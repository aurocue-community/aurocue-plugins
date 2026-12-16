# Radio Browser 电台源

声明式电台源配置，把公开的 [Radio Browser](https://www.radio-browser.info/) 电台目录接进 Aurocue 的「电台」页。

## 功能

- 按名称搜索公开直播电台
- 按曲风筛选：爵士、古典、电子、摇滚、流行、氛围、民谣、嘻哈、蓝调、灵魂、放克、雷鬼、乡村、金属、独立、Lounge、怀旧、钢琴、新闻
- 按国家/地区筛选：中国、美国、英国、日本、韩国、法国、德国、加拿大、澳大利亚
- 收藏、最近收听与再次打开
- 直播流经 Aurocue 本地代理播放，不录制、不落盘

## 导入

1. 打开 Aurocue 的 **电台** 或 **插件中心**，选择 **导入电台源配置**。
2. 把 [`radio-source.json`](radio-source.json) 的完整内容粘贴进去；或从 [Release v1.0.0](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.0.0/radio-browser.radiosource.json) 下载同名文件。
3. 校验通过后保存并启用。之后才会按配置里的 `request.baseUrl`（`https://all.api.radio-browser.info`）拉取目录。

## 配置说明

| 字段 | 值 |
|---|---|
| id | `community.radio-browser` |
| 版本 | `1.0.0` |
| 请求地址 | `https://all.api.radio-browser.info/json/stations/search` |
| 鉴权 | 无（公开目录，不含任何 Token / Cookie） |
| 网络白名单 | 由 `request.baseUrl` 的主机名自动生成 |
| 直播流 | 允许 http / https，经宿主本地代理播放 |

## 已知限制

- Radio Browser 是第三方社区目录，部分电台可能停播、限制地区或码流不稳定；换一个台即可。
- 不提供回放、录制或下载直播流；电台播放不会写入本地曲库和推荐画像。
- 数据与目录归 Radio Browser 及其贡献者所有，使用请遵守其条款与当地版权法规。
