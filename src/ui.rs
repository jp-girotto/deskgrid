use crate::css::StyleSheet;
use crate::desktop::{
    are_native_icons_visible, find_desktop_owner_hwnd, get_primary_work_area, open_folder,
    open_in_explorer, open_item, pick_icon_file, scan_desktop, start_css_watcher,
    start_desktop_watcher, str_to_wide_null, toggle_native_desktop_icons,
};
use crate::icons::{icon_image_to_hicon, load_custom_image, IconCache};
use crate::model::{
    AnimationSpeed, CollapseDirection, DesktopItem, GroupColor, GroupStyle, HeaderLabelMode,
    HeaderMode, HeaderSide, LayoutConfig, ALL_ICONS_GROUP_ID,
};
use crate::renderer::{
    collapsed_rect, drop_target_at, expanded_rect, hit_test, max_scroll, render_group, target_rect,
    DropTargetKind, FontPack, HitZone, RecordingPhase, RenderState, HEADER_HEIGHT,
    MIN_EXPANDED_WIDTH, MIN_HEIGHT, MIN_WIDTH,
};
use notify::RecommendedWatcher;
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::size_of;
use std::path::Path;
use std::ptr::{copy_nonoverlapping, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Transform};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK,
    VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    KillTimer, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassW, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TrackPopupMenuEx,
    TranslateMessage, UpdateLayeredWindow, CS_DBLCLKS, GWLP_HWNDPARENT, HICON, HWND_BOTTOM,
    HWND_NOTOPMOST, ICONINFO, IDC_ARROW, IDC_HAND, IDC_SIZEALL, IDC_SIZENS, IDC_SIZENWSE,
    IDC_SIZEWE, MA_ACTIVATE, MA_NOACTIVATE, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE,
    TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_TOPALIGN, ULW_ALPHA, WINDOWPOS, WM_APP,
    WM_CHAR, WM_CONTEXTMENU, WM_DESTROY, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NULL,
    WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WM_WINDOWPOSCHANGING, WNDCLASSW, WS_CLIPSIBLINGS,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_POPUP,
};

const WM_APP_TRAY: u32 = WM_APP + 1;
const WM_APP_REFRESH: u32 = WM_APP + 2;
const WM_APP_RELOAD_CSS: u32 = WM_APP + 3;
const WM_MOUSELEAVE: u32 = 0x02A3;

const ANIM_TIMER_ID: usize = 101;

// Tray commands
const TRAY_CMD_NEW_GROUP: u32 = 1001;
const TRAY_CMD_AUTO_ORG: u32 = 1002;
const TRAY_CMD_REFRESH: u32 = 1003;
const TRAY_CMD_TOGGLE_NATIVE: u32 = 1004;
const TRAY_CMD_TOGGLE_PIN: u32 = 1005;
const TRAY_CMD_TOGGLE_LOCK: u32 = 1006;
const TRAY_CMD_TOGGLE_SNAP: u32 = 1007;
const TRAY_CMD_OPEN_CONFIG: u32 = 1008;
const TRAY_CMD_QUIT: u32 = 1009;
const TRAY_CMD_TOGGLE_SHOW_ALL: u32 = 1010;
const TRAY_CMD_EXPAND_ALL: u32 = 1011;
const TRAY_CMD_EDIT_CSS: u32 = 1012;
const TRAY_CMD_PICK_TRAY_ICON: u32 = 1013;
const TRAY_CMD_RESET_TRAY_ICON: u32 = 1014;
const TRAY_CMD_SPEED_BASE: u32 = 1100;
const TRAY_CMD_DEF_DIR_BASE: u32 = 1120;

// Group commands
const GRP_CMD_RENAME: u32 = 2001;
const GRP_CMD_SORT: u32 = 2002;
const GRP_CMD_COLLAPSE: u32 = 2003;
const GRP_CMD_NEW_GROUP: u32 = 2004;
const GRP_CMD_DELETE: u32 = 2005;
const GRP_CMD_TOGGLE_SHOW_ALL: u32 = 2006;
const GRP_CMD_EDIT_CSS: u32 = 2007;
const GRP_CMD_RESET_STYLE: u32 = 2008;
const GRP_CMD_PICK_ICON: u32 = 2009;
const GRP_CMD_CLEAR_ICON: u32 = 2010;
const GRP_CMD_NEW_SUBFOLDER: u32 = 2011;
const GRP_CMD_ANIM_WIZARD: u32 = 2012;
const GRP_CMD_ANIM_SET_CLOSED: u32 = 2013;
const GRP_CMD_ANIM_SET_OPEN: u32 = 2014;
const GRP_CMD_ANIM_TEST: u32 = 2015;
const GRP_CMD_ANIM_LOCK: u32 = 2016;
const GRP_CMD_ANIM_CLEAR: u32 = 2017;

const GRP_CMD_COLOR_BASE: u32 = 2100;
const GRP_CMD_OPACITY_BASE: u32 = 2200;
const GRP_CMD_DIR_BASE: u32 = 2300;
const GRP_CMD_HEADER_BASE: u32 = 2320;
const GRP_CMD_BORDER_BASE: u32 = 2340;
const GRP_CMD_RADIUS_BASE: u32 = 2360;
const GRP_CMD_ICONSIZE_BASE: u32 = 2380;
const GRP_CMD_SIDE_BASE: u32 = 2400;
const GRP_CMD_LABEL_BASE: u32 = 2420;

// Item commands
const ITEM_CMD_OPEN: u32 = 3001;
const ITEM_CMD_LOCATION: u32 = 3002;
const ITEM_CMD_PICK_ICON: u32 = 3003;
const ITEM_CMD_RESET_ICON: u32 = 3004;
const ITEM_CMD_MOVE_UP: u32 = 3005;
const ITEM_CMD_MOVE_SUB_BASE: u32 = 3100;
const ITEM_CMD_MOVE_GRP_BASE: u32 = 3300;

// Subfolder commands
const SUB_CMD_OPEN: u32 = 4001;
const SUB_CMD_RENAME: u32 = 4002;
const SUB_CMD_NEW_CHILD: u32 = 4003;
const SUB_CMD_PICK_ICON: u32 = 4004;
const SUB_CMD_RESET_ICON: u32 = 4005;
const SUB_CMD_MOVE_UP: u32 = 4006;
const SUB_CMD_DELETE: u32 = 4007;

static PIN_TO_DESKTOP: AtomicBool = AtomicBool::new(true);

#[derive(Debug, Clone)]
struct AnimState {
    from_rect: (i32, i32, i32, i32),
    to_rect: (i32, i32, i32, i32),
    start: Instant,
    duration_ms: f32,
    opening: bool,
}

impl AnimState {
    fn sample(&self, now: Instant) -> ((i32, i32, i32, i32), f32, bool) {
        if self.duration_ms <= 1.0 {
            let alpha = if self.opening { 1.0 } else { 0.0 };
            return (self.to_rect, alpha, true);
        }
        let elapsed = now.duration_since(self.start).as_secs_f32() * 1000.0;
        let raw_t = (elapsed / self.duration_ms).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - raw_t).powi(3);
        let lerp = |a: i32, b: i32| -> i32 { (a as f32 + (b - a) as f32 * eased).round() as i32 };
        let rect = (
            lerp(self.from_rect.0, self.to_rect.0),
            lerp(self.from_rect.1, self.to_rect.1),
            lerp(self.from_rect.2, self.to_rect.2),
            lerp(self.from_rect.3, self.to_rect.3),
        );
        let alpha = if self.opening {
            ((raw_t - 0.15) / 0.85).clamp(0.0, 1.0)
        } else {
            (1.0 - raw_t * 1.4).clamp(0.0, 1.0)
        };
        (rect, alpha, raw_t >= 1.0)
    }
}

#[derive(Debug, Clone)]
struct RecordingAnim {
    group_id: u64,
    phase: RecordingPhase,
    wizard_chain: bool,
}

#[derive(Debug, Clone)]
enum DragPayload {
    Item { item_index: usize, item_key: String },
    Subfolder { folder_index: usize, folder_id: u64 },
}

#[derive(Debug, Clone)]
enum DragOp {
    MoveGroup {
        group_id: u64,
        editing_closed_rect: bool,
        start_cursor: (i32, i32),
        start_pos: (i32, i32),
    },
    ResizeGroup {
        group_id: u64,
        editing_closed_rect: bool,
        mode: HitZone,
        start_cursor: (i32, i32),
        start_size: (i32, i32),
    },
    DragEntryPending {
        group_id: u64,
        from_path: Vec<u64>,
        payload: DragPayload,
        start_cursor: (i32, i32),
    },
    DragEntryActive {
        from_group_id: u64,
        from_path: Vec<u64>,
        payload: DragPayload,
        target_group_id: Option<u64>,
        target_kind: Option<DropTargetKind>,
    },
}

struct GroupUiState {
    hwnd: HWND,
    folder_path: Vec<u64>,
    hover_zone: HitZone,
    selected_entry: Option<HitZone>,
    scroll_offset: i32,
    tracking_mouse: bool,
    current_rect: (i32, i32, i32, i32),
}

#[derive(Debug, Clone)]
enum EditTarget {
    GroupTitle,
    Subfolder {
        folder_path: Vec<u64>,
        folder_id: u64,
        folder_idx: usize,
    },
}

struct EditingState {
    group_id: u64,
    target: EditTarget,
    buffer: String,
}

struct AppController {
    hinstance: HINSTANCE,
    controller_hwnd: HWND,
    tray_icon: HICON,
    config: LayoutConfig,
    stylesheet: StyleSheet,
    items: HashMap<String, DesktopItem>,
    icons: IconCache,
    fonts: FontPack,
    windows: HashMap<u64, GroupUiState>,
    hwnd_to_group: HashMap<isize, u64>,
    anims: HashMap<u64, AnimState>,
    anim_timer_active: bool,
    drag: Option<DragOp>,
    editing: Option<EditingState>,
    recording: Option<RecordingAnim>,
    _desktop_watcher: Option<RecommendedWatcher>,
    _css_watcher: Option<RecommendedWatcher>,
}

thread_local! {
    static APP: RefCell<Option<AppController>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut AppController) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut borrow = cell.try_borrow_mut().ok()?;
        let app = borrow.as_mut()?;
        Some(f(app))
    })
}

fn work_area_max_h() -> i32 {
    let (_, top, _, bottom) = get_primary_work_area();
    (bottom - top - 32).max(400)
}

pub fn run() -> Result<(), String> {
    unsafe {
        let hinstance: HINSTANCE = GetModuleHandleW(PCWSTR::null())
            .map_err(|e| format!("GetModuleHandleW falhou: {e}"))?
            .into();

        register_window_classes(hinstance)?;

        let controller_hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("DeskGridControllerClass"),
            w!("DeskGrid"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            HWND(null_mut()),
            None,
            hinstance,
            None,
        )
        .map_err(|e| format!("Falha ao criar janela controladora: {e}"))?;

        let scanned = scan_desktop();
        let work_area = get_primary_work_area();
        let mut config = LayoutConfig::load_or_create(&scanned, work_area);
        if config.show_all_mode {
            config.ensure_all_icons_group(&scanned, work_area);
        }
        PIN_TO_DESKTOP.store(config.pin_to_desktop, Ordering::SeqCst);

        let stylesheet = StyleSheet::load_or_create(&LayoutConfig::css_path());

        let tray_icon = load_tray_hicon(config.custom_tray_icon.as_deref());
        add_tray_icon(controller_hwnd, tray_icon);

        let mut item_map = HashMap::new();
        for item in scanned {
            item_map.insert(item.key.clone(), item);
        }

        let desktop_watcher = start_desktop_watcher(controller_hwnd.0 as isize, WM_APP_REFRESH);
        let css_watcher = start_css_watcher(controller_hwnd.0 as isize, WM_APP_RELOAD_CSS);
        let fonts = FontPack::load_system_fonts();

        let controller = AppController {
            hinstance,
            controller_hwnd,
            tray_icon,
            config,
            stylesheet,
            items: item_map,
            icons: IconCache::new(),
            fonts,
            windows: HashMap::new(),
            hwnd_to_group: HashMap::new(),
            anims: HashMap::new(),
            anim_timer_active: false,
            drag: None,
            editing: None,
            recording: None,
            _desktop_watcher: desktop_watcher,
            _css_watcher: css_watcher,
        };

        APP.with(|cell| {
            *cell.borrow_mut() = Some(controller);
        });

        rebuild_all_group_windows();

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND(null_mut()), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if let Some((ctrl_hwnd, icon)) = with_app(|app| {
            let _ = app.config.save();
            (app.controller_hwnd, app.tray_icon)
        }) {
            let _ = KillTimer(ctrl_hwnd, ANIM_TIMER_ID);
            remove_tray_icon(ctrl_hwnd);
            if !icon.0.is_null() {
                let _ = DestroyIcon(icon);
            }
        }
        APP.with(|cell| {
            *cell.borrow_mut() = None;
        });
    }
    Ok(())
}

unsafe fn register_window_classes(hinstance: HINSTANCE) -> Result<(), String> {
    let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();

    let ctrl_class = WNDCLASSW {
        lpfnWndProc: Some(controller_wnd_proc),
        hInstance: hinstance,
        lpszClassName: w!("DeskGridControllerClass"),
        hCursor: cursor,
        ..Default::default()
    };
    if RegisterClassW(&ctrl_class) == 0 {
        return Err("RegisterClassW (Controller) falhou".to_string());
    }

    let grp_class = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(group_wnd_proc),
        hInstance: hinstance,
        lpszClassName: w!("DeskGridGroupClass"),
        hCursor: cursor,
        ..Default::default()
    };
    if RegisterClassW(&grp_class) == 0 {
        return Err("RegisterClassW (Group) falhou".to_string());
    }

    Ok(())
}

fn rebuild_all_group_windows() {
    let old_hwnds: Vec<HWND> = with_app(|app| {
        let list = app.windows.values().map(|s| s.hwnd).collect();
        app.windows.clear();
        app.hwnd_to_group.clear();
        app.anims.clear();
        app.drag = None;
        app.editing = None;
        app.recording = None;
        list
    })
    .unwrap_or_default();

    for hwnd in old_hwnds {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }

    let max_h = work_area_max_h();
    let specs: Vec<(u64, i32, i32, i32, i32, HINSTANCE, bool)> = with_app(|app| {
        app.config
            .active_groups()
            .into_iter()
            .map(|g| {
                let style = app.stylesheet.resolve_for_group(g);
                let (x, y, w, h) = target_rect(g, &[], &style, max_h);
                (g.id, x, y, w, h, app.hinstance, app.config.pin_to_desktop)
            })
            .collect()
    })
    .unwrap_or_default();

    for (id, x, y, w, h, hinst, pin) in specs {
        create_group_window(id, x, y, w, h, hinst, pin);
    }
    repaint_all_groups();
}

fn create_group_window(
    group_id: u64,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    hinstance: HINSTANCE,
    pin_to_desktop: bool,
) {
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            w!("DeskGridGroupClass"),
            w!("DeskGrid Group"),
            WS_POPUP | WS_CLIPSIBLINGS,
            x,
            y,
            w,
            h,
            HWND(null_mut()),
            None,
            hinstance,
            None,
        )
    };

    let Ok(hwnd) = hwnd else {
        return;
    };

    with_app(|app| {
        app.hwnd_to_group.insert(hwnd.0 as isize, group_id);
        app.windows.insert(
            group_id,
            GroupUiState {
                hwnd,
                folder_path: Vec::new(),
                hover_zone: HitZone::Outside,
                selected_entry: None,
                scroll_offset: 0,
                tracking_mouse: false,
                current_rect: (x, y, w, h),
            },
        );
    });

    apply_pin_mode(hwnd, pin_to_desktop);
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

fn apply_pin_mode(hwnd: HWND, pin_to_desktop: bool) {
    unsafe {
        if pin_to_desktop {
            if let Some(owner) = find_desktop_owner_hwnd() {
                SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, owner.0 as isize);
            }
            let _ = SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        } else {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

fn repaint_group(group_id: u64) {
    let max_h = work_area_max_h();
    let now = Instant::now();
    let render_data = with_app(|app| {
        let group = app.config.get_group(group_id)?.clone();
        let style = app.stylesheet.resolve_for_group(&group);
        let locked = app.config.locked;

        let folder_path = {
            let ui = app.windows.get_mut(&group_id)?;
            // Validate folder_path still exists
            while !ui.folder_path.is_empty() && group.entries_at(&ui.folder_path).is_none() {
                ui.folder_path.pop();
            }
            ui.folder_path.clone()
        };

        let (rect, content_alpha, override_size) = if let Some(anim) = app.anims.get(&group_id) {
            let (r, alpha, _) = anim.sample(now);
            (r, alpha, Some((r.2, r.3)))
        } else {
            let r = target_rect(&group, &folder_path, &style, max_h);
            let alpha = if group.collapsed { 0.0 } else { 1.0 };
            (r, alpha, None)
        };

        let ui = app.windows.get_mut(&group_id)?;
        ui.current_rect = rect;
        let hwnd = ui.hwnd;
        let hover_zone = ui.hover_zone;
        let is_hovered_any = ui.hover_zone != HitZone::Outside;
        let selected_entry = ui.selected_entry;
        let scroll_offset = ui.scroll_offset;

        let (dragging_entry, is_drag_target, drop_slot, drop_into_folder, drop_into_parent) =
            match &app.drag {
                Some(DragOp::DragEntryActive {
                    from_group_id,
                    payload,
                    target_group_id,
                    target_kind,
                    ..
                }) => {
                    let dragging = if *from_group_id == group_id {
                        match payload {
                            DragPayload::Item { item_index, .. } => Some(HitZone::Item(*item_index)),
                            DragPayload::Subfolder { folder_index, .. } => {
                                Some(HitZone::Subfolder(*folder_index))
                            }
                        }
                    } else {
                        None
                    };
                    let is_tgt = *target_group_id == Some(group_id);
                    let (slot, into_f, into_p) = if is_tgt {
                        match target_kind {
                            Some(DropTargetKind::ItemSlot(s)) => (Some(*s), None, false),
                            Some(DropTargetKind::IntoSubfolder(f)) => (None, Some(*f), false),
                            Some(DropTargetKind::IntoParent) => (None, None, true),
                            None => (None, None, false),
                        }
                    } else {
                        (None, None, false)
                    };
                    (dragging, is_tgt, slot, into_f, into_p)
                }
                _ => (None, false, None, None, false),
            };

        let (editing_text, editing_subfolder_idx) = match &app.editing {
            Some(e) if e.group_id == group_id => match &e.target {
                EditTarget::GroupTitle => (Some(e.buffer.as_str()), None),
                EditTarget::Subfolder { folder_idx, .. } => {
                    (Some(e.buffer.as_str()), Some(*folder_idx))
                }
            },
            _ => (None, None),
        };

        let recording = app
            .recording
            .as_ref()
            .filter(|r| r.group_id == group_id)
            .map(|r| r.phase);

        let state = RenderState {
            folder_path: &folder_path,
            hover_zone,
            is_hovered_any,
            selected_entry,
            dragging_entry,
            is_drag_target,
            drop_slot,
            drop_into_folder,
            drop_into_parent,
            scroll_offset,
            locked,
            editing_text,
            editing_subfolder_idx,
            override_size,
            content_alpha,
            recording,
        };

        let (w, h, bgra) = render_group(
            &group,
            &style,
            max_h,
            &app.items,
            &app.config.custom_icons,
            &mut app.icons,
            &app.fonts,
            &state,
        );
        Some((hwnd, rect.0, rect.1, w, h, bgra))
    });

    if let Some(Some((hwnd, x, y, w, h, bgra))) = render_data {
        present_bgra(hwnd, x, y, w, h, &bgra);
    }
}

fn repaint_all_groups() {
    let ids: Vec<u64> = with_app(|app| {
        app.config
            .active_groups()
            .into_iter()
            .map(|g| g.id)
            .collect()
    })
    .unwrap_or_default();
    for id in ids {
        repaint_group(id);
    }
}

fn start_animation(
    group_id: u64,
    from_rect: (i32, i32, i32, i32),
    to_rect: (i32, i32, i32, i32),
    opening: bool,
) {
    let timer_hwnd = with_app(|app| {
        let dur = app.config.animation_speed.duration_ms();
        if dur <= 1.0 || from_rect == to_rect {
            app.anims.remove(&group_id);
            return None;
        }
        app.anims.insert(
            group_id,
            AnimState {
                from_rect,
                to_rect,
                start: Instant::now(),
                duration_ms: dur,
                opening,
            },
        );
        if !app.anim_timer_active {
            app.anim_timer_active = true;
            return Some(app.controller_hwnd);
        }
        None
    })
    .flatten();

    if let Some(ctrl_hwnd) = timer_hwnd {
        unsafe {
            let _ = SetTimer(ctrl_hwnd, ANIM_TIMER_ID, 16, None);
        }
    }
    repaint_group(group_id);
}

fn tick_animations() {
    let now = Instant::now();
    let (to_repaint, stop_timer_hwnd) = with_app(|app| {
        let mut repaint_ids = Vec::new();
        let mut finished = Vec::new();
        for (&gid, anim) in &app.anims {
            repaint_ids.push(gid);
            let (_, _, done) = anim.sample(now);
            if done {
                finished.push(gid);
            }
        }
        for gid in finished {
            app.anims.remove(&gid);
        }
        let stop_hwnd = if app.anims.is_empty() && app.anim_timer_active {
            app.anim_timer_active = false;
            Some(app.controller_hwnd)
        } else {
            None
        };
        (repaint_ids, stop_hwnd)
    })
    .unwrap_or_default();

    if let Some(ctrl_hwnd) = stop_timer_hwnd {
        unsafe {
            let _ = KillTimer(ctrl_hwnd, ANIM_TIMER_ID);
        }
    }

    for gid in to_repaint {
        repaint_group(gid);
    }
}

fn begin_record_animation(group_id: u64, phase: RecordingPhase, wizard_chain: bool) {
    let max_h = work_area_max_h();
    let anim_pair = with_app(|app| {
        let folder_path = app
            .windows
            .get(&group_id)
            .map(|u| u.folder_path.clone())
            .unwrap_or_default();
        let from_r = app.windows.get(&group_id)?.current_rect;
        let g = app.config.get_group_mut(group_id)?;
        let style = app.stylesheet.resolve_for_group(g);

        match phase {
            RecordingPhase::ClosedBefore => {
                if g.closed_rect.is_none() {
                    g.closed_rect = Some(collapsed_rect(g, &folder_path, &style, max_h));
                }
                g.collapsed = true;
            }
            RecordingPhase::OpenAfter => {
                g.collapsed = false;
            }
        }

        let g_clone = g.clone();
        let to_r = target_rect(&g_clone, &folder_path, &style, max_h);
        app.recording = Some(RecordingAnim {
            group_id,
            phase,
            wizard_chain,
        });
        let _ = app.config.save();
        Some((from_r, to_r, phase == RecordingPhase::OpenAfter))
    })
    .flatten();

    if let Some((from_r, to_r, opening)) = anim_pair {
        start_animation(group_id, from_r, to_r, opening);
    }
}

fn commit_record_animation(group_id: u64) {
    let next_step = with_app(|app| {
        let rec = app.recording.take()?;
        if rec.group_id != group_id {
            app.recording = Some(rec);
            return None;
        }
        let _ = app.config.save();
        match rec.phase {
            RecordingPhase::ClosedBefore => {
                if rec.wizard_chain {
                    return Some("next_open");
                }
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.animation_locked = true;
                    let _ = app.config.save();
                }
                Some("preview")
            }
            RecordingPhase::OpenAfter => {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    if g.closed_rect.is_some() {
                        g.animation_locked = true;
                    }
                    let _ = app.config.save();
                }
                Some("preview")
            }
        }
    })
    .flatten();

    match next_step {
        Some("next_open") => {
            begin_record_animation(group_id, RecordingPhase::OpenAfter, false);
        }
        Some("preview") => {
            // Smoothly preview the transition so the user sees their Before ↔ After live!
            toggle_collapse(group_id);
        }
        _ => repaint_group(group_id),
    }
}

fn present_bgra(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, bgra: &[u8]) {
    if w <= 0 || h <= 0 || bgra.len() < (w * h * 4) as usize {
        return;
    }
    unsafe {
        let hdc_mem = CreateCompatibleDC(None);
        if hdc_mem.0.is_null() {
            return;
        }

        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let mut bits: *mut std::ffi::c_void = null_mut();
        let hbm_res = CreateDIBSection(hdc_mem, &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
        if let Ok(hbm) = hbm_res {
            if !bits.is_null() {
                copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, (w * h * 4) as usize);
                let old = SelectObject(hdc_mem, HGDIOBJ(hbm.0));
                let pt_dst = POINT { x, y };
                let pt_src = POINT { x: 0, y: 0 };
                let sz = SIZE { cx: w, cy: h };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let _ = UpdateLayeredWindow(
                    hwnd,
                    None,
                    Some(&pt_dst),
                    Some(&sz),
                    hdc_mem,
                    Some(&pt_src),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
                let _ = SelectObject(hdc_mem, old);
            }
            let _ = DeleteObject(HGDIOBJ(hbm.0));
        }
        let _ = DeleteDC(hdc_mem);
    }
}

fn refresh_desktop_items() {
    let scanned = scan_desktop();
    let work_area = get_primary_work_area();
    let max_h = work_area_max_h();
    let mut item_map = HashMap::new();
    for item in &scanned {
        item_map.insert(item.key.clone(), item.clone());
    }

    let need_rebuild = with_app(|app| {
        let old_ids: Vec<u64> = app.config.active_groups().iter().map(|g| g.id).collect();
        app.items = item_map;
        app.config.sync_with_desktop(&scanned, work_area);
        let _ = app.config.save();
        for g in app.config.active_groups() {
            let style = app.stylesheet.resolve_for_group(g);
            if let Some(ui) = app.windows.get_mut(&g.id) {
                let ms = max_scroll(g, &ui.folder_path, &style, max_h);
                ui.scroll_offset = ui.scroll_offset.min(ms);
            }
        }
        let new_ids: Vec<u64> = app.config.active_groups().iter().map(|g| g.id).collect();
        old_ids != new_ids
    })
    .unwrap_or(false);

    if need_rebuild {
        rebuild_all_group_windows();
    } else {
        repaint_all_groups();
    }
}

fn reload_css() {
    let sheet = StyleSheet::load_or_create(&LayoutConfig::css_path());
    with_app(|app| {
        app.stylesheet = sheet;
    });
    repaint_all_groups();
}

fn create_new_group_and_edit() {
    let work_area = get_primary_work_area();
    let max_h = work_area_max_h();
    let was_show_all = with_app(|app| {
        if app.config.show_all_mode {
            app.config.show_all_mode = false;
            true
        } else {
            false
        }
    })
    .unwrap_or(false);

    if was_show_all {
        rebuild_all_group_windows();
    }

    let created = with_app(|app| {
        let n = app.config.groups.len() + 1;
        let id = app.config.add_group(format!("Novo Grupo {n}"), work_area);
        let _ = app.config.save();
        let g = app.config.get_group(id).unwrap();
        let style = app.stylesheet.resolve_for_group(g);
        let (x, y, w, h) = target_rect(g, &[], &style, max_h);
        (
            id,
            x,
            y,
            w,
            h,
            g.title.clone(),
            app.hinstance,
            app.config.pin_to_desktop,
        )
    });

    if let Some((id, x, y, w, h, title, hinst, pin)) = created {
        create_group_window(id, x, y, w, h, hinst, pin);
        let hwnd = with_app(|app| {
            app.editing = Some(EditingState {
                group_id: id,
                target: EditTarget::GroupTitle,
                buffer: title,
            });
            app.windows.get(&id).map(|u| u.hwnd)
        })
        .flatten();
        repaint_group(id);
        if let Some(hwnd) = hwnd {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
                let _ = SetFocus(hwnd);
            }
        }
    }
}

fn create_subfolder_and_edit(group_id: u64, target_path: Vec<u64>) {
    let hwnd = with_app(|app| {
        let count = app
            .config
            .get_group(group_id)?
            .entries_at(&target_path)?
            .0
            .len();
        let name = format!("Pasta {}", count + 1);
        let new_id = app.config.create_subfolder(group_id, &target_path, name.clone())?;
        let _ = app.config.save();

        // Ensure group is expanded and showing target_path
        if let Some(g) = app.config.get_group_mut(group_id) {
            g.collapsed = false;
        }
        let ui = app.windows.get_mut(&group_id)?;
        ui.folder_path = target_path.clone();
        ui.scroll_offset = 0;

        app.editing = Some(EditingState {
            group_id,
            target: EditTarget::Subfolder {
                folder_path: target_path,
                folder_id: new_id,
                folder_idx: count,
            },
            buffer: name,
        });
        Some(ui.hwnd)
    })
    .flatten();

    repaint_group(group_id);
    if let Some(hwnd) = hwnd {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(hwnd);
        }
    }
}

unsafe extern "system" fn controller_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APP_TRAY => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP || ev == WM_CONTEXTMENU {
                show_tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_APP_REFRESH => {
            refresh_desktop_items();
            LRESULT(0)
        }
        WM_APP_RELOAD_CSS => {
            reload_css();
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == ANIM_TIMER_ID {
                tick_animations();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let info = with_app(|app| {
        (
            app.config.pin_to_desktop,
            app.config.locked,
            app.config.snap_to_grid,
            app.config.show_all_mode,
            app.config.animation_speed,
            app.config.default_collapse_direction,
            app.config.custom_tray_icon.is_some(),
        )
    })
    .unwrap_or((
        true,
        false,
        true,
        false,
        AnimationSpeed::Smooth,
        CollapseDirection::Up,
        false,
    ));
    let (pin, locked, snap, show_all_mode, anim_speed, def_dir, has_custom_tray) = info;
    let native_hidden = !are_native_icons_visible();

    let Ok(menu) = CreatePopupMenu() else {
        return;
    };

    append_menu_item(menu, TRAY_CMD_NEW_GROUP, "+ Novo Grupo", false, true);
    append_menu_item(
        menu,
        TRAY_CMD_TOGGLE_SHOW_ALL,
        "Modo: Mostrar todos os ícones juntos",
        show_all_mode,
        true,
    );
    append_menu_item(
        menu,
        TRAY_CMD_EXPAND_ALL,
        "Expandir todos os grupos",
        false,
        true,
    );
    append_menu_item(
        menu,
        TRAY_CMD_AUTO_ORG,
        "Auto-organizar por tipo",
        false,
        true,
    );
    append_menu_item(menu, TRAY_CMD_REFRESH, "Atualizar ícones agora", false, true);
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

    if let Ok(speed_menu) = CreatePopupMenu() {
        for (i, sp) in AnimationSpeed::ALL.iter().enumerate() {
            append_menu_item(
                speed_menu,
                TRAY_CMD_SPEED_BASE + i as u32,
                sp.display_name(),
                *sp == anim_speed,
                true,
            );
        }
        let lbl = str_to_wide_null("Velocidade das animações");
        let _ = AppendMenuW(menu, MF_POPUP, speed_menu.0 as usize, PCWSTR(lbl.as_ptr()));
    }

    if let Ok(dir_menu) = CreatePopupMenu() {
        for (i, d) in CollapseDirection::ALL.iter().enumerate() {
            append_menu_item(
                dir_menu,
                TRAY_CMD_DEF_DIR_BASE + i as u32,
                d.display_name(),
                *d == def_dir,
                true,
            );
        }
        let lbl = str_to_wide_null("Direção das animações (todos)");
        let _ = AppendMenuW(menu, MF_POPUP, dir_menu.0 as usize, PCWSTR(lbl.as_ptr()));
    }

    append_menu_item(
        menu,
        TRAY_CMD_EDIT_CSS,
        "Editar CSS personalizado (style.css)...",
        false,
        true,
    );

    if let Ok(icon_menu) = CreatePopupMenu() {
        append_menu_item(
            icon_menu,
            TRAY_CMD_PICK_TRAY_ICON,
            "Trocar ícone da bandeja...",
            false,
            true,
        );
        append_menu_item(
            icon_menu,
            TRAY_CMD_RESET_TRAY_ICON,
            "Restaurar ícone padrão",
            false,
            has_custom_tray,
        );
        let lbl = str_to_wide_null("Ícone da bandeja");
        let _ = AppendMenuW(menu, MF_POPUP, icon_menu.0 as usize, PCWSTR(lbl.as_ptr()));
    }

    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

    append_menu_item(
        menu,
        TRAY_CMD_TOGGLE_NATIVE,
        "Ocultar ícones nativos do Windows",
        native_hidden,
        true,
    );
    append_menu_item(
        menu,
        TRAY_CMD_TOGGLE_PIN,
        "Fixar na Área de Trabalho (atrás das janelas)",
        pin,
        true,
    );
    append_menu_item(
        menu,
        TRAY_CMD_TOGGLE_LOCK,
        "Travar posição dos grupos",
        locked,
        true,
    );
    append_menu_item(
        menu,
        TRAY_CMD_TOGGLE_SNAP,
        "Alinhar à grade ao arrastar",
        snap,
        true,
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

    append_menu_item(
        menu,
        TRAY_CMD_OPEN_CONFIG,
        "Abrir pasta de configuração",
        false,
        true,
    );
    append_menu_item(menu, TRAY_CMD_QUIT, "Sair do DeskGrid", false, true);

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenuEx(
        menu,
        (TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY).0,
        pt.x,
        pt.y,
        hwnd,
        None,
    )
    .0 as u32;
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));

    match cmd {
        TRAY_CMD_NEW_GROUP => create_new_group_and_edit(),
        TRAY_CMD_TOGGLE_SHOW_ALL => {
            let scanned = scan_desktop();
            let wa = get_primary_work_area();
            let mut item_map = HashMap::new();
            for item in &scanned {
                item_map.insert(item.key.clone(), item.clone());
            }
            with_app(|app| {
                app.items = item_map;
                app.config.show_all_mode = !app.config.show_all_mode;
                if app.config.show_all_mode {
                    app.config.ensure_all_icons_group(&scanned, wa);
                }
                let _ = app.config.save();
            });
            rebuild_all_group_windows();
        }
        TRAY_CMD_EXPAND_ALL => {
            let collapsed_ids: Vec<u64> = with_app(|app| {
                app.config
                    .active_groups()
                    .into_iter()
                    .filter(|g| g.collapsed)
                    .map(|g| g.id)
                    .collect()
            })
            .unwrap_or_default();
            for gid in collapsed_ids {
                toggle_collapse(gid);
            }
        }
        TRAY_CMD_AUTO_ORG => {
            let scanned = scan_desktop();
            let wa = get_primary_work_area();
            let mut item_map = HashMap::new();
            for item in &scanned {
                item_map.insert(item.key.clone(), item.clone());
            }
            with_app(|app| {
                app.items = item_map;
                app.config.show_all_mode = false;
                app.config.auto_organize(&scanned, wa);
                let _ = app.config.save();
            });
            rebuild_all_group_windows();
        }
        TRAY_CMD_REFRESH => {
            with_app(|app| app.icons.clear());
            refresh_desktop_items();
        }
        TRAY_CMD_EDIT_CSS => {
            let css_path = LayoutConfig::css_path();
            let _ = StyleSheet::load_or_create(&css_path);
            open_item(&css_path);
        }
        TRAY_CMD_PICK_TRAY_ICON => {
            if let Some(path) = pick_icon_file(hwnd, "Escolha o novo ícone da bandeja") {
                let path_str = path.to_string_lossy().to_string();
                update_tray_icon_file(Some(path_str));
            }
        }
        TRAY_CMD_RESET_TRAY_ICON => {
            update_tray_icon_file(None);
        }
        TRAY_CMD_TOGGLE_NATIVE => {
            let _ = toggle_native_desktop_icons();
        }
        TRAY_CMD_TOGGLE_PIN => {
            let new_pin = !pin;
            PIN_TO_DESKTOP.store(new_pin, Ordering::SeqCst);
            let hwnds: Vec<HWND> = with_app(|app| {
                app.config.pin_to_desktop = new_pin;
                let _ = app.config.save();
                app.windows.values().map(|u| u.hwnd).collect()
            })
            .unwrap_or_default();
            for h in hwnds {
                apply_pin_mode(h, new_pin);
            }
        }
        TRAY_CMD_TOGGLE_LOCK => {
            with_app(|app| {
                app.config.locked = !app.config.locked;
                let _ = app.config.save();
            });
            repaint_all_groups();
        }
        TRAY_CMD_TOGGLE_SNAP => {
            with_app(|app| {
                app.config.snap_to_grid = !app.config.snap_to_grid;
                let _ = app.config.save();
            });
        }
        TRAY_CMD_OPEN_CONFIG => {
            let dir = LayoutConfig::config_dir();
            let _ = std::fs::create_dir_all(&dir);
            open_folder(&dir);
        }
        TRAY_CMD_QUIT => {
            PostQuitMessage(0);
        }
        c if (TRAY_CMD_SPEED_BASE..TRAY_CMD_SPEED_BASE + AnimationSpeed::ALL.len() as u32)
            .contains(&c) =>
        {
            let sp = AnimationSpeed::ALL[(c - TRAY_CMD_SPEED_BASE) as usize];
            with_app(|app| {
                app.config.animation_speed = sp;
                let _ = app.config.save();
            });
        }
        c if (TRAY_CMD_DEF_DIR_BASE..TRAY_CMD_DEF_DIR_BASE + CollapseDirection::ALL.len() as u32)
            .contains(&c) =>
        {
            let dir = CollapseDirection::ALL[(c - TRAY_CMD_DEF_DIR_BASE) as usize];
            with_app(|app| {
                app.config.default_collapse_direction = dir;
                for g in &mut app.config.groups {
                    g.collapse_direction = dir;
                }
                if let Some(ref mut all_g) = app.config.all_icons_group {
                    all_g.collapse_direction = dir;
                }
                let _ = app.config.save();
            });
            repaint_all_groups();
        }
        _ => {}
    }
}

fn update_tray_icon_file(new_path: Option<String>) {
    let new_icon = load_tray_hicon(new_path.as_deref());
    let old = with_app(|app| {
        app.config.custom_tray_icon = new_path;
        let _ = app.config.save();
        let prev = app.tray_icon;
        app.tray_icon = new_icon;
        (app.controller_hwnd, prev)
    });
    if let Some((ctrl_hwnd, prev_icon)) = old {
        unsafe {
            modify_tray_icon(ctrl_hwnd, new_icon);
            if !prev_icon.0.is_null() {
                let _ = DestroyIcon(prev_icon);
            }
        }
    }
}

unsafe fn show_group_context_menu(hwnd: HWND, group_id: u64, screen_x: i32, screen_y: i32) {
    let info = with_app(|app| {
        let g = app.config.get_group(group_id)?;
        let resolved = app.stylesheet.resolve_for_group(g);
        let can_delete = group_id != ALL_ICONS_GROUP_ID && app.config.groups.len() > 1;
        let folder_path = app
            .windows
            .get(&group_id)
            .map(|u| u.folder_path.clone())
            .unwrap_or_default();
        Some((
            g.collapsed,
            g.color,
            g.opacity,
            g.collapse_direction,
            g.header_side,
            g.header_label_mode,
            g.closed_rect.is_some(),
            g.animation_locked,
            g.show_all_icons,
            g.custom_icon.is_some(),
            resolved.header_mode,
            resolved.border_width,
            resolved.border_radius,
            resolved.icon_size,
            can_delete,
            folder_path,
        ))
    })
    .flatten();

    let Some((
        collapsed,
        current_color,
        current_opacity,
        current_dir,
        current_side,
        current_label,
        has_before_after,
        anim_locked,
        show_all_icons,
        has_custom_icon,
        current_header_mode,
        current_bw,
        current_br,
        current_icon_sz,
        can_delete,
        folder_path,
    )) = info
    else {
        return;
    };

    let Ok(menu) = CreatePopupMenu() else {
        return;
    };

    append_menu_item(menu, GRP_CMD_NEW_SUBFOLDER, "+ Nova Subpasta aqui", false, true);
    append_menu_item(menu, GRP_CMD_RENAME, "Renomear grupo", false, true);
    append_menu_item(menu, GRP_CMD_SORT, "Ordenar A–Z", false, true);
    append_menu_item(
        menu,
        GRP_CMD_COLLAPSE,
        if collapsed {
            "Expandir grupo"
        } else {
            "Recolher grupo"
        },
        false,
        true,
    );
    append_menu_item(
        menu,
        GRP_CMD_TOGGLE_SHOW_ALL,
        "Mostrar todos os ícones (auto-altura)",
        show_all_icons,
        true,
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

    // Orientation / Side header & label mode submenu
    if let Ok(side_menu) = CreatePopupMenu() {
        for (i, s) in HeaderSide::ALL.iter().enumerate() {
            append_menu_item(
                side_menu,
                GRP_CMD_SIDE_BASE + i as u32,
                s.display_name(),
                *s == current_side,
                true,
            );
        }
        let _ = AppendMenuW(side_menu, MF_SEPARATOR, 0, PCWSTR::null());
        for (i, l) in HeaderLabelMode::ALL.iter().enumerate() {
            append_menu_item(
                side_menu,
                GRP_CMD_LABEL_BASE + i as u32,
                l.display_name(),
                *l == current_label,
                true,
            );
        }
        let label = str_to_wide_null("Lado da pasta e Rótulo");
        let _ = AppendMenuW(menu, MF_POPUP, side_menu.0 as usize, PCWSTR(label.as_ptr()));
    }

    // Before/After Animation + Directions submenu
    if let Ok(anim_menu) = CreatePopupMenu() {
        append_menu_item(
            anim_menu,
            GRP_CMD_ANIM_WIZARD,
            "★ Gravar Antes → Depois (assistente)",
            false,
            true,
        );
        append_menu_item(
            anim_menu,
            GRP_CMD_ANIM_SET_CLOSED,
            "1. Definir posição FECHADA (Antes)...",
            false,
            true,
        );
        append_menu_item(
            anim_menu,
            GRP_CMD_ANIM_SET_OPEN,
            "2. Definir posição ABERTA (Depois)...",
            false,
            true,
        );
        append_menu_item(
            anim_menu,
            GRP_CMD_ANIM_TEST,
            "▶ Testar animação (Abrir / Fechar)",
            false,
            true,
        );
        append_menu_item(
            anim_menu,
            GRP_CMD_ANIM_LOCK,
            "Travar animação (Antes ↔ Depois)",
            anim_locked,
            true,
        );
        append_menu_item(
            anim_menu,
            GRP_CMD_ANIM_CLEAR,
            "Limpar Antes/Depois (voltar ao automático)",
            false,
            has_before_after || anim_locked,
        );
        let _ = AppendMenuW(anim_menu, MF_SEPARATOR, 0, PCWSTR::null());
        for (i, d) in CollapseDirection::ALL.iter().enumerate() {
            append_menu_item(
                anim_menu,
                GRP_CMD_DIR_BASE + i as u32,
                d.display_name(),
                !has_before_after && *d == current_dir,
                true,
            );
        }
        let label = str_to_wide_null("Animação (Antes e Depois / Direção)");
        let _ = AppendMenuW(menu, MF_POPUP, anim_menu.0 as usize, PCWSTR(label.as_ptr()));
    }

    // Color submenu
    if let Ok(color_menu) = CreatePopupMenu() {
        for (i, c) in GroupColor::ALL.iter().enumerate() {
            append_menu_item(
                color_menu,
                GRP_CMD_COLOR_BASE + i as u32,
                c.display_name(),
                *c == current_color,
                true,
            );
        }
        let label = str_to_wide_null("Cor do grupo");
        let _ = AppendMenuW(menu, MF_POPUP, color_menu.0 as usize, PCWSTR(label.as_ptr()));
    }

    // Opacity submenu
    let opacities: [(u8, &str); 8] = [
        (0, "0% (Totalmente transparente)"),
        (51, "20% (Ultra leve)"),
        (102, "40% (Vidro suave)"),
        (153, "60% (Translúcido)"),
        (192, "75% (Equilibrado)"),
        (212, "83% (Padrão)"),
        (238, "93% (Mais sólido)"),
        (255, "100% (Opaco)"),
    ];
    if let Ok(op_menu) = CreatePopupMenu() {
        for (i, (val, lbl)) in opacities.iter().enumerate() {
            let checked = (current_opacity as i32 - *val as i32).abs() <= 10;
            append_menu_item(op_menu, GRP_CMD_OPACITY_BASE + i as u32, lbl, checked, true);
        }
        let label = str_to_wide_null("Transparência / Opacidade");
        let _ = AppendMenuW(menu, MF_POPUP, op_menu.0 as usize, PCWSTR(label.as_ptr()));
    }

    // CSS-like window customization submenu
    let borders: [(f32, &str); 4] = [
        (0.0, "Sem borda (0 px)"),
        (1.0, "Fina (1 px)"),
        (2.0, "Média (2 px)"),
        (3.0, "Grossa (3 px)"),
    ];
    let radii: [(f32, &str); 4] = [
        (0.0, "Quadrado (0 px)"),
        (6.0, "Sutil (6 px)"),
        (12.0, "Padrão (12 px)"),
        (22.0, "Bem arredondado (22 px)"),
    ];
    let icon_sizes: [(i32, &str); 4] = [
        (32, "Pequeno (32 px)"),
        (38, "Padrão (38 px)"),
        (48, "Grande (48 px)"),
        (56, "Extra grande (56 px)"),
    ];

    if let Ok(css_menu) = CreatePopupMenu() {
        if let Ok(hm_menu) = CreatePopupMenu() {
            for (i, hm) in HeaderMode::ALL.iter().enumerate() {
                append_menu_item(
                    hm_menu,
                    GRP_CMD_HEADER_BASE + i as u32,
                    hm.display_name(),
                    *hm == current_header_mode,
                    true,
                );
            }
            let lbl = str_to_wide_null("Cabeçalho");
            let _ = AppendMenuW(css_menu, MF_POPUP, hm_menu.0 as usize, PCWSTR(lbl.as_ptr()));
        }
        if let Ok(b_menu) = CreatePopupMenu() {
            for (i, (val, lbl)) in borders.iter().enumerate() {
                append_menu_item(
                    b_menu,
                    GRP_CMD_BORDER_BASE + i as u32,
                    lbl,
                    (current_bw - *val).abs() < 0.4,
                    true,
                );
            }
            let lbl = str_to_wide_null("Borda");
            let _ = AppendMenuW(css_menu, MF_POPUP, b_menu.0 as usize, PCWSTR(lbl.as_ptr()));
        }
        if let Ok(r_menu) = CreatePopupMenu() {
            for (i, (val, lbl)) in radii.iter().enumerate() {
                append_menu_item(
                    r_menu,
                    GRP_CMD_RADIUS_BASE + i as u32,
                    lbl,
                    (current_br - *val).abs() < 2.0,
                    true,
                );
            }
            let lbl = str_to_wide_null("Arredondamento (border-radius)");
            let _ = AppendMenuW(css_menu, MF_POPUP, r_menu.0 as usize, PCWSTR(lbl.as_ptr()));
        }
        if let Ok(is_menu) = CreatePopupMenu() {
            for (i, (val, lbl)) in icon_sizes.iter().enumerate() {
                append_menu_item(
                    is_menu,
                    GRP_CMD_ICONSIZE_BASE + i as u32,
                    lbl,
                    current_icon_sz == *val,
                    true,
                );
            }
            let lbl = str_to_wide_null("Tamanho dos ícones");
            let _ = AppendMenuW(css_menu, MF_POPUP, is_menu.0 as usize, PCWSTR(lbl.as_ptr()));
        }
        let _ = AppendMenuW(css_menu, MF_SEPARATOR, 0, PCWSTR::null());
        append_menu_item(
            css_menu,
            GRP_CMD_RESET_STYLE,
            "Resetar estilo deste grupo",
            false,
            true,
        );
        append_menu_item(
            css_menu,
            GRP_CMD_EDIT_CSS,
            "Editar CSS avançado (style.css)...",
            false,
            true,
        );
        let label = str_to_wide_null("Estilo da janela (CSS)");
        let _ = AppendMenuW(menu, MF_POPUP, css_menu.0 as usize, PCWSTR(label.as_ptr()));
    }

    // Group header icon submenu
    if let Ok(icon_menu) = CreatePopupMenu() {
        append_menu_item(
            icon_menu,
            GRP_CMD_PICK_ICON,
            "Escolher ícone do grupo...",
            false,
            true,
        );
        append_menu_item(
            icon_menu,
            GRP_CMD_CLEAR_ICON,
            "Remover ícone do grupo",
            false,
            has_custom_icon,
        );
        let label = str_to_wide_null("Ícone do grupo");
        let _ = AppendMenuW(menu, MF_POPUP, icon_menu.0 as usize, PCWSTR(label.as_ptr()));
    }

    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    append_menu_item(menu, GRP_CMD_NEW_GROUP, "+ Novo Grupo", false, true);
    append_menu_item(menu, GRP_CMD_DELETE, "Excluir grupo", false, can_delete);

    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenuEx(
        menu,
        (TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY).0,
        screen_x,
        screen_y,
        hwnd,
        None,
    )
    .0 as u32;
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));

    match cmd {
        GRP_CMD_NEW_SUBFOLDER => create_subfolder_and_edit(group_id, folder_path),
        GRP_CMD_RENAME => {
            with_app(|app| {
                if let Some(g) = app.config.get_group(group_id) {
                    app.editing = Some(EditingState {
                        group_id,
                        target: EditTarget::GroupTitle,
                        buffer: g.title.clone(),
                    });
                }
            });
            repaint_group(group_id);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(hwnd);
        }
        GRP_CMD_SORT => {
            with_app(|app| {
                let items = app.items.clone();
                app.config.sort_folder(group_id, &folder_path, &items);
                let _ = app.config.save();
            });
            repaint_group(group_id);
        }
        GRP_CMD_COLLAPSE => toggle_collapse(group_id),
        GRP_CMD_TOGGLE_SHOW_ALL => {
            let max_h = work_area_max_h();
            let anim_rects = with_app(|app| {
                let from_r = app.windows.get(&group_id)?.current_rect;
                let g = app.config.get_group_mut(group_id)?;
                g.show_all_icons = !g.show_all_icons;
                if g.show_all_icons {
                    g.collapsed = false;
                }
                let g_clone = g.clone();
                let style = app.stylesheet.resolve_for_group(&g_clone);
                let to_r = target_rect(&g_clone, &folder_path, &style, max_h);
                if let Some(ui) = app.windows.get_mut(&group_id) {
                    ui.scroll_offset = 0;
                }
                let _ = app.config.save();
                Some((from_r, to_r))
            })
            .flatten();
            if let Some((from_r, to_r)) = anim_rects {
                start_animation(group_id, from_r, to_r, true);
            }
        }
        GRP_CMD_ANIM_WIZARD => {
            begin_record_animation(group_id, RecordingPhase::ClosedBefore, true);
        }
        GRP_CMD_ANIM_SET_CLOSED => {
            begin_record_animation(group_id, RecordingPhase::ClosedBefore, false);
        }
        GRP_CMD_ANIM_SET_OPEN => {
            begin_record_animation(group_id, RecordingPhase::OpenAfter, false);
        }
        GRP_CMD_ANIM_TEST => toggle_collapse(group_id),
        GRP_CMD_ANIM_LOCK => {
            let max_h = work_area_max_h();
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.animation_locked = !g.animation_locked;
                    if g.animation_locked && g.closed_rect.is_none() {
                        let style = app.stylesheet.resolve_for_group(g);
                        g.closed_rect = Some(collapsed_rect(g, &folder_path, &style, max_h));
                    }
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        GRP_CMD_ANIM_CLEAR => {
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.closed_rect = None;
                    g.animation_locked = false;
                    let _ = app.config.save();
                }
                if app
                    .recording
                    .as_ref()
                    .map(|r| r.group_id == group_id)
                    .unwrap_or(false)
                {
                    app.recording = None;
                }
            });
            repaint_group(group_id);
        }
        GRP_CMD_EDIT_CSS => {
            let css_path = LayoutConfig::css_path();
            let _ = StyleSheet::load_or_create(&css_path);
            open_item(&css_path);
        }
        GRP_CMD_RESET_STYLE => {
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.style = GroupStyle::default();
                    if g.color == GroupColor::Transparent {
                        g.color = GroupColor::Slate;
                    }
                    g.opacity = 212;
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        GRP_CMD_PICK_ICON => {
            if let Some(path) = pick_icon_file(hwnd, "Escolha o ícone para o grupo") {
                let pstr = path.to_string_lossy().to_string();
                with_app(|app| {
                    if let Some(g) = app.config.get_group_mut(group_id) {
                        g.custom_icon = Some(pstr);
                        let _ = app.config.save();
                    }
                });
                repaint_group(group_id);
            }
        }
        GRP_CMD_CLEAR_ICON => {
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.custom_icon = None;
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        GRP_CMD_NEW_GROUP => create_new_group_and_edit(),
        GRP_CMD_DELETE => {
            let deleted = with_app(|app| {
                let ok = app.config.delete_group(group_id);
                if ok {
                    let _ = app.config.save();
                }
                ok
            })
            .unwrap_or(false);
            if deleted {
                rebuild_all_group_windows();
            }
        }
        c if (GRP_CMD_SIDE_BASE..GRP_CMD_SIDE_BASE + HeaderSide::ALL.len() as u32).contains(&c) => {
            let side = HeaderSide::ALL[(c - GRP_CMD_SIDE_BASE) as usize];
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.header_side = side;
                    if !g.animation_locked {
                        g.collapse_direction = side.natural_collapse_direction();
                        g.closed_rect = None;
                    }
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        c if (GRP_CMD_LABEL_BASE..GRP_CMD_LABEL_BASE + HeaderLabelMode::ALL.len() as u32)
            .contains(&c) =>
        {
            let mode = HeaderLabelMode::ALL[(c - GRP_CMD_LABEL_BASE) as usize];
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.header_label_mode = mode;
                    if !g.animation_locked {
                        g.closed_rect = None;
                    }
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        c if (GRP_CMD_DIR_BASE..GRP_CMD_DIR_BASE + CollapseDirection::ALL.len() as u32)
            .contains(&c) =>
        {
            let dir = CollapseDirection::ALL[(c - GRP_CMD_DIR_BASE) as usize];
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.collapse_direction = dir;
                    g.closed_rect = None;
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        c if (GRP_CMD_COLOR_BASE..GRP_CMD_COLOR_BASE + GroupColor::ALL.len() as u32)
            .contains(&c) =>
        {
            let color = GroupColor::ALL[(c - GRP_CMD_COLOR_BASE) as usize];
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.color = color;
                    g.style.background = None;
                    g.style.header_background = None;
                    if color == GroupColor::Transparent {
                        g.opacity = 0;
                    } else if g.opacity == 0 {
                        g.opacity = 212;
                    }
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        c if (GRP_CMD_OPACITY_BASE..GRP_CMD_OPACITY_BASE + opacities.len() as u32).contains(&c) => {
            let val = opacities[(c - GRP_CMD_OPACITY_BASE) as usize].0;
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.opacity = val;
                    g.style.opacity = None;
                    if val > 0 && g.color == GroupColor::Transparent {
                        g.color = GroupColor::Slate;
                    }
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        c if (GRP_CMD_HEADER_BASE..GRP_CMD_HEADER_BASE + HeaderMode::ALL.len() as u32)
            .contains(&c) =>
        {
            let hm = HeaderMode::ALL[(c - GRP_CMD_HEADER_BASE) as usize];
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.style.header_mode = Some(hm);
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        c if (GRP_CMD_BORDER_BASE..GRP_CMD_BORDER_BASE + borders.len() as u32).contains(&c) => {
            let bw = borders[(c - GRP_CMD_BORDER_BASE) as usize].0;
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.style.border_width = Some(bw);
                    if bw > 0.0
                        && g.color == GroupColor::Transparent
                        && g.style.border_color.is_none()
                    {
                        g.style.border_color = Some([255, 255, 255, 90]);
                    }
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        c if (GRP_CMD_RADIUS_BASE..GRP_CMD_RADIUS_BASE + radii.len() as u32).contains(&c) => {
            let br = radii[(c - GRP_CMD_RADIUS_BASE) as usize].0;
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.style.border_radius = Some(br);
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        c if (GRP_CMD_ICONSIZE_BASE..GRP_CMD_ICONSIZE_BASE + icon_sizes.len() as u32)
            .contains(&c) =>
        {
            let sz = icon_sizes[(c - GRP_CMD_ICONSIZE_BASE) as usize].0;
            with_app(|app| {
                if let Some(g) = app.config.get_group_mut(group_id) {
                    g.style.icon_size = Some(sz);
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        _ => {}
    }
}

unsafe fn show_subfolder_context_menu(
    hwnd: HWND,
    group_id: u64,
    folder_idx: usize,
    screen_x: i32,
    screen_y: i32,
) {
    let info = with_app(|app| {
        let path = app.windows.get(&group_id)?.folder_path.clone();
        let g = app.config.get_group(group_id)?;
        let (sfs, _) = g.entries_at(&path)?;
        let sf = sfs.get(folder_idx)?;
        Some((path, sf.id, sf.name.clone(), sf.custom_icon.is_some()))
    })
    .flatten();

    let Some((folder_path, folder_id, folder_name, has_custom_icon)) = info else {
        return;
    };

    let Ok(menu) = CreatePopupMenu() else {
        return;
    };

    append_menu_item(menu, SUB_CMD_OPEN, "Abrir subpasta", false, true);
    append_menu_item(menu, SUB_CMD_RENAME, "Renomear subpasta", false, true);
    append_menu_item(menu, SUB_CMD_NEW_CHILD, "+ Criar subpasta dentro", false, true);
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    append_menu_item(menu, SUB_CMD_PICK_ICON, "Trocar ícone da subpasta...", false, true);
    append_menu_item(
        menu,
        SUB_CMD_RESET_ICON,
        "Restaurar ícone padrão",
        false,
        has_custom_icon,
    );
    if !folder_path.is_empty() {
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        append_menu_item(menu, SUB_CMD_MOVE_UP, "↑ Mover para pasta pai", false, true);
    }
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    append_menu_item(menu, SUB_CMD_DELETE, "Excluir subpasta", false, true);

    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenuEx(
        menu,
        (TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY).0,
        screen_x,
        screen_y,
        hwnd,
        None,
    )
    .0 as u32;
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));

    match cmd {
        SUB_CMD_OPEN => {
            with_app(|app| {
                if let Some(ui) = app.windows.get_mut(&group_id) {
                    ui.folder_path.push(folder_id);
                    ui.scroll_offset = 0;
                    ui.selected_entry = None;
                }
            });
            repaint_group(group_id);
        }
        SUB_CMD_RENAME => {
            with_app(|app| {
                app.editing = Some(EditingState {
                    group_id,
                    target: EditTarget::Subfolder {
                        folder_path: folder_path.clone(),
                        folder_id,
                        folder_idx,
                    },
                    buffer: folder_name,
                });
            });
            repaint_group(group_id);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(hwnd);
        }
        SUB_CMD_NEW_CHILD => {
            let mut child_path = folder_path;
            child_path.push(folder_id);
            create_subfolder_and_edit(group_id, child_path);
        }
        SUB_CMD_PICK_ICON => {
            if let Some(path) =
                pick_icon_file(hwnd, &format!("Trocar ícone da subpasta {folder_name}"))
            {
                let pstr = path.to_string_lossy().to_string();
                with_app(|app| {
                    app.config
                        .set_subfolder_icon(group_id, &folder_path, folder_id, Some(pstr));
                    let _ = app.config.save();
                });
                repaint_group(group_id);
            }
        }
        SUB_CMD_RESET_ICON => {
            with_app(|app| {
                app.config
                    .set_subfolder_icon(group_id, &folder_path, folder_id, None);
                let _ = app.config.save();
            });
            repaint_group(group_id);
        }
        SUB_CMD_MOVE_UP => {
            if !folder_path.is_empty() {
                let mut parent = folder_path.clone();
                parent.pop();
                with_app(|app| {
                    if app.config.move_subfolder_nested(
                        folder_id,
                        group_id,
                        &folder_path,
                        group_id,
                        &parent,
                    ) {
                        let _ = app.config.save();
                    }
                });
                repaint_group(group_id);
            }
        }
        SUB_CMD_DELETE => {
            with_app(|app| {
                if app.config.delete_subfolder(group_id, &folder_path, folder_id) {
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        _ => {}
    }
}

unsafe fn show_item_context_menu(
    hwnd: HWND,
    group_id: u64,
    item_idx: usize,
    screen_x: i32,
    screen_y: i32,
) {
    let info = with_app(|app| {
        let folder_path = app.windows.get(&group_id)?.folder_path.clone();
        let g = app.config.get_group(group_id)?;
        let (subfolders, folder_items) = g.entries_at(&folder_path)?;
        let key = folder_items.get(item_idx)?.clone();
        let item = app.items.get(&key)?.clone();
        let has_custom = app.config.custom_icons.contains_key(&key);
        let sibling_subfolders: Vec<(u64, String)> =
            subfolders.iter().map(|f| (f.id, f.name.clone())).collect();
        let other_groups: Vec<(u64, String)> = if group_id == ALL_ICONS_GROUP_ID {
            Vec::new()
        } else {
            app.config
                .groups
                .iter()
                .filter(|og| og.id != group_id)
                .map(|og| (og.id, og.title.clone()))
                .collect()
        };
        Some((
            folder_path,
            key,
            item,
            has_custom,
            sibling_subfolders,
            other_groups,
        ))
    })
    .flatten();

    let Some((folder_path, item_key, item, has_custom, sibling_subfolders, other_groups)) = info
    else {
        return;
    };

    let Ok(menu) = CreatePopupMenu() else {
        return;
    };

    append_menu_item(menu, ITEM_CMD_OPEN, "Abrir", false, true);
    append_menu_item(
        menu,
        ITEM_CMD_LOCATION,
        "Abrir local do arquivo",
        false,
        true,
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    append_menu_item(menu, ITEM_CMD_PICK_ICON, "Trocar ícone...", false, true);
    append_menu_item(
        menu,
        ITEM_CMD_RESET_ICON,
        "Restaurar ícone padrão",
        false,
        has_custom,
    );

    if !folder_path.is_empty() || !sibling_subfolders.is_empty() || !other_groups.is_empty() {
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    }

    if !folder_path.is_empty() {
        append_menu_item(menu, ITEM_CMD_MOVE_UP, "↑ Subir para pasta pai", false, true);
    }

    if !sibling_subfolders.is_empty() {
        if let Ok(sub_menu) = CreatePopupMenu() {
            for (i, (_, name)) in sibling_subfolders.iter().enumerate() {
                append_menu_item(sub_menu, ITEM_CMD_MOVE_SUB_BASE + i as u32, name, false, true);
            }
            let label = str_to_wide_null("Mover para subpasta");
            let _ = AppendMenuW(menu, MF_POPUP, sub_menu.0 as usize, PCWSTR(label.as_ptr()));
        }
    }

    if !other_groups.is_empty() {
        if let Ok(move_menu) = CreatePopupMenu() {
            for (i, (_, title)) in other_groups.iter().enumerate() {
                append_menu_item(
                    move_menu,
                    ITEM_CMD_MOVE_GRP_BASE + i as u32,
                    title,
                    false,
                    true,
                );
            }
            let label = str_to_wide_null("Mover para grupo");
            let _ = AppendMenuW(menu, MF_POPUP, move_menu.0 as usize, PCWSTR(label.as_ptr()));
        }
    }

    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenuEx(
        menu,
        (TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY).0,
        screen_x,
        screen_y,
        hwnd,
        None,
    )
    .0 as u32;
    let _ = DestroyMenu(menu);
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));

    match cmd {
        ITEM_CMD_OPEN => open_item(&item.path),
        ITEM_CMD_LOCATION => open_in_explorer(&item.path),
        ITEM_CMD_PICK_ICON => {
            if let Some(path) = pick_icon_file(hwnd, &format!("Trocar ícone de {}", item.name)) {
                let pstr = path.to_string_lossy().to_string();
                with_app(|app| {
                    app.config.custom_icons.insert(item_key.clone(), pstr);
                    let _ = app.config.save();
                });
                repaint_all_groups();
            }
        }
        ITEM_CMD_RESET_ICON => {
            with_app(|app| {
                app.config.custom_icons.remove(&item_key);
                let _ = app.config.save();
            });
            repaint_all_groups();
        }
        ITEM_CMD_MOVE_UP => {
            if !folder_path.is_empty() {
                let mut parent = folder_path.clone();
                parent.pop();
                with_app(|app| {
                    if app.config.move_item_nested(
                        &item_key,
                        group_id,
                        &folder_path,
                        group_id,
                        &parent,
                        None,
                    ) {
                        let _ = app.config.save();
                    }
                });
                repaint_group(group_id);
            }
        }
        c if (ITEM_CMD_MOVE_SUB_BASE
            ..ITEM_CMD_MOVE_SUB_BASE + sibling_subfolders.len() as u32)
            .contains(&c) =>
        {
            let target_sf_id = sibling_subfolders[(c - ITEM_CMD_MOVE_SUB_BASE) as usize].0;
            let mut dst_path = folder_path.clone();
            dst_path.push(target_sf_id);
            with_app(|app| {
                if app.config.move_item_nested(
                    &item_key,
                    group_id,
                    &folder_path,
                    group_id,
                    &dst_path,
                    None,
                ) {
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
        }
        c if (ITEM_CMD_MOVE_GRP_BASE..ITEM_CMD_MOVE_GRP_BASE + other_groups.len() as u32)
            .contains(&c) =>
        {
            let target_id = other_groups[(c - ITEM_CMD_MOVE_GRP_BASE) as usize].0;
            with_app(|app| {
                let dst_path = app
                    .windows
                    .get(&target_id)
                    .map(|u| u.folder_path.clone())
                    .unwrap_or_default();
                if app.config.move_item_nested(
                    &item_key,
                    group_id,
                    &folder_path,
                    target_id,
                    &dst_path,
                    None,
                ) {
                    let _ = app.config.save();
                }
            });
            repaint_group(group_id);
            repaint_group(target_id);
        }
        _ => {}
    }
}

unsafe fn append_menu_item(
    menu: windows::Win32::UI::WindowsAndMessaging::HMENU,
    id: u32,
    text: &str,
    checked: bool,
    enabled: bool,
) {
    let wide = str_to_wide_null(text);
    let mut flags = MF_STRING;
    if checked {
        flags |= MF_CHECKED;
    }
    if !enabled {
        flags |= MF_GRAYED;
    }
    let _ = AppendMenuW(menu, flags, id as usize, PCWSTR(wide.as_ptr()));
}

fn toggle_collapse(group_id: u64) {
    let max_h = work_area_max_h();
    let now = Instant::now();
    let anim_info = with_app(|app| {
        let folder_path = app
            .windows
            .get(&group_id)
            .map(|u| u.folder_path.clone())
            .unwrap_or_default();
        let from_rect = if let Some(existing) = app.anims.get(&group_id) {
            existing.sample(now).0
        } else {
            let g = app.config.get_group(group_id)?;
            let style = app.stylesheet.resolve_for_group(g);
            target_rect(g, &folder_path, &style, max_h)
        };

        let g = app.config.get_group_mut(group_id)?;
        g.collapsed = !g.collapsed;
        let opening = !g.collapsed;
        let g_clone = g.clone();
        let style = app.stylesheet.resolve_for_group(&g_clone);
        let to_rect = target_rect(&g_clone, &folder_path, &style, max_h);
        let _ = app.config.save();
        if let Some(ui) = app.windows.get_mut(&group_id) {
            ui.scroll_offset = 0;
        }
        Some((from_rect, to_rect, opening))
    })
    .flatten();

    if let Some((from_rect, to_rect, opening)) = anim_info {
        start_animation(group_id, from_rect, to_rect, opening);
    }
}

fn finish_editing(commit: bool) {
    let group_id = with_app(|app| {
        let edit = app.editing.take()?;
        if commit {
            let trimmed = edit.buffer.trim();
            if !trimmed.is_empty() {
                match edit.target {
                    EditTarget::GroupTitle => {
                        if let Some(g) = app.config.get_group_mut(edit.group_id) {
                            g.title = trimmed.to_string();
                            let _ = app.config.save();
                        }
                    }
                    EditTarget::Subfolder {
                        folder_path,
                        folder_id,
                        ..
                    } => {
                        if app.config.rename_subfolder(
                            edit.group_id,
                            &folder_path,
                            folder_id,
                            trimmed.to_string(),
                        ) {
                            let _ = app.config.save();
                        }
                    }
                }
            }
        }
        Some(edit.group_id)
    })
    .flatten();

    if let Some(id) = group_id {
        repaint_group(id);
    }
}

fn loword_i32(lparam: LPARAM) -> i32 {
    (lparam.0 & 0xFFFF) as i16 as i32
}

fn hiword_i32(lparam: LPARAM) -> i32 {
    ((lparam.0 >> 16) & 0xFFFF) as i16 as i32
}

fn snap_value(val: i32, enabled: bool) -> i32 {
    if enabled {
        ((val + 6) / 12) * 12
    } else {
        val
    }
}

fn find_group_under_screen_point(sx: i32, sy: i32) -> Option<(u64, i32, i32)> {
    let max_h = work_area_max_h();
    with_app(|app| {
        for g in app.config.active_groups().into_iter().rev() {
            let folder_path = app
                .windows
                .get(&g.id)
                .map(|u| u.folder_path.as_slice())
                .unwrap_or(&[]);
            let style = app.stylesheet.resolve_for_group(g);
            let (gx, gy, gw, gh) = target_rect(g, folder_path, &style, max_h);
            if sx >= gx && sx < gx + gw && sy >= gy && sy < gy + gh {
                return Some((g.id, sx - gx, sy - gy));
            }
        }
        None
    })
    .flatten()
}

unsafe extern "system" fn group_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING => {
            if PIN_TO_DESKTOP.load(Ordering::Relaxed) {
                let wp = lparam.0 as *mut WINDOWPOS;
                if !wp.is_null() {
                    (*wp).hwndInsertAfter = HWND_BOTTOM;
                }
            }
            return LRESULT(0);
        }
        WM_MOUSEACTIVATE => {
            let needs_focus = with_app(|app| {
                let gid = app.hwnd_to_group.get(&(hwnd.0 as isize)).copied();
                let editing = app
                    .editing
                    .as_ref()
                    .map(|e| Some(e.group_id) == gid)
                    .unwrap_or(false);
                let recording = app
                    .recording
                    .as_ref()
                    .map(|r| Some(r.group_id) == gid)
                    .unwrap_or(false);
                editing || recording
            })
            .unwrap_or(false);
            return LRESULT(if needs_focus {
                MA_ACTIVATE as isize
            } else {
                MA_NOACTIVATE as isize
            });
        }
        _ => {}
    }

    let Some(group_id) = with_app(|app| app.hwnd_to_group.get(&(hwnd.0 as isize)).copied()).flatten()
    else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    match msg {
        WM_SETCURSOR => {
            let (zone, can_move, can_resize) = with_app(|app| {
                let g = app.config.get_group(group_id);
                let anim_locked = g.map(|x| x.animation_locked).unwrap_or(false);
                let is_rec = app
                    .recording
                    .as_ref()
                    .map(|r| r.group_id == group_id)
                    .unwrap_or(false);
                let move_ok = is_rec || (!app.config.locked && !anim_locked);
                let resize_ok = move_ok;
                let z = app
                    .windows
                    .get(&group_id)
                    .map(|u| u.hover_zone)
                    .unwrap_or(HitZone::Outside);
                (z, move_ok, resize_ok)
            })
            .unwrap_or((HitZone::Outside, false, false));

            let cursor_id = match zone {
                HitZone::CollapseButton
                | HitZone::MenuButton
                | HitZone::BackButton
                | HitZone::SaveAnimButton
                | HitZone::Item(_)
                | HitZone::Subfolder(_) => IDC_HAND,
                HitZone::ResizeCorner if can_resize => IDC_SIZENWSE,
                HitZone::ResizeRight if can_resize => IDC_SIZEWE,
                HitZone::ResizeBottom if can_resize => IDC_SIZENS,
                HitZone::Header if can_move => IDC_SIZEALL,
                HitZone::Header => IDC_HAND,
                _ => IDC_ARROW,
            };
            if let Ok(c) = LoadCursorW(None, cursor_id) {
                SetCursor(c);
            }
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let lx = loword_i32(lparam);
            let ly = hiword_i32(lparam);
            let max_h = work_area_max_h();
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);

            let need_track = with_app(|app| {
                if let Some(ui) = app.windows.get_mut(&group_id) {
                    if !ui.tracking_mouse {
                        ui.tracking_mouse = true;
                        return true;
                    }
                }
                false
            })
            .unwrap_or(false);
            if need_track {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
            }

            let active_drag = with_app(|app| app.drag.clone()).flatten();
            if let Some(drag) = active_drag {
                match drag {
                    DragOp::MoveGroup {
                        group_id: gid,
                        editing_closed_rect,
                        start_cursor,
                        start_pos,
                    } => {
                        with_app(|app| {
                            let snap = app.config.snap_to_grid;
                            let nx = snap_value(start_pos.0 + (pt.x - start_cursor.0), snap);
                            let ny = snap_value(start_pos.1 + (pt.y - start_cursor.1), snap);
                            if let Some(g) = app.config.get_group_mut(gid) {
                                if editing_closed_rect {
                                    if let Some(ref mut cr) = g.closed_rect {
                                        cr.0 = nx;
                                        cr.1 = ny;
                                    }
                                } else {
                                    let dx = nx - g.x;
                                    let dy = ny - g.y;
                                    g.x = nx;
                                    g.y = ny;
                                    if let Some(ref mut cr) = g.closed_rect {
                                        if !g.animation_locked {
                                            cr.0 += dx;
                                            cr.1 += dy;
                                        }
                                    }
                                }
                            }
                        });
                        repaint_group(gid);
                        return LRESULT(0);
                    }
                    DragOp::ResizeGroup {
                        group_id: gid,
                        editing_closed_rect,
                        mode,
                        start_cursor,
                        start_size,
                    } => {
                        with_app(|app| {
                            let snap = app.config.snap_to_grid;
                            let folder_path = app
                                .windows
                                .get(&gid)
                                .map(|u| u.folder_path.clone())
                                .unwrap_or_default();
                            let Some(g) = app.config.get_group_mut(gid) else {
                                return;
                            };
                            let dx = pt.x - start_cursor.0;
                            let dy = pt.y - start_cursor.1;
                            if editing_closed_rect {
                                if let Some(ref mut cr) = g.closed_rect {
                                    if matches!(mode, HitZone::ResizeCorner | HitZone::ResizeRight)
                                    {
                                        cr.2 = snap_value((start_size.0 + dx).max(MIN_WIDTH), snap)
                                            .max(MIN_WIDTH);
                                    }
                                    if matches!(
                                        mode,
                                        HitZone::ResizeCorner | HitZone::ResizeBottom
                                    ) {
                                        cr.3 =
                                            snap_value((start_size.1 + dy).max(HEADER_HEIGHT), snap)
                                                .max(HEADER_HEIGHT);
                                    }
                                }
                            } else {
                                if matches!(mode, HitZone::ResizeCorner | HitZone::ResizeRight) {
                                    g.width = snap_value(
                                        (start_size.0 + dx).max(MIN_EXPANDED_WIDTH),
                                        snap,
                                    )
                                    .max(MIN_EXPANDED_WIDTH);
                                }
                                if matches!(mode, HitZone::ResizeCorner | HitZone::ResizeBottom) {
                                    g.show_all_icons = false;
                                    g.height =
                                        snap_value((start_size.1 + dy).max(MIN_HEIGHT), snap)
                                            .max(MIN_HEIGHT);
                                }
                                let g_clone = g.clone();
                                let style = app.stylesheet.resolve_for_group(&g_clone);
                                let ms = max_scroll(&g_clone, &folder_path, &style, max_h);
                                if let Some(ui) = app.windows.get_mut(&gid) {
                                    ui.scroll_offset = ui.scroll_offset.min(ms);
                                }
                            }
                        });
                        repaint_group(gid);
                        return LRESULT(0);
                    }
                    DragOp::DragEntryPending {
                        group_id: gid,
                        from_path,
                        payload,
                        start_cursor,
                    } => {
                        let dist = (pt.x - start_cursor.0).abs() + (pt.y - start_cursor.1).abs();
                        if dist >= 8 {
                            with_app(|app| {
                                app.drag = Some(DragOp::DragEntryActive {
                                    from_group_id: gid,
                                    from_path,
                                    payload,
                                    target_group_id: Some(gid),
                                    target_kind: None,
                                });
                            });
                            repaint_group(gid);
                        }
                        return LRESULT(0);
                    }
                    DragOp::DragEntryActive {
                        from_group_id,
                        from_path,
                        payload,
                        target_group_id: prev_target,
                        target_kind: prev_kind,
                    } => {
                        let hit = find_group_under_screen_point(pt.x, pt.y);
                        let (new_target, new_kind) = if let Some((tid, rx, ry)) = hit {
                            let kind = with_app(|app| {
                                let g = app.config.get_group(tid)?;
                                let style = app.stylesheet.resolve_for_group(g);
                                let ui = app.windows.get(&tid)?;
                                Some(drop_target_at(
                                    g,
                                    &ui.folder_path,
                                    &style,
                                    max_h,
                                    rx,
                                    ry,
                                    ui.scroll_offset,
                                ))
                            })
                            .flatten();
                            (Some(tid), kind)
                        } else {
                            (None, None)
                        };

                        if new_target != prev_target || new_kind != prev_kind {
                            with_app(|app| {
                                app.drag = Some(DragOp::DragEntryActive {
                                    from_group_id,
                                    from_path,
                                    payload,
                                    target_group_id: new_target,
                                    target_kind: new_kind,
                                });
                            });
                            if let Some(old_id) = prev_target {
                                repaint_group(old_id);
                            }
                            if let Some(new_id) = new_target {
                                repaint_group(new_id);
                            }
                        }
                        return LRESULT(0);
                    }
                }
            }

            let changed = with_app(|app| {
                let locked = app.config.locked;
                let g = app.config.get_group(group_id)?.clone();
                let style = app.stylesheet.resolve_for_group(&g);
                let is_rec = app
                    .recording
                    .as_ref()
                    .map(|r| r.group_id == group_id)
                    .unwrap_or(false);
                let ui = app.windows.get_mut(&group_id)?;
                let zone = hit_test(
                    &g,
                    &ui.folder_path,
                    &style,
                    max_h,
                    lx,
                    ly,
                    ui.scroll_offset,
                    locked,
                    is_rec,
                );
                if ui.hover_zone != zone {
                    ui.hover_zone = zone;
                    return Some(true);
                }
                Some(false)
            })
            .flatten()
            .unwrap_or(false);

            if changed {
                repaint_group(group_id);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let changed = with_app(|app| {
                let ui = app.windows.get_mut(&group_id)?;
                ui.tracking_mouse = false;
                if ui.hover_zone != HitZone::Outside {
                    ui.hover_zone = HitZone::Outside;
                    return Some(true);
                }
                Some(false)
            })
            .flatten()
            .unwrap_or(false);
            if changed {
                repaint_group(group_id);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            finish_editing(true);

            let lx = loword_i32(lparam);
            let ly = hiword_i32(lparam);
            let max_h = work_area_max_h();
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);

            let action = with_app(|app| {
                let locked = app.config.locked;
                let g = app.config.get_group(group_id)?.clone();
                let style = app.stylesheet.resolve_for_group(&g);
                let rec_phase = app
                    .recording
                    .as_ref()
                    .filter(|r| r.group_id == group_id)
                    .map(|r| r.phase);
                let is_rec = rec_phase.is_some();
                let editing_closed = rec_phase == Some(RecordingPhase::ClosedBefore);
                let can_move_resize = is_rec || (!locked && !g.animation_locked);

                let ui = app.windows.get_mut(&group_id)?;
                let folder_path = ui.folder_path.clone();
                let zone = hit_test(
                    &g,
                    &folder_path,
                    &style,
                    max_h,
                    lx,
                    ly,
                    ui.scroll_offset,
                    locked,
                    is_rec,
                );
                ui.hover_zone = zone;

                match zone {
                    HitZone::SaveAnimButton => Some("save_anim"),
                    HitZone::BackButton => {
                        ui.folder_path.pop();
                        ui.scroll_offset = 0;
                        ui.selected_entry = None;
                        Some("repaint")
                    }
                    HitZone::CollapseButton => Some("collapse"),
                    HitZone::MenuButton => Some("menu"),
                    HitZone::Header if can_move_resize => {
                        let start_pos = if editing_closed {
                            let cr = g
                                .closed_rect
                                .unwrap_or_else(|| collapsed_rect(&g, &folder_path, &style, max_h));
                            (cr.0, cr.1)
                        } else {
                            (g.x, g.y)
                        };
                        app.drag = Some(DragOp::MoveGroup {
                            group_id,
                            editing_closed_rect: editing_closed,
                            start_cursor: (pt.x, pt.y),
                            start_pos,
                        });
                        Some("capture")
                    }
                    HitZone::Header if g.animation_locked => {
                        // When animation is locked, a single click on the header smoothly opens/closes!
                        Some("collapse")
                    }
                    HitZone::ResizeCorner | HitZone::ResizeRight | HitZone::ResizeBottom
                        if can_move_resize =>
                    {
                        let cur_r = if editing_closed {
                            g.closed_rect
                                .unwrap_or_else(|| collapsed_rect(&g, &folder_path, &style, max_h))
                        } else {
                            expanded_rect(&g, &folder_path, &style, max_h)
                        };
                        app.drag = Some(DragOp::ResizeGroup {
                            group_id,
                            editing_closed_rect: editing_closed,
                            mode: zone,
                            start_cursor: (pt.x, pt.y),
                            start_size: (cur_r.2, cur_r.3),
                        });
                        Some("capture")
                    }
                    HitZone::Subfolder(sf_idx) => {
                        ui.selected_entry = Some(HitZone::Subfolder(sf_idx));
                        if let Some((sfs, _)) = g.entries_at(&folder_path) {
                            if let Some(sf) = sfs.get(sf_idx) {
                                app.drag = Some(DragOp::DragEntryPending {
                                    group_id,
                                    from_path: folder_path,
                                    payload: DragPayload::Subfolder {
                                        folder_index: sf_idx,
                                        folder_id: sf.id,
                                    },
                                    start_cursor: (pt.x, pt.y),
                                });
                                return Some("capture_repaint");
                            }
                        }
                        Some("repaint")
                    }
                    HitZone::Item(idx) => {
                        ui.selected_entry = Some(HitZone::Item(idx));
                        if let Some((_, items)) = g.entries_at(&folder_path) {
                            if let Some(key) = items.get(idx).cloned() {
                                app.drag = Some(DragOp::DragEntryPending {
                                    group_id,
                                    from_path: folder_path,
                                    payload: DragPayload::Item {
                                        item_index: idx,
                                        item_key: key,
                                    },
                                    start_cursor: (pt.x, pt.y),
                                });
                                return Some("capture_repaint");
                            }
                        }
                        Some("repaint")
                    }
                    _ => {
                        ui.selected_entry = None;
                        Some("repaint")
                    }
                }
            })
            .flatten();

            match action {
                Some("save_anim") => commit_record_animation(group_id),
                Some("collapse") => toggle_collapse(group_id),
                Some("menu") => show_group_context_menu(hwnd, group_id, pt.x, pt.y),
                Some("capture") => {
                    SetCapture(hwnd);
                }
                Some("capture_repaint") => {
                    SetCapture(hwnd);
                    repaint_group(group_id);
                }
                Some("repaint") => repaint_group(group_id),
                _ => {}
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let drag = with_app(|app| app.drag.take()).flatten();
            if let Some(d) = drag {
                let _ = ReleaseCapture();
                match d {
                    DragOp::MoveGroup { .. } | DragOp::ResizeGroup { .. } => {
                        with_app(|app| {
                            let _ = app.config.save();
                        });
                    }
                    DragOp::DragEntryActive {
                        from_group_id,
                        from_path,
                        payload,
                        target_group_id,
                        target_kind,
                    } => {
                        if let Some(tid) = target_group_id {
                            with_app(|app| {
                                let base_dst_path = app
                                    .windows
                                    .get(&tid)
                                    .map(|u| u.folder_path.clone())
                                    .unwrap_or_default();

                                let (dst_path, insert_idx) = match target_kind {
                                    Some(DropTargetKind::IntoSubfolder(sf_idx)) => {
                                        let sf_id = app
                                            .config
                                            .get_group(tid)
                                            .and_then(|g| g.entries_at(&base_dst_path))
                                            .and_then(|(sfs, _)| sfs.get(sf_idx))
                                            .map(|sf| sf.id);
                                        if let Some(id) = sf_id {
                                            let mut p = base_dst_path.clone();
                                            p.push(id);
                                            (p, None)
                                        } else {
                                            (base_dst_path, None)
                                        }
                                    }
                                    Some(DropTargetKind::IntoParent) => {
                                        let mut p = base_dst_path.clone();
                                        p.pop();
                                        (p, None)
                                    }
                                    Some(DropTargetKind::ItemSlot(s)) => (base_dst_path, Some(s)),
                                    None => (base_dst_path, None),
                                };

                                let moved = match payload {
                                    DragPayload::Item { item_key, .. } => {
                                        app.config.move_item_nested(
                                            &item_key,
                                            from_group_id,
                                            &from_path,
                                            tid,
                                            &dst_path,
                                            insert_idx,
                                        )
                                    }
                                    DragPayload::Subfolder { folder_id, .. } => {
                                        app.config.move_subfolder_nested(
                                            folder_id,
                                            from_group_id,
                                            &from_path,
                                            tid,
                                            &dst_path,
                                        )
                                    }
                                };
                                if moved {
                                    let _ = app.config.save();
                                }
                                if let Some(ui) = app.windows.get_mut(&from_group_id) {
                                    ui.selected_entry = None;
                                }
                            });
                            repaint_group(from_group_id);
                            if tid != from_group_id {
                                repaint_group(tid);
                            }
                        } else {
                            repaint_group(from_group_id);
                        }
                    }
                    DragOp::DragEntryPending { .. } => {}
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let lx = loword_i32(lparam);
            let ly = hiword_i32(lparam);
            let max_h = work_area_max_h();
            let hit = with_app(|app| {
                let locked = app.config.locked;
                let g = app.config.get_group(group_id)?.clone();
                let style = app.stylesheet.resolve_for_group(&g);
                let is_rec = app
                    .recording
                    .as_ref()
                    .map(|r| r.group_id == group_id)
                    .unwrap_or(false);
                let ui = app.windows.get_mut(&group_id)?;
                let folder_path = ui.folder_path.clone();
                let zone = hit_test(
                    &g,
                    &folder_path,
                    &style,
                    max_h,
                    lx,
                    ly,
                    ui.scroll_offset,
                    locked,
                    is_rec,
                );
                match zone {
                    HitZone::Header if !is_rec => Some(("collapse", None)),
                    HitZone::Subfolder(sf_idx) => {
                        let (sfs, _) = g.entries_at(&folder_path)?;
                        let sf = sfs.get(sf_idx)?;
                        ui.folder_path.push(sf.id);
                        ui.scroll_offset = 0;
                        ui.selected_entry = None;
                        Some(("repaint", None))
                    }
                    HitZone::Item(idx) => {
                        let (_, items) = g.entries_at(&folder_path)?;
                        let key = items.get(idx)?;
                        let item = app.items.get(key)?;
                        Some(("open", Some(item.path.clone())))
                    }
                    _ => None,
                }
            })
            .flatten();

            match hit {
                Some(("collapse", _)) => toggle_collapse(group_id),
                Some(("repaint", _)) => repaint_group(group_id),
                Some(("open", Some(path))) => open_item(&path),
                _ => {}
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let lx = loword_i32(lparam);
            let ly = hiword_i32(lparam);
            let max_h = work_area_max_h();
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);

            let zone = with_app(|app| {
                let locked = app.config.locked;
                let g = app.config.get_group(group_id)?.clone();
                let style = app.stylesheet.resolve_for_group(&g);
                let is_rec = app
                    .recording
                    .as_ref()
                    .map(|r| r.group_id == group_id)
                    .unwrap_or(false);
                let ui = app.windows.get_mut(&group_id)?;
                let z = hit_test(
                    &g,
                    &ui.folder_path,
                    &style,
                    max_h,
                    lx,
                    ly,
                    ui.scroll_offset,
                    locked,
                    is_rec,
                );
                if matches!(z, HitZone::Item(_) | HitZone::Subfolder(_)) {
                    ui.selected_entry = Some(z);
                }
                Some(z)
            })
            .flatten();

            match zone {
                Some(HitZone::Subfolder(sf_idx)) => {
                    repaint_group(group_id);
                    show_subfolder_context_menu(hwnd, group_id, sf_idx, pt.x, pt.y);
                }
                Some(HitZone::Item(idx)) => {
                    repaint_group(group_id);
                    show_item_context_menu(hwnd, group_id, idx, pt.x, pt.y);
                }
                Some(_) => {
                    show_group_context_menu(hwnd, group_id, pt.x, pt.y);
                }
                None => {}
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let step = -(delta / 120) * 36;
            let max_h = work_area_max_h();
            let changed = with_app(|app| {
                let g = app.config.get_group(group_id)?.clone();
                let style = app.stylesheet.resolve_for_group(&g);
                let ui = app.windows.get_mut(&group_id)?;
                let max_s = max_scroll(&g, &ui.folder_path, &style, max_h);
                let next = (ui.scroll_offset + step).clamp(0, max_s);
                if next != ui.scroll_offset {
                    ui.scroll_offset = next;
                    return Some(true);
                }
                Some(false)
            })
            .flatten()
            .unwrap_or(false);
            if changed {
                repaint_group(group_id);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let is_editing = with_app(|app| {
                app.editing
                    .as_ref()
                    .map(|e| e.group_id == group_id)
                    .unwrap_or(false)
            })
            .unwrap_or(false);

            let is_recording = with_app(|app| {
                app.recording
                    .as_ref()
                    .map(|r| r.group_id == group_id)
                    .unwrap_or(false)
            })
            .unwrap_or(false);

            if is_editing {
                if vk == VK_RETURN.0 {
                    finish_editing(true);
                    return LRESULT(0);
                } else if vk == VK_ESCAPE.0 {
                    finish_editing(false);
                    return LRESULT(0);
                } else if vk == VK_BACK.0 {
                    let updated = with_app(|app| {
                        if let Some(ref mut edit) = app.editing {
                            if edit.group_id == group_id {
                                edit.buffer.pop();
                                return true;
                            }
                        }
                        false
                    })
                    .unwrap_or(false);
                    if updated {
                        repaint_group(group_id);
                    }
                    return LRESULT(0);
                }
            } else if is_recording {
                if vk == VK_RETURN.0 {
                    commit_record_animation(group_id);
                    return LRESULT(0);
                } else if vk == VK_ESCAPE.0 {
                    with_app(|app| {
                        app.recording = None;
                    });
                    repaint_group(group_id);
                    return LRESULT(0);
                }
            } else if vk == VK_BACK.0 {
                // Navigate up one subfolder level with Backspace!
                let popped = with_app(|app| {
                    let ui = app.windows.get_mut(&group_id)?;
                    if ui.folder_path.pop().is_some() {
                        ui.scroll_offset = 0;
                        ui.selected_entry = None;
                        return Some(true);
                    }
                    Some(false)
                })
                .flatten()
                .unwrap_or(false);
                if popped {
                    repaint_group(group_id);
                    return LRESULT(0);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                if !ch.is_control() {
                    let updated = with_app(|app| {
                        if let Some(ref mut edit) = app.editing {
                            if edit.group_id == group_id && edit.buffer.chars().count() < 40 {
                                edit.buffer.push(ch);
                                return true;
                            }
                        }
                        false
                    })
                    .unwrap_or(false);
                    if updated {
                        repaint_group(group_id);
                    }
                }
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            let is_this_editing = with_app(|app| {
                app.editing
                    .as_ref()
                    .map(|e| e.group_id == group_id)
                    .unwrap_or(false)
            })
            .unwrap_or(false);
            if is_this_editing {
                finish_editing(true);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn load_tray_hicon(custom_path: Option<&str>) -> HICON {
    if let Some(p) = custom_path {
        if let Some(img) = load_custom_image(Path::new(p), 64) {
            if let Some(hicon) = icon_image_to_hicon(&img) {
                return hicon;
            }
        }
    }
    unsafe { create_default_tray_icon() }
}

unsafe fn add_tray_icon(hwnd: HWND, icon: HICON) {
    let mut nid = NOTIFYICONDATAW::default();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = icon;

    let tip = "DeskGrid v0.3 — Organizador de Grupos da Área de Trabalho";
    for (i, ch) in tip.encode_utf16().take(nid.szTip.len() - 1).enumerate() {
        nid.szTip[i] = ch;
    }

    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn modify_tray_icon(hwnd: HWND, icon: HICON) {
    let mut nid = NOTIFYICONDATAW::default();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON;
    nid.hIcon = icon;
    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut nid = NOTIFYICONDATAW::default();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn create_default_tray_icon() -> HICON {
    let size = 32u32;
    let mut pixmap = Pixmap::new(size, size).unwrap();

    let tiles = [
        (3.0, 3.0, [66, 165, 245]),
        (17.0, 3.0, [167, 118, 255]),
        (3.0, 17.0, [52, 211, 153]),
        (17.0, 17.0, [251, 191, 36]),
    ];

    for (x, y, rgb) in tiles {
        let mut pb = PathBuilder::new();
        let w = 12.0;
        let h = 12.0;
        let r = 3.0;
        pb.move_to(x + r, y);
        pb.line_to(x + w - r, y);
        pb.quad_to(x + w, y, x + w, y + r);
        pb.line_to(x + w, y + h - r);
        pb.quad_to(x + w, y + h, x + w - r, y + h);
        pb.line_to(x + r, y + h);
        pb.quad_to(x, y + h, x, y + h - r);
        pb.line_to(x, y + r);
        pb.quad_to(x, y, x + r, y);
        pb.close();
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(Color::from_rgba8(rgb[0], rgb[1], rgb[2], 255));
            pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    let mut bgra = pixmap.take();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = size as i32;
    bmi.bmiHeader.biHeight = -(size as i32);
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB.0;

    let mut bits: *mut std::ffi::c_void = null_mut();
    let hdc = CreateCompatibleDC(None);
    let color_bmp: HBITMAP = match CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
        Ok(b) => b,
        Err(_) => {
            let _ = DeleteDC(hdc);
            return HICON(null_mut());
        }
    };
    if !bits.is_null() {
        copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
    }
    let _ = DeleteDC(hdc);

    let mask_bmp = CreateBitmap(size as i32, size as i32, 1, 1, None);
    let icon_info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };

    let hicon = CreateIconIndirect(&icon_info).unwrap_or(HICON(null_mut()));
    let _ = DeleteObject(HGDIOBJ(color_bmp.0));
    let _ = DeleteObject(HGDIOBJ(mask_bmp.0));
    hicon
}
