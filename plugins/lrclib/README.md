# LRCLIB 歌词插件（社区第三方）

- `metadata-provider`，`metadataCapabilities: ["lyrics"]`。
- 按歌名/歌手/专辑/时长调用 `lrclib.net` 公开歌词搜索接口，优先返回带时间轴歌词，其次纯文本；不返回音频地址。
- 安装启用后，播放页自动补歌词/手动重试会使用该插件；未安装时核心只读取本地已有歌词。
