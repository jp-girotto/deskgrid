use crate::css::ResolvedStyle;
use crate::icons::IconCache;
use crate::model::{
    CollapseDirection, DesktopItem, Group, HeaderLabelMode, HeaderMode, HeaderSide, VirtualFolder,
};
use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::fs;
use tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, Paint, Path, PathBuilder, Pixmap, PixmapPaint,
    PixmapRef, Rect, Stroke, Transform,
};

pub const HEADER_HEIGHT: i32 = 38;
pub const SIDE_HEADER_ICON_ONLY_W: i32 = 48;
pub const SIDE_HEADER_WITH_NAME_W: i32 = 114;
pub const PADDING_Y: i32 = 10;
pub const MIN_WIDTH: i32 = 48;
pub const MIN_EXPANDED_WIDTH: i32 = 164;
pub const MIN_HEIGHT: i32 = 96;
pub const RESIZE_GRIP: i32 = 16;
pub const COLLAPSED_SIDE_W: i32 = 172;
pub const COLLAPSED_CENTER_W: i32 = 196;

pub const SUBFOLDER_HEADER_H: i32 = 34;
pub const SUBFOLDER_GAP: i32 = 6;
pub const SUBFOLDER_PAD: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingPhase {
    ClosedBefore,
    OpenAfter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitZone {
    Header,
    CollapseButton,
    MenuButton,
    SaveAnimButton,
    ResizeCorner,
    ResizeRight,
    ResizeBottom,
    SubfolderHeader(u64),
    Item(String),
    Body,
    Outside,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropTarget {
    pub folder_path: Vec<u64>,
    pub insert_index: Option<usize>,
    pub highlight_folder_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct FolderBox {
    pub folder_id: u64,
    pub full_path: Vec<u64>,
    pub name: String,
    pub custom_icon: Option<String>,
    pub expanded: bool,
    pub total_entries: usize,
    pub is_empty: bool,
    pub outer_rect: (i32, i32, i32, i32),
    pub header_rect: (i32, i32, i32, i32),
}

#[derive(Debug, Clone)]
pub struct ItemSlot {
    pub folder_path: Vec<u64>,
    pub item_index: usize,
    pub item_key: String,
    pub rect: (i32, i32, i32, i32),
}

#[derive(Debug, Clone, Default)]
pub struct BodyLayout {
    pub total_content_h: i32,
    pub folders: Vec<FolderBox>,
    pub items: Vec<ItemSlot>,
}

pub struct RenderState<'a> {
    pub hover_zone: &'a HitZone,
    pub is_hovered_any: bool,
    pub selected_entry: Option<&'a HitZone>,
    pub dragging_entry: Option<&'a HitZone>,
    pub is_drag_target: bool,
    pub drop_target: Option<&'a DropTarget>,
    pub scroll_offset: i32,
    pub locked: bool,
    pub editing_text: Option<&'a str>,
    pub editing_subfolder_id: Option<u64>,
    pub override_size: Option<(i32, i32)>,
    pub content_alpha: f32,
    pub recording: Option<RecordingPhase>,
}

pub struct FontPack {
    pub regular: Font,
    pub bold: Font,
}

impl FontPack {
    pub fn load_system_fonts() -> Self {
        let regular_candidates = [
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            r"C:\Windows\Fonts\tahoma.ttf",
        ];
        let bold_candidates = [
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\seguisb.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
        ];

        let regular_bytes = regular_candidates
            .iter()
            .find_map(|p| fs::read(p).ok())
            .expect("Não foi possível carregar fonte do sistema Windows (segoeui.ttf)");
        let bold_bytes = bold_candidates
            .iter()
            .find_map(|p| fs::read(p).ok())
            .unwrap_or_else(|| regular_bytes.clone());

        let regular = Font::from_bytes(regular_bytes, FontSettings::default())
            .expect("Falha ao inicializar fonte regular");
        let bold = Font::from_bytes(bold_bytes, FontSettings::default())
            .expect("Falha ao inicializar fonte negrito");

        Self { regular, bold }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PanelLayout {
    pub header: (i32, i32, i32, i32),
    pub body: (i32, i32, i32, i32),
    pub collapse_btn: (i32, i32, i32, i32),
    pub menu_btn: (i32, i32, i32, i32),
    pub save_btn: Option<(i32, i32, i32, i32)>,
    pub has_body: bool,
}

pub fn side_header_width(label_mode: HeaderLabelMode) -> i32 {
    match label_mode {
        HeaderLabelMode::IconOnly => SIDE_HEADER_ICON_ONLY_W,
        HeaderLabelMode::IconAndName | HeaderLabelMode::NameOnly => SIDE_HEADER_WITH_NAME_W,
    }
}

pub fn compute_layout(group: &Group, w: i32, h: i32, is_recording: bool) -> PanelLayout {
    let btn = 24;
    match group.header_side {
        HeaderSide::Top | HeaderSide::Bottom => {
            let hh = HEADER_HEIGHT.min(h);
            let has_body = h > HEADER_HEIGHT + 8;
            let hy = if group.header_side == HeaderSide::Bottom && has_body {
                h - hh
            } else {
                0
            };
            let by = if group.header_side == HeaderSide::Bottom {
                0
            } else {
                hh
            };
            let bh = if has_body { (h - hh).max(0) } else { 0 };
            let btn_y = hy + (hh - btn) / 2;

            let collapse_btn = ((w - 8 - btn).max(4), btn_y, btn, btn);
            let menu_btn = ((collapse_btn.0 - btn - 4).max(4), btn_y, btn, btn);
            let save_btn = if is_recording && w >= 120 {
                Some(((menu_btn.0 - 54).max(4), hy + (hh - 22) / 2, 50, 22))
            } else {
                None
            };

            PanelLayout {
                header: (0, hy, w, hh),
                body: (0, by, w, bh),
                collapse_btn,
                menu_btn,
                save_btn,
                has_body,
            }
        }
        HeaderSide::Left | HeaderSide::Right => {
            let desired_sw = side_header_width(group.header_label_mode);
            let hw = desired_sw.min(w);
            let has_body = w > hw + 12;
            let hx = if group.header_side == HeaderSide::Right && has_body {
                w - hw
            } else {
                0
            };
            let bx = if group.header_side == HeaderSide::Right {
                0
            } else {
                hw
            };
            let bw = if has_body { (w - hw).max(0) } else { 0 };

            let (menu_btn, collapse_btn, save_btn) = if hw >= 80 {
                let by = (h - btn - 8).max(4);
                let cx = hx + hw / 2;
                let mb = (cx - btn - 3, by, btn, btn);
                let cb = (cx + 3, by, btn, btn);
                let sb = if is_recording {
                    Some((hx + (hw - 60) / 2, (by - 28).max(4), 60, 22))
                } else {
                    None
                };
                (mb, cb, sb)
            } else {
                let cx = hx + (hw - btn) / 2;
                let cb_y = (h - btn - 6).max(4);
                let mb_y = (cb_y - btn - 4).max(4);
                let sb = if is_recording {
                    Some((hx + 4, (mb_y - 26).max(4), (hw - 8).max(32), 22))
                } else {
                    None
                };
                ((cx, mb_y, btn, btn), (cx, cb_y, btn, btn), sb)
            };

            PanelLayout {
                header: (hx, 0, hw, h),
                body: (bx, 0, bw, h),
                collapse_btn,
                menu_btn,
                save_btn,
                has_body,
            }
        }
    }
}

pub fn cell_metrics(style: &ResolvedStyle) -> (i32, i32) {
    let icon_sz = style.icon_size.clamp(24, 64);
    let cell_w = (icon_sz + 46).max(76);
    let cell_h = (icon_sz + 44).max(76);
    (cell_w, cell_h)
}

/// Computes the exact recursive in-place layout of all subfolders and items inside `body`.
pub fn compute_body_layout(
    group: &Group,
    style: &ResolvedStyle,
    body: (i32, i32, i32, i32),
    scroll_offset: i32,
) -> BodyLayout {
    let mut out = BodyLayout::default();
    let pad_x = style.padding.clamp(4, 28);
    let x = body.0 + pad_x;
    let avail_w = (body.2 - pad_x * 2).max(80);
    let start_y = body.1 + PADDING_Y - scroll_offset;

    let end_y = layout_level(
        &group.subfolders,
        &group.items,
        &[],
        x,
        start_y,
        avail_w,
        style,
        &mut out,
    );

    out.total_content_h = (end_y - start_y) + PADDING_Y * 2;
    out
}

#[allow(clippy::too_many_arguments)]
fn layout_level(
    subfolders: &[VirtualFolder],
    items: &[String],
    parent_path: &[u64],
    x: i32,
    mut cur_y: i32,
    avail_w: i32,
    style: &ResolvedStyle,
    out: &mut BodyLayout,
) -> i32 {
    // 1. Lay out inline expandable subfolders first
    for sf in subfolders {
        let mut full_path = parent_path.to_vec();
        full_path.push(sf.id);

        let header_rect = (x, cur_y, avail_w, SUBFOLDER_HEADER_H);
        let box_idx = out.folders.len();
        out.folders.push(FolderBox {
            folder_id: sf.id,
            full_path: full_path.clone(),
            name: sf.name.clone(),
            custom_icon: sf.custom_icon.clone(),
            expanded: sf.expanded,
            total_entries: sf.total_entries(),
            is_empty: sf.items.is_empty() && sf.subfolders.is_empty(),
            outer_rect: header_rect,
            header_rect,
        });

        if sf.expanded {
            let inner_x = x + SUBFOLDER_PAD;
            let inner_w = (avail_w - SUBFOLDER_PAD * 2).max(76);
            let inner_start_y = cur_y + SUBFOLDER_HEADER_H + 6;
            let inner_end_y = if sf.subfolders.is_empty() && sf.items.is_empty() {
                inner_start_y + 34
            } else {
                layout_level(
                    &sf.subfolders,
                    &sf.items,
                    &full_path,
                    inner_x,
                    inner_start_y,
                    inner_w,
                    style,
                    out,
                )
            };
            let outer_h = (inner_end_y - cur_y) + 8;
            out.folders[box_idx].outer_rect = (x, cur_y, avail_w, outer_h);
            cur_y += outer_h + SUBFOLDER_GAP;
        } else {
            cur_y += SUBFOLDER_HEADER_H + SUBFOLDER_GAP;
        }
    }

    // 2. Lay out desktop items at this folder level in a balanced grid
    if !items.is_empty() {
        if !subfolders.is_empty() {
            cur_y += 2;
        }
        let (base_w, cell_h) = cell_metrics(style);
        let cols = (avail_w / base_w).max(1);
        let cell_w = avail_w / cols;
        let start_x = x + (avail_w - cell_w * cols) / 2;

        for (idx, key) in items.iter().enumerate() {
            let col = (idx as i32) % cols;
            let row = (idx as i32) / cols;
            let ix = start_x + col * cell_w;
            let iy = cur_y + row * cell_h;
            out.items.push(ItemSlot {
                folder_path: parent_path.to_vec(),
                item_index: idx,
                item_key: key.clone(),
                rect: (ix, iy, cell_w, cell_h),
            });
        }

        let rows = ((items.len() as i32) + cols - 1) / cols;
        cur_y += rows * cell_h;
    }

    cur_y
}

/// Height needed to show every expanded subfolder and icon with zero scrollbars.
pub fn required_height_for_all(group: &Group, style: &ResolvedStyle, max_h: i32) -> i32 {
    let w = group.width.max(MIN_EXPANDED_WIDTH);
    let body_w = if group.header_side.is_vertical() {
        (w - side_header_width(group.header_label_mode)).max(80)
    } else {
        w
    };
    let layout = compute_body_layout(group, style, (0, 0, body_w, 0), 0);
    let extra_h = if group.header_side.is_vertical() {
        8
    } else {
        HEADER_HEIGHT + 8
    };
    let needed = extra_h + layout.total_content_h.max(60);
    needed.clamp(MIN_HEIGHT, max_h.max(MIN_HEIGHT))
}

pub fn expanded_rect(group: &Group, style: &ResolvedStyle, max_work_h: i32) -> (i32, i32, i32, i32) {
    let min_w = if group.header_side.is_vertical() {
        side_header_width(group.header_label_mode) + 96
    } else {
        MIN_EXPANDED_WIDTH
    };
    let w = group.width.max(min_w);
    let h = if group.show_all_icons {
        required_height_for_all(group, style, max_work_h)
    } else {
        group.height.max(MIN_HEIGHT)
    };
    (group.x, group.y, w, h)
}

pub fn collapsed_rect(group: &Group, style: &ResolvedStyle, max_work_h: i32) -> (i32, i32, i32, i32) {
    if let Some(custom) = group.closed_rect {
        return (
            custom.0,
            custom.1,
            custom.2.max(MIN_WIDTH),
            custom.3.max(HEADER_HEIGHT),
        );
    }

    let (ex, ey, ew, eh) = expanded_rect(group, style, max_work_h);

    if group.header_side.is_vertical() {
        let tab_w = side_header_width(group.header_label_mode).min(ew);
        let tab_h = if group.header_label_mode == HeaderLabelMode::IconOnly {
            eh.min(118).max(96)
        } else {
            eh.min(148).max(112)
        };
        return match group.collapse_direction {
            CollapseDirection::Left => (ex, ey, tab_w, tab_h),
            CollapseDirection::Right => (ex + ew - tab_w, ey, tab_w, tab_h),
            CollapseDirection::Down => (ex, ey + eh - tab_h, tab_w, tab_h),
            CollapseDirection::Up => (ex, ey, tab_w, tab_h),
            CollapseDirection::Center => (
                ex + (ew - tab_w) / 2,
                ey + (eh - tab_h) / 2,
                tab_w,
                tab_h,
            ),
        };
    }

    let side_w = COLLAPSED_SIDE_W.min(ew);
    let center_w = COLLAPSED_CENTER_W.min(ew);
    match group.collapse_direction {
        CollapseDirection::Up => (ex, ey, ew, HEADER_HEIGHT),
        CollapseDirection::Down => (ex, ey + eh - HEADER_HEIGHT, ew, HEADER_HEIGHT),
        CollapseDirection::Left => (ex, ey, side_w, HEADER_HEIGHT),
        CollapseDirection::Right => (ex + ew - side_w, ey, side_w, HEADER_HEIGHT),
        CollapseDirection::Center => (
            ex + (ew - center_w) / 2,
            ey + (eh - HEADER_HEIGHT) / 2,
            center_w,
            HEADER_HEIGHT,
        ),
    }
}

pub fn target_rect(group: &Group, style: &ResolvedStyle, max_work_h: i32) -> (i32, i32, i32, i32) {
    if group.collapsed {
        collapsed_rect(group, style, max_work_h)
    } else {
        expanded_rect(group, style, max_work_h)
    }
}

pub fn max_scroll(group: &Group, style: &ResolvedStyle, max_work_h: i32) -> i32 {
    if group.collapsed || group.show_all_icons {
        return 0;
    }
    let (_, _, w, h) = expanded_rect(group, style, max_work_h);
    let layout = compute_layout(group, w, h, false);
    if !layout.has_body {
        return 0;
    }
    let body = compute_body_layout(group, style, layout.body, 0);
    (body.total_content_h - layout.body.3).max(0)
}

#[allow(clippy::too_many_arguments)]
pub fn hit_test(
    group: &Group,
    style: &ResolvedStyle,
    max_work_h: i32,
    x: i32,
    y: i32,
    scroll_offset: i32,
    locked: bool,
    is_recording: bool,
) -> HitZone {
    let (_, _, w, h) = target_rect(group, style, max_work_h);
    if x < 0 || y < 0 || x >= w || y >= h {
        return HitZone::Outside;
    }

    let layout = compute_layout(group, w, h, is_recording);

    if let Some(sb) = layout.save_btn {
        if point_in_rect(x, y, sb) {
            return HitZone::SaveAnimButton;
        }
    }
    if point_in_rect(x, y, layout.collapse_btn) {
        return HitZone::CollapseButton;
    }
    if point_in_rect(x, y, layout.menu_btn) {
        return HitZone::MenuButton;
    }

    let can_resize = (!locked && !group.animation_locked && layout.has_body) || is_recording;
    if can_resize {
        if x >= w - RESIZE_GRIP && y >= h - RESIZE_GRIP {
            return HitZone::ResizeCorner;
        }
        if x >= w - 6 {
            return HitZone::ResizeRight;
        }
        if y >= h - 6 {
            return HitZone::ResizeBottom;
        }
    }

    if point_in_rect(x, y, layout.header) || !layout.has_body {
        return HitZone::Header;
    }

    let body_layout = compute_body_layout(group, style, layout.body, scroll_offset);

    // Check items first (deepest interactive elements)
    for slot in body_layout.items.iter().rev() {
        if point_in_rect(x, y, slot.rect) {
            return HitZone::Item(slot.item_key.clone());
        }
    }

    // Check subfolder headers (deepest nested first)
    for fb in body_layout.folders.iter().rev() {
        if point_in_rect(x, y, fb.header_rect) {
            return HitZone::SubfolderHeader(fb.folder_id);
        }
    }

    HitZone::Body
}

pub fn drop_target_at(
    group: &Group,
    style: &ResolvedStyle,
    max_work_h: i32,
    x: i32,
    y: i32,
    scroll_offset: i32,
) -> DropTarget {
    let (_, _, w, h) = target_rect(group, style, max_work_h);
    let layout = compute_layout(group, w, h, false);
    if !layout.has_body {
        return DropTarget {
            folder_path: Vec::new(),
            insert_index: None,
            highlight_folder_id: None,
        };
    }

    let body_layout = compute_body_layout(group, style, layout.body, scroll_offset);

    // 1. Dropped on an existing item -> insert at that item's folder & slot
    for slot in body_layout.items.iter().rev() {
        if point_in_rect(x, y, slot.rect) {
            return DropTarget {
                folder_path: slot.folder_path.clone(),
                insert_index: Some(slot.item_index),
                highlight_folder_id: slot.folder_path.last().copied(),
            };
        }
    }

    // 2. Dropped anywhere on a subfolder box (closed header OR expanded interior!)
    for fb in body_layout.folders.iter().rev() {
        if point_in_rect(x, y, fb.outer_rect) {
            return DropTarget {
                folder_path: fb.full_path.clone(),
                insert_index: None,
                highlight_folder_id: Some(fb.folder_id),
            };
        }
    }

    // 3. Dropped on group root body
    DropTarget {
        folder_path: Vec::new(),
        insert_index: None,
        highlight_folder_id: None,
    }
}

fn point_in_rect(x: i32, y: i32, r: (i32, i32, i32, i32)) -> bool {
    x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3
}

/// Renders a group into a premultiplied BGRA8 buffer ready for `UpdateLayeredWindow`.
#[allow(clippy::too_many_arguments)]
pub fn render_group(
    group: &Group,
    style: &ResolvedStyle,
    max_work_h: i32,
    items: &HashMap<String, DesktopItem>,
    custom_icons: &HashMap<String, String>,
    icons: &mut IconCache,
    fonts: &FontPack,
    state: &RenderState<'_>,
) -> (i32, i32, Vec<u8>) {
    let (_, _, def_w, def_h) = target_rect(group, style, max_work_h);
    let (w, h) = state.override_size.unwrap_or((def_w, def_h));
    let w = w.max(MIN_WIDTH);
    let h = h.max(HEADER_HEIGHT);
    let mut pixmap = Pixmap::new(w as u32, h as u32).unwrap();

    let is_recording = state.recording.is_some();
    let layout = compute_layout(group, w, h, is_recording);
    let show_body = layout.has_body && state.content_alpha > 0.02;

    let radius = style.border_radius;
    let bg = style.background;
    let hbg = style.header_background;
    let accent = style.accent_color;
    let text_c = style.text_color;
    let subtext_c = style.subtext_color;
    let is_light = style.is_light;

    let show_header_chrome = match style.header_mode {
        HeaderMode::Always | HeaderMode::Transparent => true,
        HeaderMode::Hover => {
            state.is_hovered_any
                || !show_body
                || state.editing_text.is_some()
                || state.is_drag_target
                || is_recording
        }
    };

    // 1. Panel background
    if let Some(panel_path) =
        rounded_rect_path(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, radius)
    {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        let effective_bg_alpha = if bg[3] == 0 {
            if state.is_hovered_any && style.header_mode == HeaderMode::Hover {
                18
            } else {
                1
            }
        } else {
            bg[3]
        };
        paint.set_color(Color::from_rgba8(bg[0], bg[1], bg[2], effective_bg_alpha));
        pixmap.fill_path(&panel_path, &paint, FillRule::Winding, Transform::identity(), None);
    }

    // 2. Header background
    let hr = layout.header;
    let effective_header_alpha = if !show_header_chrome {
        0
    } else if hbg[3] == 0
        && (!show_body
            || is_recording
            || (state.is_hovered_any && style.header_mode == HeaderMode::Hover))
    {
        if !show_body || is_recording {
            165
        } else {
            115
        }
    } else {
        hbg[3]
    };

    if effective_header_alpha > 0 {
        let header_path = if !show_body {
            rounded_rect_path(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, radius)
        } else {
            match group.header_side {
                HeaderSide::Top => {
                    top_rounded_rect_path(0.5, 0.5, hr.2 as f32 - 1.0, hr.3 as f32, radius)
                }
                HeaderSide::Bottom => bottom_rounded_rect_path(
                    0.5,
                    hr.1 as f32,
                    hr.2 as f32 - 1.0,
                    hr.3 as f32 - 0.5,
                    radius,
                ),
                HeaderSide::Left => {
                    left_rounded_rect_path(0.5, 0.5, hr.2 as f32, hr.3 as f32 - 1.0, radius)
                }
                HeaderSide::Right => right_rounded_rect_path(
                    hr.0 as f32,
                    0.5,
                    hr.2 as f32 - 0.5,
                    hr.3 as f32 - 1.0,
                    radius,
                ),
            }
        };
        if let Some(hp) = header_path {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(Color::from_rgba8(
                hbg[0],
                hbg[1],
                hbg[2],
                effective_header_alpha,
            ));
            pixmap.fill_path(&hp, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    // 3. Header separator line
    if show_body && show_header_chrome && effective_header_alpha > 20 {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(
            accent[0],
            accent[1],
            accent[2],
            if is_light { 70 } else { 52 },
        ));
        let sep = match group.header_side {
            HeaderSide::Top => Rect::from_xywh(1.0, hr.3 as f32 - 1.0, w as f32 - 2.0, 1.0),
            HeaderSide::Bottom => Rect::from_xywh(1.0, hr.1 as f32, w as f32 - 2.0, 1.0),
            HeaderSide::Left => Rect::from_xywh(hr.2 as f32 - 1.0, 1.0, 1.0, h as f32 - 2.0),
            HeaderSide::Right => Rect::from_xywh(hr.0 as f32, 1.0, 1.0, h as f32 - 2.0),
        };
        if let Some(r) = sep {
            pixmap.fill_rect(r, &paint, Transform::identity(), None);
        }
    }

    // 4. Header content
    if show_header_chrome {
        draw_header_button(
            &mut pixmap,
            layout.menu_btn,
            *state.hover_zone == HitZone::MenuButton,
            is_light,
        );
        draw_dots_icon(&mut pixmap, layout.menu_btn, [text_c[0], text_c[1], text_c[2]]);

        draw_header_button(
            &mut pixmap,
            layout.collapse_btn,
            *state.hover_zone == HitZone::CollapseButton,
            is_light,
        );
        draw_chevron_icon(
            &mut pixmap,
            layout.collapse_btn,
            group.collapsed,
            group.collapse_direction,
            [text_c[0], text_c[1], text_c[2]],
        );

        if let Some(sb) = layout.save_btn {
            let hovered = *state.hover_zone == HitZone::SaveAnimButton;
            if let Some(p) =
                rounded_rect_path(sb.0 as f32, sb.1 as f32, sb.2 as f32, sb.3 as f32, 6.0)
            {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(Color::from_rgba8(
                    if hovered { 34 } else { 22 },
                    if hovered { 197 } else { 163 },
                    if hovered { 94 } else { 74 },
                    235,
                ));
                pixmap.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
            }
            let lbl = "✓ OK";
            let lw = measure_text(&fonts.bold, lbl, 11.5);
            draw_text(
                &mut pixmap,
                &fonts.bold,
                lbl,
                11.5,
                sb.0 as f32 + (sb.2 as f32 - lw) / 2.0,
                sb.1 as f32 + 15.0,
                [255, 255, 255, 255],
                None,
            );
        }

        let display_title = match state.recording {
            Some(RecordingPhase::ClosedBefore) => "ANTES (Fechado)".to_string(),
            Some(RecordingPhase::OpenAfter) => "DEPOIS (Aberto)".to_string(),
            None => group.title.clone(),
        };
        let total_here = group.items.len() + group.subfolders.len();

        if group.header_side.is_vertical() {
            render_vertical_header_content(
                &mut pixmap,
                group,
                style,
                &layout,
                &display_title,
                total_here,
                icons,
                fonts,
                state,
            );
        } else {
            render_horizontal_header_content(
                &mut pixmap,
                group,
                style,
                &layout,
                &display_title,
                total_here,
                icons,
                fonts,
                state,
            );
        }
    }

    // 5. Body content (inline expandable subfolders + items!)
    if show_body {
        let br = layout.body;
        let clip_top = br.1;
        let clip_bottom = (br.1 + br.3 - 4).max(clip_top);
        let alpha_mul = state.content_alpha.clamp(0.0, 1.0);

        if group.subfolders.is_empty() && group.items.is_empty() {
            let hint = "Arraste ícones para cá";
            let hw = measure_text(&fonts.regular, hint, 12.5);
            let hx = (br.0 as f32 + (br.2 as f32 - hw) / 2.0).max(br.0 as f32 + 8.0);
            let hy = br.1 as f32 + br.3 as f32 / 2.0 + 4.0;
            draw_text(
                &mut pixmap,
                &fonts.regular,
                hint,
                12.5,
                hx,
                hy,
                [
                    subtext_c[0],
                    subtext_c[1],
                    subtext_c[2],
                    (180.0 * alpha_mul) as u8,
                ],
                Some((clip_top, clip_bottom)),
            );
        } else {
            let body_layout = compute_body_layout(group, style, br, state.scroll_offset);
            let icon_sz = style.icon_size.clamp(24, 64);
            let font_sz = style.font_size;

            // 5a. Draw subfolder containers & headers (parent before child so nesting layers cleanly!)
            for fb in &body_layout.folders {
                let (ox, oy, ow, oh) = fb.outer_rect;
                if oy + oh < clip_top || oy > clip_bottom {
                    continue;
                }

                let zone = HitZone::SubfolderHeader(fb.folder_id);
                let is_hovered = *state.hover_zone == zone;
                let is_selected = state.selected_entry == Some(&zone);
                let is_dragging = state.dragging_entry == Some(&zone);
                let is_drop_here = state
                    .drop_target
                    .and_then(|d| d.highlight_folder_id)
                    == Some(fb.folder_id);

                // Clip card rect vertically to body bounds
                let vis_top = oy.max(clip_top);
                let vis_bot = (oy + oh).min(clip_bottom);
                if vis_bot > vis_top {
                    let card_h = (vis_bot - vis_top) as f32;
                    if let Some(card_path) =
                        rounded_rect_path(ox as f32, vis_top as f32, ow as f32, card_h, 9.0)
                    {
                        let mut fill = Paint::default();
                        fill.anti_alias = true;
                        let card_alpha = if is_drop_here {
                            75.0
                        } else if fb.expanded {
                            if is_light { 22.0 } else { 28.0 }
                        } else if is_hovered || is_selected {
                            if is_light { 34.0 } else { 42.0 }
                        } else {
                            if is_light { 16.0 } else { 22.0 }
                        };
                        let (cr, cg, cb) = if is_drop_here {
                            (accent[0], accent[1], accent[2])
                        } else if is_light {
                            (0, 0, 0)
                        } else {
                            (255, 255, 255)
                        };
                        fill.set_color(Color::from_rgba8(
                            cr,
                            cg,
                            cb,
                            (card_alpha * alpha_mul) as u8,
                        ));
                        pixmap.fill_path(
                            &card_path,
                            &fill,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );

                        // Subtle border around subfolder card (brighter if expanded or drop target!)
                        let mut stroke_p = Paint::default();
                        stroke_p.anti_alias = true;
                        if is_drop_here {
                            stroke_p.set_color(Color::from_rgba8(
                                accent[0],
                                accent[1],
                                accent[2],
                                (235.0 * alpha_mul) as u8,
                            ));
                        } else if fb.expanded {
                            stroke_p.set_color(Color::from_rgba8(
                                accent[0],
                                accent[1],
                                accent[2],
                                (95.0 * alpha_mul) as u8,
                            ));
                        } else {
                            stroke_p.set_color(Color::from_rgba8(
                                if is_light { 0 } else { 255 },
                                if is_light { 0 } else { 255 },
                                if is_light { 0 } else { 255 },
                                (34.0 * alpha_mul) as u8,
                            ));
                        }
                        let mut stroke = Stroke::default();
                        stroke.width = if is_drop_here { 1.8 } else { 1.0 };
                        pixmap.stroke_path(
                            &card_path,
                            &stroke_p,
                            &stroke,
                            Transform::identity(),
                            None,
                        );
                    }
                }

                // Draw subfolder header bar content if visible
                let (hx, hy, hw, hh) = fb.header_rect;
                if hy + hh > clip_top && hy < clip_bottom {
                    // Header hover highlight when expanded
                    if fb.expanded && (is_hovered || is_selected) && hy >= clip_top && hy + hh <= clip_bottom
                    {
                        if let Some(hp) =
                            top_rounded_rect_path(hx as f32, hy as f32, hw as f32, hh as f32, 9.0)
                        {
                            let mut p = Paint::default();
                            p.anti_alias = true;
                            p.set_color(Color::from_rgba8(
                                if is_light { 0 } else { 255 },
                                if is_light { 0 } else { 255 },
                                if is_light { 0 } else { 255 },
                                (24.0 * alpha_mul) as u8,
                            ));
                            pixmap.fill_path(&hp, &p, FillRule::Winding, Transform::identity(), None);
                        }
                    }

                    // Expand/collapse chevron on the left of the subfolder bar
                    let chev_r = (hx + 6, hy + (hh - 18) / 2, 18, 18);
                    if chev_r.1 >= clip_top && chev_r.1 + chev_r.3 <= clip_bottom {
                        draw_folder_chevron(
                            &mut pixmap,
                            chev_r,
                            fb.expanded,
                            [text_c[0], text_c[1], text_c[2]],
                            alpha_mul,
                        );
                    }

                    // Folder icon (custom or accent vector folder)
                    let ficon_x = hx + 26;
                    let ficon_y = hy + (hh - 20) / 2;
                    let fop = if is_dragging {
                        0.45 * alpha_mul
                    } else {
                        alpha_mul
                    };
                    if let Some(ref cpath) = fb.custom_icon {
                        if let Some(img) = icons.get_custom_only(cpath) {
                            draw_scaled_icon(
                                &mut pixmap,
                                img,
                                ficon_x,
                                ficon_y,
                                20,
                                fop,
                                Some((clip_top, clip_bottom)),
                            );
                        } else {
                            draw_vector_folder(
                                &mut pixmap,
                                ficon_x,
                                ficon_y,
                                20,
                                accent,
                                fop,
                                clip_top,
                                clip_bottom,
                            );
                        }
                    } else {
                        draw_vector_folder(
                            &mut pixmap,
                            ficon_x,
                            ficon_y,
                            20,
                            accent,
                            fop,
                            clip_top,
                            clip_bottom,
                        );
                    }

                    // Count badge on the right of subfolder header
                    let cnt_str = fb.total_entries.to_string();
                    let cnt_w = measure_text(&fonts.regular, &cnt_str, 11.0);
                    let badge_w = (cnt_w + 12.0).max(20.0);
                    let badge_x = (hx + hw) as f32 - badge_w - 8.0;
                    let badge_y = hy as f32 + (hh as f32 - 17.0) / 2.0;

                    if badge_y >= clip_top as f32 && badge_y + 17.0 <= clip_bottom as f32 {
                        if let Some(bp) = rounded_rect_path(badge_x, badge_y, badge_w, 17.0, 8.5) {
                            let mut paint = Paint::default();
                            paint.anti_alias = true;
                            paint.set_color(Color::from_rgba8(
                                accent[0],
                                accent[1],
                                accent[2],
                                ((if is_light { 42.0 } else { 54.0 }) * alpha_mul) as u8,
                            ));
                            pixmap.fill_path(&bp, &paint, FillRule::Winding, Transform::identity(), None);
                        }
                        draw_text(
                            &mut pixmap,
                            &fonts.regular,
                            &cnt_str,
                            11.0,
                            badge_x + (badge_w - cnt_w) / 2.0,
                            badge_y + 12.3,
                            [
                                subtext_c[0],
                                subtext_c[1],
                                subtext_c[2],
                                (235.0 * alpha_mul) as u8,
                            ],
                            Some((clip_top, clip_bottom)),
                        );
                    }

                    // Subfolder name (or inline rename input)
                    let name_x = (hx + 52) as f32;
                    let max_name_w = (badge_x - name_x - 8.0).max(32.0);
                    let is_renaming = state.editing_subfolder_id == Some(fb.folder_id);
                    let label = if is_renaming {
                        format!("{}|", state.editing_text.unwrap_or(&fb.name))
                    } else {
                        fb.name.clone()
                    };

                    if is_renaming && hy + 4 >= clip_top && hy + hh - 4 <= clip_bottom {
                        if let Some(bp) = rounded_rect_path(
                            name_x - 4.0,
                            hy as f32 + 5.0,
                            max_name_w + 6.0,
                            (hh - 10) as f32,
                            5.0,
                        ) {
                            let mut fill = Paint::default();
                            fill.anti_alias = true;
                            fill.set_color(Color::from_rgba8(12, 16, 24, 210));
                            pixmap.fill_path(&bp, &fill, FillRule::Winding, Transform::identity(), None);
                            let mut sp = Paint::default();
                            sp.anti_alias = true;
                            sp.set_color(Color::from_rgba8(accent[0], accent[1], accent[2], 230));
                            let mut st = Stroke::default();
                            st.width = 1.4;
                            pixmap.stroke_path(&bp, &sp, &st, Transform::identity(), None);
                        }
                    }

                    let clipped_name = truncate_text(&fonts.bold, &label, 12.5, max_name_w);
                    let text_y = hy as f32 + hh as f32 / 2.0 + 4.5;
                    if style.text_shadow {
                        draw_text(
                            &mut pixmap,
                            &fonts.bold,
                            &clipped_name,
                            12.5,
                            name_x,
                            text_y + 1.0,
                            [0, 0, 0, (145.0 * alpha_mul) as u8],
                            Some((clip_top, clip_bottom)),
                        );
                    }
                    draw_text(
                        &mut pixmap,
                        &fonts.bold,
                        &clipped_name,
                        12.5,
                        name_x,
                        text_y,
                        [
                            text_c[0],
                            text_c[1],
                            text_c[2],
                            ((if is_dragging { 120.0 } else { text_c[3] as f32 }) * alpha_mul)
                                as u8,
                        ],
                        Some((clip_top, clip_bottom)),
                    );

                    // Separator line between subfolder header and expanded interior
                    if fb.expanded && hy + hh >= clip_top && hy + hh < clip_bottom {
                        if let Some(sep) =
                            Rect::from_xywh((hx + 8) as f32, (hy + hh) as f32, (hw - 16) as f32, 1.0)
                        {
                            let mut sp = Paint::default();
                            sp.set_color(Color::from_rgba8(
                                accent[0],
                                accent[1],
                                accent[2],
                                (48.0 * alpha_mul) as u8,
                            ));
                            pixmap.fill_rect(sep, &sp, Transform::identity(), None);
                        }
                    }
                }

                // Empty hint inside expanded subfolder
                if fb.expanded && fb.is_empty {
                    let hint = "Arraste ícones para dentro";
                    let hw_t = measure_text(&fonts.regular, hint, 11.5);
                    let tx = ox as f32 + ((ow as f32 - hw_t) / 2.0).max(8.0);
                    let ty = (oy + SUBFOLDER_HEADER_H + 22) as f32;
                    draw_text(
                        &mut pixmap,
                        &fonts.regular,
                        hint,
                        11.5,
                        tx,
                        ty,
                        [
                            subtext_c[0],
                            subtext_c[1],
                            subtext_c[2],
                            (165.0 * alpha_mul) as u8,
                        ],
                        Some((clip_top, clip_bottom)),
                    );
                }
            }

            // 5b. Draw all visible desktop items (both root items and items inside expanded subfolders!)
            for slot in &body_layout.items {
                let (cx, cy, cell_w, cell_h) = slot.rect;
                if cy + cell_h < clip_top || cy > clip_bottom {
                    continue;
                }
                let Some(item) = items.get(&slot.item_key) else {
                    continue;
                };

                let zone = HitZone::Item(slot.item_key.clone());
                let is_hovered = *state.hover_zone == zone;
                let is_selected = state.selected_entry == Some(&zone);
                let is_dragging = state.dragging_entry == Some(&zone);

                draw_cell_highlight(
                    &mut pixmap,
                    cx,
                    cy,
                    cell_w,
                    cell_h,
                    clip_top,
                    clip_bottom,
                    is_selected,
                    is_hovered,
                    accent,
                    is_light,
                    alpha_mul,
                );

                // Insertion bar when dragging over this exact slot
                if let Some(dt) = state.drop_target {
                    if state.is_drag_target
                        && dt.folder_path == slot.folder_path
                        && dt.insert_index == Some(slot.item_index)
                    {
                        let marker_y = (cy + 8).max(clip_top) as f32;
                        let marker_h = (cell_h - 20).min(clip_bottom - cy - 8).max(4) as f32;
                        if let Some(r) = Rect::from_xywh((cx + 1) as f32, marker_y, 3.0, marker_h) {
                            let mut paint = Paint::default();
                            paint.set_color(Color::from_rgba8(accent[0], accent[1], accent[2], 240));
                            pixmap.fill_rect(r, &paint, Transform::identity(), None);
                        }
                    }
                }

                let custom_path = custom_icons.get(&item.key).map(|s| s.as_str());
                let icon = icons.get_or_load(&item.key, &item.path, item.is_dir, custom_path);
                let icon_x = cx + (cell_w - icon_sz) / 2;
                let icon_y = cy + 6;
                if icon_y + icon_sz > clip_top && icon_y < clip_bottom {
                    let op = if is_dragging {
                        0.45 * alpha_mul
                    } else {
                        alpha_mul
                    };
                    draw_scaled_icon(
                        &mut pixmap,
                        icon,
                        icon_x,
                        icon_y,
                        icon_sz,
                        op,
                        Some((clip_top, clip_bottom)),
                    );
                }

                draw_cell_label(
                    &mut pixmap,
                    &fonts.regular,
                    &item.name,
                    font_sz,
                    cx,
                    cy,
                    cell_w,
                    icon_sz,
                    text_c,
                    style.text_shadow,
                    is_dragging,
                    alpha_mul,
                    clip_top,
                    clip_bottom,
                );
            }
        }

        // Scrollbar indicator
        let max_s = max_scroll(group, style, max_work_h);
        if max_s > 0 && state.override_size.is_none() {
            let track_y = (br.1 + 6) as f32;
            let track_h = (br.3 - 18).max(20) as f32;
            let visible_h = br.3 as f32;
            let thumb_h =
                (track_h * (visible_h / (visible_h + max_s as f32))).clamp(22.0, track_h);
            let ratio = state.scroll_offset as f32 / max_s as f32;
            let thumb_y = track_y + (track_h - thumb_h) * ratio;
            let track_x = (br.0 + br.2) as f32 - 7.0;
            if let Some(tp) = rounded_rect_path(track_x, thumb_y, 3.5, thumb_h, 1.75) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(Color::from_rgba8(
                    subtext_c[0],
                    subtext_c[1],
                    subtext_c[2],
                    (145.0 * alpha_mul) as u8,
                ));
                pixmap.fill_path(&tp, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
    }

    // Resize grip
    let show_grip = ((show_body && !state.locked && !group.animation_locked) || is_recording)
        && state.override_size.is_none()
        && (bg[3] > 0 || state.is_hovered_any || is_recording);
    if show_grip {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(subtext_c[0], subtext_c[1], subtext_c[2], 135));
        let mut stroke = Stroke::default();
        stroke.width = 1.3;
        stroke.line_cap = LineCap::Round;
        for offset in [5.0f32, 9.0, 13.0] {
            let mut pb = PathBuilder::new();
            pb.move_to(w as f32 - offset, h as f32 - 3.0);
            pb.line_to(w as f32 - 3.0, h as f32 - offset);
            if let Some(p) = pb.finish() {
                pixmap.stroke_path(&p, &paint, &stroke, Transform::identity(), None);
            }
        }
    }

    // 6. Outer border
    let draw_border = is_recording
        || state.is_drag_target
        || (style.border_width > 0.05 && style.border_color[3] > 0)
        || (bg[3] == 0 && state.is_hovered_any);
    if draw_border {
        let bw = if is_recording || state.is_drag_target {
            2.2
        } else if style.border_width > 0.05 && style.border_color[3] > 0 {
            style.border_width
        } else {
            1.0
        };
        let inset = bw / 2.0 + 0.25;
        if let Some(border_path) = rounded_rect_path(
            inset,
            inset,
            w as f32 - inset * 2.0,
            h as f32 - inset * 2.0,
            radius,
        ) {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            if let Some(phase) = state.recording {
                match phase {
                    RecordingPhase::ClosedBefore => {
                        paint.set_color(Color::from_rgba8(251, 191, 36, 245))
                    }
                    RecordingPhase::OpenAfter => {
                        paint.set_color(Color::from_rgba8(52, 211, 153, 245))
                    }
                }
            } else if state.is_drag_target {
                paint.set_color(Color::from_rgba8(accent[0], accent[1], accent[2], 235));
            } else if style.border_width > 0.05 && style.border_color[3] > 0 {
                paint.set_color(Color::from_rgba8(
                    style.border_color[0],
                    style.border_color[1],
                    style.border_color[2],
                    style.border_color[3],
                ));
            } else {
                paint.set_color(Color::from_rgba8(255, 255, 255, 55));
            }
            let mut stroke = Stroke::default();
            stroke.width = bw;
            pixmap.stroke_path(&border_path, &paint, &stroke, Transform::identity(), None);
        }
    }

    let mut bgra = pixmap.take();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

    (w, h, bgra)
}

#[allow(clippy::too_many_arguments)]
fn render_horizontal_header_content(
    pixmap: &mut Pixmap,
    group: &Group,
    style: &ResolvedStyle,
    layout: &PanelLayout,
    display_title: &str,
    total_here: usize,
    icons: &mut IconCache,
    fonts: &FontPack,
    state: &RenderState<'_>,
) {
    let hr = layout.header;
    let accent = style.accent_color;
    let text_c = style.text_color;
    let subtext_c = style.subtext_color;
    let is_light = style.is_light;

    let mut cur_x = 12.0f32;
    let show_icon = group.header_label_mode != HeaderLabelMode::NameOnly;
    let show_name =
        group.header_label_mode != HeaderLabelMode::IconOnly || state.recording.is_some();

    if show_icon {
        if let Some(ref custom_path) = group.custom_icon {
            if let Some(img) = icons.get_custom_only(custom_path) {
                draw_scaled_icon(pixmap, img, cur_x as i32, hr.1 + 9, 20, 1.0, None);
                cur_x += 26.0;
            }
        } else if group.header_label_mode == HeaderLabelMode::IconOnly {
            draw_vector_folder(pixmap, cur_x as i32, hr.1 + 9, 20, accent, 1.0, hr.1, hr.1 + hr.3);
            cur_x += 26.0;
        } else if style.show_accent_pill {
            if let Some(pill) = rounded_rect_path(cur_x, hr.1 as f32 + 11.0, 4.0, 16.0, 2.0) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(Color::from_rgba8(accent[0], accent[1], accent[2], accent[3]));
                pixmap.fill_path(&pill, &paint, FillRule::Winding, Transform::identity(), None);
            }
            cur_x += 12.0;
        }
    }

    let right_limit = layout
        .save_btn
        .map(|s| s.0 - 6)
        .unwrap_or(layout.menu_btn.0 - 8);

    if state.editing_text.is_some() && state.editing_subfolder_id.is_none() {
        let edit_text = state.editing_text.unwrap_or("");
        let box_x = cur_x - 2.0;
        let box_y = hr.1 as f32 + 6.0;
        let box_w = (right_limit as f32 - box_x).max(48.0);
        let box_h = 26.0;
        if let Some(bp) = rounded_rect_path(box_x, box_y, box_w, box_h, 6.0) {
            let mut fill = Paint::default();
            fill.anti_alias = true;
            fill.set_color(Color::from_rgba8(
                if is_light { 255 } else { 12 },
                if is_light { 255 } else { 15 },
                if is_light { 255 } else { 22 },
                220,
            ));
            pixmap.fill_path(&bp, &fill, FillRule::Winding, Transform::identity(), None);
            let mut stroke_paint = Paint::default();
            stroke_paint.anti_alias = true;
            stroke_paint.set_color(Color::from_rgba8(accent[0], accent[1], accent[2], 230));
            let mut stroke = Stroke::default();
            stroke.width = 1.5;
            pixmap.stroke_path(&bp, &stroke_paint, &stroke, Transform::identity(), None);
        }
        let display = format!("{edit_text}|");
        let clipped = truncate_text(&fonts.bold, &display, 14.0, box_w - 14.0);
        draw_text(
            pixmap,
            &fonts.bold,
            &clipped,
            14.0,
            box_x + 7.0,
            box_y + 18.0,
            [text_c[0], text_c[1], text_c[2], 255],
            None,
        );
    } else if show_name {
        let lock_prefix = if group.animation_locked && state.recording.is_none() {
            "🔒 "
        } else {
            ""
        };
        let full_title = format!("{lock_prefix}{display_title}");
        let count_str = total_here.to_string();
        let badge_text_w = measure_text(&fonts.regular, &count_str, 11.5);
        let badge_w = if style.show_count_badge && state.recording.is_none() {
            (badge_text_w + 12.0).max(20.0)
        } else {
            0.0
        };
        let max_title_w = (right_limit as f32 - cur_x - badge_w - 8.0).max(28.0);
        let title_str = truncate_text(&fonts.bold, &full_title, 13.5, max_title_w);
        let title_w = measure_text(&fonts.bold, &title_str, 13.5);

        if style.text_shadow {
            draw_text(
                pixmap,
                &fonts.bold,
                &title_str,
                13.5,
                cur_x,
                hr.1 as f32 + 25.0,
                [0, 0, 0, 140],
                None,
            );
        }
        draw_text(
            pixmap,
            &fonts.bold,
            &title_str,
            13.5,
            cur_x,
            hr.1 as f32 + 24.0,
            text_c,
            None,
        );

        if style.show_count_badge && state.recording.is_none() {
            let badge_x = cur_x + title_w + 8.0;
            if badge_x + badge_w <= right_limit as f32 {
                if let Some(bp) = rounded_rect_path(badge_x, hr.1 as f32 + 10.5, badge_w, 17.0, 8.5)
                {
                    let mut paint = Paint::default();
                    paint.anti_alias = true;
                    paint.set_color(Color::from_rgba8(
                        accent[0],
                        accent[1],
                        accent[2],
                        if is_light { 42 } else { 52 },
                    ));
                    pixmap.fill_path(&bp, &paint, FillRule::Winding, Transform::identity(), None);
                }
                draw_text(
                    pixmap,
                    &fonts.regular,
                    &count_str,
                    11.5,
                    badge_x + (badge_w - badge_text_w) / 2.0,
                    hr.1 as f32 + 22.8,
                    subtext_c,
                    None,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_vertical_header_content(
    pixmap: &mut Pixmap,
    group: &Group,
    style: &ResolvedStyle,
    layout: &PanelLayout,
    display_title: &str,
    total_here: usize,
    icons: &mut IconCache,
    fonts: &FontPack,
    state: &RenderState<'_>,
) {
    let hr = layout.header;
    let accent = style.accent_color;
    let text_c = style.text_color;
    let subtext_c = style.subtext_color;
    let is_light = style.is_light;

    let mut cur_y = 12i32;
    let bottom_limit = layout
        .save_btn
        .map(|s| s.1 - 6)
        .unwrap_or_else(|| layout.menu_btn.1.min(layout.collapse_btn.1) - 6);

    let show_icon = group.header_label_mode != HeaderLabelMode::NameOnly;
    let show_name = group.header_label_mode != HeaderLabelMode::IconOnly;

    if show_icon && cur_y + 24 <= bottom_limit {
        let icon_sz = if group.header_label_mode == HeaderLabelMode::IconOnly {
            26
        } else {
            28
        };
        let ix = hr.0 + (hr.2 - icon_sz) / 2;
        if let Some(ref custom_path) = group.custom_icon {
            if let Some(img) = icons.get_custom_only(custom_path) {
                draw_scaled_icon(pixmap, img, ix, cur_y, icon_sz, 1.0, None);
            } else {
                draw_vector_folder(pixmap, ix, cur_y, icon_sz, accent, 1.0, 0, hr.3);
            }
        } else {
            draw_vector_folder(pixmap, ix, cur_y, icon_sz, accent, 1.0, 0, hr.3);
        }
        cur_y += icon_sz + 8;
    }

    if show_name && cur_y + 14 <= bottom_limit {
        let max_w = (hr.2 - 12).max(24) as f32;
        let text_to_draw = if state.editing_text.is_some() && state.editing_subfolder_id.is_none() {
            format!("{}|", state.editing_text.unwrap_or(""))
        } else {
            display_title.to_string()
        };
        let lines = wrap_two_lines(&fonts.bold, &text_to_draw, 12.0, max_w);
        for line in lines {
            if cur_y + 14 > bottom_limit {
                break;
            }
            let lw = measure_text(&fonts.bold, &line, 12.0);
            let tx = hr.0 as f32 + ((hr.2 as f32 - lw) / 2.0).max(4.0);
            if style.text_shadow {
                draw_text(
                    pixmap,
                    &fonts.bold,
                    &line,
                    12.0,
                    tx,
                    cur_y as f32 + 12.0,
                    [0, 0, 0, 140],
                    None,
                );
            }
            draw_text(
                pixmap,
                &fonts.bold,
                &line,
                12.0,
                tx,
                cur_y as f32 + 11.0,
                text_c,
                None,
            );
            cur_y += 15;
        }

        if style.show_count_badge && cur_y + 18 <= bottom_limit && state.recording.is_none() {
            let count_str = total_here.to_string();
            let tw = measure_text(&fonts.regular, &count_str, 11.0);
            let bw = (tw + 12.0).max(22.0);
            let bx = hr.0 as f32 + (hr.2 as f32 - bw) / 2.0;
            let by = cur_y as f32 + 4.0;
            if let Some(bp) = rounded_rect_path(bx, by, bw, 17.0, 8.5) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(Color::from_rgba8(
                    accent[0],
                    accent[1],
                    accent[2],
                    if is_light { 42 } else { 52 },
                ));
                pixmap.fill_path(&bp, &paint, FillRule::Winding, Transform::identity(), None);
            }
            draw_text(
                pixmap,
                &fonts.regular,
                &count_str,
                11.0,
                bx + (bw - tw) / 2.0,
                by + 12.3,
                subtext_c,
                None,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cell_highlight(
    pixmap: &mut Pixmap,
    cx: i32,
    cy: i32,
    cell_w: i32,
    cell_h: i32,
    clip_top: i32,
    clip_bottom: i32,
    is_selected: bool,
    is_hovered: bool,
    accent: [u8; 4],
    is_light: bool,
    alpha_mul: f32,
) {
    if !is_selected && !is_hovered {
        return;
    }
    let rx = (cx + 3) as f32;
    let ry = (cy + 2) as f32;
    let rw = (cell_w - 6) as f32;
    let rh = (cell_h - 6) as f32;
    if ry < clip_top as f32 || ry + rh > clip_bottom as f32 + 4.0 {
        return;
    }
    if let Some(cp) = rounded_rect_path(rx, ry, rw, rh, 8.0) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        if is_selected {
            paint.set_color(Color::from_rgba8(
                accent[0],
                accent[1],
                accent[2],
                ((if is_light { 62.0 } else { 78.0 }) * alpha_mul) as u8,
            ));
        } else {
            paint.set_color(Color::from_rgba8(
                if is_light { 0 } else { 255 },
                if is_light { 0 } else { 255 },
                if is_light { 0 } else { 255 },
                ((if is_light { 24.0 } else { 36.0 }) * alpha_mul) as u8,
            ));
        }
        pixmap.fill_path(&cp, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cell_label(
    pixmap: &mut Pixmap,
    font: &Font,
    name: &str,
    font_sz: f32,
    cx: i32,
    cy: i32,
    cell_w: i32,
    icon_sz: i32,
    text_c: [u8; 4],
    text_shadow: bool,
    is_dragging: bool,
    alpha_mul: f32,
    clip_top: i32,
    clip_bottom: i32,
) {
    let lines = wrap_two_lines(font, name, font_sz, (cell_w - 8) as f32);
    let base_a = if is_dragging { 120.0 } else { text_c[3] as f32 };
    let text_alpha = (base_a * alpha_mul).round() as u8;
    let line_step = (font_sz + 2.5).round() as i32;
    for (li, line) in lines.iter().enumerate() {
        let lw = measure_text(font, line, font_sz);
        let tx = cx as f32 + ((cell_w as f32 - lw) / 2.0).max(2.0);
        let ty = (cy + icon_sz + 18 + (li as i32) * line_step) as f32;
        if text_shadow {
            draw_text(
                pixmap,
                font,
                line,
                font_sz,
                tx,
                ty + 1.0,
                [0, 0, 0, (175.0 * alpha_mul) as u8],
                Some((clip_top, clip_bottom)),
            );
        }
        draw_text(
            pixmap,
            font,
            line,
            font_sz,
            tx,
            ty,
            [text_c[0], text_c[1], text_c[2], text_alpha],
            Some((clip_top, clip_bottom)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_vector_folder(
    pixmap: &mut Pixmap,
    x: i32,
    y: i32,
    size: i32,
    accent: [u8; 4],
    opacity: f32,
    clip_top: i32,
    clip_bottom: i32,
) {
    let s = size.max(16) as u32;
    let Some(mut tmp) = Pixmap::new(s, s) else {
        return;
    };
    let sf = s as f32;

    let mut pb_back = PathBuilder::new();
    pb_back.move_to(sf * 0.08, sf * 0.24);
    pb_back.line_to(sf * 0.14, sf * 0.16);
    pb_back.line_to(sf * 0.42, sf * 0.16);
    pb_back.line_to(sf * 0.50, sf * 0.25);
    pb_back.line_to(sf * 0.90, sf * 0.25);
    pb_back.line_to(sf * 0.92, sf * 0.34);
    pb_back.line_to(sf * 0.08, sf * 0.34);
    pb_back.close();
    if let Some(p) = pb_back.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(
            (accent[0] as f32 * 0.72) as u8,
            (accent[1] as f32 * 0.72) as u8,
            (accent[2] as f32 * 0.72) as u8,
            (245.0 * opacity) as u8,
        ));
        tmp.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }

    if let Some(front) =
        rounded_rect_path(sf * 0.08, sf * 0.28, sf * 0.84, sf * 0.58, (sf * 0.12).max(3.0))
    {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(
            accent[0],
            accent[1],
            accent[2],
            (240.0 * opacity) as u8,
        ));
        tmp.fill_path(&front, &paint, FillRule::Winding, Transform::identity(), None);

        if let Some(hi) = Rect::from_xywh(sf * 0.14, sf * 0.31, sf * 0.72, 1.5) {
            let mut hp = Paint::default();
            hp.set_color(Color::from_rgba8(255, 255, 255, (90.0 * opacity) as u8));
            tmp.fill_rect(hi, &hp, Transform::identity(), None);
        }
    }

    blit_clipped(pixmap, &tmp, x, y, clip_top, clip_bottom);
}

fn draw_folder_chevron(
    pixmap: &mut Pixmap,
    r: (i32, i32, i32, i32),
    expanded: bool,
    rgb: [u8; 3],
    alpha_mul: f32,
) {
    let cx = r.0 as f32 + r.2 as f32 / 2.0;
    let cy = r.1 as f32 + r.3 as f32 / 2.0;
    let mut pb = PathBuilder::new();
    if expanded {
        pb.move_to(cx - 4.0, cy - 2.0);
        pb.line_to(cx, cy + 2.5);
        pb.line_to(cx + 4.0, cy - 2.0);
    } else {
        pb.move_to(cx - 2.0, cy - 4.0);
        pb.line_to(cx + 2.5, cy);
        pb.line_to(cx - 2.0, cy + 4.0);
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(
            rgb[0],
            rgb[1],
            rgb[2],
            (215.0 * alpha_mul) as u8,
        ));
        let mut stroke = Stroke::default();
        stroke.width = 1.7;
        stroke.line_cap = LineCap::Round;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn draw_scaled_icon(
    pixmap: &mut Pixmap,
    icon: &crate::icons::IconImage,
    box_x: i32,
    box_y: i32,
    box_size: i32,
    opacity: f32,
    clip_y: Option<(i32, i32)>,
) {
    let Some(src_ref) = PixmapRef::from_bytes(&icon.pixels, icon.width, icon.height) else {
        return;
    };
    let scale = (box_size as f32 / icon.width as f32).min(box_size as f32 / icon.height as f32);
    let draw_w = icon.width as f32 * scale;
    let draw_h = icon.height as f32 * scale;
    let off_x = (box_size as f32 - draw_w) / 2.0;
    let off_y = (box_size as f32 - draw_h) / 2.0;

    let mut paint = PixmapPaint::default();
    paint.quality = FilterQuality::Bilinear;
    paint.opacity = opacity.clamp(0.0, 1.0);

    let (clip_top, clip_bottom) = clip_y.unwrap_or((0, pixmap.height() as i32));
    if box_y >= clip_top && box_y + box_size <= clip_bottom {
        let transform = Transform::from_scale(scale, scale)
            .post_translate(box_x as f32 + off_x, box_y as f32 + off_y);
        pixmap.draw_pixmap(0, 0, src_ref, &paint, transform, None);
    } else if let Some(mut tmp) = Pixmap::new(box_size as u32, box_size as u32) {
        tmp.draw_pixmap(
            0,
            0,
            src_ref,
            &paint,
            Transform::from_scale(scale, scale).post_translate(off_x, off_y),
            None,
        );
        blit_clipped(pixmap, &tmp, box_x, box_y, clip_top, clip_bottom);
    }
}

fn blit_clipped(
    dst: &mut Pixmap,
    src: &Pixmap,
    dx: i32,
    dy: i32,
    clip_top: i32,
    clip_bottom: i32,
) {
    let dw = dst.width() as i32;
    let dh = dst.height() as i32;
    let sw = src.width() as i32;
    let sh = src.height() as i32;
    let dst_data = dst.data_mut();
    let src_data = src.data();

    for sy in 0..sh {
        let y = dy + sy;
        if y < clip_top || y >= clip_bottom || y < 0 || y >= dh {
            continue;
        }
        for sx in 0..sw {
            let x = dx + sx;
            if x < 0 || x >= dw {
                continue;
            }
            let si = ((sy * sw + sx) * 4) as usize;
            let sa = src_data[si + 3] as u16;
            if sa == 0 {
                continue;
            }
            let di = ((y * dw + x) * 4) as usize;
            let inv_sa = 255 - sa;
            for c in 0..4 {
                let s = src_data[si + c] as u16;
                let d = dst_data[di + c] as u16;
                dst_data[di + c] = (s + ((d * inv_sa + 127) / 255)).min(255) as u8;
            }
        }
    }
}

fn draw_header_button(
    pixmap: &mut Pixmap,
    r: (i32, i32, i32, i32),
    hovered: bool,
    is_light: bool,
) {
    if !hovered {
        return;
    }
    if let Some(p) = rounded_rect_path(r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32, 6.0) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(
            if is_light { 0 } else { 255 },
            if is_light { 0 } else { 255 },
            if is_light { 0 } else { 255 },
            if is_light { 26 } else { 36 },
        ));
        pixmap.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn draw_chevron_icon(
    pixmap: &mut Pixmap,
    r: (i32, i32, i32, i32),
    collapsed: bool,
    dir: CollapseDirection,
    rgb: [u8; 3],
) {
    let cx = r.0 as f32 + r.2 as f32 / 2.0;
    let cy = r.1 as f32 + r.3 as f32 / 2.0;
    let mut pb = PathBuilder::new();

    match (dir, collapsed) {
        (CollapseDirection::Up, false) | (CollapseDirection::Down, true) => {
            pb.move_to(cx - 4.5, cy + 2.0);
            pb.line_to(cx, cy - 2.5);
            pb.line_to(cx + 4.5, cy + 2.0);
        }
        (CollapseDirection::Up, true) | (CollapseDirection::Down, false) => {
            pb.move_to(cx - 4.5, cy - 2.0);
            pb.line_to(cx, cy + 2.5);
            pb.line_to(cx + 4.5, cy - 2.0);
        }
        (CollapseDirection::Left, false) | (CollapseDirection::Right, true) => {
            pb.move_to(cx + 2.5, cy - 4.5);
            pb.line_to(cx - 2.5, cy);
            pb.line_to(cx + 2.5, cy + 4.5);
        }
        (CollapseDirection::Left, true) | (CollapseDirection::Right, false) => {
            pb.move_to(cx - 2.5, cy - 4.5);
            pb.line_to(cx + 2.5, cy);
            pb.line_to(cx - 2.5, cy + 4.5);
        }
        (CollapseDirection::Center, false) => {
            pb.move_to(cx - 4.5, cy);
            pb.line_to(cx + 4.5, cy);
        }
        (CollapseDirection::Center, true) => {
            pb.move_to(cx - 4.5, cy);
            pb.line_to(cx + 4.5, cy);
            pb.move_to(cx, cy - 4.5);
            pb.line_to(cx, cy + 4.5);
        }
    }

    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(rgb[0], rgb[1], rgb[2], 215));
        let mut stroke = Stroke::default();
        stroke.width = 1.8;
        stroke.line_cap = LineCap::Round;
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn draw_dots_icon(pixmap: &mut Pixmap, r: (i32, i32, i32, i32), rgb: [u8; 3]) {
    let cx = r.0 as f32 + r.2 as f32 / 2.0;
    let cy = r.1 as f32 + r.3 as f32 / 2.0;
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(Color::from_rgba8(rgb[0], rgb[1], rgb[2], 205));
    for dx in [-5.0f32, 0.0, 5.0] {
        if let Some(c) = PathBuilder::from_circle(cx + dx, cy, 1.5) {
            pixmap.fill_path(&c, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let mut pb = PathBuilder::new();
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
    pb.finish()
}

fn top_rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h);
    pb.line_to(x, y + h);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn bottom_rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x, y);
    pb.line_to(x + w, y);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.close();
    pb.finish()
}

fn left_rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w).min(h / 2.0).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w, y);
    pb.line_to(x + w, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn right_rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w).min(h / 2.0).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x, y + h);
    pb.close();
    pb.finish()
}

fn measure_text(font: &Font, text: &str, size: f32) -> f32 {
    let mut width = 0.0f32;
    for ch in text.chars() {
        width += font.metrics(ch, size).advance_width;
    }
    width
}

fn truncate_text(font: &Font, text: &str, size: f32, max_w: f32) -> String {
    if measure_text(font, text, size) <= max_w {
        return text.to_string();
    }
    let ell_w = measure_text(font, "…", size);
    let mut out = String::new();
    let mut w = 0.0f32;
    for ch in text.chars() {
        let cw = font.metrics(ch, size).advance_width;
        if w + cw + ell_w > max_w {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out.push('…');
    out
}

fn wrap_two_lines(font: &Font, text: &str, size: f32, max_w: f32) -> Vec<String> {
    if measure_text(font, text, size) <= max_w {
        return vec![text.to_string()];
    }

    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() > 1 {
        let mut line1 = String::new();
        let mut split_idx = 0;
        for (i, word) in words.iter().enumerate() {
            let candidate = if line1.is_empty() {
                (*word).to_string()
            } else {
                format!("{line1} {word}")
            };
            if measure_text(font, &candidate, size) <= max_w {
                line1 = candidate;
                split_idx = i + 1;
            } else {
                break;
            }
        }
        if !line1.is_empty() && split_idx < words.len() {
            let rest = words[split_idx..].join(" ");
            let line2 = truncate_text(font, &rest, size, max_w);
            return vec![line1, line2];
        }
    }

    let mut line1 = String::new();
    let mut w = 0.0f32;
    let mut split_byte = 0usize;
    for (byte_idx, ch) in text.char_indices() {
        let cw = font.metrics(ch, size).advance_width;
        if w + cw > max_w && !line1.is_empty() {
            break;
        }
        line1.push(ch);
        w += cw;
        split_byte = byte_idx + ch.len_utf8();
    }
    let rest = text[split_byte..].trim_start();
    if rest.is_empty() {
        vec![line1]
    } else {
        vec![line1, truncate_text(font, rest, size, max_w)]
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    pixmap: &mut Pixmap,
    font: &Font,
    text: &str,
    size: f32,
    start_x: f32,
    baseline_y: f32,
    rgba: [u8; 4],
    clip_y: Option<(i32, i32)>,
) {
    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let (cy_min, cy_max) = clip_y.unwrap_or((0, ph));
    let data = pixmap.data_mut();

    let mut pen_x = start_x;
    for ch in text.chars() {
        let (metrics, bitmap) = font.rasterize(ch, size);
        let gx = pen_x.round() as i32 + metrics.xmin;
        let gy = baseline_y.round() as i32 - metrics.height as i32 - metrics.ymin;

        for row in 0..metrics.height {
            let py = gy + row as i32;
            if py < cy_min || py >= cy_max || py < 0 || py >= ph {
                continue;
            }
            for col in 0..metrics.width {
                let px = gx + col as i32;
                if px < 0 || px >= pw {
                    continue;
                }
                let cov = bitmap[row * metrics.width + col] as u16;
                if cov == 0 {
                    continue;
                }
                let sa = (cov * rgba[3] as u16 + 127) / 255;
                if sa == 0 {
                    continue;
                }
                let inv_sa = 255 - sa;
                let di = ((py * pw + px) * 4) as usize;
                let sr = (rgba[0] as u16 * sa + 127) / 255;
                let sg = (rgba[1] as u16 * sa + 127) / 255;
                let sb = (rgba[2] as u16 * sa + 127) / 255;

                data[di] = (sr + ((data[di] as u16 * inv_sa + 127) / 255)).min(255) as u8;
                data[di + 1] = (sg + ((data[di + 1] as u16 * inv_sa + 127) / 255)).min(255) as u8;
                data[di + 2] = (sb + ((data[di + 2] as u16 * inv_sa + 127) / 255)).min(255) as u8;
                data[di + 3] = (sa + ((data[di + 3] as u16 * inv_sa + 127) / 255)).min(255) as u8;
            }
        }
        pen_x += metrics.advance_width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::css::StyleSheet;
    use crate::model::{Category, GroupColor, GroupStyle};
    use std::path::PathBuf;

    #[test]
    fn renders_inline_expanded_subfolders_and_hits_nested_items() {
        let fonts = FontPack::load_system_fonts();
        let mut icons = IconCache::new();
        let p1 = PathBuf::from(r"C:\Users\Test\Desktop\Steam.lnk");
        let k1 = DesktopItem::normalize_key(&p1);
        let p2 = PathBuf::from(r"C:\Users\Test\Desktop\Chrome.lnk");
        let k2 = DesktopItem::normalize_key(&p2);
        let mut items = HashMap::new();
        items.insert(
            k1.clone(),
            DesktopItem {
                path: p1,
                key: k1.clone(),
                name: "Steam".to_string(),
                is_dir: false,
                extension: "lnk".to_string(),
            },
        );
        items.insert(
            k2.clone(),
            DesktopItem {
                path: p2,
                key: k2.clone(),
                name: "Chrome".to_string(),
                is_dir: false,
                extension: "lnk".to_string(),
            },
        );

        let group = Group {
            id: 1,
            title: "Apps".to_string(),
            x: 24,
            y: 24,
            width: 340,
            height: 320,
            collapsed: false,
            color: GroupColor::Ocean,
            opacity: 212,
            items: vec![k2.clone()],
            subfolders: vec![VirtualFolder {
                id: 10,
                name: "Jogos".to_string(),
                expanded: true,
                custom_icon: None,
                items: vec![k1.clone()],
                subfolders: vec![],
            }],
            auto_category: Some(Category::Apps),
            collapse_direction: CollapseDirection::Up,
            header_side: HeaderSide::Top,
            header_label_mode: HeaderLabelMode::IconAndName,
            closed_rect: None,
            animation_locked: false,
            show_all_icons: false,
            custom_icon: None,
            style: GroupStyle::default(),
        };

        let sheet = StyleSheet::default();
        let style = sheet.resolve_for_group(&group);
        let custom_icons = HashMap::new();
        let hover = HitZone::SubfolderHeader(10);

        let state = RenderState {
            hover_zone: &hover,
            is_hovered_any: true,
            selected_entry: None,
            dragging_entry: None,
            is_drag_target: false,
            drop_target: None,
            scroll_offset: 0,
            locked: false,
            editing_text: None,
            editing_subfolder_id: None,
            override_size: None,
            content_alpha: 1.0,
            recording: None,
        };

        let (w, h, bgra) = render_group(
            &group,
            &style,
            1000,
            &items,
            &custom_icons,
            &mut icons,
            &fonts,
            &state,
        );
        assert_eq!(w, 340);
        assert_eq!(h, 320);
        assert_eq!(bgra.len(), (w * h * 4) as usize);

        // Both the nested item inside expanded "Jogos" AND root item "Chrome" are laid out simultaneously!
        let layout = compute_layout(&group, w, h, false);
        let body = compute_body_layout(&group, &style, layout.body, 0);
        assert_eq!(body.folders.len(), 1);
        assert_eq!(body.items.len(), 2);
        assert_eq!(body.items[0].item_key, k1);
        assert_eq!(body.items[0].folder_path, vec![10]);
        assert_eq!(body.items[1].item_key, k2);
        assert!(body.items[1].folder_path.is_empty());

        // Hit-testing subfolder header returns SubfolderHeader(10)
        let fh = body.folders[0].header_rect;
        assert_eq!(
            hit_test(&group, &style, 1000, fh.0 + 10, fh.1 + 10, 0, false, false),
            HitZone::SubfolderHeader(10)
        );
        // Hit-testing nested item inside expanded subfolder returns Item(k1)
        let ir = body.items[0].rect;
        assert_eq!(
            hit_test(&group, &style, 1000, ir.0 + 10, ir.1 + 10, 0, false, false),
            HitZone::Item(k1)
        );
    }
}
