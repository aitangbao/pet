use crate::{
    error::{AppError, Result},
    model::Preferences,
    storage::{atomic_json, AppState},
};
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

/// 快捷键必须带控制、命令或 Option/Alt 修饰键，避免截获普通文本输入；None 为关闭。
pub fn validate(value: Option<&str>) -> Result<()> {
    if let Some(value) = value {
        if value.len() > 100
            || !value.split('+').any(|part| {
                [
                    "alt",
                    "option",
                    "ctrl",
                    "control",
                    "super",
                    "cmd",
                    "command",
                    "commandorcontrol",
                    "cmdorctrl",
                ]
                .contains(&part.to_ascii_lowercase().as_str())
            })
        {
            return Err(AppError::Validation(
                "快捷键至少包含 Ctrl、Command 或 Alt/Option，并搭配一个按键。".into(),
            ));
        }
        value.parse::<Shortcut>().map_err(|_| {
            AppError::Validation("快捷键格式无效，例如 Alt+B 或 CommandOrControl+Shift+J。".into())
        })?;
    }
    Ok(())
}

/// 启动时注册失败只记录界面可见的提示，不阻止桌宠运行；用户可从菜单重新设置。
pub fn initialize(app: &tauri::AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let preferences = state.preferences()?;
    let result = validate(preferences.shortcut.as_deref()).and_then(|()| {
        if let Some(value) = &preferences.shortcut {
            app.global_shortcut()
                .register(value.as_str())
                .map_err(|_| {
                    AppError::Validation(
                        "聊天快捷键注册失败，可能被其他应用占用，请在「设置 → 通用」中更换。"
                            .into(),
                    )
                })?;
        }
        Ok(())
    });
    if let Err(error) = result {
        *state.shortcut_warning.lock().map_err(|_| AppError::State)? = Some(error.to_string());
    } else {
        *state
            .registered_shortcut
            .lock()
            .map_err(|_| AppError::State)? = preferences.shortcut;
    }
    Ok(())
}

/// 先注册新键并写盘，再移除旧键；任何阶段失败都尝试恢复旧配置和注册，防止保存后失效。
pub fn save(app: &tauri::AppHandle, state: &AppState, preferences: &Preferences) -> Result<()> {
    validate(preferences.shortcut.as_deref())?;
    if preferences.system_prompt.chars().count() > 16000 {
        return Err(AppError::Validation("提示词不能超过 16000 个字符。".into()));
    }
    let mut registered = state
        .registered_shortcut
        .lock()
        .map_err(|_| AppError::State)?;
    let previous = state.preferences()?;
    // 不同文字别名可能对应同一组合键，按解析结果比较，避免重复注册自己的快捷键。
    let previous_key = registered
        .as_deref()
        .and_then(|key| key.parse::<Shortcut>().ok());
    let next_key = preferences
        .shortcut
        .as_deref()
        .and_then(|key| key.parse::<Shortcut>().ok());
    let changed = previous_key != next_key;
    if changed {
        if let Some(new) = &preferences.shortcut {
            app.global_shortcut().register(new.as_str()).map_err(|_| {
                AppError::Validation("快捷键注册失败，可能已被占用，请更换组合。".into())
            })?;
        }
    }
    let path = state.root.join("preferences.json");
    if let Err(error) = atomic_json(&path, preferences) {
        if changed {
            if let Some(new) = &preferences.shortcut {
                let _ = app.global_shortcut().unregister(new.as_str());
            }
        }
        return Err(error);
    }
    if changed {
        if let Some(old) = registered.as_deref() {
            if app.global_shortcut().unregister(old).is_err() {
                let rollback = atomic_json(&path, &previous);
                if let Some(new) = &preferences.shortcut {
                    let _ = app.global_shortcut().unregister(new.as_str());
                }
                rollback?;
                return Err(AppError::Validation(
                    "无法替换旧快捷键，已恢复设置，请稍后重试。".into(),
                ));
            }
        }
    }
    *registered = preferences.shortcut.clone();
    *state.shortcut_warning.lock().map_err(|_| AppError::State)? = None;
    let _ = app.emit("preferences-changed", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_requires_modifier_and_valid_key() {
        for value in [
            None,
            Some("Alt+B"),
            Some("CommandOrControl+Shift+J"),
            Some("Ctrl+Shift+Space"),
        ] {
            assert!(validate(value).is_ok());
        }
        for value in ["B", "Shift+B", "Alt+", "Ctrl+NotAKey"] {
            assert!(validate(Some(value)).is_err());
        }
    }
}
