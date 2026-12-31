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
    /// 是否在启动和后台运行期间主动查询 GitHub 正式版，旧配置默认开启。
    pub auto_check_updates: bool,
    /// 对全部角色生效的自定义提示词；空白时使用当前角色默认值。
    pub system_prompt: String,
    #[serde(flatten)]
    pub options: ChatOptions,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            shortcut: Some("Alt+B".into()),
            auto_check_updates: true,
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
    /// 自定义名称与置顶状态绑定会话编号，切换会话不改变归属。
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub metadata: HashMap<uuid::Uuid, ConversationMeta>,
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

/// 名称为空时动态使用首条问题的摘要。
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct ConversationMeta {
    title: String,
    pinned: bool,
}

/// 下拉列表保留自定义名称，自动摘要与其他会话的正文分开处理。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSummary {
    id: uuid::Uuid,
    title: String,
    custom_title: String,
    pinned: bool,
}

impl Session {
    /// 稳定排序保证置顶优先，同组中保留最近使用顺序。
    pub fn summaries(&self) -> Vec<ConversationSummary> {
        let mut list: Vec<_> = std::iter::once((self.conversation_id, &self.messages))
            .chain(self.archived.iter().map(|c| (c.id, &c.messages)))
            .map(|(id, messages)| {
                let meta = self.metadata.get(&id).cloned().unwrap_or_default();
                let title = if meta.title.is_empty() {
                    messages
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
                        .unwrap_or_else(|| "新对话".into())
                } else {
                    meta.title.clone()
                };
                ConversationSummary {
                    id,
                    title,
                    custom_title: meta.title,
                    pinned: meta.pinned,
                }
            })
            .collect();
        list.sort_by_key(|item| !item.pinned);
        list
    }

    /// 仅允许修改仍处于活动状态的会话，避免过期弹窗改错目标。
    pub fn customize(
        &mut self,
        id: uuid::Uuid,
        title: &str,
        pinned: bool,
    ) -> crate::error::Result<()> {
        let title = title.trim();
        if self.conversation_id != id {
            return Err(crate::error::AppError::Validation(
                "会话已切换，请重新打开设置。".into(),
            ));
        }
        if title.chars().count() > 60 || title.chars().any(char::is_control) {
            return Err(crate::error::AppError::Validation(
                "会话名称最多 60 个字符，不能包含换行或控制字符。".into(),
            ));
        }
        if title.is_empty() && !pinned {
            self.metadata.remove(&id);
        } else {
            self.metadata.insert(
                id,
                ConversationMeta {
                    title: title.into(),
                    pinned,
                },
            );
        }
        Ok(())
    }

    /// 在未提交的快照上从历史问题分出新会话。只复制该问题之前的上下文，原对话完整保留。
    pub fn branch_before(
        &mut self,
        message_id: uuid::Uuid,
        question: &str,
    ) -> crate::error::Result<()> {
        let index = self
            .messages
            .iter()
            .position(|m| m.id == message_id && m.role == Role::User)
            .ok_or_else(|| {
                crate::error::AppError::Validation("原问题已不存在，请重新选择。".into())
            })?;
        let prefix = self.messages[..index].to_vec();
        self.switch(None, false)?;
        self.messages = prefix;
        let summary = question
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(32)
            .collect::<String>();
        self.customize(self.conversation_id, &format!("重发 · {summary}"), false)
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
        if delete {
            self.metadata.remove(&self.conversation_id);
        } else {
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
    fn pins_names_and_branch_are_isolated() {
        let mut session = Session::default();
        let original = session.conversation_id;
        session.customize(original, "  工作  ", true).unwrap();
        for (role, text) in [
            (Role::User, "第一问"),
            (Role::Assistant, "第一答"),
            (Role::User, "第二问"),
            (Role::Assistant, "第二答"),
        ] {
            session.messages.push(Message::new(role, text.into()));
        }
        assert!(session
            .branch_before(session.messages[1].id, "错误")
            .is_err());
        session
            .branch_before(session.messages[2].id, "修改的问题")
            .unwrap();
        assert_eq!(session.messages.len(), 2);
        assert_eq!(session.messages[1].content, "第一答");
        assert!(session.customize(original, "错误", false).is_err());
        let mut saved: Session =
            serde_json::from_slice(&serde_json::to_vec(&session).unwrap()).unwrap();
        let summaries = saved.summaries();
        assert_eq!(summaries[0].title, "工作");
        assert!(summaries[0].pinned);
        assert_eq!(summaries[1].title, "重发 · 修改的问题");
        saved.switch(Some(original), false).unwrap();
        assert_eq!(saved.messages.len(), 4);
        assert!(saved.customize(original, &"字".repeat(61), false).is_err());
        saved.customize(original, "", false).unwrap();
        assert_eq!(saved.summaries()[0].title, "第一问");
        saved.customize(original, "删除", true).unwrap();
        saved.switch(None, true).unwrap();
        assert!(!saved.metadata.contains_key(&original));
    }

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
