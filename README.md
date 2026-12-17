# Aurocue 社区插件 · Aurocue Community Plugins

**给 Aurocue AI 音乐播放器的社区插件、电台源与扩展。**

Aurocue 是全平台 AI 音乐播放器：说一句场景或心情，AI 替你选歌、排歌、生成整档电台，播完自动续播不重复。原生能力是本地音乐文件播放；其他来源和玩法通过插件聚合进来。这个仓库用来放社区成员分享的插件、电台源、自定义音源配置和模板。

> 本仓库由社区成员匿名或化名维护，与 Aurocue 官方没有隶属、合作或背书关系，也不承诺任何平台、音源或功能长期可用。官方入口：[官网](https://aurocue.app/) · [下载](https://aurocue.app/#download) · [安装向导](https://aurocue.app/install-wizard.md)。

## 让 AI 帮你安装和配置

复制官网首页的一句话安装提示，发给能读写本机或连接 MCP 的 AI 助手：

> 请按 https://aurocue.app/install-wizard.md 里的安装流程执行。

安装向导会去 GitHub 搜索 `aurocue` 相关的社区插件，列出来让用户自行选择；它不保证能找到什么，也不承诺支持哪些平台。

## 插件目录

| 插件 | 类型 | 能做什么 | 版本 | 安装 |
|---|---|---|---|---|
| **Radio Browser 电台源** | 声明式电台源（JSON） | 搜索和播放全球公开直播电台，按名称、曲风、国家筛选，收藏与最近收听 | `v1.0.0` | [下载 radio-browser.radiosource.json](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.1.0/radio-browser.radiosource.json) · [说明](plugins/radio-browser/README.md) |
| **Radio Browser 华语电台源** | 声明式电台源（JSON） | 基于同一公开目录筛选中国地区（`countrycode=CN`）的公开直播电台 | `v1.0.0` | [下载 radio-browser-zh.radiosource.json](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.1.0/radio-browser-zh.radiosource.json) · [说明](plugins/radio-browser-zh/README.md) |
| **轻量音源** | LX 自定义源脚本（JS） | QQ / 网易云 / 酷狗 / 酷我 的播放链接解析（`musicUrl`），多线路并发、缓存与冷却 | `v2.1.0` | [下载 light-source.js](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.2.0/light-source.js) · [说明](plugins/light-source/README.md) |

更多插件欢迎社区继续提交。这里只列出仓库里已经写好、能按说明安装的东西；没有列出的平台或玩法，不代表有插件可用。

## 当前 Aurocue 0.3.0 能直接安装的类型

- **声明式电台源 JSON**：在电台页或插件中心粘贴导入，校验后自动启用。
- **LX 自定义源脚本 JS**：在音源页粘贴导入并启用；当前脚本只做播放链接解析（`musicUrl`），搜索/元数据与云盘/歌单同步这类外部插件能力还需要 Aurocue 宿主的后续运行时支持。
- **WASM `.aurora-plugin`**：插件中心支持带签名校验的包；开发模板见 [`templates/http-radio`](templates/http-radio/README.md)。

云盘（如百度网盘）与网易云歌单同步目前仍属于 Aurocue 应用内的可选实现，尚未外置成可安装的社区插件包；等宿主插件运行时支持后再在本仓库发布。

## 快速开始：导入电台源

1. 安装 Aurocue（macOS / Windows）：打开 [官网下载页](https://aurocue.app/#download)。
2. 打开 Aurocue 的 **电台** 或 **插件中心**，点击 **导入电台源配置**。
3. 下载 Release 里的 `radio-browser.radiosource.json`（或 `radio-browser-zh.radiosource.json`），或打开对应 `plugins/` 目录复制 `radio-source.json` 全文，粘贴进导入框。
4. 校验通过后保存并启用；此时才会请求 `all.api.radio-browser.info` 的公开目录。导入后可以在电台页搜索、按曲风 / 国家筛选、收藏常听电台。

> 导入前不会联网；网络域名白名单由配置里的 `request.baseUrl` 自动生成；不内置 Token、Cookie 或音频地址。

## 插件能做什么

插件让「接什么来源、加什么玩法」由社区自己决定：

- **声明式电台源**：一份 JSON 配置就能接入一个公开电台目录，不用写代码。
- **LX 自定义音源脚本**：在 Aurocue 的「音源」页导入并启用，脚本在本地沙箱运行，请求走宿主代理。
- **WASM 插件（`.aurora-plugin`）**：带签名校验和权限清单，只通过宿主提供的 HTTP、KV、密钥、播放等接口工作；模板见 [`templates/http-radio`](templates/http-radio/README.md)。

想自己写插件？可以阅读 Aurocue 的插件说明，也可以让 AI 帮你查文档、写配置或写脚本；写好后欢迎分享到这个仓库。

## 参与贡献

- 有新电台源或插件想分享：发 Issue 或 Pull Request，附上用途、权限范围、数据来源与条款说明。
- 可以匿名或使用化名贡献，不需要公开个人身份；请确保内容不含个人隐私或凭据。
- 不收录：盗版内容、绕过付费 / DRM / 登录限制的工具、内置音频直链或凭据的包、侵犯版权的来源。
- 插件由贡献者自行维护，是否可用、是否长期有效由来源方和贡献者负责；欢迎在 Issue / Discussions 里交流写法、报告失效。

## 免责声明

- 本仓库不托管任何音频文件，不内置音频直链、Token 或 Cookie；所有内容由对应的第三方来源提供。
- 第三方电台目录、插件、音源和内容非官方合作，版权归各自权利人所有；请遵守来源服务条款和所在地区的法律法规。
- 仓库内容按「现状」提供，使用风险由使用者自行承担；社区仓库与 Aurocue 官方无隶属或背书关系。
