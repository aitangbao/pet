use crate::{
    characters, deepseek,
    error::{AppError, Result},
    model::{ChatOptions, Message, Preferences, Role, Snapshot},
    storage::{atomic_json, AppState, ConfigFile, SettingsInput, SettingsView},
};
use tauri::{Emitter, Manager, State};

/// 构建前端快照；内部推理字段不发给 WebView，也不通过应用事件广播。
#[tauri::command]
pub fn bootstrap(state: State<'_, AppState>) -> Result<Snapshot> {
    let session = state.session.lock().map_err(|_| AppError::State)?.clone();
    let characters = state
        .characters
        .lock()
        .map_err(|_| AppError::State)?
        .clone();
    let conversations = session.summaries();
    let mut messages = session.messages;
    for message in &mut messages {
        message.reasoning_content = None;
        message.server_tool_calls = None;
    }
    Ok(Snapshot {
        conversations,
        conversation_id: session.conversation_id,
        preferences: state.preferences()?,
        shortcut_warning: state
            .shortcut_warning
            .lock()
            .map_err(|_| AppError::State)?
            .clone(),
        characters,
        selected_id: session.selected_id,
        messages,
    })
}

/// 显示独立聊天窗口；若桌宠正贴边收纳，会临时展开并在聊天隐藏后归位。
#[tauri::command]
pub fn show_chat(app: tauri::AppHandle) -> Result<()> {
    crate::docking::restore_pet_for_chat(app.clone())?;
    show_chat_window(&app)
}

/// 打开聊天时单独通知输入框，即使窗口已在前台、没有新的系统焦点事件也能继续输入。
/// 快捷键使用此入口，避免将“打开聊天”误当作“主动展开桌宠”。
fn show_chat_window(app: &tauri::AppHandle) -> Result<()> {
    focus_chat_window(app)?;
    app.emit_to("chat", "focus-composer", ())
        .map_err(|_| AppError::State)
}

/// 只激活原生窗口，打开偏好设置时由弹窗自行管理输入焦点。
fn focus_chat_window(app: &tauri::AppHandle) -> Result<()> {
    let window = app.get_webview_window("chat").ok_or(AppError::State)?;
    if window.is_minimized().unwrap_or(false) {
        window.unminimize().map_err(|_| AppError::State)?;
    }
    window.show().map_err(|_| AppError::State)?;
    // macOS 按应用而非单个窗口控制切换器。聊天显示后先恢复 Dock 和 ⌘Tab 入口，
    // 再激活窗口；失焦或最小化时不回退为辅助应用，否则用户无法切回来。
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Regular)
        .map_err(|_| AppError::State)?;
    window.set_focus().map_err(|_| AppError::State)?;
    Ok(())
}

/// 隐藏聊天后尝试回到此前的贴边收纳；用户主动移动过则保持展开。
#[tauri::command]
pub fn hide_chat(app: tauri::AppHandle) -> Result<()> {
    let window = app.get_webview_window("chat").ok_or(AppError::State)?;
    window.hide().map_err(|_| AppError::State)?;
    // 仅在聊天确实隐藏后移除切换入口，保留托盘、桌宠和贴边标签。
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory)
        .map_err(|_| AppError::State)?;
    crate::docking::resume_after_chat(app)
}

/// 切换角色与发送互斥；原子提交偏好后通知两个窗口同步刷新。
#[tauri::command]
pub async fn select_character(
    id: String,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    if !state
        .characters
        .lock()
        .map_err(|_| AppError::State)?
        .iter()
        .any(|c| c.manifest.id == id)
    {
        return Err(AppError::Validation("找不到该角色。".into()));
    }
    let mut session = state.session.lock().map_err(|_| AppError::State)?.clone();
    session.selected_id = id;
    state.commit(session)?;
    let _ = app.emit("session-changed", ());
    Ok(())
}

/// 使用原生目录选择器导入，不允许前端提交任意源路径；取消选择不产生副作用。
#[tauri::command]
pub async fn import_character(state: State<'_, AppState>, app: tauri::AppHandle) -> Result<bool> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    let Some(directory) = rfd::AsyncFileDialog::new()
        .set_title("选择包含 pet.json 的角色包目录")
        .pick_folder()
        .await
    else {
        return Ok(false);
    };
    let mut all = state.characters.lock().map_err(|_| AppError::State)?;
    let character = characters::import(directory.path(), &state.root.join("Characters"), &all)?;
    all.push(character);
    drop(all);
    let _ = app.emit("session-changed", ());
    Ok(true)
}

/// 每次发送绑定当前会话与附件快照，编辑重发额外指定原用户消息。
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendInput {
    content: String,
    request_id: uuid::Uuid,
    conversation_id: uuid::Uuid,
    attachment_ids: Vec<String>,
    edit_id: Option<uuid::Uuid>,
}

/// 一次只允许一个会话请求；网络调用不持有文件锁，成功后一次性写入用户和助手消息。
/// 返回 true 表示已保存，false 表示主动停止；失败或停止不改动历史。
#[tauri::command]
pub async fn send_message(
    input: SendInput,
    on_delta: tauri::ipc::Channel<String>,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<bool> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    let SendInput {
        content,
        request_id,
        conversation_id,
        attachment_ids,
        edit_id,
    } = input;
    let attachments = state
        .attachments
        .lock()
        .map_err(|_| AppError::State)?
        .clone();
    // 拖放附件通过异步事件刷新。界面未确认的新增附件不能随旧草稿发送。
    if !attachments
        .iter()
        .map(|a| &a.info.id)
        .eq(attachment_ids.iter())
    {
        return Err(AppError::Validation(
            "附件已变化，请确认列表后重新发送。".into(),
        ));
    }
    let text = if content.trim().is_empty() && !attachments.is_empty() {
        "请分析附件内容。"
    } else {
        content.trim()
    };
    if text.is_empty() || text.chars().count() > 16_000 {
        return Err(AppError::Validation("请输入 1～16000 个字符。".into()));
    }
    let mut session = state.session.lock().map_err(|_| AppError::State)?.clone();
    if session.conversation_id != conversation_id {
        return Err(AppError::Validation(
            "当前会话已变化，请重新确认后发送。".into(),
        ));
    }
    // 请求和持久化全部成功前，编辑分支只存在于本轮的会话副本中。
    if let Some(id) = edit_id {
        session.branch_before(id, text)?;
    }
    let role_prompt = state
        .characters
        .lock()
        .map_err(|_| AppError::State)?
        .iter()
        .find(|c| c.manifest.id == session.selected_id)
        .ok_or(AppError::State)?
        .manifest
        .persona
        .system_prompt
        .clone();
    let preferences = state.preferences()?;
    let prompt = if preferences.system_prompt.trim().is_empty() {
        &role_prompt
    } else {
        &preferences.system_prompt
    };
    let config = state.config()?;
    let mut user = Message::new(Role::User, text.into());
    user.attachment_names = attachments.iter().map(|a| a.info.name.clone()).collect();
    session.messages.push(user);
    // 取消时直接丢弃上传或推理请求，保留原附件，不把未完成的消息写入历史。
    let (cancel, stopped) = tokio::sync::oneshot::channel();
    *state.cancellation.lock().map_err(|_| AppError::State)? = Some((request_id, cancel));
    // 首个空帧表示停止通道已就绪，避免前端在注册之前发出取消。
    let _ = on_delta.send(String::new());
    let request = deepseek::reply(
        &state.client,
        &config,
        prompt,
        &session.messages,
        &preferences.options,
        &attachments,
        |part| {
            let _ = on_delta.send(part.to_owned());
        },
    );
    let result = tokio::select! {
        biased;
        _ = stopped => None,
        answer = request => Some(answer),
    };
    let active = state
        .cancellation
        .lock()
        .map_err(|_| AppError::State)?
        .take();
    if active.is_none() || result.is_none() {
        return Ok(false);
    }
    let reply = result.ok_or(AppError::State)??;
    let mut content = reply.reply;
    if !reply.sources.is_empty() {
        content.push_str("\n\n参考来源");
        for source in &reply.sources {
            content.push_str(&format!("\n{}\n{}", source.title, source.url));
        }
    }
    let mut assistant = Message::new(Role::Assistant, content);
    assistant.reasoning_content = reply.reasoning_content;
    assistant.server_tool_calls = reply.server_tool_calls;
    assistant.search_status = reply.search_status;
    session.messages.push(assistant);
    if session.messages.len() > 40 {
        session.messages.drain(..session.messages.len() - 40);
    }
    state.commit(session)?;
    state
        .attachments
        .lock()
        .map_err(|_| AppError::State)?
        .clear();
    let _ = app.emit("attachments-changed", ());
    let _ = app.emit("session-changed", ());
    let _ = app.emit("pet-emotion", reply.emotion);
    // 只在回复已持久化且聊天不可见时提醒，不发送正文或附件信息，不抢焦点。
    if let Some(window) = app.get_webview_window("chat") {
        if !window.is_visible().unwrap_or(true) || window.is_minimized().unwrap_or(false) {
            let _ = app.emit("reply-ready", true);
        }
    }
    Ok(true)
}

/// 停止指定请求，不等待发送锁。已经完成的请求保持提交结果。
#[tauri::command]
pub fn stop_generation(state: State<'_, AppState>, request_id: uuid::Uuid) -> Result<()> {
    state.stop_request(request_id)
}

/// 切换或新建时隔离上下文，未发送附件必须先处理，避免跨会话误发。
#[tauri::command]
pub async fn switch_conversation(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    current: uuid::Uuid,
    target: Option<uuid::Uuid>,
    delete: bool,
) -> Result<uuid::Uuid> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    if !state
        .attachments
        .lock()
        .map_err(|_| AppError::State)?
        .is_empty()
    {
        return Err(AppError::Validation(
            "请先发送或移除当前会话的附件。".into(),
        ));
    }
    let mut session = state.session.lock().map_err(|_| AppError::State)?.clone();
    if session.conversation_id != current || (delete && target.is_some()) {
        return Err(AppError::State);
    }
    session.switch(target, delete)?;
    let id = session.conversation_id;
    state.commit(session)?;
    let _ = app.emit("session-changed", ());
    Ok(id)
}

/// 改名和置顶与发送、删除、切换串行处理，写盘成功后再通知两个窗口。
#[tauri::command]
pub async fn save_conversation(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    current: uuid::Uuid,
    title: String,
    pinned: bool,
) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    let mut session = state.session.lock().map_err(|_| AppError::State)?.clone();
    session.customize(current, &title, pinned)?;
    state.commit(session)?;
    let _ = app.emit("session-changed", ());
    Ok(())
}

/// 返回磁盘配置摘要；密钥只以“已配置”状态展示。
#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<SettingsView> {
    let config = state.file_config()?;
    let effective = state.config()?;
    Ok(SettingsView {
        base_url: config.base_url,
        model: config.model,
        key_configured: !effective.api_key.is_empty(),
        advanced_model: config.advanced_model,
    })
}

/// 校验配置后原子写入；不会发起外部验证请求，不会把密钥加入事件或会话历史。
#[tauri::command]
pub async fn save_settings(input: SettingsInput, state: State<'_, AppState>) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    deepseek::endpoint(&input.base_url)?;
    let model = input.model.trim();
    if model.is_empty()
        || model.len() > 128
        || input.api_key.len() > 4096
        || input.advanced_model.trim().is_empty()
        || input.advanced_model.len() > 128
    {
        return Err(AppError::Validation("模型名称或密钥格式不正确。".into()));
    }
    let mut config = state.file_config()?;
    config.base_url = input.base_url.trim().into();
    config.model = model.into();
    config.advanced_model = input.advanced_model.trim().into();
    if input.clear_key {
        config.api_key.clear();
    } else if !input.api_key.trim().is_empty() {
        config.api_key = input.api_key.trim().into();
    }
    atomic_json(
        &state.root.join("config.json"),
        &ConfigFile { deepseek: config },
    )
}

/// 退出所有窗口及托盘进程。
#[tauri::command]
pub fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

/// 全局快捷键只切换聊天，隐藏时与 Esc 和关闭按钮共用同一套归位逻辑。
pub fn toggle_chat(app: tauri::AppHandle) -> Result<()> {
    let window = app.get_webview_window("chat").ok_or(AppError::State)?;
    if window.is_visible().map_err(|_| AppError::State)? {
        hide_chat(app)
    } else {
        // 快捷键只切换聊天；已收纳的桌宠与边缘标签始终保持原状态。
        show_chat_window(&app)
    }
}

/// 桌宠和托盘共用聊天入口。由聊天页检查编辑、附件和弹窗状态后处理新会话请求。
#[tauri::command]
pub fn open_chat_action(app: tauri::AppHandle, action: String) -> Result<()> {
    if !matches!(action.as_str(), "general" | "role" | "new") {
        return Err(AppError::State);
    }
    crate::docking::restore_pet_for_chat(app.clone())?;
    focus_chat_window(&app)?;
    app.emit_to("chat", "chat-action", action)
        .map_err(|_| AppError::State)?;
    Ok(())
}

/// 对话开关与发送串行化，原子保存，不改动提示词或已注册快捷键。
#[tauri::command]
pub async fn save_chat_options(
    options: ChatOptions,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    let mut preferences = state.preferences()?;
    preferences.options = options;
    atomic_json(&state.root.join("preferences.json"), &preferences)?;
    let _ = app.emit("preferences-changed", ());
    Ok(())
}

/// 提示词和快捷键一并保存；注册冲突或写盘失败会保留旧设置。
#[tauri::command]
pub async fn save_preferences(
    preferences: Preferences,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    crate::shortcuts::save(&app, &state, &preferences)
}

/// 只返回附件名称、类型和大小，原文件字节与路径留在 Rust 内存中。
#[tauri::command]
pub fn pending_attachments(
    state: State<'_, AppState>,
) -> Result<Vec<crate::attachments::AttachmentInfo>> {
    Ok(state
        .attachments
        .lock()
        .map_err(|_| AppError::State)?
        .iter()
        .map(|a| a.info.clone())
        .collect())
}

/// 原生文件选择器支持多选；取消时保持现有附件列表。
#[tauri::command]
pub async fn pick_attachments(state: State<'_, AppState>, app: tauri::AppHandle) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    if let Some(files) = rfd::AsyncFileDialog::new()
        .set_title("添加聊天附件")
        .add_filter("支持的文件", crate::attachments::EXTENSIONS)
        .pick_files()
        .await
    {
        let paths = files
            .iter()
            .map(|f| f.path().to_path_buf())
            .collect::<Vec<_>>();
        crate::attachments::append(
            &mut *state.attachments.lock().map_err(|_| AppError::State)?,
            &paths,
        )?;
        let _ = app.emit("attachments-changed", ());
    }
    Ok(())
}

/// 系统拖放事件提供路径，前端不能通过任意路径读取命令访问本地文件。
pub fn add_dropped_attachments(app: &tauri::AppHandle, paths: &[std::path::PathBuf]) -> Result<()> {
    let state = app.state::<AppState>();
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    crate::attachments::append(
        &mut *state.attachments.lock().map_err(|_| AppError::State)?,
        paths,
    )?;
    let _ = app.emit("attachments-changed", ());
    Ok(())
}

/// 发送期间不允许移除附件，避免请求内容与用户看见的列表不一致。
#[tauri::command]
pub async fn remove_attachment(
    id: String,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    state
        .attachments
        .lock()
        .map_err(|_| AppError::State)?
        .retain(|a| a.info.id != id);
    let _ = app.emit("attachments-changed", ());
    Ok(())
}

/// 只处理用户在输入框粘贴的二进制数据，不主动读取系统剪贴板。
#[tauri::command]
pub fn paste_image(
    request: tauri::ipc::Request<'_>,
    state: State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<()> {
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::State);
    };
    crate::attachments::paste(
        &mut *state.attachments.lock().map_err(|_| AppError::State)?,
        bytes,
    )?;
    let _ = app.emit("attachments-changed", ());
    Ok(())
}

/// 按临时附件编号获取本地预览，发送或移除后编号立即失效。
#[tauri::command]
pub fn preview_image(id: String, state: State<'_, AppState>) -> Result<String> {
    crate::attachments::preview(&state.attachments.lock().map_err(|_| AppError::State)?, &id)
}
