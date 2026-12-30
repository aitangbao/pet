use crate::{
    error::{AppError, Result},
    storage::AppState,
};
use std::time::{Duration, Instant};
use tauri::Manager;

/// 收纳位置为物理像素；恢复后的短暂保护期避免窗口移动回调立即再次吸附。
#[derive(Default)]
pub struct DockState {
    position: Option<tauri::PhysicalPosition<i32>>,
    suppress_until: Option<Instant>,
}

/// 计算左右边缘吸附与标签位置，兼容副屏的负坐标和不同 DPI。
pub fn placement(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    area: (i32, i32, i32, i32),
    scale: f64,
    body: (i32, i32),
) -> Option<(i32, i32, i32)> {
    let (left, top, screen_width, screen_height) = area;
    let right = left + screen_width;
    let threshold = (20.0 * scale) as i32;
    let left_side = x + body.0 <= left + threshold;
    if !left_side && x + body.1 < right - threshold {
        return None;
    }
    let pet_x = if left_side {
        left
    } else {
        (right - width).max(left)
    };
    let tab_width = (18.0 * scale) as i32;
    let tab_height = (72.0 * scale) as i32;
    let tab_x = if left_side { left } else { right - tab_width };
    let pet_y = y.clamp(top, (top + screen_height - height).max(top));
    let tab_y = (pet_y + height / 2 - tab_height / 2)
        .clamp(top, (top + screen_height - tab_height).max(top));
    Some((pet_x, tab_x, tab_y))
}

/// 仅在拖动后的空闲检测调用；贴边时显示独立窄标签并隐藏宠物，聊天窗口状态不变。
#[tauri::command]
pub fn dock_pet(app: tauri::AppHandle, body_left: f64, body_right: f64) -> Result<bool> {
    let state = app.state::<AppState>();
    let mut dock = state.dock.lock().map_err(|_| AppError::State)?;
    if dock.position.is_some()
        || dock
            .suppress_until
            .is_some_and(|until| Instant::now() < until)
    {
        return Ok(false);
    }
    let pet = app.get_webview_window("pet").ok_or(AppError::State)?;
    let Some(monitor) = pet.current_monitor().map_err(|_| AppError::State)? else {
        return Ok(false);
    };
    let position = pet.outer_position().map_err(|_| AppError::State)?;
    let size = pet.outer_size().map_err(|_| AppError::State)?;
    let scale = monitor.scale_factor();
    if !body_left.is_finite()
        || !body_right.is_finite()
        || body_left < 0.0
        || body_right <= body_left
        || body_right > size.width as f64 / scale + 1.0
    {
        return Err(AppError::Validation("角色可见范围无效。".into()));
    }
    let area = monitor.work_area();
    let Some((pet_x, tab_x, tab_y)) = placement(
        position.x,
        position.y,
        size.width as i32,
        size.height as i32,
        (
            area.position.x,
            area.position.y,
            area.size.width as i32,
            area.size.height as i32,
        ),
        scale,
        (
            (body_left * scale).round() as i32,
            (body_right * scale).round() as i32,
        ),
    ) else {
        return Ok(false);
    };
    let restore_y = position.y.clamp(
        area.position.y,
        (area.position.y + area.size.height as i32 - size.height as i32).max(area.position.y),
    );
    let edge = app.get_webview_window("edge").ok_or(AppError::State)?;
    edge.set_position(tauri::PhysicalPosition::new(tab_x, tab_y))
        .map_err(|_| AppError::State)?;
    edge.show().map_err(|_| AppError::State)?;
    if pet.hide().is_err() {
        let _ = edge.hide();
        return Err(AppError::State);
    }
    dock.position = Some(tauri::PhysicalPosition::new(pet_x, restore_y));
    Ok(true)
}

/// 从标签、托盘或快捷键恢复宠物；操作成功才清除收纳状态。
#[tauri::command]
pub fn restore_pet(app: tauri::AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let mut dock = state.dock.lock().map_err(|_| AppError::State)?;
    let pet = app.get_webview_window("pet").ok_or(AppError::State)?;
    if let Some(position) = dock.position {
        pet.set_position(position).map_err(|_| AppError::State)?;
    }
    pet.show().map_err(|_| AppError::State)?;
    if let Some(edge) = app.get_webview_window("edge") {
        edge.hide().map_err(|_| AppError::State)?;
    }
    dock.position = None;
    dock.suppress_until = Some(Instant::now() + Duration::from_secs(2));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transparent_window_padding_does_not_trigger_docking() {
        assert!(placement(1660, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (87, 153)).is_none());
        assert!(placement(1760, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (87, 153)).is_some());
        assert!(placement(-60, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (87, 153)).is_none());
        assert!(placement(-70, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (87, 153)).is_some());
    }

    #[test]
    fn edge_detection_handles_negative_coordinates_and_scale() {
        assert!(placement(100, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (0, 240)).is_none());
        assert_eq!(
            placement(1690, 900, 240, 260, (0, 0, 1920, 1080), 1.0, (0, 240)),
            Some((1680, 1902, 914))
        );
        assert_eq!(
            placement(-1930, -100, 480, 520, (-1920, 0, 1920, 2160), 2.0, (0, 480)),
            Some((-1920, -1920, 188))
        );
    }
}
