# Aurocue 社区插件 · Aurocue Community Plugins

**给 Aurocue AI 音乐播放器的社区插件、电台源与自定义音源扩展。**

Aurocue 是为主播和门店做的 AI 音乐播放器：说一句场景或心情，AI 替你选歌、排歌、开播，播完自动续播不重复——不用每天手动排歌，也不怕同一套歌单循环到熟客听腻。这个仓库用来放社区维护的插件与音源配置，让播放器接入更多声源、电台和玩法。

> 本仓库由社区维护，与 Aurocue 官方没有隶属、合作或背书关系。Aurocue 官方入口：[官网与下载](https://aurocue.github.io/aurocue-site/)。

## 适合谁

- **主播 / 语音房 / 带货直播间**：想给直播加背景音乐、氛围电台或更多歌源，又不想自己每天排歌。
- **咖啡厅、餐厅、小酒馆、理发店、服装店等门店**：全天营业需要一个不重样的音乐氛围。
- **喜欢折腾本地曲库的人**：想给 Aurocue 接更多合法公开的电台目录、自定义音源脚本或 WASM 插件。

## 插件目录

| 插件 | 类型 | 能做什么 | 版本 | 安装 |
|---|---|---|---|---|
| **Radio Browser 电台源** | 声明式电台源（JSON） | 搜索和播放全球公开直播电台，按名称、曲风、国家筛选，收藏与最近收听 | `v1.0.0` | [下载 radio-browser.radiosource.json](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.0.0/radio-browser.radiosource.json) · [说明](plugins/radio-browser/README.md) |

### 即将推出

下面这些能力目前还内置在 Aurocue 的兼容构建里，尚未做成可安装的外置插件包；等宿主插件能力完成后会优先迁到这里：

- 百度网盘（云盘索引同步）
- 网易云歌单同步（「网抑云」）
- 网易云榜单
- 更多公开电台目录与自定义音源

## 快速开始：导入 Radio Browser 电台源

1. 安装 Aurocue（macOS / Windows）：打开 [官网下载页](https://aurocue.github.io/aurocue-site/#download)。
2. 打开 Aurocue 的 **电台** 或 **插件中心**，点击 **导入电台源配置**。
3. 下载 Release 里的 [`radio-browser.radiosource.json`](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.0.0/radio-browser.radiosource.json)，或打开 [`plugins/radio-browser/radio-source.json`](plugins/radio-browser/radio-source.json) 复制全文，粘贴进导入框。
4. 校验通过后保存并启用；此时才会请求 `all.api.radio-browser.info` 的公开目录。导入后可以在电台页搜索、按曲风 / 国家筛选、收藏常听电台。

> 导入前不会联网；网络域名白名单由配置里的 `request.baseUrl` 自动生成；不内置 Token、Cookie 或音频地址。

## 为什么是插件

音乐播放器的基础功能大家都差不多。Aurocue 想解决的是**每天排歌、选歌又累又耗时**这件事：把散落的歌源和电台接进来，再让 AI 电台按你的直播或门店场景自动选歌、排节目、写串词，播完自动续下一批并排除已播歌曲。

插件让「接什么声源」由你自己决定：

- **声明式电台源**：一份 JSON 配置就能接入一个公开电台目录，不用写代码。
- **LX 自定义音源脚本**：在 Aurocue 的「音源」页导入并启用，脚本在本地沙箱运行，请求走宿主代理。
- **WASM 插件（`.aurora-plugin`）**：带签名校验和权限清单，只通过宿主提供的 HTTP、KV、密钥、播放等接口工作；模板见 [`templates/http-radio`](templates/http-radio/README.md)。

## 参与贡献

- 有新电台源或插件想分享：发 Issue 或 Pull Request，附上用途、权限范围、数据来源与条款说明。
- 不收录：盗版内容、绕过付费 / DRM / 登录限制的工具、内置音频直链或凭据的包、侵犯版权的来源。

## 免责声明

- 本仓库不托管任何音频文件，不内置音频直链、Token 或 Cookie；所有内容由对应的第三方来源提供。
- 第三方电台目录、音源和内容非官方合作，版权归各自权利人所有；请遵守来源服务条款和所在地区的法律法规。
- 仓库内容按「现状」提供，使用风险由使用者自行承担；社区仓库与 Aurocue 官方无隶属或背书关系。
