//! 社区第三方 Apple Music 榜单插件（非官方）。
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

fn apple_genres() -> Value {
    json!([
        {"id":"14","label":"流行"},{"id":"18","label":"嘻哈/说唱"},{"id":"21","label":"摇滚"},
        {"id":"7","label":"电子"},{"id":"15","label":"R&B/灵魂"},{"id":"20","label":"另类"},
        {"id":"6","label":"乡村"},{"id":"11","label":"爵士"},{"id":"5","label":"古典"},
        {"id":"17","label":"舞曲"},{"id":"10","label":"创作歌手"},{"id":"12","label":"拉丁"}
    ])
}

fn apple_periods() -> Value {
    json!([
        {"id":"day","label":"日榜","available":true,"native":true},
        {"id":"week","label":"周榜","available":false,"native":false,"hint":"需要积累 7 天日榜快照"},
        {"id":"month","label":"月榜","available":false,"native":false,"hint":"需要积累 30 天日榜快照"},
        {"id":"year","label":"年榜","available":false,"native":false,"hint":"需要积累一年日榜快照"}
    ])
}

fn apple_source(id: &str, region: &str, region_label: &str, name: &str) -> Value {
    json!({
        "id": id, "provider": "apple", "name": name,
        "region": region, "regionLabel": region_label,
        "periods": apple_periods(), "genres": apple_genres(), "genreKind": "filter"
    })
}

fn value_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn chart_catalog(_input: String) -> FnResult<String> {
    Ok(json!({ "sources": [
        apple_source("apple:cn", "CN", "中国", "Apple 中国"),
        apple_source("apple:us", "US", "美国", "Apple 美国"),
        apple_source("apple:gb", "GB", "英国", "Apple 英国"),
        apple_source("apple:jp", "JP", "日本", "Apple 日本")
    ]})
    .to_string())
}

#[plugin_fn]
pub fn chart_entries(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let source_id = request.get("sourceId").and_then(Value::as_str).unwrap_or("");
    let period = request.get("period").and_then(Value::as_str).unwrap_or("day");
    if period != "day" {
        return Err(WithReturnCode::new(Error::msg("Apple 只提供日榜"), -1));
    }
    let region = match source_id {
        "apple:cn" => "cn",
        "apple:us" => "us",
        "apple:gb" => "gb",
        "apple:jp" => "jp",
        _ => return Err(WithReturnCode::new(Error::msg("未知 Apple 榜单来源"), -1)),
    };
    let mut last_error = String::new();
    for limit in [50u32, 25] {
        let url = format!(
            "https://rss.marketingtools.apple.com/api/v2/{region}/music/most-played/{limit}/songs.json"
        );
        let response = match call_host(
            "http.request",
            json!({
                "method": "GET",
                "url": url,
                "headers": { "Accept": "application/json", "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Safari/605.1.15" },
                "timeoutMs": 12000
            }),
        ) {
            Ok(value) => value,
            Err(error) => { last_error = error; continue; }
        };
        let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
        if !(200..300).contains(&status) {
            last_error = format!("Apple 榜单返回 HTTP {status}");
            continue;
        }
        let body = response.get("body").and_then(Value::as_str).unwrap_or("{}");
        let parsed: Value = match serde_json::from_str(body) {
            Ok(value) => value,
            Err(_) => { last_error = "Apple 榜单返回了非 JSON 页面".into(); continue; }
        };
        let results = parsed
            .get("feed")
            .and_then(|feed| feed.get("results"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut entries = Vec::new();
        for (index, item) in results.iter().enumerate() {
            let title = item.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
            if title.is_empty() {
                continue;
            }
            let artist = item.get("artistName").and_then(Value::as_str).unwrap_or("").trim().to_string();
            let apple_id = value_text(item.get("id"));
            let cover = item
                .get("artworkUrl100")
                .and_then(Value::as_str)
                .map(|url| url.replace("100x100bb", "300x300bb"))
                .unwrap_or_default();
            let external_url = item.get("url").and_then(Value::as_str);
            let mut genre_ids = Vec::new();
            let mut genres = Vec::new();
            if let Some(list) = item.get("genres").and_then(Value::as_array) {
                for genre in list {
                    let id = value_text(genre.get("genreId"));
                    let name = genre.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                    if !id.is_empty() { genre_ids.push(id); }
                    if !name.is_empty() && !genres.contains(&name) { genres.push(name); }
                }
            }
            let key = if apple_id.is_empty() { format!("{title}|{artist}") } else { apple_id };
            entries.push(json!({
                "id": format!("{source_id}:{key}"),
                "rank": index as u32 + 1,
                "title": title,
                "artist": artist,
                "album": "",
                "cover": cover,
                "externalUrl": external_url,
                "genreIds": genre_ids,
                "genres": genres
            }));
        }
        if entries.is_empty() {
            last_error = "Apple 榜单暂时为空".into();
            continue;
        }
        return Ok(json!({ "entries": entries }).to_string());
    }
    Err(WithReturnCode::new(Error::msg(last_error), -1))
}
