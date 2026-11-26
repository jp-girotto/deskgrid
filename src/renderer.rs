use crate::css::ResolvedStyle;
use crate::icons::IconCache;
use crate::model::{CollapseDirection, DesktopItem, Group, HeaderMode};
use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::fs;
use tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, Paint, Path, PathBuilder, Pixmap, PixmapPaint,
    PixmapRef, Rect, Stroke, Transform,
};

pub const HEADER_HEIGHT: i32 = 38;
pub const PADDING_Y: i32 = 10;
pub const MIN_WIDTH: i32 = 156;
pub const MIN_HEIGHT: i32 = 120;
pub const RESIZE_GRIP: i32 = 16;
pub const COLLAPSED_SIDE_W: i32 = 172;
pub const COLLAPSED_CENTER_W: i32 = 196;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitZone {
    Header,
    CollapseButton,
    MenuButton,
    ResizeCorner,
    ResizeRight,
    ResizeBottom,
    Item(usize),
    Body,
    Outside,
}

pub struct RenderState<'a> {
    pub hover_zone: HitZone,
    pub is_hovered_any: bool,
    pub selected_index: Option<usize>,
    pub dragging_index: Option<usize>,
    pub is_drag_target: bool,
    pub drop_slot: Option<usize>,
    pub scroll_offset: i32,
    pub locked: bool,
    pub editing_title: Option<&'a str>,
    pub override_size: Option<(i32, i32)>,
    pub content_alpha: f32,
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

pub fn cell_metrics(style: &ResolvedStyle) -> (i32, i32) {
    let icon_sz = style.icon_size.clamp(24, 64);
    let cell_w = (icon_sz + 46).max(76);
    let cell_h = (icon_sz + 44).max(76);
    (cell_w, cell_h)
}

pub fn grid_metrics(width: i32, style: &ResolvedStyle) -> (i32, i32, i32, i32) {
    let (base_w, cell_h) = cell_metrics(style);
    let pad_x = style.padding.clamp(0, 32);
    let usable_w = (width - pad_x * 2).max(base_w);
    let cols = (usable_w / base_w).max(1);
    let cell_w = usable_w / cols;
    let start_x = pad_x + (usable_w - cell_w * cols) / 2;
    (cols, cell_w, cell_h, start_x)
}

/// Height needed to show every icon in the group with zero scrollbars.
pub fn required_height_for_all(group: &Group, style: &ResolvedStyle, max_h: i32) -> i32 {
    let w = group.width.max(MIN_WIDTH);
    let (cols, _, cell_h, _) = grid_metrics(w, style);
    let rows = ((group.items.len() as i32) + cols - 1).max(1) / cols;
    let needed = HEADER_HEIGHT + PADDING_Y * 2 + rows * cell_h + 8;
    needed.clamp(MIN_HEIGHT, max_h.max(MIN_HEIGHT))
}

pub fn expanded_rect(
    group: &Group,
    style: &ResolvedStyle,
    max_work_h: i32,
) -> (i32, i32, i32, i32) {
    let w = group.width.max(MIN_WIDTH);
    let h = if group.show_all_icons {
        required_height_for_all(group, style, max_work_h)
    } else {
        group.height.max(MIN_HEIGHT)
    };
    (group.x, group.y, w, h)
}

pub fn collapsed_rect(
    group: &Group,
    style: &ResolvedStyle,
    max_work_h: i32,
) -> (i32, i32, i32, i32) {
    let (ex, ey, ew, eh) = expanded_rect(group, style, max_work_h);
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

pub fn target_rect(
    group: &Group,
    style: &ResolvedStyle,
    max_work_h: i32,
) -> (i32, i32, i32, i32) {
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
    let (cols, _, cell_h, _) = grid_metrics(w, style);
    let rows = ((group.items.len() as i32) + cols - 1) / cols;
    let content_h = PADDING_Y * 2 + rows * cell_h;
    let visible_h = (h - HEADER_HEIGHT).max(0);
    (content_h - visible_h).max(0)
}

pub fn button_rects(width: i32) -> ((i32, i32, i32, i32), (i32, i32, i32, i32)) {
    let btn_size = 24;
    let btn_y = (HEADER_HEIGHT - btn_size) / 2;
    let collapse = (width - 10 - btn_size, btn_y, btn_size, btn_size);
    let menu = (width - 10 - btn_size * 2 - 4, btn_y, btn_size, btn_size);
    (menu, collapse)
}

pub fn hit_test(
    group: &Group,
    style: &ResolvedStyle,
    max_work_h: i32,
    x: i32,
    y: i32,
    scroll_offset: i32,
    locked: bool,
) -> HitZone {
    let (_, _, w, h) = target_rect(group, style, max_work_h);
    if x < 0 || y < 0 || x >= w || y >= h {
        return HitZone::Outside;
    }

    let (menu_r, collapse_r) = button_rects(w);
    if point_in_rect(x, y, collapse_r) {
        return HitZone::CollapseButton;
    }
    if point_in_rect(x, y, menu_r) {
        return HitZone::MenuButton;
    }

    if !locked && !group.collapsed {
        if x >= w - RESIZE_GRIP && y >= h - RESIZE_GRIP {
            return HitZone::ResizeCorner;
        }
        if x >= w - 6 && y >= HEADER_HEIGHT {
            return HitZone::ResizeRight;
        }
        if y >= h - 6 {
            return HitZone::ResizeBottom;
        }
    }

    if y < HEADER_HEIGHT || group.collapsed {
        return HitZone::Header;
    }

    let (cols, cell_w, cell_h, start_x) = grid_metrics(w, style);
    let rel_x = x - start_x;
    let rel_y = y - HEADER_HEIGHT - PADDING_Y + scroll_offset;
    if rel_x >= 0 && rel_y >= 0 {
        let col = rel_x / cell_w;
        let row = rel_y / cell_h;
        if col < cols {
            let idx = (row * cols + col) as usize;
            if idx < group.items.len() {
                return HitZone::Item(idx);
            }
        }
    }

    HitZone::Body
}

pub fn drop_slot_at(
    group: &Group,
    style: &ResolvedStyle,
    x: i32,
    y: i32,
    scroll_offset: i32,
) -> usize {
    if group.collapsed {
        return group.items.len();
    }
    let (cols, cell_w, cell_h, start_x) = grid_metrics(group.width.max(MIN_WIDTH), style);
    let rel_x = (x - start_x).max(0);
    let rel_y = (y - HEADER_HEIGHT - PADDING_Y + scroll_offset).max(0);
    let col = (rel_x / cell_w).min(cols - 1);
    let row = rel_y / cell_h;
    let idx = (row * cols + col) as usize;
    idx.min(group.items.len())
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
    let w = w.max(64);
    let h = h.max(HEADER_HEIGHT);
    let mut pixmap = Pixmap::new(w as u32, h as u32).unwrap();

    let radius = style.border_radius;
    let bg = style.background;
    let hbg = style.header_background;
    let accent = style.accent_color;
    let text_c = style.text_color;
    let subtext_c = style.subtext_color;
    let is_light = style.is_light;
    let show_body = h > HEADER_HEIGHT + 4 && state.content_alpha > 0.02;

    let show_header_chrome = match style.header_mode {
        HeaderMode::Always => true,
        HeaderMode::Transparent => true,
        HeaderMode::Hover => {
            state.is_hovered_any
                || !show_body
                || state.editing_title.is_some()
                || state.is_drag_target
        }
    };

    // 1. Panel background
    // Note: Keep alpha >= 1 inside the rounded rect so Win32 UpdateLayeredWindow
    // still delivers mouse hover/right-click/drag events even at 0% transparency!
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

    // 2. Header fill & chrome
    let header_h = HEADER_HEIGHT as f32;
    let effective_header_alpha = if !show_header_chrome {
        0
    } else if hbg[3] == 0 && (!show_body || (state.is_hovered_any && style.header_mode == HeaderMode::Hover)) {
        // When collapsed or hovered in Hover-header mode, show a soft pill so user can grab/expand it
        if !show_body { 155 } else { 110 }
    } else {
        hbg[3]
    };

    if effective_header_alpha > 0 {
        let header_path = if !show_body {
            rounded_rect_path(0.5, 0.5, w as f32 - 1.0, header_h - 1.0, radius)
        } else {
            top_rounded_rect_path(0.5, 0.5, w as f32 - 1.0, header_h, radius)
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

    // 3. Header separator line (when expanded & header has background)
    if show_body && show_header_chrome && effective_header_alpha > 20 {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(
            accent[0],
            accent[1],
            accent[2],
            if is_light { 70 } else { 52 },
        ));
        if let Some(r) = Rect::from_xywh(1.0, header_h - 1.0, w as f32 - 2.0, 1.0) {
            pixmap.fill_rect(r, &paint, Transform::identity(), None);
        }
    }

    // 4. Header content (custom group icon or accent pill, title, badge, buttons)
    if show_header_chrome {
        let mut title_start_x = 14.0f32;
        if let Some(ref custom_path) = group.custom_icon {
            if let Some(img) = icons.get_custom_only(custom_path) {
                draw_scaled_icon(&mut pixmap, img, 11, 9, 20, 1.0, None);
                title_start_x = 36.0;
            }
        } else if style.show_accent_pill {
            if let Some(pill) = rounded_rect_path(12.0, 11.0, 4.0, 16.0, 2.0) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(Color::from_rgba8(accent[0], accent[1], accent[2], accent[3]));
                pixmap.fill_path(&pill, &paint, FillRule::Winding, Transform::identity(), None);
            }
            title_start_x = 24.0;
        }

        let (menu_r, collapse_r) = button_rects(w);
        draw_header_button(
            &mut pixmap,
            menu_r,
            state.hover_zone == HitZone::MenuButton,
            is_light,
        );
        draw_dots_icon(&mut pixmap, menu_r, [text_c[0], text_c[1], text_c[2]]);

        draw_header_button(
            &mut pixmap,
            collapse_r,
            state.hover_zone == HitZone::CollapseButton,
            is_light,
        );
        draw_chevron_icon(
            &mut pixmap,
            collapse_r,
            group.collapsed,
            group.collapse_direction,
            [text_c[0], text_c[1], text_c[2]],
        );

        let title_max_x = menu_r.0 - 8;
        if let Some(edit_text) = state.editing_title {
            let box_x = title_start_x - 2.0;
            let box_y = 6.0;
            let box_w = (title_max_x as f32 - box_x).max(48.0);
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
                &mut pixmap,
                &fonts.bold,
                &clipped,
                14.0,
                box_x + 7.0,
                box_y + 18.0,
                [text_c[0], text_c[1], text_c[2], 255],
                None,
            );
        } else {
            let count_str = group.items.len().to_string();
            let badge_text_w = measure_text(&fonts.regular, &count_str, 11.5);
            let badge_w = if style.show_count_badge {
                (badge_text_w + 12.0).max(20.0)
            } else {
                0.0
            };
            let max_title_w = (title_max_x as f32 - title_start_x - badge_w - 8.0).max(32.0);
            let title_str = truncate_text(&fonts.bold, &group.title, 14.0, max_title_w);
            let title_w = measure_text(&fonts.bold, &title_str, 14.0);

            if style.text_shadow {
                draw_text(
                    &mut pixmap,
                    &fonts.bold,
                    &title_str,
                    14.0,
                    title_start_x,
                    25.0,
                    [0, 0, 0, 140],
                    None,
                );
            }
            draw_text(
                &mut pixmap,
                &fonts.bold,
                &title_str,
                14.0,
                title_start_x,
                24.0,
                text_c,
                None,
            );

            if style.show_count_badge {
                let badge_x = title_start_x + title_w + 8.0;
                if badge_x + badge_w <= title_max_x as f32 {
                    if let Some(bp) = rounded_rect_path(badge_x, 10.5, badge_w, 17.0, 8.5) {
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
                        &mut pixmap,
                        &fonts.regular,
                        &count_str,
                        11.5,
                        badge_x + (badge_w - badge_text_w) / 2.0,
                        22.8,
                        subtext_c,
                        None,
                    );
                }
            }
        }
    }

    // 5. Body content (icons grid)
    if show_body {
        let clip_top = HEADER_HEIGHT;
        let clip_bottom = h - 4;
        let alpha_mul = state.content_alpha.clamp(0.0, 1.0);

        if group.items.is_empty() {
            let hint = "Arraste ícones para cá";
            let hw = measure_text(&fonts.regular, hint, 13.0);
            let hx = ((w as f32 - hw) / 2.0).max(16.0);
            let hy = HEADER_HEIGHT as f32 + ((h - HEADER_HEIGHT) as f32) / 2.0 + 4.0;
            draw_text(
                &mut pixmap,
                &fonts.regular,
                hint,
                13.0,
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
            let (cols, cell_w, cell_h, start_x) = grid_metrics(w, style);
            let icon_sz = style.icon_size.clamp(24, 64);
            let font_sz = style.font_size;

            for (idx, key) in group.items.iter().enumerate() {
                let Some(item) = items.get(key) else {
                    continue;
                };
                let col = (idx as i32) % cols;
                let row = (idx as i32) / cols;
                let cx = start_x + col * cell_w;
                let cy = HEADER_HEIGHT + PADDING_Y + row * cell_h - state.scroll_offset;

                if cy + cell_h < clip_top || cy > clip_bottom {
                    continue;
                }

                let is_hovered = state.hover_zone == HitZone::Item(idx);
                let is_selected = state.selected_index == Some(idx);
                let is_dragging = state.dragging_index == Some(idx);

                // Cell highlight
                if is_selected || is_hovered {
                    let rx = (cx + 3) as f32;
                    let ry = (cy + 2) as f32;
                    let rw = (cell_w - 6) as f32;
                    let rh = (cell_h - 6) as f32;
                    if ry >= clip_top as f32 && ry + rh <= h as f32 {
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
                            pixmap.fill_path(
                                &cp,
                                &paint,
                                FillRule::Winding,
                                Transform::identity(),
                                None,
                            );
                        }
                    }
                }

                // Drop slot insertion bar
                if state.drop_slot == Some(idx) && state.is_drag_target {
                    let marker_y = (cy + 8).max(clip_top) as f32;
                    let marker_h = (cell_h - 20).min(clip_bottom - cy - 8).max(4) as f32;
                    if let Some(r) = Rect::from_xywh((cx + 1) as f32, marker_y, 3.0, marker_h) {
                        let mut paint = Paint::default();
                        paint.set_color(Color::from_rgba8(accent[0], accent[1], accent[2], 240));
                        pixmap.fill_rect(r, &paint, Transform::identity(), None);
                    }
                }

                // Icon (aspect-ratio preserved, supports custom icon!)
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

                // 2-line wrapped label
                let lines = wrap_two_lines(&fonts.regular, &item.name, font_sz, (cell_w - 8) as f32);
                let base_a = if is_dragging { 120.0 } else { text_c[3] as f32 };
                let text_alpha = (base_a * alpha_mul).round() as u8;
                let line_step = (font_sz + 2.5).round() as i32;
                for (li, line) in lines.iter().enumerate() {
                    let lw = measure_text(&fonts.regular, line, font_sz);
                    let tx = cx as f32 + ((cell_w as f32 - lw) / 2.0).max(2.0);
                    let ty = (cy + icon_sz + 18 + (li as i32) * line_step) as f32;
                    if style.text_shadow {
                        draw_text(
                            &mut pixmap,
                            &fonts.regular,
                            line,
                            font_sz,
                            tx,
                            ty + 1.0,
                            [0, 0, 0, (175.0 * alpha_mul) as u8],
                            Some((clip_top, clip_bottom)),
                        );
                    }
                    draw_text(
                        &mut pixmap,
                        &fonts.regular,
                        line,
                        font_sz,
                        tx,
                        ty,
                        [text_c[0], text_c[1], text_c[2], text_alpha],
                        Some((clip_top, clip_bottom)),
                    );
                }
            }
        }

        // Scrollbar indicator
        let max_s = max_scroll(group, style, max_work_h);
        if max_s > 0 && state.override_size.is_none() {
            let track_y = (HEADER_HEIGHT + 6) as f32;
            let track_h = (h - HEADER_HEIGHT - 18).max(20) as f32;
            let visible_h = (h - HEADER_HEIGHT) as f32;
            let thumb_h =
                (track_h * (visible_h / (visible_h + max_s as f32))).clamp(22.0, track_h);
            let ratio = state.scroll_offset as f32 / max_s as f32;
            let thumb_y = track_y + (track_h - thumb_h) * ratio;
            if let Some(tp) = rounded_rect_path(w as f32 - 7.0, thumb_y, 3.5, thumb_h, 1.75) {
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

        // Resize grip
        if !state.locked && state.override_size.is_none() && (bg[3] > 0 || state.is_hovered_any) {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(Color::from_rgba8(
                subtext_c[0],
                subtext_c[1],
                subtext_c[2],
                (125.0 * alpha_mul) as u8,
            ));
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
    }

    // 6. Outer border (or accent drag-target highlight, or subtle hover outline when transparent)
    let draw_border = state.is_drag_target
        || (style.border_width > 0.05 && style.border_color[3] > 0)
        || (bg[3] == 0 && state.is_hovered_any);
    if draw_border {
        let bw = if state.is_drag_target {
            2.0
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
            if state.is_drag_target {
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

    // Convert premultiplied RGBA -> premultiplied BGRA for Win32 UpdateLayeredWindow
    let mut bgra = pixmap.take();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

    (w, h, bgra)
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
            // Up chevron (collapse up / expand up)
            pb.move_to(cx - 4.5, cy + 2.0);
            pb.line_to(cx, cy - 2.5);
            pb.line_to(cx + 4.5, cy + 2.0);
        }
        (CollapseDirection::Up, true) | (CollapseDirection::Down, false) => {
            // Down chevron
            pb.move_to(cx - 4.5, cy - 2.0);
            pb.line_to(cx, cy + 2.5);
            pb.line_to(cx + 4.5, cy - 2.0);
        }
        (CollapseDirection::Left, false) | (CollapseDirection::Right, true) => {
            // Left chevron
            pb.move_to(cx + 2.5, cy - 4.5);
            pb.line_to(cx - 2.5, cy);
            pb.line_to(cx + 2.5, cy + 4.5);
        }
        (CollapseDirection::Left, true) | (CollapseDirection::Right, false) => {
            // Right chevron
            pb.move_to(cx - 2.5, cy - 4.5);
            pb.line_to(cx + 2.5, cy);
            pb.line_to(cx - 2.5, cy + 4.5);
        }
        (CollapseDirection::Center, false) => {
            // Shrink inward (minus)
            pb.move_to(cx - 4.5, cy);
            pb.line_to(cx + 4.5, cy);
        }
        (CollapseDirection::Center, true) => {
            // Expand outward (plus)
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
    fn renders_group_and_hit_tests_cleanly() {
        let fonts = FontPack::load_system_fonts();
        let mut icons = IconCache::new();
        let item_path = PathBuf::from(r"C:\Users\Test\Desktop\MeuArquivo.pdf");
        let key = DesktopItem::normalize_key(&item_path);
        let mut items = HashMap::new();
        items.insert(
            key.clone(),
            DesktopItem {
                path: item_path,
                key: key.clone(),
                name: "Meu Documento Importante.pdf".to_string(),
                is_dir: false,
                extension: "pdf".to_string(),
            },
        );

        let group = Group {
            id: 1,
            title: "Documentos".to_string(),
            x: 24,
            y: 24,
            width: 340,
            height: 260,
            collapsed: false,
            color: GroupColor::Ocean,
            opacity: 212,
            items: vec![key],
            auto_category: Some(Category::Documents),
            collapse_direction: CollapseDirection::Right,
            show_all_icons: false,
            custom_icon: None,
            style: GroupStyle::default(),
        };

        let sheet = StyleSheet::default();
        let style = sheet.resolve_for_group(&group);
        let custom_icons = HashMap::new();

        let state = RenderState {
            hover_zone: HitZone::Item(0),
            is_hovered_any: true,
            selected_index: Some(0),
            dragging_index: None,
            is_drag_target: true,
            drop_slot: Some(0),
            scroll_offset: 0,
            locked: false,
            editing_title: None,
            override_size: None,
            content_alpha: 1.0,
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
        assert_eq!(h, 260);
        assert_eq!(bgra.len(), (w * h * 4) as usize);
        assert!(bgra.iter().any(|&b| b != 0));

        assert_eq!(hit_test(&group, &style, 1000, 40, 16, 0, false), HitZone::Header);
        assert_eq!(
            hit_test(&group, &style, 1000, w - 16, 16, 0, false),
            HitZone::CollapseButton
        );
        assert_eq!(
            hit_test(&group, &style, 1000, w - 44, 16, 0, false),
            HitZone::MenuButton
        );
        assert_eq!(
            hit_test(&group, &style, 1000, w - 4, h - 4, 0, false),
            HitZone::ResizeCorner
        );
        assert_eq!(
            hit_test(&group, &style, 1000, 40, HEADER_HEIGHT + 30, 0, false),
            HitZone::Item(0)
        );

        // Verify directional collapsed rect math
        let cr = collapsed_rect(&group, &style, 1000);
        assert_eq!(cr.0, 24 + 340 - COLLAPSED_SIDE_W);
        assert_eq!(cr.2, COLLAPSED_SIDE_W);
        assert_eq!(cr.3, HEADER_HEIGHT);
    }
}
