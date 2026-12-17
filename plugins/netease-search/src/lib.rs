//! 社区第三方网易云音乐搜索插件（非官方）。
//! 只返回曲目元数据；播放由宿主按 manifest.playbackSource=wy 交给用户导入的 LX 音源脚本。
#![no_main]

use extism_pdk::*;
use serde_json::{json, Value};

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

fn value_text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => {
            let trimmed = text.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        }
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn health(_input: String) -> FnResult<String> {
    Ok(json!({ "online": true, "message": "已配置网易云公开搜索接口（第三方来源）" }).to_string())
}

#[plugin_fn]
pub fn search(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let query = request
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if query.is_empty() {
        return Err(WithReturnCode::new(Error::msg("搜索关键词为空"), -1));
    }
    let page = request.get("page").and_then(Value::as_u64).unwrap_or(1).max(1);
    let limit = request
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 50);
    let offset = (page - 1) * limit;
    let url = format!(
        "https://music.163.com/api/search/get?s={}&type=1&limit={limit}&offset={offset}",
        percent_encode(query)
    );
    let response = call_host(
        "http.request",
        json!({
            "method": "GET",
            "url": url,
            "headers": { "Accept": "application/json", "Referer": "https://music.163.com/" },
            "timeoutMs": 6000
        }),
    )
    .map_err(|message| WithReturnCode::new(Error::msg(message), -1))?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(WithReturnCode::new(
            Error::msg(format!("网易云搜索返回 HTTP {status}")),
            -1,
        ));
    }
    let body = response.get("body").and_then(Value::as_str).unwrap_or("{}");
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| WithReturnCode::new(Error::msg("网易云响应不是合法 JSON"), -1))?;
    let code = parsed.get("code").and_then(Value::as_i64).unwrap_or(-1);
    if code != 200 {
        return Err(WithReturnCode::new(
            Error::msg(format!("网易云搜索返回错误码 {code}")),
            -1,
        ));
    }
    let result = parsed.get("result").cloned().unwrap_or(Value::Null);
    let total = result.get("songCount").and_then(Value::as_u64);
    let songs = result
        .get("songs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut items = Vec::new();
    for song in songs {
        let id = value_text(song.get("id")).unwrap_or_default();
        let title = value_text(song.get("name")).unwrap_or_default();
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let artist_values = song
            .get("artists")
            .or_else(|| song.get("ar"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let artists = artist_values
            .iter()
            .filter_map(|artist| value_text(artist.get("name")))
            .collect::<Vec<_>>();
        let album_value = song.get("album").or_else(|| song.get("al"));
        let album_name = album_value.and_then(|album| value_text(album.get("name")));
        let album_id = album_value
            .and_then(|album| value_text(album.get("id")))
            .unwrap_or_default();
        let cover = album_value.and_then(|album| value_text(album.get("picUrl")));
        let duration = song
            .get("duration")
            .or_else(|| song.get("dt"))
            .and_then(Value::as_u64);
        items.push(json!({
            "providerId": id,
            "title": title,
            "artists": artists,
            "album": album_name.map(|name| json!({ "id": album_id, "name": name })),
            "durationMs": duration,
            "coverUrl": cover,
            "externalUrl": format!("https://music.163.com/#/song?id={id}")
        }));
        if items.len() as u64 >= limit {
            break;
        }
    }
    let has_more = result
        .get("hasMore")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| total.map(|total| page * limit < total).unwrap_or(items.len() as u64 >= limit));
    Ok(json!({ "items": items, "total": total, "hasMore": has_more }).to_string())
}
