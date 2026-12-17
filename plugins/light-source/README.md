# 轻量音源（LX 自定义源脚本）

社区共享的 LX 自定义源脚本（MIT），为 Aurocue 的「音源」页提供 QQ 音乐 / 网易云音乐 / 酷狗音乐 / 酷我音乐的播放链接解析（`musicUrl`）能力。

## 功能

- 多线路并发取链，谁先通过音频头校验用谁
- 支持 `128k` / `320k` / `flac`（QQ 音乐当前支持 `128k`）
- 请求超时、冷却、缓存与并发上限
- 只负责播放链接解析；搜索和曲目元数据由 Aurocue 自身的来源或你安装的其他插件提供

## 安装

1. 下载 [`light-source.js`](light-source.js) 或从 [Release v1.2.0](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.2.0/light-source.js) 下载。
2. 打开 Aurocue 的 **音源** 页，粘贴脚本全文导入（脚本必须以 `/**` 开头；若播放器检测到混淆或动态代码会拒绝）。
3. 导入后点击启用，等待握手完成；需要播放时由音源解析对应平台的播放链接。

也可以让 AI 助手通过 MCP 导入：`aurora_source_import_text({ text })` → `aurora_source_enable({ source_id })` → `aurora_source_status` / `aurora_source_logs` 检查状态。

## 说明

- 本脚本由社区成员分享（原作者：本地定制，MIT 许可）；使用前请自行阅读脚本内容，脚本会在本地沙箱运行，网络请求经宿主代理与域名白名单限制。
- 脚本依赖的第三方接口由脚本内列出的站点提供，可能改版、限流或失效，社区不保证长期可用。
- 请遵守各音乐平台的服务条款和当地版权法规，不要用于绕过付费、会员限制或 DRM。
