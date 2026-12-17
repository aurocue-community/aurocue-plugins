//! 社区第三方 WebDAV 云盘插件（非官方）。
//! 配置/密钥只通过宿主 Host API 访问；扫描只返回音频元数据，播放解析由宿主校验代理。
#![no_main]

use extism_pdk::*;
use serde_json::{json, Value};
use std::collections::HashSet;

#[host_fn("extism:host/user")]
extern "ExtismHost" {
    fn aurora_call(input: String) -> String;
}

fn call_raw(api: &str, params: Value) -> Result<Value, String> {
    let request = json!({ "api": api, "params": params }).to_string();
    let response = unsafe { aurora_call(request) }.map_err(|error| error.to_string())?;
    serde_json::from_str::<Value>(&response).map_err(|_| "宿主返回了非 JSON 响应".to_string())
}

fn call_host(api: &str, params: Value) -> Result<Value, String> {
    let envelope = call_raw(api, params)?;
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
        .map_err(|_| plugin_error("输入必须是 JSON"))
}

fn plugin_error(message: impl Into<String>) -> WithReturnCode<Error> {
    WithReturnCode::new(Error::msg(message.into()), -1)
}

fn config_text(key: &str) -> String {
    call_host("config.get", json!({ "key": key }))
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn password() -> String {
    call_host("secret.get", json!({ "key": "password" }))
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        let b0 = bytes[index] as u32;
        let b1 = if index + 1 < bytes.len() { bytes[index + 1] as u32 } else { 0 };
        let b2 = if index + 2 < bytes.len() { bytes[index + 2] as u32 } else { 0 };
        out.push(TABLE[((b0 >> 2) & 0x3f) as usize] as char);
        out.push(TABLE[(((b0 & 0x3) << 4) | ((b1 >> 4) & 0xf)) as usize] as char);
        out.push(if index + 1 < bytes.len() { TABLE[(((b1 & 0xf) << 2) | ((b2 >> 6) & 0x3)) as usize] as char } else { '=' });
        out.push(if index + 2 < bytes.len() { TABLE[(b2 & 0x3f) as usize] as char } else { '=' });
        index += 3;
    }
    out
}

fn auth_header() -> String {
    let username = config_text("username");
    let pass = password();
    format!("Basic {}", base64_encode(format!("{username}:{pass}").as_bytes()))
}

fn origin_and_base(base_url: &str) -> Option<(String, String)> {
    let trimmed = base_url.trim().trim_end_matches('/');
    let parsed = trimmed.parse::<http_url::Url>().ok()?;
    let origin = format!("{}://{}", parsed.scheme, parsed.host_port);
    Some((origin, parsed.path.trim_end_matches('/').to_string()))
}

mod http_url {
    #[derive(Debug)]
    pub struct Url {
        pub scheme: String,
        pub host_port: String,
        pub path: String,
    }
    impl std::str::FromStr for Url {
        type Err = ();
        fn from_str(raw: &str) -> Result<Self, Self::Err> {
            let (scheme, rest) = raw.split_once("://").ok_or(())?;
            if scheme != "http" && scheme != "https" {
                return Err(());
            }
            let (host, path) = match rest.find('/') {
                Some(index) => (&rest[..index], rest[index..].to_string()),
                None => (rest, String::new()),
            };
            if host.is_empty() || host.contains(['@', '?', '#']) {
                return Err(());
            }
            Ok(Self {
                scheme: scheme.to_string(),
                host_port: host.to_string(),
                path: if path.is_empty() { "/".into() } else { path },
            })
        }
    }
}

fn xml_unescape(raw: &str) -> String {
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// 更宽松的 XML 元素提取：支持带命名空间前缀（如 `<D:response>` / `<d:response>`）。
fn find_elements(xml: &str, local_name: &str) -> Vec<String> {
    let lower = xml.to_ascii_lowercase();
    let target = local_name.to_ascii_lowercase();
    let mut out = Vec::new();
    let bytes = lower.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }
        let pos = index + 1;
        if pos < bytes.len() && bytes[pos] == b'/' {
            index += 1;
            continue;
        }
        let name_start = pos;
        let mut name_end = pos;
        while name_end < bytes.len() && bytes[name_end] != b'>' && bytes[name_end] != b'/' && !bytes[name_end].is_ascii_whitespace() {
            name_end += 1;
        }
        let name = &lower[name_start..name_end];
        let local = name.rsplit(':').next().unwrap_or(name);
        if local != target {
            index += 1;
            continue;
        }
        let Some(open_rel) = lower[index..].find('>') else { break; };
        let open_end = index + open_rel + 1;
        let self_closing = lower[index..open_end].trim_end().ends_with("/>");
        if self_closing {
            out.push(String::new());
            index = open_end;
            continue;
        }
        // 找对应的关闭标签，允许带前缀。
        let mut search = open_end;
        let mut found: Option<(usize, usize)> = None;
        while search < lower.len() {
            let Some(st) = lower[search..].find("</") else { break; };
            let tag_start = search + st + 2;
            let Some(end_rel) = lower[tag_start..].find('>') else { break; };
            let close_name = &lower[tag_start..tag_start + end_rel];
            let close_local = close_name.trim().rsplit(':').next().unwrap_or(close_name.trim());
            if close_local == target {
                found = Some((search + st, tag_start + end_rel + 1));
                break;
            }
            search = tag_start + end_rel + 1;
        }
        if let Some((close_start, close_end)) = found {
            out.push(xml[open_end..close_start].to_string());
            index = close_end;
        } else {
            break;
        }
    }
    out
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn propfind(url: &str, depth: &str) -> Result<String, String> {
    let base = config_text("baseUrl");
    if base.trim().is_empty() {
        return Err("auth_required: 请先在插件配置中填写 WebDAV 地址、账号和密码".into());
    }
    let body = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/><d:displayname/></d:prop></d:propfind>"#;
    let response = call_host(
        "http.request",
        json!({
            "method": "PROPFIND",
            "url": url,
            "headers": {
                "Authorization": auth_header(),
                "Depth": depth,
                "Content-Type": "application/xml; charset=utf-8"
            },
            "body": body,
            "timeoutMs": 4000
        }),
    )?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if status == 207 || status == 200 {
        Ok(response.get("body").and_then(Value::as_str).unwrap_or("").to_string())
    } else if status == 401 || status == 403 {
        Err("auth_required: WebDAV 认证失败，请检查账号与密码".into())
    } else {
        Err(format!("webdav_http_error: WebDAV 返回 HTTP {status}"))
    }
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn auth_status(_input: String) -> FnResult<String> {
    let base = config_text("baseUrl");
    let username = config_text("username");
    if base.trim().is_empty() {
        return Ok(json!({ "loggedIn": false, "message": "请先在插件配置中填写 WebDAV 地址、账号和密码" }).to_string());
    }
    match propfind(base.trim(), "0") {
        Ok(_) => Ok(json!({
            "loggedIn": true,
            "accountName": if username.trim().is_empty() { base.trim() } else { username.trim() },
            "message": null
        })
        .to_string()),
        Err(error) => {
            let message = error.split_once(": ").map(|(_, m)| m).unwrap_or(&error).to_string();
            Ok(json!({ "loggedIn": false, "message": message }).to_string())
        }
    }
}

#[plugin_fn]
pub fn open_auth(_input: String) -> FnResult<String> {
    let base = config_text("baseUrl");
    if base.trim().is_empty() {
        return Err(plugin_error("auth_required: 请在插件中心填写 WebDAV 配置"));
    }
    let _ = call_host(
        "log.write",
        json!({ "level": "info", "message": "WebDAV 为配置型插件：请在插件设置中填写地址与账号" }),
    );
    Ok("{}".into())
}

#[plugin_fn]
pub fn disconnect(_input: String) -> FnResult<String> {
    let _ = call_host("secret.delete", json!({ "key": "password" }));
    Ok("{}".into())
}

fn root_value() -> Value {
    let base = config_text("baseUrl");
    if base.trim().is_empty() {
        return Value::Null;
    }
    let host = base
        .parse::<http_url::Url>()
        .ok()
        .map(|url| url.host_port)
        .unwrap_or_else(|| "WebDAV".into());
    json!({ "id": "webdav-root", "path": "/", "name": host })
}

#[plugin_fn]
pub fn current_directory(_input: String) -> FnResult<String> {
    Ok(root_value().to_string())
}

#[plugin_fn]
pub fn list_roots(_input: String) -> FnResult<String> {
    let root = root_value();
    if root.is_null() {
        Ok("[]".into())
    } else {
        Ok(json!([root]).to_string())
    }
}

fn audio_extensions() -> &'static [&'static str] {
    &[
        "mp3", "flac", "m4a", "aac", "wav", "aiff", "aif", "alac", "ogg", "opus", "ape", "dsf",
        "dff", "wv",
    ]
}

fn parse_dir_listing(xml: &str, self_url: &str) -> Vec<Value> {
    let mut entries = Vec::new();
    if let Some((_origin, _)) = origin_and_base(&config_text("baseUrl")) {
        for response in find_elements(xml, "response") {
            let href = find_elements(&response, "href")
                .into_iter()
                .next()
                .map(|value| xml_unescape(value.trim()))
                .unwrap_or_default();
            if href.is_empty() {
                continue;
            }
            let decoded = percent_decode(&href);
            let is_collection = find_elements(&response, "resourcetype")
                .iter()
                .any(|value| value.to_ascii_lowercase().contains("collection"));
            if is_collection {
                continue;
            }
            let file_name = decoded.rsplit('/').next().unwrap_or(&decoded).to_string();
            let extension = file_name
                .rsplit_once('.')
                .map(|(_, ext)| ext.to_ascii_lowercase())
                .unwrap_or_default();
            if !audio_extensions().contains(&extension.as_str()) {
                continue;
            }
            let title = file_name
                .rsplit_once('.')
                .map(|(stem, _)| stem.to_string())
                .unwrap_or_else(|| file_name.clone());
            let parent = decoded
                .trim_end_matches('/')
                .rsplit_once('/')
                .map(|(parent, _)| parent.to_string())
                .unwrap_or_default();
            let folder = parent.rsplit('/').next().unwrap_or("").to_string();
            let size = find_elements(&response, "getcontentlength")
                .into_iter()
                .next()
                .and_then(|value| xml_unescape(value.trim()).parse::<u64>().ok());
            let _ = self_url;
            entries.push(json!({
                "remoteId": href,
                "remotePath": decoded,
                "title": title,
                "artist": "",
                "album": if folder.is_empty() { Value::Null } else { Value::String(folder) },
                "size": size,
                "format": extension,
                "source": "webdav"
            }));
        }
    }
    entries
}

fn list_child_collections(xml: &str, self_url: &str, origin: &str) -> Vec<String> {
    let self_path = self_url
        .strip_prefix(origin)
        .unwrap_or(self_url)
        .trim_end_matches('/');
    let mut dirs = Vec::new();
    for response in find_elements(xml, "response") {
        let href = find_elements(&response, "href")
            .into_iter()
            .next()
            .map(|value| xml_unescape(value.trim()))
            .unwrap_or_default();
        if href.is_empty() {
            continue;
        }
        let is_collection = find_elements(&response, "resourcetype")
            .iter()
            .any(|value| value.to_ascii_lowercase().contains("collection"));
        if !is_collection {
            continue;
        }
        let href_trimmed = href.trim_end_matches('/');
        if href_trimmed == self_path || href_trimmed.is_empty() {
            continue;
        }
        let resolved = if href.starts_with("http://") || href.starts_with("https://") {
            href.trim_end_matches('/').to_string()
        } else if href.starts_with('/') {
            format!("{origin}{}", href.trim_end_matches('/'))
        } else {
            format!("{origin}/{href}").trim_end_matches('/').to_string()
        };
        dirs.push(resolved);
    }
    dirs
}

#[plugin_fn]
pub fn scan_audio(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let base = config_text("baseUrl");
    if base.trim().is_empty() {
        return Err(plugin_error("auth_required: 请先配置 WebDAV 地址与账号"));
    }
    let (origin, base_path) = origin_and_base(&base)
        .ok_or_else(|| plugin_error("invalid_config: WebDAV 地址格式不合法，需要 http(s)://host/path"))?;
    let start = format!("{origin}{}", if base_path.is_empty() { "/" } else { &base_path });
    let mut queue = vec![start.clone()];
    let mut visited = HashSet::new();
    visited.insert(start);
    let mut entries = Vec::new();
    let mut dirs_scanned = 0usize;
    let mut errors = Vec::new();
    while !queue.is_empty() && dirs_scanned < 120 && entries.len() < 2000 {
        let dir = queue.remove(0);
        dirs_scanned += 1;
        match propfind(&dir, "1") {
            Ok(xml) => {
                entries.extend(parse_dir_listing(&xml, &dir));
                for child in list_child_collections(&xml, &dir, &origin) {
                    if visited.insert(child.clone()) {
                        queue.push(child);
                    }
                }
            }
            Err(error) => errors.push(error.split_once(": ").map(|(_, m)| m.to_string()).unwrap_or(error)),
        }
    }
    let _ = request;
    Ok(json!({
        "entries": entries,
        "failed": errors.len(),
        "errors": errors.into_iter().take(10).collect::<Vec<_>>()
    })
    .to_string())
}

#[plugin_fn]
pub fn resolve_stream(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let remote = ["remoteId", "sourceId"]
        .iter()
        .find_map(|key| request.get(*key).and_then(Value::as_str))
        .unwrap_or("")
        .trim();
    if remote.is_empty() {
        return Err(plugin_error("invalid_contract: 缺少 WebDAV 文件标识"));
    }
    let base = config_text("baseUrl");
    let (origin, _) = origin_and_base(&base)
        .ok_or_else(|| plugin_error("invalid_config: WebDAV 地址格式不合法"))?;
    let url = if remote.starts_with("http://") || remote.starts_with("https://") {
        remote.to_string()
    } else if remote.starts_with('/') {
        format!("{origin}{remote}")
    } else {
        format!("{origin}/{remote}")
    };
    let filename = percent_decode(remote)
        .rsplit('/')
        .next()
        .unwrap_or("track")
        .to_string();
    Ok(json!({
        "url": url,
        "headers": [["Authorization", auth_header()]],
        "filename": filename
    })
    .to_string())
}
