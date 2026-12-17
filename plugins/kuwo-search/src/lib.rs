//! 社区第三方酷我搜索插件（非官方）。
//! 只返回曲目元数据；播放由宿主按 manifest.playbackSource=kw 交给用户导入的 LX 音源脚本。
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

fn string_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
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

fn decode_html(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
}

fn normalize_cover(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.starts_with("https://") {
        return Some(raw.to_string());
    }
    if let Some(rest) = raw.strip_prefix("http://") {
        return Some(format!("https://{rest}"));
    }
    let path = match raw.split_once('/') {
        Some((head, rest)) if head.chars().all(|ch| ch.is_ascii_digit()) => rest,
        _ => raw,
    };
    if path.is_empty() {
        return None;
    }
    Some(format!("https://img1.kwcdn.kuwo.cn/star/albumcover/500/{path}"))
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn health(_input: String) -> FnResult<String> {
    Ok(json!({ "online": true, "message": "已配置酷我公开搜索接口（第三方来源）" }).to_string())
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
    let page_index = (page - 1).to_string();
    let url = format!(
        "https://search.kuwo.cn/r.s?client=kt&all={}&pn={page_index}&rn={limit}&uid=794762570&ver=kwplayer_ar_9.2.2.1&vipver=1&show_copyright_off=1&newver=1&ft=music&cluster=0&strategy=2012&encoding=utf8&rformat=json&vermerge=1&mobi=1&issubtitle=1",
        percent_encode(query)
    );
    let response = call_host(
        "http.request",
        json!({
            "method": "GET",
            "url": url,
            "headers": { "Accept": "application/json", "Referer": "https://www.kuwo.cn/" },
            "timeoutMs": 6000
        }),
    )
    .map_err(|message| WithReturnCode::new(Error::msg(message), -1))?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(WithReturnCode::new(
            Error::msg(format!("酷我搜索返回 HTTP {status}")),
            -1,
        ));
    }
    let body = response.get("body").and_then(Value::as_str).unwrap_or("{}");
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| WithReturnCode::new(Error::msg("酷我响应不是合法 JSON"), -1))?;
    let list = parsed
        .get("abslist")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let total = parsed
        .get("TOTAL")
        .and_then(|value| match value {
            Value::String(text) => text.trim().parse::<u64>().ok(),
            Value::Number(number) => number.as_u64(),
            _ => None,
        })
        .unwrap_or(0);
    let mut items = Vec::new();
    for song in list {
        let music_id = value_text(song.get("MUSICRID")).unwrap_or_default();
        let provider_id = music_id.strip_prefix("MUSIC_").unwrap_or(&music_id).trim().to_string();
        let title = value_text(song.get("SONGNAME"))
            .or_else(|| value_text(song.get("NAME")))
            .map(|value| decode_html(&value))
            .unwrap_or_default();
        if provider_id.is_empty() || title.is_empty() {
            continue;
        }
        let artist = value_text(song.get("ARTIST"))
            .map(|value| decode_html(&value))
            .unwrap_or_default();
        let artists = artist
            .split('&')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        let album = value_text(song.get("ALBUM")).map(|value| decode_html(&value));
        let duration = value_text(song.get("DURATION"))
            .and_then(|text| text.parse::<f64>().ok())
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .map(|seconds| (seconds * 1000.0).round() as u64);
        let cover = value_text(song.get("web_albumpic_short")).and_then(|value| normalize_cover(&value));
        items.push(json!({
            "providerId": provider_id,
            "title": title,
            "artists": artists,
            "album": album.map(|name| json!({ "id": "", "name": name })),
            "durationMs": duration,
            "coverUrl": cover,
            "externalUrl": format!("https://www.kuwo.cn/play_detail/{provider_id}")
        }));
        if items.len() as u64 >= limit {
            break;
        }
    }
    let has_more = if total > 0 {
        page * limit < total
    } else {
        items.len() as u64 >= limit
    };
    Ok(json!({ "items": items, "total": if total > 0 { Some(total) } else { None }, "hasMore": has_more }).to_string())
}
