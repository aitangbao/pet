<div align="center">

# pet

**住在桌面上的蓝鲸 AI 伙伴**

散步、眨眼，陪你聊聊今天的问题。

Rust · Tauri 2 · Vue 3 · TypeScript · Naive UI

</div>

pet 是一款轻量桌面宠物。小蓝鲸住在透明悬浮窗口里，平时在家附近散步，双击就能打开聊天；它通过 DeepSeek 以自己的性格回答问题，也会用表情回应你。

支持 macOS 和 Windows 的构建。当前主要在 macOS 开发与验证，其他平台仍需实机测试。

## 应用截图

<img src="docs/screenshots/pet-desktop.png" alt="浅色模式下的蓝色聊天气泡、海边出行清单示例与蓝鲸 Mini 桌宠" width="1000" />

<details>
<summary>查看深色模式和贴边标签</summary>

<img src="docs/screenshots/pet-dark.png" alt="深色模式下的示例对话与屏幕右侧的蓝色贴边标签" width="1000" />

</details>

## 功能

- **桌面陪伴**：透明无边框、置顶窗口，单击互动、双击聊天、拖动搬家。
- **角色动画**：精灵图状态动画、附近散步、回复表情，内置小蓝鲸和蓝鲸 Mini。
- **文字聊天**：DeepSeek API 对话，支持自定义 API 地址和模型。
- **流式回答**：逐段显示正文，支持停止生成。主动停止后恢复原问题和待发附件，不保存未完成的回答。服务端可能已产生用量。
- **多会话**：点击顶部加号新建会话，下拉切换，右击会话名称或点击旁边的「…」可重命名、置顶或删除当前会话。文字草稿在运行期间分别保留，切换前请先处理待发附件。
- **编辑并重发**：点击历史问题下方的「编辑并重发」，修改后发送。收到完整回答后会另存为新会话，只沿用该问题之前的上下文，原聊天保留。历史附件需重新添加。
- **回复提醒**：聊天窗口隐藏或最小化时，回复完成后桌宠会显示可点击的气泡。贴边时显示提示点，打开聊天后清除。
- **图片粘贴**：在输入框粘贴图片后可点击缩略图预览，确认发送后才会提交给模型。
- **Markdown 回答**：展示标题、列表、引用、代码块和表格；支持复制整条回答、单独复制代码和表格（TSV，可粘贴到电子表格）。
- **角色包**：切换角色、导入自定义 PNG 精灵图和性格配置。
- **联网与思考**：独立的联网搜索、深度思考开关，记住上次选择，并展示服务端搜索状态。
- **文件分析**：选择文件或拖入聊天窗口，支持文本、图片、PDF、Word、PPT 和 Excel。
- **聊天定制**：预设或自定义全局快捷键，自定义提示词，随时恢复角色默认。
- **贴边收纳**：拖近屏幕左侧或右侧显示“松开收纳”，松手后收起为小聊天气泡标签，点击展开并打开聊天。
- **本地保存**：聊天历史和 API 配置保存在本机，配置保存后下次发送即生效。
- **明暗主题**：聊天窗口跟随系统外观自动切换明暗主题。
- **开机自动启动**：首次正式运行默认开启，登录系统后启动桌宠；可在「设置 → 通用」中关闭，之后保留你的选择。
- **版本信息**：「设置 → 通用」中显示当前安装包版本。默认在启动时及运行期间每 24 小时向 GitHub 查询最新正式版，失败后 1 小时再试。可在「通用」中关闭自动检查或立即检查。发现新版后可选「稍后」或「下载并更新」。确认后显示下载进度，签名校验通过再安装。请先保存草稿和设置。
- **系统托盘**：重新打开聊天、显示桌宠和退出应用。

回答通过安全的 Markdown 语法节点渲染，不执行原始 HTML，不自动加载远程图片；点击网页链接会在系统默认浏览器打开。透明窗口的留白区域仍会接收鼠标事件。当前不提供语音或笔记检索功能。

## 下载与安装

前往 [GitHub Releases](https://github.com/aitangbao/pet/releases/latest) 下载对应系统的安装包。macOS 分为 Apple Silicon 与 Intel 两种版本，Windows 提供 x64 安装程序。

发布包由 [GitHub Actions](https://github.com/aitangbao/pet/actions/workflows/release.yml) 自动构建；本项目尚未配置 macOS 公证和 Windows 代码签名。

## 快速开始

需要稳定版 Rust、Node.js 22.12+，以及 [Tauri 对应平台的系统依赖](https://v2.tauri.app/start/prerequisites/)。

- macOS：Xcode Command Line Tools。
- Windows：MSVC C++ Build Tools 和 WebView2。

在项目根目录运行：

```bash
npm ci
npm run tauri dev
```

宠物启动后会出现在桌面右下角。仅运行 `npm run dev` 只提供浏览器说明页，完整功能需要在 Tauri 桌面窗口中使用。

## 使用

| 操作 | 效果 |
| --- | --- |
| 单击桌宠 | 表情反馈 |
| 双击桌宠 | 打开聊天 |
| 拖动桌宠 | 移动到新的位置 |
| 右键桌宠 | 打开聊天、新建会话、切换角色、暂停或继续散步、打开设置或退出 |
| 聚焦桌宠后按 Shift + F10 | 从键盘打开桌宠菜单 |
| 拖到屏幕左右边缘 | 收纳为窄标签 |
| 点击边缘标签 | 展开宠物并打开聊天 |
| 右键边缘标签 | 仅展开宠物 |
| `Alt + B`（macOS 为 `⌥ B`） | 全局打开或隐藏聊天，可修改或关闭 |
| Enter | 输入法选词时确认候选词，完成输入后再按一次发送 |
| ⌘ V 或 Ctrl + V | 在输入框粘贴剪贴板图片 |
| Shift + Enter | 输入换行 |
| Esc | 隐藏聊天窗口 |
| 关闭聊天窗口 | 隐藏聊天，桌宠继续运行 |

聊天窗口初始大小为 640×680，仅加宽窗口并保留原始高度；窄屏下仅适配宽度，也可以手动调整大小。右键菜单可通过点击其他位置或按 Esc 收起。

宠物只在窗口内围绕当前位置散步，不会越走越远。应用退出可使用桌宠右键菜单或系统托盘。macOS 上，打开聊天或设置后可用 `⌘ Tab` 或 Dock 切回 pet。隐藏聊天后，pet 会从切换器和 Dock 中消失，桌宠继续运行。

使用全局快捷键打开或隐藏聊天时，已贴边收纳的桌宠始终保持隐藏，边缘标签留在原处。点击边缘标签打开聊天时，桌宠会临时展开；通过 Esc、全局快捷键或关闭聊天窗口隐藏聊天后，只要没有移动过桌宠，就会自动回到原来的贴边位置。右键标签或系统托盘的“显示桌宠”属于主动展开，不会在之后自动收纳。

## 配置 DeepSeek

打开聊天窗口右上角的「设置 → 模型连接」，填写 API Key、API 地址和模型名称。

- 点击「获取模型列表」或首次聚焦模型输入框，读取当前服务的可用模型。聊天和联网 / 附件模型可以分别选择，也可直接输入名称。更改 API 地址后，请为新地址输入对应的密钥再查询。
- 使用 DeepSeek 官方地址时，点击「查询余额」可按币种查看总余额、充值余额和赠金。余额仅在当前设置页展示，不写入本机配置。

首次启动会创建配置文件：

| 平台 | 配置文件 |
| --- | --- |
| macOS | `~/Library/Application Support/com.pet.rust/config.json` |
| Windows | `%APPDATA%\com.pet.rust\config.json` |

```json
{
  "deepseek": {
    "apiKey": "填写你的 API Key",
    "baseURL": "https://api.deepseek.com",
    "model": "deepseek-v4-flash",
    "advancedModel": "deepseek-flash"
  }
}
```

模型需填写账户支持的名称。远程 API 地址必须使用 HTTPS，本机 `localhost`、`127.0.0.1`、`::1` 服务可以使用 HTTP。支持服务根地址、`/v1` 或完整 `/chat/completions` 地址。

可使用以下环境变量覆盖文件配置：

- `DEEPSEEK_API_KEY`
- `DEEPSEEK_BASE_URL`
- `DEEPSEEK_MODEL`
- `DEEPSEEK_ADVANCED_MODEL`

每次发送都会重新读取配置。设置页不会回显已有密钥；密钥留空保存表示保留，勾选清除才会删除文件中的密钥。环境变量优先于文件。

## 附件、联网与深度思考

点击输入框旁的附件按钮，或直接把文件拖入聊天窗口。每轮最多 5 个文件，单个不超过 10 MiB，总计不超过 20 MiB；文本需为 UTF-8 编码且不超过 128 KiB。添加后可逐个移除，也可不输入文字直接发送，让 pet 分析附件。

- 文本和图片随当次对话发送；PDF、Word、PPT 经配置服务的 Files API 提取文字，Excel 使用 Files API 转换；PDF/Office 中的图像不随文字解析，需识图时可直接上传图片。兼容网关需支持对应接口和能力。
- 附件只用于当次请求，本地聊天记录仅保存文件名。后续继续分析原附件需重新添加。发送失败会保留附件，并在同一进程、相同服务和凭证下复用已成功上传的文档引用。
- 选择文件时不会上传，点击发送后才提交给配置的 API。文档上传后由该服务管理，文档解析可能单独计费；超时不代表远程解析已停止，因此上传不会自动重试。

输入框上方可分别切换“联网搜索”和“深度思考”。两者可单独使用或同时开启，并在重启后保留。开启联网表示允许模型按需搜索，不保证每一轮都会搜索；回复下方的状态来自实际工具记录，返回的网页来源会附在正文末尾。思考模式仅展示最终回答。

普通聊天使用 `model`；联网或附件使用 `advancedModel`，默认 `deepseek-flash`。可在「设置 → 模型连接」中修改。接口与模型必须支持所启用功能，具体能力见 DeepSeek 的 [联网工具](https://api-docs.deepseek.com/guides/web_tools/)、[思考模式](https://api-docs.deepseek.com/guides/thinking_mode/)、[文件解析](https://api-docs.deepseek.com/guides/document_parsing/) 文档。

## 快捷键与提示词

在「设置 → 通用」切换“登录时自动启动”，点击“保存设置”后生效。首次正式运行默认启用；主动关闭后，后续启动不会重新开启。请将应用安装在固定位置后使用此功能。

从聊天窗口右上角的齿轮、桌宠右键菜单或系统托盘打开同一个设置页。快捷键和更新检查在「通用」，角色和自定义提示词在「角色与提示词」。

打开或隐藏聊天的快捷键预设为 `Alt+B`、`Ctrl+Shift+Space`、`CommandOrControl+Shift+J`，也可以选择关闭或录入自定义组合。自定义组合需包含 Ctrl、Command 或 Alt/Option，注册冲突会提示更换。

提示词留空时使用当前角色默认性格；填写自定义内容后，对全部角色生效。点击“恢复角色默认”并保存即可还原。提示词、快捷键和对话开关保存在配置文件同目录的 `preferences.json`。

## 自定义角色

一个角色包是包含下列文件的目录：

```text
my-pet/
├── pet.json
└── spritesheet.png
```

`pet.json` 示例：

```json
{
  "id": "my-pet",
  "displayName": "我的伙伴",
  "spokenName": "小伙伴",
  "spriteSheet": "spritesheet.png",
  "pixelArt": false,
  "grid": { "columns": 4, "rows": 2 },
  "stateFrames": {
    "idle": [0, 1],
    "talking": [2, 0],
    "happy": [3],
    "walkLeft": [4],
    "walkRight": [5],
    "confused": [6],
    "sleepy": [7]
  },
  "frameDuration": 0.24,
  "persona": {
    "greeting": "你好，今天想聊什么？",
    "systemPrompt": "你是一位温暖、简洁的桌面伙伴。"
  }
}
```

在「设置 → 角色与提示词」点击“导入角色”，选择该目录。导入立即生效，当前角色在保存设置后切换。角色 ID 只能包含字母、数字、短横线和下划线，不能与已有角色重复。网格按从左至右、从上至下编号，从 0 开始；`walkFrameDuration` 可单独配置步态速度。PNG 最大 16 MiB，单边最大 8192 像素，总像素最大 3200 万。

## 数据与隐私

配置文件同目录还保存 `session.json`、`preferences.json`、`startup.json` 和 `Characters/`。`startup.json` 只记录首次自动启动设置已完成，开关显示系统实际状态。每个会话保留最近 40 条消息，每次请求最多发送当前会话最近 20 条上下文。切换角色不切换会话。发送失败会恢复输入，删除会话需要确认。

配置和聊天记录使用临时文件加原子替换保存。API Key 以明文保存在本机配置文件中；Unix 系统文件权限为 `0600`。密钥不会返回到界面、聊天历史或应用事件。

聊天内容和主动发送的附件会提交给你配置的 API 服务。文档上传及解析结果由该服务管理；本地原文件不会被修改。本地历史还会保存后续请求需要的服务端上下文字段，这些字段不会显示在界面中。pet 没有遥测、账户系统或远程数据库。请勿把密钥、聊天记录或本地配置上传至公开仓库。

## 构建与测试

```bash
npm run build
npm test
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --locked -- -D warnings
npm run tauri build
```

`npm run build` 会先执行 Vue / TypeScript 类型检查，再打包前端资源。

安装包位于 `src-tauri/target/release/bundle/`，需要在相应操作系统构建。项目未配置发布证书和 macOS 公证。版本检查只读取公开发布页的响应头，不上传聊天内容或 API Key。确认更新后从 GitHub 获取签名清单和当前平台的安装包。

macOS 本地开发可使用 `npm run install:mac`：检查、测试和打包成功后更新 `/Applications/pet.app`，旧应用备份到 `.installed-backups/`。更新不会删除用户配置和聊天记录。

## 自动发布

发布前需在 GitHub Actions Secrets 配置与应用内公钥配对的 `TAURI_SIGNING_PRIVATE_KEY`。如私钥已加密，另配置 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`。私钥须离线备份，不可提交到仓库。更新包签名与 Apple Developer ID 签名、公证相互独立。

普通提交并推送 `main` 只更新源码，不触发打包发布。需要发布版本时，再创建并推送版本标签。

将 `package.json`、`src-tauri/Cargo.toml` 和 `src-tauri/tauri.conf.json` 的版本保持一致，提交后推送对应标签：

```bash
git tag v0.2.1
git push origin main
git push origin v0.2.1
```

流水线会检查版本、执行测试与 Clippy，然后分别构建 macOS Apple Silicon、macOS Intel 和 Windows x64 安装包。全部平台成功后才公开 Release；构建失败时保留草稿以便排查。Actions 页面也可以手动指定已有标签重新执行。

无需配置个人 GitHub Token，使用当前仓库内置的 `GITHUB_TOKEN`。API 密钥和本地聊天记录不参与构建。

## 项目结构

```text
pet/
├── src/
│   ├── api.ts           # Tauri 命令与前端类型契约
│   ├── components/      # 消息、输入区、设置页与品牌标识
│   ├── views/           # 聊天、桌宠、边缘标签、浏览器预览
│   ├── App.vue          # 明暗主题与窗口视图选择
│   ├── main.ts          # Vue 应用入口
│   ├── engine.mjs       # 桌宠动画与运动算法
│   ├── message-time.mjs # 本地聊天时间格式
│   ├── style.css        # 主题变量与窗口级样式
│   ├── theme.ts         # Naive UI 明暗主题覆盖
│   └── types.ts         # 快照、角色、设置与消息类型
├── resources/characters/ # 内置角色素材
├── public/favicon.png   # 浏览器预览页图标
├── tests/               # 动画、运动边界与时间格式测试
├── scripts/             # 本地构建与安装
└── src-tauri/
    ├── src/             # 角色、对话、配置与持久化
    ├── capabilities/    # 桌面窗口权限
    └── icons/           # 平台应用图标
```

## 许可证

源码采用 [MIT License](LICENSE)。角色素材和图标的使用说明见 [素材声明](THIRD_PARTY_NOTICES.md)。
