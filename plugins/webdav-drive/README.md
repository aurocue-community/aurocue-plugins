# WebDAV 云盘（云盘插件）

社区第三方非官方 `.aurora-plugin` 云盘插件：连接你自己提供的 WebDAV 服务（如 NAS、Nextcloud/InfiniCloud 等支持 WebDAV 的服务），索引同步远程音频到 Aurocue 音乐库并按需播放/下载。

## 功能

- 在 Aurocue **云盘** 页出现「WebDAV 云盘」卡片；在 **插件中心 → WebDAV 云盘** 配置 WebDAV 地址、账号与密码/应用密码
- 打开云盘页点「刷新状态」验证连通；点「添加当前目录」把根目录加入同步根，再点「同步全部」递归扫描音频文件（mp3 / flac / m4a / aac / wav / aiff / ogg / opus / ape / dsf / dff / wv）
- 同步只把远程路径与文件元数据写入音乐库（索引同步）；播放/下载时插件返回受控 `StreamSpec`，由宿主校验并代理请求
- 密码只保存在本机加密存储，不写入 SQLite、日志或前端；播放/下载请求头只在内存中使用

## 权限说明

| 权限 | 说明 |
|---|---|
| 网络白名单 | `*`（任意公网主机；因为 WebDAV 服务器地址由用户自己填写；宿主仍会拦截内网/回环地址、重定向与非法 URL） |
| 密钥 | `password`（本机加密存储） |
| 播放解析 / 下载 | 允许返回 `StreamSpec` 给宿主的受控播放缓存/下载管线 |
| KV | 不需要（已关闭） |

## 配置项

| 字段 | 说明 |
|---|---|
| WebDAV 地址 | 例如 `https://dav.example.com/remote.php/dav/files/你的用户名`，需要是可以访问的 WebDAV 根路径 |
| 账号 / 密码 | 服务提供的 WebDAV 用户名与密码或应用专用密码 |

## 安装

1. 从 [Release v1.3.0](https://github.com/aurocue-community/aurocue-plugins/releases/download/v1.3.0/webdav-drive.aurora-plugin) 下载 `webdav-drive.aurora-plugin`。
2. 在 Aurocue **插件中心 → 导入插件包** 核对权限（注意网络权限为任意公网主机）与公钥指纹（`sha256:333b1599adfd97abe87485e39dab43931f29a9a0e1d04e19113ca87669ce21b8`），确认安装并启用。
3. 打开 **云盘** 页，填写 WebDAV 配置并保存；点「刷新状态」→「添加当前目录」→「同步全部」。
4. 同步后的曲目出现在音乐库；首次播放会由宿主完整缓存到本地，之后可秒开。

## 合规与限制

- 只读取你账号下可访问的文件；请确保你对自己的网盘/服务器上的音频拥有相应使用权，并遵守服务条款与当地版权法规。
- 当前只支持索引同步，不支持 `mirror` 本地镜像模式；CUE 分轨、自动转码等能力以宿主版本为准。
- 宿主代理会拦截私有/回环地址：本插件适用于公网可访问的 WebDAV 服务；局域网 NAS 地址（如 `192.168.x.x`）目前会被宿主安全策略拒绝。
- 不同 WebDAV 服务的 PROPFIND/认证行为可能有差异（如摘要认证、自签证书），遇到问题请查看插件中心日志。
