//! 社区第三方 ListenBrainz 榜单插件（非官方）。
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

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or("").trim().to_string()
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn chart_catalog(_input: String) -> FnResult<String> {
    Ok(json!({ "sources": [{
        "id": "listenbrainz",
        "provider": "listenbrainz",
        "name": "ListenBrainz 全球榜",
        "region": "GLOBAL",
        "regionLabel": "全球",
        "periods": [
            {"id":"week","label":"周榜","available":true,"native":true},
            {"id":"month","label":"月榜","available":true,"native":true},
            {"id":"year","label":"年榜","available":true,"native":true},
            {"id":"all_time","label":"全时段","available":true,"native":true}
        ],
        "genres": [],
        "genreKind": "none"
    }]})
    .to_string())
}

#[plugin_fn]
pub fn chart_entries(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let source_id = request.get("sourceId").and_then(Value::as_str).unwrap_or("");
    if source_id != "listenbrainz" {
        return Err(WithReturnCode::new(Error::msg("未知 ListenBrainz 榜单来源"), -1));
    }
    let period = request.get("period").and_then(Value::as_str).unwrap_or("week");
    if !matches!(period, "week" | "month" | "year" | "all_time") {
        return Err(WithReturnCode::new(Error::msg("未知 ListenBrainz 榜单周期"), -1));
    }
    let url = format!(
        "https://api.listenbrainz.org/1/stats/sitewide/recordings?range={period}"
    );
    let response = call_host(
        "http.request",
        json!({
            "method": "GET",
            "url": url,
            "headers": { "Accept": "application/json", "User-Agent": "Aurocue/0.3 (macOS music player)" },
            "timeoutMs": 15000
        }),
    )
    .map_err(|message| WithReturnCode::new(Error::msg(message), -1))?;
    let status = response.get("status").and_then(Value::as_u64).unwrap_or(0);
    if !(200..300).contains(&status) {
        return Err(WithReturnCode::new(
            Error::msg(format!("ListenBrainz 返回 HTTP {status}")),
            -1,
        ));
    }
    let body = response.get("body").and_then(Value::as_str).unwrap_or("{}");
    let parsed: Value = serde_json::from_str(body)
        .map_err(|_| WithReturnCode::new(Error::msg("ListenBrainz 响应不是合法 JSON"), -1))?;
    let payload = parsed.get("payload").cloned().unwrap_or(Value::Null);
    let recordings = payload
        .get("recordings")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut entries = Vec::new();
    for (index, item) in recordings.iter().enumerate() {
        let title = text(item.get("track_name"));
        if title.is_empty() {
            continue;
        }
        let artist = text(item.get("artist_name"));
        let recording_mbid = text(item.get("recording_mbid"));
        let release_mbid = {
            let a = text(item.get("caa_release_mbid"));
            if a.is_empty() { text(item.get("release_mbid")) } else { a }
        };
        let cover = if release_mbid.is_empty() {
            String::new()
        } else {
            format!("https://coverartarchive.org/release/{release_mbid}/front-250")
        };
        let external_url = if recording_mbid.is_empty() {
            Value::Null
        } else {
            Value::String(format!("https://musicbrainz.org/recording/{recording_mbid}"))
        };
        let key = if recording_mbid.is_empty() {
            format!("{title}|{artist}")
        } else {
            recording_mbid
        };
        entries.push(json!({
            "id": format!("listenbrainz:{key}"),
            "rank": index as u32 + 1,
            "title": title,
            "artist": artist,
            "album": text(item.get("release_name")),
            "cover": cover,
            "externalUrl": external_url,
            "genreIds": [],
            "genres": []
        }));
    }
    if entries.is_empty() {
        return Err(WithReturnCode::new(Error::msg("ListenBrainz 榜单暂时为空"), -1));
    }
    Ok(json!({ "entries": entries }).to_string())
}
