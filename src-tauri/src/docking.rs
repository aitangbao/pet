use crate::{
    error::{AppError, Result},
    storage::AppState,
};
use std::time::{Duration, Instant};
use tauri::Manager;

/// 收纳锚点同时保存桌宠恢复位置与边缘标签位置，统一使用物理像素。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DockAnchor {
    pet: tauri::PhysicalPosition<i32>,
    edge: tauri::PhysicalPosition<i32>,
}

/// 当前贴边锚点、为打开聊天而临时展开的锚点，以及恢复后的防重复吸附保护期。
#[derive(Default)]
pub struct DockState {
    anchor: Option<DockAnchor>,
    resume: Option<DockAnchor>,
    suppress_until: Option<Instant>,
    /// 应用内拖动会话；使用令牌隔离延迟到达的旧拖动请求。
    drag: Option<PetDrag>,
}

/// 起始鼠标位置和窗口位置均为物理像素，避免混合 DPI 下累计相对位移误差。
struct PetDrag {
    token: String,
    cursor: tauri::PhysicalPosition<f64>,
    origin: tauri::PhysicalPosition<i32>,
}

/// 根据当前全局鼠标计算绝对窗口位置，不调用系统窗口拖动或平铺接口。
fn drag_position(
    origin: tauri::PhysicalPosition<i32>,
    start: tauri::PhysicalPosition<f64>,
    current: tauri::PhysicalPosition<f64>,
) -> tauri::PhysicalPosition<i32> {
    tauri::PhysicalPosition::new(
        (origin.x as f64 + current.x - start.x).round() as i32,
        (origin.y as f64 + current.y - start.y).round() as i32,
    )
}

/// 开始宠物专用拖动；主动移动会取消聊天关闭后的自动归位锚点。
#[tauri::command]
pub fn begin_pet_drag(app: tauri::AppHandle) -> Result<String> {
    let state = app.state::<AppState>();
    let mut dock = state.dock.lock().map_err(|_| AppError::State)?;
    let pet = app.get_webview_window("pet").ok_or(AppError::State)?;
    let token = uuid::Uuid::new_v4().to_string();
    let cursor = app.cursor_position().map_err(|_| AppError::State)?;
    let origin = pet.outer_position().map_err(|_| AppError::State)?;
    dock.drag = Some(PetDrag {
        token: token.clone(),
        cursor,
        origin,
    });
    dock.cancel_resume();
    dock.suppress_until = None;
    Ok(token)
}

/// 前端单次等待完成后才发送下一次移动，后端使用系统鼠标坐标避免窗口移动造成反馈抖动。
#[tauri::command]
pub fn move_pet_drag(
    app: tauri::AppHandle,
    token: String,
    body_left: f64,
    body_right: f64,
    body_center_y: f64,
) -> Result<bool> {
    let state = app.state::<AppState>();
    let dock = state.dock.lock().map_err(|_| AppError::State)?;
    let Some(drag) = dock.drag.as_ref().filter(|drag| drag.token == token) else {
        return Ok(false);
    };
    let cursor = app.cursor_position().map_err(|_| AppError::State)?;
    let position = drag_position(drag.origin, drag.cursor, cursor);
    let pet = app.get_webview_window("pet").ok_or(AppError::State)?;
    pet.set_position(position).map_err(|_| AppError::State)?;
    // 提示与松手后的收纳共用几何计算，避免提示出现却不能收纳。
    Ok(dock_candidate(&pet, body_left, body_right, body_center_y)?.is_some())
}

/// 结束匹配的拖动；过期令牌不能结束后续的新拖动。
#[tauri::command]
pub fn end_pet_drag(app: tauri::AppHandle, token: String) -> Result<()> {
    let state = app.state::<AppState>();
    let mut dock = state.dock.lock().map_err(|_| AppError::State)?;
    dock.finish_drag(&token);
    Ok(())
}

impl DockState {
    fn finish_drag(&mut self, token: &str) {
        if self.drag.as_ref().is_some_and(|drag| drag.token == token) {
            self.drag = None;
        }
    }

    /// 成功收纳后记录标签与桌宠位置；任何待恢复状态都应以新的收纳结果为准。
    fn remember(&mut self, anchor: DockAnchor) {
        self.anchor = Some(anchor);
        self.resume = None;
    }

    /// 展开完成后提交状态；只有打开聊天触发的展开才保留待恢复锚点。
    fn finish_restore(&mut self, resume_after_chat: bool) {
        if resume_after_chat {
            if let Some(anchor) = self.anchor.take() {
                self.resume = Some(anchor);
            }
        } else {
            self.anchor = None;
            self.resume = None;
        }
    }

    /// 只有桌宠仍在原恢复位置时才允许自动归位，用户移动过就取消。
    /// 允许 2 个物理像素的窗口管理器取整误差，仍小于前端的拖动阈值。
    fn pending_resume(&self, current_pet: tauri::PhysicalPosition<i32>) -> Option<DockAnchor> {
        self.resume.filter(|anchor| {
            (anchor.pet.x - current_pet.x).abs() <= 2 && (anchor.pet.y - current_pet.y).abs() <= 2
        })
    }

    fn finish_resume(&mut self, anchor: DockAnchor) {
        self.anchor = Some(anchor);
        self.resume = None;
    }

    fn cancel_resume(&mut self) {
        self.resume = None;
    }
}

/// 计算左右边缘吸附与标签位置，兼容副屏的负坐标和不同 DPI。
/// body 为窗口内角色可见左右边界及中心高度，所有位置均为物理像素。
pub fn placement(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    area: (i32, i32, i32, i32),
    scale: f64,
    body: (i32, i32, i32),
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
    // 与 tauri.conf.json 中 edge 窗口的逻辑尺寸一致，按目标显示器的缩放比例取整。
    let tab_width = (20.0 * scale).round() as i32;
    let tab_height = (56.0 * scale).round() as i32;
    let tab_x = if left_side { left } else { right - tab_width };
    // 只限制标签在工作区内；垂直中心取角色可见区域，不用透明窗口的中心。
    let tab_y = (y + body.2.clamp(0, height) - tab_height / 2)
        .clamp(top, (top + screen_height - tab_height).max(top));
    Some((pet_x, tab_x, tab_y))
}

/// 实时预览和正式收纳共用角色可见边界、工作区与 DPI 换算。
fn dock_candidate(
    pet: &tauri::WebviewWindow,
    body_left: f64,
    body_right: f64,
    body_center_y: f64,
) -> Result<Option<DockAnchor>> {
    let Some(monitor) = pet.current_monitor().map_err(|_| AppError::State)? else {
        return Ok(None);
    };
    let position = pet.outer_position().map_err(|_| AppError::State)?;
    let size = pet.outer_size().map_err(|_| AppError::State)?;
    let scale = monitor.scale_factor();
    if !body_left.is_finite()
        || !body_right.is_finite()
        || body_left < 0.0
        || body_right <= body_left
        || body_right > size.width as f64 / scale + 1.0
        || !body_center_y.is_finite()
        || body_center_y < 0.0
        || body_center_y > size.height as f64 / scale + 1.0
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
            (body_center_y * scale).round() as i32,
        ),
    ) else {
        return Ok(None);
    };
    // 收纳和展开只改变水平位置，透明留白越界不应使桌宠上下跳动。
    let restore_y = position.y;
    Ok(Some(DockAnchor {
        pet: tauri::PhysicalPosition::new(pet_x, restore_y),
        edge: tauri::PhysicalPosition::new(tab_x, tab_y),
    }))
}

/// 仅在拖动后的空闲检测调用；贴边时显示独立窄标签并隐藏宠物，聊天窗口状态不变。
#[tauri::command]
pub fn dock_pet(
    app: tauri::AppHandle,
    body_left: f64,
    body_right: f64,
    body_center_y: f64,
) -> Result<bool> {
    let state = app.state::<AppState>();
    let mut dock = state.dock.lock().map_err(|_| AppError::State)?;
    if dock.drag.is_some()
        || dock.anchor.is_some()
        || dock
            .suppress_until
            .is_some_and(|until| Instant::now() < until)
    {
        return Ok(false);
    }
    let pet = app.get_webview_window("pet").ok_or(AppError::State)?;
    let Some(anchor) = dock_candidate(&pet, body_left, body_right, body_center_y)? else {
        return Ok(false);
    };
    let edge = app.get_webview_window("edge").ok_or(AppError::State)?;
    edge.set_position(anchor.edge)
        .map_err(|_| AppError::State)?;
    edge.show().map_err(|_| AppError::State)?;
    if pet.hide().is_err() {
        let _ = edge.hide();
        return Err(AppError::State);
    }
    dock.remember(anchor);
    Ok(true)
}

/// 从标签、托盘或快捷键主动恢复宠物，同时取消尚未完成的聊天归位。
#[tauri::command]
pub fn restore_pet(app: tauri::AppHandle) -> Result<()> {
    restore_pet_inner(app, false)
}

/// 打开聊天时恢复桌宠；若来自贴边收纳，会在聊天隐藏后恢复原标签位置。
pub fn restore_pet_for_chat(app: tauri::AppHandle) -> Result<()> {
    restore_pet_inner(app, true)
}

fn restore_pet_inner(app: tauri::AppHandle, resume_after_chat: bool) -> Result<()> {
    let state = app.state::<AppState>();
    let mut dock = state.dock.lock().map_err(|_| AppError::State)?;
    let pet = app.get_webview_window("pet").ok_or(AppError::State)?;
    if let Some(anchor) = dock.anchor {
        pet.set_position(anchor.pet).map_err(|_| AppError::State)?;
    }
    pet.show().map_err(|_| AppError::State)?;
    if let Some(edge) = app.get_webview_window("edge") {
        edge.hide().map_err(|_| AppError::State)?;
    }
    dock.finish_restore(resume_after_chat);
    dock.suppress_until = Some(Instant::now() + Duration::from_secs(2));
    Ok(())
}

/// 聊天隐藏后，如果桌宠仍在临时展开的位置，就恢复原贴边标签与收纳状态。
/// 仅在 Esc、全局快捷键或聊天窗口关闭已经隐藏窗口后调用，不能用于主动“显示桌宠”。
pub fn resume_after_chat(app: tauri::AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let mut dock = state.dock.lock().map_err(|_| AppError::State)?;
    let pet = app.get_webview_window("pet").ok_or(AppError::State)?;
    let current = pet.outer_position().map_err(|_| AppError::State)?;
    let Some(anchor) = dock.pending_resume(current) else {
        // 用户拖动过桌宠，或主动展开/重新收纳已取消待恢复状态。
        dock.cancel_resume();
        return Ok(());
    };
    let edge = app.get_webview_window("edge").ok_or(AppError::State)?;
    edge.set_position(anchor.edge)
        .map_err(|_| AppError::State)?;
    edge.show().map_err(|_| AppError::State)?;
    if pet.hide().is_err() {
        let _ = edge.hide();
        return Err(AppError::State);
    }
    dock.finish_resume(anchor);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn application_drag_uses_absolute_coordinates_without_accumulating_deltas() {
        let origin = tauri::PhysicalPosition::new(-800, 100);
        let start = tauri::PhysicalPosition::new(-600.0, 200.0);
        assert_eq!(
            drag_position(origin, start, tauri::PhysicalPosition::new(-550.0, 230.0)),
            tauri::PhysicalPosition::new(-750, 130)
        );
        assert_eq!(drag_position(origin, start, start), origin);
        let mut dock = DockState {
            drag: Some(PetDrag {
                token: "new-drag".into(),
                cursor: start,
                origin,
            }),
            ..Default::default()
        };
        dock.finish_drag("old-drag");
        assert!(dock.drag.is_some());
        dock.finish_drag("new-drag");
        assert!(dock.drag.is_none());
    }

    #[test]
    fn transparent_window_padding_does_not_trigger_docking() {
        assert!(placement(1660, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (87, 153, 190)).is_none());
        assert!(placement(1760, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (87, 153, 190)).is_some());
        assert!(placement(-60, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (87, 153, 190)).is_none());
        assert!(placement(-70, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (87, 153, 190)).is_some());
    }

    #[test]
    fn edge_detection_handles_negative_coordinates_and_scale() {
        assert!(placement(100, 100, 240, 260, (0, 0, 1920, 1080), 1.0, (0, 240, 130)).is_none());
        assert_eq!(
            placement(1690, 900, 240, 260, (0, 0, 1920, 1080), 1.0, (0, 240, 130)),
            Some((1680, 1900, 1002))
        );
        assert_eq!(
            placement(
                -1930,
                -100,
                480,
                520,
                (-1920, 0, 1920, 2160),
                2.0,
                (0, 480, 260)
            ),
            Some((-1920, -1920, 104))
        );
    }

    #[test]
    fn edge_tab_preserves_visible_pet_height_on_both_sides() {
        // 角色中心在窗口内 190px，透明窗口中心为 130px，不能混用。
        for x in [-70, 1760] {
            let (_, _, tab_y) =
                placement(x, 320, 240, 260, (0, 0, 1920, 1080), 1.0, (87, 153, 190)).unwrap();
            assert_eq!(tab_y + 28, 320 + 190);
        }
        // 高 DPI 副屏有负坐标，中心仍按同一套物理坐标对齐。
        let (_, _, tab_y) = placement(
            -2060,
            400,
            480,
            520,
            (-1920, 0, 1920, 2160),
            2.0,
            (174, 306, 380),
        )
        .unwrap();
        assert_eq!(tab_y + 56, 400 + 380);
    }

    #[test]
    fn edge_tab_only_clamps_when_it_would_leave_the_work_area() {
        let area = (0, 25, 1920, 1055);
        for (y, expected) in [(-200, 25), (1000, 1024)] {
            let (_, _, tab_y) = placement(1760, y, 240, 260, area, 1.0, (87, 153, 190)).unwrap();
            assert_eq!(tab_y, expected);
        }
    }

    fn anchor() -> DockAnchor {
        DockAnchor {
            pet: tauri::PhysicalPosition::new(1680, 200),
            edge: tauri::PhysicalPosition::new(1902, 294),
        }
    }

    #[test]
    fn chat_restore_remembers_dock_anchor_and_resumes_after_hide() {
        let mut dock = DockState::default();
        let anchor = anchor();
        dock.remember(anchor);
        dock.finish_restore(true);
        assert_eq!(dock.anchor, None);
        assert_eq!(dock.resume, Some(anchor));
        assert_eq!(dock.pending_resume(anchor.pet), Some(anchor));
        assert_eq!(
            dock.pending_resume(tauri::PhysicalPosition::new(anchor.pet.x + 2, anchor.pet.y,)),
            Some(anchor)
        );

        dock.finish_resume(anchor);
        assert_eq!(dock.anchor, Some(anchor));
        assert_eq!(dock.resume, None);
    }

    #[test]
    fn manual_restore_movement_and_new_dock_cancel_chat_resume() {
        let mut dock = DockState::default();
        let anchor = anchor();
        dock.remember(anchor);
        dock.finish_restore(false);
        assert_eq!(dock.anchor, None);
        assert_eq!(dock.resume, None);

        // 聊天已经打开时再次调用 show_chat，不能覆盖尚未完成的归位锚点。
        dock.remember(anchor);
        dock.finish_restore(true);
        dock.finish_restore(true);
        assert_eq!(dock.anchor, None);
        assert_eq!(dock.resume, Some(anchor));

        let moved = tauri::PhysicalPosition::new(anchor.pet.x - 30, anchor.pet.y);
        assert_eq!(dock.pending_resume(moved), None);
        dock.cancel_resume();
        assert_eq!(dock.resume, None);

        dock.remember(anchor);
        dock.finish_restore(true);
        let other = DockAnchor {
            pet: tauri::PhysicalPosition::new(0, 240),
            edge: tauri::PhysicalPosition::new(0, 334),
        };
        dock.remember(other);
        assert_eq!(dock.anchor, Some(other));
        assert_eq!(dock.resume, None);
    }
}
