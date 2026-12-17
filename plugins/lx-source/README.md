# LX 音源插件（社区第三方）

- capability：`source-converter`，`sourceFormats: ["lx"]`。
- 启用后宿主才允许导入和启用 LX 格式音源（`/** @name ... */` 脚本）；LX 脚本仍由宿主沙箱执行。
- 不访问网络、不需要密钥；只负责声明并校验 LX 格式。
