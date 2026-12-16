# 模板：HTTP JSON 电台源（WASM 插件）

编写 `.aurora-plugin` 第三方插件的最小起点，使用 Extism PDK，编译目标为 `wasm32-unknown-unknown`。

- 插件只能通过宿主 `aurora_call` Host API 工作：`http.request`（受 manifest 网络白名单约束）、`kv`、`secret`、`log.write`、`playback.resolve`。
- WASI 关闭，插件不能直接访问文件系统、socket 或进程。
- `manifest.json` 声明插件 id、名称、版本、权限（网络白名单、KV、密钥名）、配置表单与免责声明。
- 打包与签名工具由宿主提供，生成的 `.aurora-plugin` 是 zip 包，包含 `manifest.json`、`plugin.wasm`，可选 `README.md`、`LICENSE`、`icon.png` 与 `ui/`。

## 构建

```bash
rustup target add wasm32-unknown-unknown
bash build.sh
```

## 本地打包测试

参考 Aurocue 的插件包文档：需要 `plugin-pack` 工具与一个仅用于本地测试的 64 位十六进制 Ed25519 种子，生成 `.aurora-plugin` 后在 Aurocue「插件中心」导入。不要把测试种子用于正式分发。

## 注意

- 这是开发模板，不是可直接使用的在线电台插件；它默认用 `example.radio` 作为 id，只用于演示 Host API。
- 正式插件请声明最小权限、写明来源与免责声明；不内置音频直链、Token 或 Cookie。
