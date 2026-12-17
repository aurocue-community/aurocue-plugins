# Radio Browser 华语电台源

声明式电台源配置，基于公开的 [Radio Browser](https://www.radio-browser.info/) 目录，筛选中国地区（`countrycode=CN`）的公开直播电台，接进 Aurocue 的「电台」页。

## 功能

- 按名称搜索华语 / 中文公开直播电台
- 按曲风筛选（爵士、古典、电子、摇滚、流行、氛围、民谣、新闻等）
- 收藏、最近收听与再次打开
- 直播流经 Aurocue 本地代理播放，不录制、不落盘

## 导入

1. 打开 Aurocue 的 **电台** 或 **插件中心**，选择 **导入电台源配置**。
2. 把 [`radio-source.json`](radio-source.json) 的完整内容粘贴进去；或从 [Release v1.1.0](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.1.0/radio-browser-zh.radiosource.json) 下载同名文件。
3. 校验通过后保存并启用。之后才会按配置里的 `request.baseUrl`（`https://all.api.radio-browser.info`）拉取目录。

## 说明与限制

- 与 `community.radio-browser` 使用同一个公开目录，只是固定筛选中国地区；想搜全球电台请同时安装全球版。
- Radio Browser 是第三方社区目录，部分电台可能停播、限制地区或码流不稳定；换一个台即可。
- 数据与目录归 Radio Browser 及其贡献者所有，使用请遵守其条款与当地版权法规。
