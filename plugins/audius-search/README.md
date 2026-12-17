# Audius 社区搜索（音乐平台搜索 / 播放插件）

社区第三方非官方 `.aurora-plugin` 插件：通过 Audius 公开 API 搜索曲目元数据，并在播放时由宿主校验域名白名单、代理音频流。

## 功能

- 在 Aurocue **搜索** 页新增元数据来源「Audius 社区搜索」（需在插件中心启用，并在设置 → 元数据源确认启用）
- 搜索只返回曲目元数据（标题、歌手、时长、封面、来源页），不返回音频直链
- 播放时插件返回受控 `StreamSpec`，由 Aurocue 宿主完成白名单/公网/重定向校验并经本地 `127.0.0.1` 代理播放
- 不读取账号 Cookie，不需要登录；不内置会员/付费/DRM 绕过能力

## 权限说明

| 权限 | 说明 |
|---|---|
| 网络白名单 | `api.audius.co`、`*.audius.co`、`*.audiusindex.org`、`*.figment.io`、`*.monophonic.digital`、`*.open-audio-validator.com`、`*.altego.net`、`*.rickyrombo.com`、`*.cloudflarestorage.com`（Audius 公开 API 及其内容节点） |
| 播放解析 | 允许返回 `StreamSpec`，由宿主代理播放 |
| KV / 密钥 / 下载 | 不需要（已关闭） |

## 安装

1. 从 [Release v1.3.0](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.3.0/audius-search.aurora-plugin) 下载 `audius-search.aurora-plugin`。
2. 打开 Aurocue **插件中心 → 导入插件包**，核对权限清单、版本 `v1.0.0` 与未验证第三方公钥指纹（`sha256:333b1599adfd97abe87485e39dab43931f29a9a0e1d04e19113ca87669ce21b8`）后确认安装。
3. 在插件中心启用插件；到 **设置 → 元数据源** 确认「Audius 社区搜索」已启用。
4. 回到 **搜索** 页输入关键词，来源筛选选择「Audius 社区搜索」即可。

也可以让 AI 助手通过安装向导/MCP 调用 `plugin_inspect_package` → 用户确认 → `plugin_install_package` → `plugin_set_enabled`。

## 合规与限制

- 本插件由社区成员匿名维护，与 Audius 及 Aurocue 官方均无隶属、合作或背书关系。
- 只使用 Audius 公开 API；曲目内容由 Audius 及其创作者提供，版权归权利人所有。请遵守 Audius 服务条款和当地版权法规。
- Audius 接口、发现节点或内容 CDN 可能改版、限流或失效；社区不保证长期可用，也不保证所有曲目均可播放。
- 不下载音频、不缓存直链；播放走宿主本地代理。
