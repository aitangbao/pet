use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 角色包使用 camelCase JSON 协议，包含动画网格、状态帧和性格配置。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub display_name: String,
    pub spoken_name: Option<String>,
    #[serde(default)]
    pub wake_words: Vec<String>,
    #[serde(default = "default_true")]
    pub pixel_art: bool,
    pub sprite_sheet: String,
    pub grid: Grid,
    pub state_frames: HashMap<String, Vec<usize>>,
    pub frame_duration: f64,
    pub walk_frame_duration: Option<f64>,
    pub persona: Persona,
}

fn default_true() -> bool {
    true
}

/// 精灵图网格尺寸，单元索引按从左至右、从上至下排列。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
}

/// 角色问候语和系统提示词，仅作为对话上下文，不允许执行本地命令。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Persona {
    pub greeting: String,
    pub system_prompt: String,
}

/// 前端仅接收受验证的角色数据和图片 data URL，不获得任意文件读取能力。
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Character {
    pub manifest: Manifest,
    pub sprite_url: String,
}

/// 聊天记录时间为距 2001-01-01 UTC 的秒数，用于本地展示和排序。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: uuid::Uuid,
    pub role: Role,
    pub content: String,
    pub created_at: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_status: Option<String>,
    /// 仅保存附件文件名，不把原文件、图片或解析正文写入聊天记录。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachment_names: Vec<String>,
    /// 供服务端多轮联网上下文回传，不向 WebView 展示工具内部字段。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_tool_calls: Option<serde_json::Value>,
}

/// 限制持久化角色，避免由前端注入 system 消息。
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

impl Message {
    /// 创建本轮消息；时间只用于显示，跨请求上下文由后端历史决定。
    pub fn new(role: Role, content: String) -> Self {
        Self {
            id: uuid::Uuid::new_v4(),
            role,
            content,
            created_at: chrono::Utc::now().timestamp_millis() as f64 / 1000.0 - 978_307_200.0,
            reasoning_content: None,
            search_status: None,
            attachment_names: Vec::new(),
            server_tool_calls: None,
        }
    }
}

/// 模型回复只向前端传递最终正文和表情，不展示内部推理内容。
#[derive(Debug, Default, Deserialize)]
pub struct Reply {
    pub reply: String,
    pub emotion: String,
    #[serde(skip)]
    pub reasoning_content: Option<String>,
    #[serde(skip)]
    pub search_status: Option<String>,
    #[serde(skip)]
    pub sources: Vec<Source>,
    #[serde(skip)]
    pub server_tool_calls: Option<serde_json::Value>,
}

/// 只接受服务器返回的 HTTP(S) 引用，不根据模型自行声明伪造联网状态。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Source {
    #[serde(default)]
    pub title: String,
    pub url: String,
}

/// 每轮对话开关，保存到本机偏好，发送时由后端读取快照。
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatOptions {
    /// 是否允许模型按需调用联网工具，true 不代表本轮一定搜索。
    pub web_search: bool,
    /// 是否开启服务端思考模式，界面仅显示最终回答。
    pub deep_thinking: bool,
}

/// 提示词为空使用角色默认；shortcut 为 None 代表关闭全局快捷键。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    /// 插件格式的组合键，例如 Alt+B；None 为关闭。
    pub shortcut: Option<String>,
    /// 对全部角色生效的自定义提示词；空白时使用当前角色默认值。
    pub system_prompt: String,
    #[serde(flatten)]
    pub options: ChatOptions,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            shortcut: Some("Alt+B".into()),
            system_prompt: String::new(),
            options: ChatOptions::default(),
        }
    }
}

/// 启动快照用于两个窗口同步；不包含配置密钥和原始文件路径。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub preferences: Preferences,
    pub shortcut_warning: Option<String>,
    pub characters: Vec<Character>,
    pub selected_id: String,
    pub messages: Vec<Message>,
}

/// 本地偏好与聊天记录一并原子写入，切换角色不会出现偏好与内存分离。
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    #[serde(default)]
    pub selected_id: String,
    #[serde(default)]
    pub messages: Vec<Message>,
}
