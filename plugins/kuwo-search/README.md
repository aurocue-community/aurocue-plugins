# 酷我音乐搜索插件（社区第三方）

- 只调用酷我公开搜索接口，返回曲名、歌手、专辑、时长、封面 URL 等元数据。
- 不返回音频地址；`playbackSource` 声明为 `kw`，播放由宿主交给用户在「音源」页导入并启用的 LX 自定义源脚本。
- 需要宿主支持 manifest `playbackSource` 字段；网络白名单仅 `search.kuwo.cn`。
