# pet 项目协作约定

- 本目录是独立的 pet 项目。使用 Rust + Tauri 2 + TypeScript，应用、窗口、可执行文件和安装包统一命名为 `pet`，标识固定为 `com.pet.rust`。
- macOS 配置固定存放在 `~/Library/Application Support/com.pet.rust/config.json`。禁止把 API Key 写入源码、日志或提交记录；前端不读取已有密钥。
- 用户已明确授权：每次代码修改完成后，执行 `npm run install:mac`，验证通过后自动构建并安装/替换 `/Applications/pet.app`，随后启动新应用。不需要再次询问是否安装。若验证或构建失败，先修复，不替换正在使用的应用；若系统权限或自动审核阻止，明确报告阻塞原因。
- `scripts/build-and-install.sh` 为上述验证、打包、备份和安装的统一入口；安装前备份旧版到 `.installed-backups/`，失败时恢复旧版。不要更改本项目以外的应用数据。
- 使用中文准确注释业务规则、持久化、网络和并发边界，按现有模块最小改动。API 请求和文件操作放在 Rust 后端，不把模型内容当 HTML 执行。
- 改动前说明思路和文件；改动后报告业务影响、验证结果、安装路径和残余风险。
- 语音唤醒与按住说话按用户要求暂不实现。未实现的功能不得对外宣称已支持。

- README 用于公开 GitHub：以独立 pet 产品介绍，不出现个人绝对路径、开发过程记录或其他应用的关联描述。
