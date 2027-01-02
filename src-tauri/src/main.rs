#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod attachments;
mod characters;
mod commands;
mod connection;
mod deepseek;
mod docking;
mod error;
mod external;
mod model;
mod shortcuts;
mod startup;
mod storage;
mod updates;

use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager, WindowEvent,
};

/// 启动桌宠及独立聊天窗口；系统托盘负责隐藏聊天后的恢复和应用退出。
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(startup::StartupState::default())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("pet")
                .build(),
        )
        // 外链统一经受限命令打开，关闭插件的自动点击代理，避免重复打开。
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        let _ = commands::toggle_chat(app.clone());
                    }
                })
                .build(),
        )
        .setup(|app| {
            let root = app.path().app_data_dir()?;
            let state = storage::AppState::open(root)?;
            app.manage(state);
            startup::initialize(app.handle())?;
            shortcuts::initialize(app.handle())?;
            let chat = MenuItem::with_id(app, "chat", "打开聊天", true, None::<&str>)?;
            let show = MenuItem::with_id(app, "show", "显示桌宠", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出 pet", true, None::<&str>)?;
            let new_chat = MenuItem::with_id(app, "new", "新建会话", true, None::<&str>)?;
            let settings = MenuItem::with_id(app, "general", "设置…", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&chat, &new_chat, &show, &settings, &quit])?;
            TrayIconBuilder::new()
                .icon(tauri::image::Image::from_bytes(include_bytes!(
                    "../icons/32x32.png"
                ))?)
                .tooltip("pet")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "chat" => {
                        let _ = commands::show_chat(app.clone());
                    }
                    "show" => {
                        let _ = docking::restore_pet(app.clone());
                    }
                    action @ ("general" | "new") => {
                        let _ = commands::open_chat_action(app.clone(), action.into());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            // 启动时只有桌宠，等用户打开聊天窗口后再加入 macOS 应用切换器。
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            // 只在创建应用时约束初始尺寸；后续显示聊天不覆盖用户手动调整的大小。
            if let Some(chat) = app.get_webview_window("chat") {
                let monitor = match chat.current_monitor()? {
                    Some(monitor) => Some(monitor),
                    None => chat.primary_monitor()?,
                };
                if let Some(monitor) = monitor {
                    let area = monitor.work_area();
                    let inner = chat.inner_size()?;
                    let size = initial_chat_size(
                        inner,
                        chat.outer_size()?,
                        area.size,
                        monitor.scale_factor(),
                    );
                    if size != inner {
                        chat.set_size(size)?;
                        let frame = chat.outer_size()?;
                        chat.set_position(tauri::PhysicalPosition::new(
                            area.position.x
                                + (area.size.width.saturating_sub(frame.width) / 2) as i32,
                            area.position.y
                                + (area.size.height.saturating_sub(frame.height) / 2) as i32,
                        ))?;
                    }
                }
            }
            if let Some(pet) = app.get_webview_window("pet") {
                if let Some(monitor) = pet.primary_monitor()? {
                    let area = monitor.work_area();
                    let scale = monitor.scale_factor();
                    let size = pet.outer_size()?;
                    pet.set_position(tauri::PhysicalPosition::new(
                        area.position.x + area.size.width as i32
                            - size.width as i32
                            - (40.0 * scale) as i32,
                        area.position.y + area.size.height as i32
                            - size.height as i32
                            - (20.0 * scale) as i32,
                    ))?;
                }
                pet.show()?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // 单 WebviewWindow 的拖放由窗口事件派发；只在释放文件后读取，不在悬停时添加。
            if let Some(paths) = attachments::window_drop_paths(window.label(), event) {
                let app = window.app_handle().clone();
                let paths = paths.to_vec();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(error) = commands::add_dropped_attachments(&app, &paths) {
                        let _ = app.emit_to("chat", "attachment-error", error.to_string());
                    }
                });
            }
            // 聊天窗口关闭时保留页面状态；应用只能从托盘或桌宠菜单退出。
            if window.label() == "chat" {
                // 手动恢复最小化窗口时也要同步清除桌宠与贴边标签的提醒。
                if matches!(event, WindowEvent::Focused(true)) {
                    let _ = window.app_handle().emit("reply-ready", false);
                }
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    if let Err(error) = commands::hide_chat(window.app_handle().clone()) {
                        eprintln!("关闭聊天窗口时未能完成隐藏或贴边归位：{error}");
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            updates::check_for_updates,
            updates::install_update,
            commands::save_conversation,
            startup::get_startup_status,
            startup::set_startup_enabled,
            external::open_external_url,
            commands::show_chat,
            commands::hide_chat,
            commands::select_character,
            commands::import_character,
            commands::send_message,
            commands::switch_conversation,
            commands::stop_generation,
            commands::get_settings,
            connection::list_models,
            connection::query_balance,
            commands::save_settings,
            commands::quit_app,
            commands::open_chat_action,
            commands::save_chat_options,
            commands::save_preferences,
            commands::pending_attachments,
            commands::paste_image,
            commands::preview_image,
            commands::pick_attachments,
            commands::remove_attachment,
            docking::begin_pet_drag,
            docking::move_pet_drag,
            docking::end_pet_drag,
            docking::dock_pet,
            docking::restore_pet
        ])
        .run(tauri::generate_context!())
        .expect("pet 启动失败，请检查系统 WebView 和应用数据目录权限");
}

/// 仅约束初始宽度以适配窄屏，保留窗口创建时的高度，不因加宽而拉高或压低窗口。
fn initial_chat_size(
    inner: tauri::PhysicalSize<u32>,
    outer: tauri::PhysicalSize<u32>,
    work_area: tauri::PhysicalSize<u32>,
    scale: f64,
) -> tauri::PhysicalSize<u32> {
    let margin = ((16.0 * scale).round() as u32).saturating_mul(2);
    let available_width = work_area
        .width
        .saturating_sub(margin)
        .saturating_sub(outer.width.saturating_sub(inner.width))
        .max(1);
    tauri::PhysicalSize::new(inner.width.min(available_width), inner.height)
}

#[cfg(test)]
mod window_size_tests {
    use super::*;
    use tauri::PhysicalSize as Size;

    #[test]
    fn wider_initial_window_preserves_height_on_normal_and_narrow_screens() {
        for (work_width, expected_width) in [(1920, 640), (500, 468)] {
            assert_eq!(
                initial_chat_size(
                    Size::new(640, 680),
                    Size::new(640, 712),
                    Size::new(work_width, 720),
                    1.0
                ),
                Size::new(expected_width, 680)
            );
        }
    }

    #[test]
    fn initial_width_uses_physical_pixels_and_does_not_resize_height() {
        assert_eq!(
            initial_chat_size(
                Size::new(1280, 1360),
                Size::new(1280, 1424),
                Size::new(1000, 1440),
                2.0
            ),
            Size::new(936, 1360)
        );
    }
}
