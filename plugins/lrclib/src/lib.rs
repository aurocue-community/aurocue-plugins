//! 社区第三方 LRCLIB 歌词插件（非官方）。
//! 只按歌名/歌手/专辑/时长检索公开歌词库，返回带时间轴或纯文本歌词。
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

fn text_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn normalize(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

fn looks_synced(text: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with('[')
            && trimmed
                .chars()
                .skip(1)
                .take_while(|ch| ch.is_ascii_digit() || *ch == ':' || *ch == '.')
                .any(|ch| ch.is_ascii_digit())
            && trimmed.get(1..).map(|rest| rest.contains(':')).unwrap_or(false)
    })
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn health(_input: String) -> FnResult<String> {
    Ok(json!({ "online": true, "message": "已配置 LRCLIB 公开歌词接口（第三方来源）" }).to_string())
}

#[plugin_fn]
pub fn lyrics(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let title = text_field(&request, "title");
    if title.is_empty() {
        return Ok(json!({ "found": false }).to_string());
    }
    let artist = text_field(&request, "artist");
    let album = text_field(&request, "album");
    let duration = request.get("durationMs").and_then(Value::as_u64).map(|ms| ms as f64 / 1000.0);
    let mut url = format!("https://lrclib.net/api/search?track_name={}", percent_encode(&title));
    if !artist.is_empty() {
        url.push_str(&format!("&artist_name={}", percent_encode(&artist)));
    }
    if !album.is_empty() {
        url.push_str(&format!("&album_name={}", percent_encode(&album)));
    }
    let response = call_host(
        "http.request",
        json!({
            "method": "GET",
            "url": url,
            "headers": { "Accept": "application/json", "User-Agent": "Aurocue/0.3 (local music player)" },
            "timeoutMs": 8000
        }),
    )
    .map_err(|message| WithReturnCode::new(Error::msg(message), -1))?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(WithReturnCode::new(
            Error::msg(format!("LRCLIB 返回 HTTP {status}")),
            -1,
        ));
    }
    let body = response.get("body").and_then(Value::as_str).unwrap_or("[]");
    let items: Vec<Value> = serde_json::from_str(body)
        .map_err(|_| WithReturnCode::new(Error::msg("LRCLIB 响应不是合法 JSON"), -1))?;
    let title_key = normalize(&title);
    let artist_key = normalize(&artist);
    let mut candidates = Vec::new();
    for item in items {
        if item.get("instrumental").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let track_name = text_field(&item, "trackName");
        let artist_name = text_field(&item, "artistName");
        let track_key = normalize(&track_name);
        let artist_norm = normalize(&artist_name);
        let title_match = title_key.is_empty() || track_key.contains(&title_key) || title_key.contains(&track_key);
        let artist_match = artist_key.is_empty() || artist_norm.contains(&artist_key) || artist_key.contains(&artist_norm);
        if !title_match || !artist_match {
            continue;
        }
        if let (Some(wanted), Some(actual)) = (duration, item.get("duration").and_then(Value::as_f64)) {
            if wanted > 0.0 && (wanted - actual).abs() > 5.0 {
                continue;
            }
        }
        let synced = text_field(&item, "syncedLyrics");
        let plain = text_field(&item, "plainLyrics");
        let text = if !synced.is_empty() { synced } else { plain };
        if text.trim().is_empty() {
            continue;
        }
        let exact = track_key == title_key;
        let is_synced = looks_synced(&text);
        candidates.push((!is_synced, !exact, text, track_name));
    }
    candidates.sort_by_key(|(not_synced, not_exact, _, _)| (*not_synced, *not_exact));
    if let Some((_, _, text, track_name)) = candidates.into_iter().next() {
        let format = if looks_synced(&text) { "synced" } else { "plain" };
        return Ok(json!({
            "found": true,
            "text": text,
            "format": format,
            "providerId": track_name
        })
        .to_string());
    }
    Ok(json!({ "found": false }).to_string())
}
