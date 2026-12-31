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
    /// macOS 框选截图快捷键。旧配置缺失时沿用原组合，显式 null 表示关闭。
    pub screenshot_shortcut: Option<String>,
    /// macOS 引用选中文字快捷键，独立于聊天窗口的显隐操作。
    pub selection_shortcut: Option<String>,
    /// 对全部角色生效的自定义提示词；空白时使用当前角色默认值。
    pub system_prompt: String,
    #[serde(flatten)]
    pub options: ChatOptions,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            shortcut: Some("Alt+B".into()),
            screenshot_shortcut: Some("Alt+Shift+S".into()),
            selection_shortcut: Some("Alt+Shift+T".into()),
            system_prompt: String::new(),
            options: ChatOptions::default(),
        }
    }
}

/// 启动快照用于两个窗口同步；不包含配置密钥和原始文件路径。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub conversation_id: uuid::Uuid,
    pub conversations: Vec<ConversationSummary>,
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
    /// 旧文件没有会话编号，使用固定零值确保首次加载时也能稳定识别。
    #[serde(default)]
    pub conversation_id: uuid::Uuid,
    /// 非当前会话只在后端保留，切换时与当前消息一起原子写入。
    #[serde(default)]
    pub archived: Vec<Conversation>,
    #[serde(default)]
    pub selected_id: String,
    #[serde(default)]
    pub messages: Vec<Message>,
}

/// 仅存储非当前会话的独立上下文，角色与模型偏好仍由所有会话共享。
#[derive(Clone, Serialize, Deserialize)]
pub struct Conversation {
    id: uuid::Uuid,
    messages: Vec<Message>,
}

/// 列表只传递首条问题摘要，不下发其他会话的历史或推理内容。
#[derive(Serialize)]
pub struct ConversationSummary {
    id: uuid::Uuid,
    title: String,
}

impl Session {
    /// 当前会话排在首位，其余按最近切换顺序排列。
    pub fn summaries(&self) -> Vec<ConversationSummary> {
        std::iter::once((self.conversation_id, &self.messages))
            .chain(self.archived.iter().map(|c| (c.id, &c.messages)))
            .map(|(id, messages)| ConversationSummary {
                id,
                title: messages
                    .first()
                    .map(|m| {
                        m.content
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .chars()
                            .take(32)
                            .collect()
                    })
                    .unwrap_or_else(|| "新对话".into()),
            })
            .collect()
    }

    /// 空编号新建，指定编号切换；删除当前会话时回到上一段对话或全新空页。
    pub fn switch(&mut self, target: Option<uuid::Uuid>, delete: bool) -> crate::error::Result<()> {
        let next = if delete && !self.archived.is_empty() {
            self.archived.remove(0)
        } else if let Some(id) = target {
            let index = self
                .archived
                .iter()
                .position(|c| c.id == id)
                .ok_or_else(|| {
                    crate::error::AppError::Validation("会话不存在，请刷新后重试。".into())
                })?;
            self.archived.remove(index)
        } else {
            Conversation {
                id: uuid::Uuid::new_v4(),
                messages: Vec::new(),
            }
        };
        if !delete {
            self.archived.insert(
                0,
                Conversation {
                    id: self.conversation_id,
                    messages: std::mem::take(&mut self.messages),
                },
            );
        }
        self.conversation_id = next.id;
        self.messages = next.messages;
        Ok(())
    }
}

#[cfg(test)]
mod conversation_tests {
    use super::*;
    #[test]
    fn legacy_history_is_isolated_and_survives_restart() {
        let mut session: Session =
            serde_json::from_str(r#"{"selectedId":"old","messages":[]}"#).unwrap();
        session
            .messages
            .push(Message::new(Role::User, "原问题".into()));
        let original = session.conversation_id;
        session.switch(None, false).unwrap();
        assert!(session.messages.is_empty());
        session
            .messages
            .push(Message::new(Role::User, "新问题".into()));
        let mut loaded: Session =
            serde_json::from_slice(&serde_json::to_vec(&session).unwrap()).unwrap();
        assert!(loaded.switch(Some(uuid::Uuid::new_v4()), false).is_err());
        loaded.switch(Some(original), false).unwrap();
        assert_eq!(loaded.messages[0].content, "原问题");
        loaded.switch(None, true).unwrap();
        assert_eq!(loaded.messages[0].content, "新问题");
        assert_eq!(loaded.summaries().len(), 1);
    }
}
