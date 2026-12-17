//! 社区第三方 LX 音源格式插件（非官方）。
//! 声明支持 `lx` 格式，并校验 LX 脚本头部；宿主据此允许导入/启用 LX 音源。
#![no_main]

use extism_pdk::*;
use serde_json::{json, Value};

fn parse_input(input: &str) -> Result<Value, WithReturnCode<Error>> {
    serde_json::from_str::<Value>(if input.trim().is_empty() { "{}" } else { input })
        .map_err(|_| WithReturnCode::new(Error::msg("输入必须是 JSON"), -1))
}

#[plugin_fn]
pub fn ping(_input: String) -> FnResult<String> {
    Ok("pong".into())
}

#[plugin_fn]
pub fn convert_source(input: String) -> FnResult<String> {
    let request = parse_input(&input)?;
    let content = request
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("");
    let trimmed = content.trim_start();
    let has_header = trimmed.starts_with("/**") || trimmed.starts_with("/*!");
    let looks_like_lx = has_header && trimmed.contains("@name");
    if !looks_like_lx {
        return Ok(json!({ "converted": false }).to_string());
    }
    Ok(json!({
        "converted": true,
        "format": "lx",
        "script": content
    })
    .to_string())
}
