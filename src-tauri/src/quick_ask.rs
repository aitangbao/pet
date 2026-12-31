//! macOS 快捷提问。只在用户主动按键时读取当前选区或交互截图，不模拟复制操作。
use crate::{
    commands,
    error::{AppError, Result},
    storage::AppState,
};
use core_foundation::{
    base::{CFType, CFTypeRef, TCFType},
    string::{CFString, CFStringRef},
};
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

const SCREEN: &str = "Alt+Shift+S";
const TEXT: &str = "Alt+Shift+T";

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateSystemWide() -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(
        element: CFTypeRef,
        name: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
}

/// 系统返回的 Create/Copy 对象均交由 CFType 释放，不保留其他应用的控件引用。
fn attribute(element: &CFType, name: &str) -> Result<CFType> {
    let key = CFString::new(name);
    let mut value = std::ptr::null();
    // SAFETY: 输入对象在调用期间有效，只有成功返回的非空引用才转移所有权。
    unsafe {
        if AXUIElementCopyAttributeValue(
            element.as_CFTypeRef(),
            key.as_concrete_TypeRef(),
            &mut value,
        ) != 0
            || value.is_null()
        {
            return Err(no_selection());
        }
        Ok(CFType::wrap_under_create_rule(value))
    }
}

fn no_selection() -> AppError {
    AppError::Validation(
        "未能读取选中文字。请先选中文本，或在不支持选区的应用中复制后粘贴。".into(),
    )
}

/// 先读取选区再激活聊天，防止焦点移动后误取聊天窗口的内容。
fn selection() -> Result<String> {
    // SAFETY: 系统对象在本线程创建和销毁，检查权限及空指针后才读取属性。
    let system = unsafe {
        if !AXIsProcessTrusted() {
            return Err(AppError::Validation(
                "请在系统设置 → 隐私与安全性 → 辅助功能中允许 pet，再选中文字并按 ⌥⇧T。".into(),
            ));
        }
        let ptr = AXUIElementCreateSystemWide();
        if ptr.is_null() {
            return Err(no_selection());
        }
        CFType::wrap_under_create_rule(ptr)
    };
    let focused = attribute(&system, "AXFocusedUIElement")?;
    let text = attribute(&focused, "AXSelectedText")?
        .downcast::<CFString>()
        .ok_or_else(no_selection)?;
    if text.char_len() > 15900 {
        return Err(AppError::Validation("选中文字过长，请缩小选区。".into()));
    }
    let text = text.to_string();
    if text.trim().is_empty() {
        return Err(no_selection());
    }
    Ok(text)
}

/// 临时目录随操作结束删除；仅成功截图进入内存附件，取消时不读取旧文件。
fn capture(app: &tauri::AppHandle) -> Result<bool> {
    let state = app.state::<AppState>();
    let _guard = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    let dir = tempfile::tempdir()?;
    let file = dir.path().join(format!(
        "截图-{}.png",
        chrono::Local::now().format("%H%M%S")
    ));
    let status = std::process::Command::new("/usr/sbin/screencapture")
        .args(["-i", "-x", "-t", "png"])
        .arg(&file)
        .status()?;
    if !status.success() {
        return Err(AppError::Validation(
            "截图已取消或不可用，请检查系统设置中的屏幕录制权限。".into(),
        ));
    }
    if !file.is_file() {
        return Ok(false);
    }
    crate::attachments::append(
        &mut *state.attachments.lock().map_err(|_| AppError::State)?,
        &[file],
    )?;
    Ok(true)
}

/// 避免阻塞窗口事件循环。系统操作完成后才展示结果，所有内容均待用户确认。
pub fn run(app: tauri::AppHandle, screen: bool) {
    tauri::async_runtime::spawn_blocking(move || {
        let result = if screen {
            capture(&app).map(|ok| ok.then(String::new))
        } else {
            selection().map(Some)
        };
        if matches!(result, Ok(None)) {
            return;
        }
        let _ = commands::show_chat(app.clone());
        match result {
            Ok(Some(_)) if screen => {
                let _ = app.emit_to("chat", "attachments-changed", ());
            }
            Ok(Some(text)) => {
                let _ = app.emit_to("chat", "selected-text", text);
            }
            Err(error) => {
                let _ = app.emit_to("chat", "attachment-error", error.to_string());
            }
            Ok(None) => {}
        }
    });
}

/// 已有聊天快捷键优先，避免升级后改变用户原有快捷键含义。
pub fn register(app: &tauri::AppHandle, state: &AppState) -> Result<()> {
    for key in [SCREEN, TEXT] {
        if app.global_shortcut().is_registered(key) || app.global_shortcut().register(key).is_err()
        {
            let mut warning = state.shortcut_warning.lock().map_err(|_| AppError::State)?;
            warning
                .get_or_insert_default()
                .push_str(&format!(" 快捷提问 {key} 已被占用。"));
        }
    }
    Ok(())
}

/// 只分派本应用实际注册的辅助按键，原有聊天组合键继续切换窗口。
pub fn dispatch(app: &tauri::AppHandle, key: &Shortcut) -> bool {
    let state = app.state::<AppState>();
    // 修改快捷键时注册操作可能正在等待主线程，事件回调不能反向等待锁。
    let Ok(registered) = state.registered_shortcut.try_lock() else {
        return true;
    };
    if registered
        .as_deref()
        .and_then(|s| s.parse::<Shortcut>().ok())
        .as_ref()
        == Some(key)
    {
        return false;
    }
    let screen = SCREEN.parse::<Shortcut>().ok().as_ref() == Some(key);
    if screen || TEXT.parse::<Shortcut>().ok().as_ref() == Some(key) {
        run(app.clone(), screen);
        return true;
    }
    false
}
