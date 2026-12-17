//! 社区第三方 Audius 搜索/播放插件（非官方）。
//! 搜索只返回元数据；播放时返回 StreamSpec，由宿主校验并代理音频流。
#![no_main]

use extism_pdk::*;
use serde_json::{json, Value};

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

fn string_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn health(_input: String) -> FnResult<String> {
    Ok(json!({ "online": true, "message": "已配置 Audius 公开 API（第三方来源）" }).to_string())
}

#[plugin_fn]
pub fn search(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let query = string_field(&request, "query").trim();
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
        "https://api.audius.co/v1/tracks/search?query={}&limit={limit}&offset={offset}&app_name=AurocueCommunity",
        percent_encode(query)
    );
    let response = call_host(
        "http.request",
        json!({
            "method": "GET",
            "url": url,
            "headers": { "Accept": "application/json" },
            "timeoutMs": 4000
        }),
    )
    .map_err(|message| WithReturnCode::new(Error::msg(message), -1))?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(WithReturnCode::new(
            Error::msg(format!("Audius 搜索返回 HTTP {status}")),
            -1,
        ));
    }
    let body = response.get("body").and_then(Value::as_str).unwrap_or("{}");
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| WithReturnCode::new(Error::msg("Audius 响应不是合法 JSON"), -1))?;
    let data = parsed.get("data").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut items = Vec::new();
    for track in data {
        if track.get("is_streamable").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        let id = string_field(&track, "id").trim().to_string();
        let title = string_field(&track, "title").trim().to_string();
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let artist = track
            .get("user")
            .map(|user| {
                let name = string_field(user, "name");
                if name.trim().is_empty() {
                    string_field(user, "handle")
                } else {
                    name
                }
            })
            .unwrap_or("")
            .trim()
            .to_string();
        let cover = track
            .get("artwork")
            .and_then(|art| {
                art.get("480x480")
                    .or_else(|| art.get("150x150"))
                    .and_then(Value::as_str)
            })
            .unwrap_or("")
            .to_string();
        let duration = track.get("duration").and_then(Value::as_u64).unwrap_or(0);
        let permalink = string_field(&track, "permalink").trim();
        let external = if permalink.is_empty() {
            Value::Null
        } else {
            Value::String(format!("https://audius.co{}", if permalink.starts_with('/') { permalink.to_string() } else { format!("/{permalink}") }))
        };
        items.push(json!({
            "providerId": id,
            "title": title,
            "artists": if artist.is_empty() { Vec::<String>::new() } else { vec![artist] },
            "album": Value::Null,
            "durationMs": if duration > 0 { Some(duration * 1000) } else { None },
            "coverUrl": if cover.is_empty() { Value::Null } else { Value::String(cover) },
            "externalUrl": external
        }));
    }
    let has_more = items.len() as u64 >= limit;
    Ok(json!({ "items": items, "hasMore": has_more }).to_string())
}

#[plugin_fn]
pub fn resolve_stream(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let id = {
        let remote = string_field(&request, "remoteId");
        if !remote.trim().is_empty() {
            remote.trim().to_string()
        } else {
            string_field(&request, "sourceId").trim().to_string()
        }
    };
    if id.is_empty() || id.len() > 64 || !id.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        return Err(WithReturnCode::new(Error::msg("缺少合法的 Audius 曲目 ID"), -1));
    }
    let url = format!("https://api.audius.co/v1/tracks/{id}/stream?app_name=AurocueCommunity");
    Ok(json!({
        "url": url,
        "headers": [],
        "filename": format!("{id}.mp3")
    })
    .to_string())
}
