## pet 0.2.7

- 调整 macOS 打包机器，使用明确的 Intel 主机构建 Intel 与 Apple Silicon 安装包，避开 ARM 托管机器容量不足导致的任务取消。
- 包含 Markdown 回答、整条回答与代码/表格独立复制。
- 包含系统默认浏览器打开网页链接，以及靠近角色头顶的贴边收纳提示。

安装包由 GitHub Actions 构建，全部平台成功后公开发布。当前未配置 macOS 公证和 Windows 代码签名。

首次使用在应用设置中填写自己的 DeepSeek API Key；安装包不包含开发者密钥。
