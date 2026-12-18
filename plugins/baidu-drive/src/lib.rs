//! 社区第三方百度网盘云盘插件（非官方）。
//! 用户通过宿主打开的应用内登录窗口登录百度网盘；宿主按权限白名单把登录 Cookie
//! 交给插件保存到本机加密存储，插件用页面对应接口列出目录、同步音频并解析播放直链。
#![no_main]

use extism_pdk::*;
use serde_json::{json, Value};

const COOKIE_SECRET_KEY: &str = "session_cookie";
const PAGE_SIZE: u32 = 100;
const MAX_DEPTH: u32 = 20;
const MAX_REQUESTS_PER_CALL: usize = 4;
const MAX_ENTRIES_PER_CALL: usize = 1000;
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const AUDIO_EXTENSIONS: &[&str] = &[
    "flac", "mp3", "m4a", "aac", "wav", "aiff", "aif", "alac", "ape", "ogg", "opus", "wma",
    "dsf", "dff",
];

#[host_fn("extism:host/user")]
extern "ExtismHost" {
    fn aurora_call(input: String) -> String;
}

fn call_host(api: &str, params: Value) -> Result<Value, String> {
    let request = json!({ "api": api, "params": params }).to_string();
    let response = unsafe { aurora_call(request) }.map_err(|error| error.to_string())?;
    let envelope: Value = serde_json::from_str(&response)
        .map_err(|_| "宿主返回了非 JSON 响应".to_string())?;
    if envelope.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(envelope.get("result").cloned().unwrap_or(Value::Null));
    }
    let code = envelope
        .pointer("/error/code")
        .and_then(Value::as_str)
        .unwrap_or("host_error");
    let message = envelope
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("宿主调用失败");
    Err(format!("{code}: {message}"))
}

fn parse_input(input: &str) -> Result<Value, WithReturnCode<Error>> {
    serde_json::from_str::<Value>(if input.trim().is_empty() { "{}" } else { input })
        .map_err(|_| WithReturnCode::new(Error::msg("输入必须是 JSON"), -1))
}

fn stored_cookie() -> Option<String> {
    call_host("secret.get", json!({ "key": COOKIE_SECRET_KEY }))
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn save_cookie(cookie: &str) {
    let _ = call_host(
        "secret.set",
        json!({ "key": COOKIE_SECRET_KEY, "value": cookie }),
    );
}

fn delete_cookie() {
    let _ = call_host("secret.delete", json!({ "key": COOKIE_SECRET_KEY }));
}

fn log(level: &str, message: &str) {
    let _ = call_host(
        "log.write",
        json!({ "level": level, "message": message }),
    );
}

fn percent_encode(raw: &str) -> String {
    let mut out = String::new();
    for byte in raw.as_bytes() {
        let ch = *byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return Vec::new();
    }
    let mut s: [u8; 256] = [0; 256];
    for (i, item) in s.iter_mut().enumerate() {
        *item = i as u8;
    }
    let mut j: u8 = 0;
    for i in 0..256usize {
        j = j
            .wrapping_add(s[i])
            .wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let mut i: u8 = 0;
    j = 0;
    let mut out = Vec::with_capacity(data.len());
    for byte in data {
        i = i.wrapping_add(1);
        j = j.wrapping_add(s[i as usize]);
        s.swap(i as usize, j as usize);
        let k = s[(s[i as usize].wrapping_add(s[j as usize])) as usize];
        out.push(byte ^ k);
    }
    out
}

fn text_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn value_text(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

fn normalize_dir(input: &str) -> String {
    let mut dir = input.trim().to_string();
    if dir.is_empty() {
        dir = "/".into();
    }
    if !dir.starts_with('/') {
        dir.insert(0, '/');
    }
    while dir.len() > 1 && dir.ends_with('/') {
        dir.pop();
    }
    dir
}

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_audio_name(name: &str) -> bool {
    AUDIO_EXTENSIONS.contains(&extension(name).as_str())
}

fn is_dir_entry(entry: &Value) -> bool {
    match entry.get("isdir") {
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(value)) => value.as_i64().unwrap_or(0) != 0,
        Some(Value::String(value)) => value.trim() == "1",
        _ => false,
    }
}

fn fs_id(entry: &Value) -> Option<String> {
    entry
        .get("fs_id")
        .or_else(|| entry.get("fsid"))
        .map(|value| match value {
            Value::String(text) => text.trim().to_string(),
            Value::Number(number) => number.to_string(),
            _ => String::new(),
        })
        .filter(|value| !value.is_empty())
}

fn number_or_string(value: Option<&Value>) -> u64 {
    value
        .and_then(|value| {
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
        })
        .unwrap_or(0)
}

fn cover_of(entry: &Value) -> Option<String> {
    entry
        .get("thumbs")
        .and_then(|thumbs| {
            thumbs
                .get("url1")
                .or_else(|| thumbs.get("url2"))
                .or_else(|| thumbs.get("url3"))
                .and_then(Value::as_str)
        })
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// 与宿主 `scanner::parse_file_name` 保持同样的命名理解。
fn parse_file_name(name: &str, path: &str) -> (String, String, String) {
    let stem = name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name);
    let mut title_part = stem.trim();
    let mut album = String::new();
    if let Some(open) = title_part.rfind('[') {
        if title_part.ends_with(']') && open + 1 < title_part.len() - 1 {
            album = title_part[open + 1..title_part.len() - 1].trim().to_string();
            title_part = title_part[..open].trim();
        }
    }
    let trimmed = title_part.trim_start();
    let leading_digits = trimmed
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .count();
    if leading_digits > 0 && leading_digits < 4 {
        let rest = trimmed[leading_digits..].trim_start_matches(['.', '-', '_', ' ', '、']);
        if !rest.is_empty() {
            title_part = rest.trim();
        }
    }
    if let Some((title, artist)) = title_part.rsplit_once(" - ") {
        let title = title.trim();
        let artist = artist.trim();
        if !title.is_empty() && !artist.is_empty() && !album.is_empty() {
            return (title.to_string(), artist.to_string(), album);
        }
    }
    if album.is_empty() {
        let parts: Vec<&str> = title_part
            .split(" - ")
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() >= 3 {
            let artist = parts[0];
            let title = parts[parts.len() - 1];
            let album = parts[1..parts.len() - 1].join(" - ");
            if !artist.is_empty() && !title.is_empty() {
                return (title.to_string(), artist.to_string(), album);
            }
        }
    }
    let fallback_album = album_or_parent(&album, path);
    (title_part.trim().to_string(), "未知歌手".into(), fallback_album)
}

fn album_or_parent(album: &str, path: &str) -> String {
    if !album.trim().is_empty() {
        return album.trim().to_string();
    }
    path.rsplit('/')
        .nth(1)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("")
        .to_string()
}

fn api_get(cookie: &str, path: &str) -> Result<Value, String> {
    let url = format!("https://pan.baidu.com{path}");
    let headers = json!({
        "Cookie": cookie,
        "User-Agent": UA,
        "Referer": "https://pan.baidu.com/disk/main",
        "Accept": "application/json, text/plain, */*",
        "X-Requested-With": "XMLHttpRequest"
    });
    let response = call_host(
        "http.request",
        json!({ "method": "GET", "url": url, "headers": headers, "timeoutMs": 8000 }),
    )?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(format!("upstream_failed: 百度接口返回 HTTP {status}"));
    }
    let body = response.get("body").and_then(Value::as_str).unwrap_or("");
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| "auth_required: 百度返回了网页，登录可能已失效，请打开登录窗口重新登录".to_string())?;
    let errno = parsed.get("errno").and_then(Value::as_i64).unwrap_or(0);
    if errno != 0 {
        let message = parsed
            .get("show_msg")
            .or_else(|| parsed.get("errmsg"))
            .and_then(Value::as_str)
            .unwrap_or("未知错误");
        if matches!(errno, -6 | 111 | 31045) {
            return Err(format!("auth_required: 百度登录已过期（errno {errno}），请重新登录"));
        }
        return Err(format!("upstream_failed: 百度接口返回 errno {errno}：{message}"));
    }
    Ok(parsed)
}

fn template_vars(cookie: &str, fields: &str) -> Result<Value, String> {
    let fields = percent_encode(fields);
    let parsed = api_get(
        cookie,
        &format!(
            "/api/gettemplatevariable?fields={fields}&app_id=250528&web=1&clienttype=0"
        ),
    )?;
    Ok(parsed.get("result").cloned().unwrap_or(Value::Null))
}

fn auth_status_value(cookie: Option<&str>) -> Value {
    let Some(cookie) = cookie.filter(|value| !value.is_empty()) else {
        return json!({
            "loggedIn": false,
            "accountName": null,
            "message": "请先打开百度网盘登录窗口登录，登录后点刷新状态"
        });
    };
    match template_vars(cookie, r#"["bdstoken","username"]"#) {
        Ok(result) => {
            let username = text_field(&result, "username").trim().to_string();
            let bdstoken = text_field(&result, "bdstoken").trim();
            if !username.is_empty() || !bdstoken.is_empty() {
                json!({
                    "loggedIn": true,
                    "accountName": if username.is_empty() { Value::Null } else { Value::String(username) },
                    "message": null
                })
            } else {
                json!({
                    "loggedIn": false,
                    "accountName": null,
                    "message": "登录状态已失效，请在登录窗口重新登录百度网盘"
                })
            }
        }
        Err(error) => json!({
            "loggedIn": false,
            "accountName": null,
            "message": error.split_once(": ").map(|(_, m)| m).unwrap_or(&error)
        }),
    }
}

fn list_page(cookie: &str, dir: &str, page: u32) -> Result<Vec<Value>, String> {
    let dir = normalize_dir(dir);
    let parsed = api_get(
        cookie,
        &format!(
            "/api/list?dir={}&order=name&desc=0&num={PAGE_SIZE}&page={page}&clienttype=0&app_id=250528&web=1",
            percent_encode(&dir)
        ),
    )?;
    let mut data = parsed;
    if let Some(inner) = data.get("data") {
        if inner.get("list").is_some() {
            data = inner.clone();
        }
    }
    Ok(data
        .get("list")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default())
}

fn build_entry(item: &Value) -> Option<Value> {
    if is_dir_entry(item) {
        return None;
    }
    let name = text_field(item, "server_filename").trim();
    let path = text_field(item, "path").trim();
    if name.is_empty() || path.is_empty() || !is_audio_name(name) {
        return None;
    }
    let id = fs_id(item)?;
    let (title, artist, album) = parse_file_name(name, path);
    let size = number_or_string(item.get("size"));
    let format = extension(name);
    let quality = match format.as_str() {
        "flac" | "wav" | "aiff" | "aif" | "alac" | "ape" | "dsf" | "dff" => "无损",
        _ => "标准",
    };
    Some(json!({
        "remoteId": id,
        "sourceId": id,
        "source": "baidu-web",
        "remotePath": path,
        "title": title,
        "artist": artist,
        "album": album,
        "cover": cover_of(item),
        "size": size,
        "format": format,
        "quality": quality
    }))
}

fn root_path_from_config() -> String {
    call_host("config.get", json!({ "key": "rootPath" }))
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .map(|value| normalize_dir(&value))
        .unwrap_or_else(|| "/".into())
}

fn folder_name(path: &str) -> String {
    if path == "/" {
        return "百度网盘".into();
    }
    path.rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or("百度网盘")
        .to_string()
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn health(_input: String) -> FnResult<String> {
    Ok(json!({
        "online": true,
        "message": "百度网盘云盘插件已就绪；请打开登录窗口登录后刷新状态"
    })
    .to_string())
}

#[plugin_fn]
pub fn open_auth(_input: String) -> FnResult<String> {
    log("info", "已打开百度网盘登录窗口；登录后点「刷新状态」同步登录态");
    Ok(json!({ "loginUrl": "https://pan.baidu.com/disk/main" }).to_string())
}

/// 宿主从应用内登录窗口按网络白名单读取 Cookie 后调用；仅保存登录态到本机加密存储。
#[plugin_fn]
pub fn import_cookie(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let cookie = request
        .get("cookie")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if cookie.is_empty() || cookie.len() > 16 * 1024 || !cookie.contains("BDUSS=") {
        return Ok("{}".into());
    }
    save_cookie(cookie);
    log("info", "已同步百度网盘登录态到本机加密存储");
    Ok("{}".into())
}

#[plugin_fn]
pub fn auth_status(_input: String) -> FnResult<String> {
    let cookie = stored_cookie();
    Ok(auth_status_value(cookie.as_deref()).to_string())
}

#[plugin_fn]
pub fn disconnect(_input: String) -> FnResult<String> {
    delete_cookie();
    log("info", "已断开百度网盘登录态");
    Ok("{}".into())
}

#[plugin_fn]
pub fn current_directory(_input: String) -> FnResult<String> {
    let path = root_path_from_config();
    let name = folder_name(&path);
    Ok(json!({ "id": path, "path": path, "name": name }).to_string())
}

#[plugin_fn]
pub fn list_roots(_input: String) -> FnResult<String> {
    Ok("[]".to_string())
}

#[plugin_fn]
pub fn scan_audio(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let cookie = stored_cookie()
        .ok_or_else(|| WithReturnCode::new(Error::msg("auth_required: 请先打开登录窗口登录百度网盘"), -1))?;
    let mut queue: std::collections::VecDeque<(String, u32, u32)> = std::collections::VecDeque::new();
    if let Some(cursor) = request.get("cursor").and_then(Value::as_str) {
        if !cursor.trim().is_empty() {
            if let Ok(value) = serde_json::from_str::<Value>(cursor) {
                if let Some(items) = value.get("queue").and_then(Value::as_array) {
                    for item in items {
                        let dir = normalize_dir(text_field(item, "dir"));
                        let page = item.get("page").and_then(Value::as_u64).unwrap_or(1).max(1) as u32;
                        let depth = item.get("depth").and_then(Value::as_u64).unwrap_or(0) as u32;
                        queue.push_back((dir, page, depth));
                    }
                }
            }
        }
    }
    if queue.is_empty() {
        let roots: Vec<String> = request
            .get("roots")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(normalize_dir)
                    .collect()
            })
            .unwrap_or_default();
        let roots = if roots.is_empty() {
            vec![extract_root(&request)]
        } else {
            roots
        };
        for root in roots {
            queue.push_back((root, 1, 0));
        }
    }

    let mut entries: Vec<Value> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut failed = 0u32;
    let mut requests = 0usize;
    let mut throttled = false;
    while !queue.is_empty()
        && requests < MAX_REQUESTS_PER_CALL
        && entries.len() < MAX_ENTRIES_PER_CALL
    {
        let Some((dir, page, depth)) = queue.pop_front() else {
            break;
        };
        requests += 1;
        let list = match list_page(&cookie, &dir, page) {
            Ok(list) => list,
            Err(error) => {
                if error.contains("http_rate_limited") || error.contains("请求过于频繁") {
                    // 宿主限流按分钟窗口计数；保留当前目录，下一轮再继续。
                    queue.push_front((dir, page, depth));
                    throttled = true;
                    break;
                }
                failed += 1;
                if errors.len() < 50 {
                    errors.push(format!("{dir}: {error}"));
                }
                continue;
            }
        };
        if list.is_empty() {
            continue;
        }
        if list.len() >= PAGE_SIZE as usize {
            if page >= 50 {
                failed += 1;
                if errors.len() < 50 {
                    errors.push(format!("{dir}: 超过 50 页，已截断"));
                }
            } else {
                queue.push_front((dir.clone(), page + 1, depth));
            }
        }
        for item in &list {
            if is_dir_entry(item) {
                let path = text_field(item, "path").trim();
                if !path.is_empty() && depth < MAX_DEPTH {
                    queue.push_back((normalize_dir(path), 1, depth + 1));
                }
                continue;
            }
            if let Some(entry) = build_entry(item) {
                entries.push(entry);
                if entries.len() >= MAX_ENTRIES_PER_CALL {
                    break;
                }
            }
        }
    }
    let done = queue.is_empty();
    let mut response = json!({
        "entries": entries,
        "failed": failed,
        "errors": errors,
        "done": done
    });
    if !done {
        let cursor_items: Vec<Value> = queue
            .iter()
            .map(|(dir, page, depth)| json!({ "dir": dir, "page": page, "depth": depth }))
            .collect();
        response["cursor"] = Value::String(json!({ "queue": cursor_items }).to_string());
        response["throttleMs"] = json!(if throttled { 5000 } else { 4500 });
    }
    Ok(response.to_string())
}

fn extract_root(request: &Value) -> String {
    request
        .get("root")
        .and_then(Value::as_str)
        .map(normalize_dir)
        .unwrap_or_else(|| "/".into())
}

#[plugin_fn]
pub fn resolve_stream(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let from_id = request
        .get("id")
        .and_then(Value::as_str)
        .and_then(|id| id.rsplit_once(':').map(|(_, id)| id));
    let remote_id = request
        .get("remoteId")
        .and_then(Value::as_str)
        .or_else(|| request.get("sourceId").and_then(Value::as_str))
        .or(from_id)
        .unwrap_or("")
        .trim();
    if remote_id.is_empty() || remote_id.len() > 64 {
        return Err(WithReturnCode::new(Error::msg("invalid_argument: 缺少合法的百度文件 ID"), -1));
    }
    let cookie = stored_cookie()
        .ok_or_else(|| WithReturnCode::new(Error::msg("auth_required: 请先打开登录窗口登录百度网盘"), -1))?;
    let vars = template_vars(&cookie, r#"["sign1","sign3","timestamp","bdstoken"]"#)
        .map_err(|error| WithReturnCode::new(Error::msg(error), -1))?;
    let sign1 = value_text(&vars, "sign1");
    let sign3 = value_text(&vars, "sign3");
    let timestamp = value_text(&vars, "timestamp");
    let bdstoken = value_text(&vars, "bdstoken");
    if sign1.is_empty() || sign3.is_empty() || timestamp.is_empty() {
        return Err(WithReturnCode::new(
            Error::msg("upstream_failed: 没有拿到百度下载签名，请在登录窗口重新进入网盘页后重试"),
            -1,
        ));
    }
    let sign = base64_encode(&rc4(sign3.as_bytes(), sign1.as_bytes()));
    let fsid = if remote_id.chars().all(|ch| ch.is_ascii_digit()) {
        remote_id.to_string()
    } else {
        serde_json::to_string(remote_id).unwrap_or_else(|_| format!("\"{remote_id}\""))
    };
    let fidlist = format!("[{fsid}]");
    let mut path = format!(
        "/api/download?sign={}&timestamp={}&fidlist={}&type=dlink&vip=2&clienttype=0&app_id=250528&web=1&channel=chunlei",
        percent_encode(&sign),
        percent_encode(&timestamp),
        percent_encode(&fidlist)
    );
    if !bdstoken.trim().is_empty() {
        path.push_str(&format!("&bdstoken={}", percent_encode(bdstoken.trim())));
    }
    let response = api_get(&cookie, &path).map_err(|error| WithReturnCode::new(Error::msg(error), -1))?;
    let data = if response
        .pointer("/data/dlink")
        .is_some()
    {
        response.get("data").cloned().unwrap_or(Value::Null)
    } else {
        response
    };
    let dlink = match data.get("dlink") {
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Array(items)) => items
            .first()
            .and_then(|item| item.get("dlink"))
            .and_then(Value::as_str)
            .map(str::to_string),
        Some(Value::Object(map)) => map
            .get("dlink")
            .and_then(Value::as_str)
            .map(str::to_string),
        _ => None,
    }
    .map(|value| value.trim().to_string())
    .filter(|value| value.starts_with("http://") || value.starts_with("https://"))
    .ok_or_else(|| WithReturnCode::new(Error::msg("upstream_failed: 没有拿到百度下载直链"), -1))?;
    Ok(json!({
        "url": dlink,
        "headers": [
            ["User-Agent", UA],
            ["Referer", "https://pan.baidu.com/"],
            ["Cookie", cookie]
        ],
        "filename": Value::Null,
        "size": Value::Null
    })
    .to_string())
}
