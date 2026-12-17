//! 社区第三方网易云歌单同步插件（非官方）。
//! 只把远程歌单/曲目元数据交给宿主；不返回任何音频 URL 字段。
#![no_main]

use extism_pdk::*;
use serde_json::{json, Value};

#[host_fn("extism:host/user")]
extern "ExtismHost" {
    fn aurora_call(input: String) -> String;
}

const LOGIN_URL_PREFIX: &str = "https://music.163.com/login?codekey=";
const COOKIE_SECRET_KEY: &str = "session_cookie";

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

fn api_base() -> String {
    let value = call_host("config.get", json!({ "key": "apiBase" }))
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default();
    let trimmed = value.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        "https://music.163.com".to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_input(input: &str) -> Result<Value, String> {
    serde_json::from_str::<Value>(if input.trim().is_empty() { "{}" } else { input })
        .map_err(|_| "输入必须是 JSON".to_string())
}

fn plugin_error(message: impl Into<String>) -> WithReturnCode<Error> {
    WithReturnCode::new(Error::msg(message.into()), -1)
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

fn stored_cookie() -> Option<String> {
    call_host("secret.get", json!({ "key": COOKIE_SECRET_KEY }))
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .filter(|value| !value.trim().is_empty())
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

fn pending_unikey() -> Option<String> {
    call_host("kv.get", json!({ "key": "qr_unikey" }))
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .filter(|value| !value.trim().is_empty())
}

fn set_pending_unikey(unikey: &str) {
    let _ = call_host(
        "kv.set",
        json!({ "key": "qr_unikey", "value": unikey }),
    );
}

fn clear_pending_unikey() {
    let _ = call_host("kv.delete", json!({ "key": "qr_unikey" }));
}

fn api_get(url: &str, cookie: Option<&str>) -> Result<Value, String> {
    let mut headers = json!({
        "Referer": "https://music.163.com/",
        "Accept": "application/json",
        "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    });
    if let Some(cookie) = cookie {
        headers["Cookie"] = Value::String(cookie.to_string());
    }
    let response = call_host(
        "http.request",
        json!({ "method": "GET", "url": url, "headers": headers, "timeoutMs": 4000 }),
    )?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(format!("netease_http_error: 网易云接口返回 HTTP {status}"));
    }
    let body = response.get("body").and_then(Value::as_str).unwrap_or("{}");
    serde_json::from_str::<Value>(body)
        .map_err(|_| "netease_parse_error: 网易云响应不是合法 JSON".to_string())
}

fn api_post_form(url: &str, body: &str) -> Result<Value, String> {
    let headers = json!({
        "Referer": "https://music.163.com/",
        "Accept": "application/json",
        "Content-Type": "application/x-www-form-urlencoded",
        "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    });
    let response = call_host(
        "http.request",
        json!({ "method": "POST", "url": url, "headers": headers, "body": body, "timeoutMs": 4000 }),
    )?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(format!("netease_http_error: 网易云接口返回 HTTP {status}"));
    }
    let response_body = response.get("body").and_then(Value::as_str).unwrap_or("{}");
    serde_json::from_str::<Value>(response_body)
        .map_err(|_| "netease_parse_error: 网易云响应不是合法 JSON".to_string())
}

fn fetch_account(cookie: &str) -> Result<Option<(String, String)>, String> {
    let value = api_get(&format!("{}/api/nuser/account/get", api_base()), Some(cookie))?;
    let code = value.get("code").and_then(Value::as_u64).unwrap_or(200);
    if code != 200 {
        return Ok(None);
    }
    let account_id = value
        .pointer("/account/id")
        .and_then(|id| {
            id.as_str()
                .map(str::to_string)
                .or_else(|| id.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    let profile_id = value
        .pointer("/profile/userId")
        .and_then(|id| {
            id.as_str()
                .map(str::to_string)
                .or_else(|| id.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    let uid = if !profile_id.trim().is_empty() { profile_id } else { account_id };
    if uid.trim().is_empty() {
        return Ok(None);
    }
    let nickname = value
        .pointer("/profile/nickname")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    Ok(Some((uid, nickname)))
}

fn extract_cookie(value: &Value) -> Option<String> {
    if let Some(cookie) = value.get("cookie").and_then(Value::as_str) {
        let trimmed = cookie.trim();
        if trimmed.contains("MUSIC_U=") {
            return Some(trimmed.to_string());
        }
    }
    None
}

fn message_without_code(error: &str) -> String {
    error
        .split_once(": ")
        .map(|(_, message)| message.to_string())
        .unwrap_or_else(|| error.to_string())
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn open_auth(_input: String) -> FnResult<String> {
    let value = api_post_form(&format!("{}/api/login/qrcode/unikey", api_base()), "type=1")
        .map_err(|error| plugin_error(message_without_code(&error)))?;
    let unikey = value
        .get("unikey")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if unikey.is_empty() {
        return Err(plugin_error("登录二维码生成失败，请稍后重试"));
    }
    set_pending_unikey(&unikey);
    let _ = call_host(
        "log.write",
        json!({
            "level": "info",
            "message": format!("请用网易云音乐 App 扫码登录：{LOGIN_URL_PREFIX}{unikey}")
        }),
    );
    Ok(json!({ "loginUrl": format!("{LOGIN_URL_PREFIX}{unikey}") }).to_string())
}

#[plugin_fn]
pub fn auth_status(_input: String) -> FnResult<String> {
    if let Some(cookie) = stored_cookie() {
        match fetch_account(&cookie) {
            Ok(Some((_uid, nickname))) => {
                return Ok(json!({
                    "loggedIn": true,
                    "accountName": if nickname.is_empty() { "已登录网易云".to_string() } else { nickname },
                    "message": null
                })
                .to_string());
            }
            Ok(None) => {
                delete_cookie();
            }
            Err(error) => {
                return Ok(json!({
                    "loggedIn": false,
                    "message": message_without_code(&error)
                })
                .to_string());
            }
        }
    }
    let Some(unikey) = pending_unikey() else {
        return Ok(json!({
            "loggedIn": false,
            "message": "点击「打开登录窗口」生成网易云扫码登录链接"
        })
        .to_string());
    };
    let body = format!("key={}&type=1", percent_encode(&unikey));
    let value = match api_post_form(&format!("{}/api/login/qrcode/client/login", api_base()), &body) {
        Ok(value) => value,
        Err(error) => {
            return Ok(json!({
                "loggedIn": false,
                "message": message_without_code(&error)
            })
            .to_string());
        }
    };
    let code = value.get("code").and_then(Value::as_u64).unwrap_or(0);
    match code {
        803 => {
            let Some(cookie) = extract_cookie(&value) else {
                clear_pending_unikey();
                return Ok(json!({
                    "loggedIn": false,
                    "message": "扫码已确认但未取到登录态，请重新打开登录窗口后再扫码"
                })
                .to_string());
            };
            save_cookie(&cookie);
            clear_pending_unikey();
            match fetch_account(&cookie) {
                Ok(Some((_uid, nickname))) => Ok(json!({
                    "loggedIn": true,
                    "accountName": if nickname.is_empty() { "已登录网易云".to_string() } else { nickname },
                    "message": null
                })
                .to_string()),
                _ => Ok(json!({
                    "loggedIn": true,
                    "accountName": "已登录网易云",
                    "message": null
                })
                .to_string()),
            }
        }
        800 => {
            clear_pending_unikey();
            Ok(json!({
                "loggedIn": false,
                "message": "登录二维码已过期，请重新点击「打开登录窗口」"
            })
            .to_string())
        }
        801 | 802 => Ok(json!({
            "loggedIn": false,
            "message": format!(
                "请在浏览器打开 {LOGIN_URL_PREFIX}{unikey} ，用网易云音乐 App 扫码（等待确认），完成后点「刷新状态」"
            )
        })
        .to_string()),
        _ => Ok(json!({
            "loggedIn": false,
            "message": format!(
                "请在浏览器打开 {LOGIN_URL_PREFIX}{unikey} 用网易云音乐 App 扫码登录后点「刷新状态」"
            )
        })
        .to_string()),
    }
}

#[plugin_fn]
pub fn list_playlists(_input: String) -> FnResult<String> {
    let cookie = stored_cookie()
        .ok_or_else(|| plugin_error("auth_required: 请先打开登录链接完成网易云扫码登录"))?;
    let (uid, _nickname) =
        fetch_account(&cookie).map_err(|error| plugin_error(message_without_code(&error)))?
        .ok_or_else(|| plugin_error("auth_required: 登录态已失效，请重新扫码登录"))?;
    let url = format!(
        "{}/api/user/playlist?uid={}&limit=1000&offset=0",
        api_base(),
        percent_encode(&uid)
    );
    let value = api_get(&url, Some(&cookie))
        .map_err(|error| plugin_error(message_without_code(&error)))?;
    let playlists = value
        .get("playlist")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut output = Vec::new();
    for item in playlists {
        let id = item
            .get("id")
            .and_then(|id| {
                id.as_str()
                    .map(str::to_string)
                    .or_else(|| id.as_u64().map(|n| n.to_string()))
            })
            .unwrap_or_default();
        let name = item.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
        if id.is_empty() || name.is_empty() {
            continue;
        }
        let track_count = item
            .get("trackCount")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let cover = item
            .get("coverImgUrl")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| value.starts_with("http"))
            .map(str::to_string);
        output.push(json!({
            "remoteId": id,
            "name": name,
            "trackCount": track_count,
            "cover": cover
        }));
    }
    Ok(Value::Array(output).to_string())
}

fn parse_song(song: &Value) -> Option<Value> {
    let id = song
        .get("id")
        .and_then(|id| {
            id.as_str()
                .map(str::to_string)
                .or_else(|| id.as_u64().map(|n| n.to_string()))
        })
        .unwrap_or_default();
    let title = song.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if title.is_empty() {
        return None;
    }
    let mut artists: Vec<String> = Vec::new();
    for key in ["ar", "artists"] {
        if let Some(list) = song.get(key).and_then(Value::as_array) {
            for artist in list {
                if let Some(name) = artist.get("name").and_then(Value::as_str) {
                    let name = name.trim();
                    if !name.is_empty() {
                        artists.push(name.to_string());
                    }
                }
            }
            if !artists.is_empty() {
                break;
            }
        }
    }
    let artist = if artists.is_empty() {
        "未知歌手".to_string()
    } else {
        artists.join(" / ")
    };
    let album_obj = song.get("al").or_else(|| song.get("album"));
    let album = album_obj
        .and_then(|value| value.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let cover = album_obj
        .and_then(|value| value.get("picUrl"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| value.starts_with("http"))
        .map(str::to_string);
    let duration_ms = song.get("dt").or_else(|| song.get("duration")).and_then(Value::as_u64);
    let duration = duration_ms.map(|ms| ms as f64 / 1000.0).filter(|value| *value > 0.0);
    Some(json!({
        "remoteTrackId": if id.is_empty() { Value::Null } else { Value::String(id) },
        "title": title,
        "artist": artist,
        "album": album,
        "cover": cover,
        "duration": duration
    }))
}

fn fetch_songs_by_ids(cookie: &str, ids: &[String]) -> Result<Vec<Value>, String> {
    let mut entries = Vec::new();
    for chunk in ids.chunks(200) {
        let joined = format!(
            "[{}]",
            chunk
                .iter()
                .map(|id| percent_encode(id))
                .collect::<Vec<_>>()
                .join(",")
        );
        let url = format!(
            "{}/api/song/detail?ids={}",
            api_base(),
            percent_encode(&joined)
        );
        let value = api_get(&url, Some(cookie))?;
        for song in value.get("songs").and_then(Value::as_array).cloned().unwrap_or_default() {
            if let Some(entry) = parse_song(&song) {
                entries.push(entry);
            }
        }
    }
    Ok(entries)
}

#[plugin_fn]
pub fn fetch_playlist(input: String) -> FnResult<String> {
    let request = parse_input(&input).map_err(plugin_error)?;
    let playlist_id = request
        .get("remotePlaylistId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if playlist_id.is_empty() || !playlist_id.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(plugin_error("invalid_contract: 远程歌单 ID 不合法"));
    }
    let cookie = stored_cookie()
        .ok_or_else(|| plugin_error("auth_required: 请先完成网易云扫码登录"))?;
    let url = format!(
        "{}/api/playlist/detail?id={}",
        api_base(),
        percent_encode(&playlist_id)
    );
    let value = api_get(&url, Some(&cookie)).map_err(|error| plugin_error(message_without_code(&error)))?;
    let playlist = value
        .get("playlist")
        .cloned()
        .ok_or_else(|| plugin_error("netease_parse_error: 远程歌单不存在或接口返回异常"))?;
    let name = playlist.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if name.is_empty() {
        return Err(plugin_error("netease_parse_error: 远程歌单名称为空"));
    }
    let mut entries = Vec::new();
    let track_ids: Vec<String> = playlist
        .get("trackIds")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.get("id").and_then(|id| {
                        id.as_str()
                            .map(str::to_string)
                            .or_else(|| id.as_u64().map(|n| n.to_string()))
                    })
                })
                .take(5000)
                .collect()
        })
        .unwrap_or_default();
    if !track_ids.is_empty() {
        if let Ok(fetched) = fetch_songs_by_ids(&cookie, &track_ids) {
            entries = fetched;
        }
    }
    if entries.is_empty() {
        if let Some(tracks) = playlist.get("tracks").and_then(Value::as_array) {
            for track in tracks {
                if let Some(entry) = parse_song(track) {
                    entries.push(entry);
                }
            }
        }
    }
    Ok(json!({
        "remoteId": playlist_id,
        "name": name,
        "entries": entries
    })
    .to_string())
}
