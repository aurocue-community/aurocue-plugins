//! 第三方示例 WASM 插件（HTTP JSON 电台源）。
//!
//! 只通过宿主 Host API 工作：`http.request`（受 manifest 网络白名单约束）、
//! `kv`、`secret`、`log.write`、`playback.resolve`。WASI 关闭，插件本身不能
//! 访问文件系统 / socket / 进程。
#![no_main]

use extism_pdk::*;
use serde_json::{json, Value};

#[host_fn("extism:host/user")]
extern "ExtismHost" {
    fn aurora_call(input: String) -> String;
}

fn call_raw(api: &str, params: Value) -> Result<Value, Error> {
    let request = json!({ "api": api, "params": params }).to_string();
    let response = unsafe { aurora_call(request)? };
    serde_json::from_str::<Value>(&response)
        .map_err(|_| Error::msg("宿主返回了非 JSON 响应"))
}

fn call_host(api: &str, params: Value) -> Result<Value, Error> {
    let envelope = call_raw(api, params)?;
    let ok = envelope.get("ok").and_then(Value::as_bool).unwrap_or(false);
    if ok {
        Ok(envelope.get("result").cloned().unwrap_or(Value::Null))
    } else {
        let code = envelope
            .pointer("/error/code")
            .and_then(Value::as_str)
            .unwrap_or("host_error");
        let message = envelope
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("宿主调用失败");
        Err(Error::msg(format!("{code}: {message}")))
    }
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

/// 通用 Host API 入口：输入 `{"api": "...", "params": {...}}`，返回宿主 JSON 信封原文。
/// 示例与测试都通过它验证权限白名单与 Host API 行为。
#[plugin_fn]
pub fn host_call(input: String) -> FnResult<String> {
    let request: Value = serde_json::from_str(if input.trim().is_empty() { "{}" } else { &input })
        .map_err(|_| WithReturnCode::new(Error::msg("输入必须是 JSON"), -1))?;
    let api = request
        .get("api")
        .and_then(Value::as_str)
        .ok_or_else(|| WithReturnCode::new(Error::msg("缺少 api 字段"), -1))?;
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let envelope = call_raw(api, params)?;
    Ok(envelope.to_string())
}

/// 拉取 JSON 电台目录：输入 `{"url": "https://all.api.radio-browser.info/..."}`。
#[plugin_fn]
pub fn fetch_stations(input: String) -> FnResult<String> {
    let request: Value = serde_json::from_str(if input.trim().is_empty() { "{}" } else { &input })
        .map_err(|_| WithReturnCode::new(Error::msg("输入必须是 JSON"), -1))?;
    let url = request
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("https://all.api.radio-browser.info/json/stations/topclick/10");
    let result = call_host(
        "http.request",
        json!({
            "method": "GET",
            "url": url,
            "headers": { "Accept": "application/json" },
            "timeoutMs": 5000
        }),
    )?;
    let body = result
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("[]");
    // 只回传解析后的 JSON 数组，不把请求 URL / 响应头透传给前端。
    let parsed: Value = serde_json::from_str(body).unwrap_or_else(|_| json!([]));
    Ok(parsed.to_string())
}

/// 演示 KV + 日志：把输入写到插件私有 KV，并记录一条脱敏日志。
#[plugin_fn]
pub fn sync_state(input: String) -> FnResult<String> {
    let value: Value = serde_json::from_str(if input.trim().is_empty() { "null" } else { &input })
        .unwrap_or_else(|_| Value::String(input.clone()));
    call_host("kv.set", json!({ "key": "last_state", "value": value }))?;
    call_host(
        "log.write",
        json!({ "level": "info", "message": "sync_state updated" }),
    )?;
    let stored = call_host("kv.get", json!({ "key": "last_state" }))?;
    Ok(stored.to_string())
}

/// 演示 `playback.resolve`：输入 StreamSpec JSON，由宿主校验白名单/协议后返回受控描述。
#[plugin_fn]
pub fn resolve_stream(input: String) -> FnResult<String> {
    let spec: Value = serde_json::from_str(if input.trim().is_empty() { "{}" } else { &input })
        .map_err(|_| WithReturnCode::new(Error::msg("输入必须是 JSON"), -1))?;
    let validated = call_host("playback.resolve", spec)?;
    Ok(validated.to_string())
}
