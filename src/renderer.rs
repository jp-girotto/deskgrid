use crate::icons::IconCache;
use crate::model::{DesktopItem, Group, GroupColor};
use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::fs;
use tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, Paint, Path, PathBuilder, Pixmap, PixmapPaint,
    PixmapRef, Rect, Stroke, Transform,
};

pub const HEADER_HEIGHT: i32 = 38;
pub const CORNER_RADIUS: f32 = 12.0;
pub const PADDING_X: i32 = 12;
pub const PADDING_Y: i32 = 10;
pub const CELL_W: i32 = 84;
pub const CELL_H: i32 = 82;
pub const ICON_SIZE: i32 = 38;
pub const MIN_WIDTH: i32 = 220;
pub const MIN_HEIGHT: i32 = 126;
pub const RESIZE_GRIP: i32 = 16;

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
    pub selected_index: Option<usize>,
    pub dragging_index: Option<usize>,
    pub is_drag_target: bool,
    pub drop_slot: Option<usize>,
    pub scroll_offset: i32,
    pub locked: bool,
    pub editing_title: Option<&'a str>,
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

pub fn effective_height(group: &Group) -> i32 {
    if group.collapsed {
        HEADER_HEIGHT
    } else {
        group.height.max(MIN_HEIGHT)
    }
}

pub fn grid_metrics(width: i32) -> (i32, i32, i32) {
    let usable_w = (width - PADDING_X * 2).max(CELL_W);
    let cols = (usable_w / CELL_W).max(1);
    let cell_w = usable_w / cols;
    let start_x = PADDING_X + (usable_w - cell_w * cols) / 2;
    (cols, cell_w, start_x)
}

pub fn max_scroll(group: &Group) -> i32 {
    if group.collapsed {
        return 0;
    }
    let (cols, _, _) = grid_metrics(group.width);
    let rows = ((group.items.len() as i32) + cols - 1) / cols;
    let content_h = PADDING_Y * 2 + rows * CELL_H;
    let visible_h = (group.height - HEADER_HEIGHT).max(0);
    (content_h - visible_h).max(0)
}

pub fn button_rects(width: i32) -> ((i32, i32, i32, i32), (i32, i32, i32, i32)) {
    let btn_size = 24;
    let btn_y = (HEADER_HEIGHT - btn_size) / 2;
    let collapse = (width - 10 - btn_size, btn_y, btn_size, btn_size);
    let menu = (width - 10 - btn_size * 2 - 4, btn_y, btn_size, btn_size);
    (menu, collapse)
}

pub fn hit_test(group: &Group, x: i32, y: i32, scroll_offset: i32, locked: bool) -> HitZone {
    let w = group.width;
    let h = effective_height(group);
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

    if y < HEADER_HEIGHT {
        return HitZone::Header;
    }

    if group.collapsed {
        return HitZone::Header;
    }

    let (cols, cell_w, start_x) = grid_metrics(w);
    let rel_x = x - start_x;
    let rel_y = y - HEADER_HEIGHT - PADDING_Y + scroll_offset;
    if rel_x >= 0 && rel_y >= 0 {
        let col = rel_x / cell_w;
        let row = rel_y / CELL_H;
        if col < cols {
            let idx = (row * cols + col) as usize;
            if idx < group.items.len() {
                return HitZone::Item(idx);
            }
        }
    }

    HitZone::Body
}

pub fn drop_slot_at(group: &Group, x: i32, y: i32, scroll_offset: i32) -> usize {
    if group.collapsed {
        return group.items.len();
    }
    let (cols, cell_w, start_x) = grid_metrics(group.width);
    let rel_x = (x - start_x).max(0);
    let rel_y = (y - HEADER_HEIGHT - PADDING_Y + scroll_offset).max(0);
    let col = (rel_x / cell_w).min(cols - 1);
    let row = rel_y / CELL_H;
    let idx = (row * cols + col) as usize;
    idx.min(group.items.len())
}

fn point_in_rect(x: i32, y: i32, r: (i32, i32, i32, i32)) -> bool {
    x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3
}

/// Renders a group into a premultiplied BGRA8 buffer ready for `UpdateLayeredWindow`.
pub fn render_group(
    group: &Group,
    items: &HashMap<String, DesktopItem>,
    icons: &mut IconCache,
    fonts: &FontPack,
    state: &RenderState<'_>,
) -> (i32, i32, Vec<u8>) {
    let w = group.width.max(MIN_WIDTH);
    let h = effective_height(group);
    let mut pixmap = Pixmap::new(w as u32, h as u32).unwrap();

    let (body_rgb, header_rgb, accent_rgb, text_rgb, subtext_rgb) = group.color.palette();
    let is_light = group.color == GroupColor::Frost;
    let body_alpha = group.opacity.clamp(110, 248);
    let header_alpha = body_alpha.saturating_add(18).min(252);

    // 1. Panel background
    if let Some(panel_path) = rounded_rect_path(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, CORNER_RADIUS) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(body_rgb[0], body_rgb[1], body_rgb[2], body_alpha));
        pixmap.fill_path(&panel_path, &paint, FillRule::Winding, Transform::identity(), None);
    }

    // 2. Header fill
    let header_h = HEADER_HEIGHT as f32;
    let header_path = if group.collapsed {
        rounded_rect_path(0.5, 0.5, w as f32 - 1.0, header_h - 1.0, CORNER_RADIUS)
    } else {
        top_rounded_rect_path(0.5, 0.5, w as f32 - 1.0, header_h, CORNER_RADIUS)
    };
    if let Some(hp) = header_path {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(
            header_rgb[0],
            header_rgb[1],
            header_rgb[2],
            header_alpha,
        ));
        pixmap.fill_path(&hp, &paint, FillRule::Winding, Transform::identity(), None);
    }

    // 3. Header separator line (when expanded)
    if !group.collapsed {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(
            accent_rgb[0],
            accent_rgb[1],
            accent_rgb[2],
            if is_light { 70 } else { 55 },
        ));
        if let Some(r) = Rect::from_xywh(1.0, header_h - 1.0, w as f32 - 2.0, 1.0) {
            pixmap.fill_rect(r, &paint, Transform::identity(), None);
        }
    }

    // 4. Accent pill on left of header
    if let Some(pill) = rounded_rect_path(12.0, 11.0, 4.0, 16.0, 2.0) {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(accent_rgb[0], accent_rgb[1], accent_rgb[2], 235));
        pixmap.fill_path(&pill, &paint, FillRule::Winding, Transform::identity(), None);
    }

    // 5. Header buttons (menu & collapse)
    let (menu_r, collapse_r) = button_rects(w);
    draw_header_button(
        &mut pixmap,
        menu_r,
        state.hover_zone == HitZone::MenuButton,
        text_rgb,
        is_light,
    );
    draw_dots_icon(&mut pixmap, menu_r, text_rgb);

    draw_header_button(
        &mut pixmap,
        collapse_r,
        state.hover_zone == HitZone::CollapseButton,
        text_rgb,
        is_light,
    );
    draw_chevron_icon(&mut pixmap, collapse_r, group.collapsed, text_rgb);

    // 6. Header title (or inline editor)
    let title_max_x = menu_r.0 - 8;
    if let Some(edit_text) = state.editing_title {
        let box_x = 22.0;
        let box_y = 6.0;
        let box_w = (title_max_x as f32 - box_x).max(60.0);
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
            stroke_paint.set_color(Color::from_rgba8(
                accent_rgb[0],
                accent_rgb[1],
                accent_rgb[2],
                230,
            ));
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
            [text_rgb[0], text_rgb[1], text_rgb[2], 255],
            None,
        );
    } else {
        let count_str = group.items.len().to_string();
        let badge_text_w = measure_text(&fonts.regular, &count_str, 11.5);
        let badge_w = (badge_text_w + 12.0).max(20.0);
        let max_title_w = (title_max_x as f32 - 24.0 - badge_w - 8.0).max(40.0);
        let title_str = truncate_text(&fonts.bold, &group.title, 14.0, max_title_w);
        let title_w = measure_text(&fonts.bold, &title_str, 14.0);

        draw_text(
            &mut pixmap,
            &fonts.bold,
            &title_str,
            14.0,
            24.0,
            24.0,
            [text_rgb[0], text_rgb[1], text_rgb[2], 250],
            None,
        );

        // Item count badge
        let badge_x = 24.0 + title_w + 8.0;
        if badge_x + badge_w <= title_max_x as f32 {
            if let Some(bp) = rounded_rect_path(badge_x, 10.5, badge_w, 17.0, 8.5) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(Color::from_rgba8(
                    accent_rgb[0],
                    accent_rgb[1],
                    accent_rgb[2],
                    if is_light { 42 } else { 48 },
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
                [subtext_rgb[0], subtext_rgb[1], subtext_rgb[2], 240],
                None,
            );
        }
    }

    // 7. Body content (icons grid)
    if !group.collapsed {
        let clip_top = HEADER_HEIGHT;
        let clip_bottom = h - 4;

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
                [subtext_rgb[0], subtext_rgb[1], subtext_rgb[2], 180],
                Some((clip_top, clip_bottom)),
            );
        } else {
            let (cols, cell_w, start_x) = grid_metrics(w);
            for (idx, key) in group.items.iter().enumerate() {
                let Some(item) = items.get(key) else {
                    continue;
                };
                let col = (idx as i32) % cols;
                let row = (idx as i32) / cols;
                let cx = start_x + col * cell_w;
                let cy = HEADER_HEIGHT + PADDING_Y + row * CELL_H - state.scroll_offset;

                if cy + CELL_H < clip_top || cy > clip_bottom {
                    continue;
                }

                let is_hovered = state.hover_zone == HitZone::Item(idx);
                let is_selected = state.selected_index == Some(idx);
                let is_dragging = state.dragging_index == Some(idx);

                // Cell background highlight
                if is_selected || is_hovered {
                    let rx = (cx + 3) as f32;
                    let ry = (cy + 2) as f32;
                    let rw = (cell_w - 6) as f32;
                    let rh = (CELL_H - 6) as f32;
                    if ry >= clip_top as f32 && ry + rh <= h as f32 {
                        if let Some(cp) = rounded_rect_path(rx, ry, rw, rh, 8.0) {
                            let mut paint = Paint::default();
                            paint.anti_alias = true;
                            if is_selected {
                                paint.set_color(Color::from_rgba8(
                                    accent_rgb[0],
                                    accent_rgb[1],
                                    accent_rgb[2],
                                    if is_light { 62 } else { 72 },
                                ));
                            } else {
                                paint.set_color(Color::from_rgba8(
                                    if is_light { 0 } else { 255 },
                                    if is_light { 0 } else { 255 },
                                    if is_light { 0 } else { 255 },
                                    if is_light { 24 } else { 30 },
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

                // Drop insertion marker
                if state.drop_slot == Some(idx) && state.is_drag_target {
                    let marker_y = (cy + 8).max(clip_top) as f32;
                    let marker_h = (CELL_H - 20).min(clip_bottom - cy - 8).max(4) as f32;
                    if let Some(r) = Rect::from_xywh((cx + 1) as f32, marker_y, 3.0, marker_h) {
                        let mut paint = Paint::default();
                        paint.set_color(Color::from_rgba8(
                            accent_rgb[0],
                            accent_rgb[1],
                            accent_rgb[2],
                            240,
                        ));
                        pixmap.fill_rect(r, &paint, Transform::identity(), None);
                    }
                }

                // Draw icon
                let icon = icons.get_or_load(&item.key, &item.path, item.is_dir);
                let icon_x = cx + (cell_w - ICON_SIZE) / 2;
                let icon_y = cy + 6;
                if icon_y + ICON_SIZE > clip_top && icon_y < clip_bottom {
                    if let Some(src_ref) = PixmapRef::from_bytes(&icon.pixels, icon.width, icon.height) {
                        let sx = ICON_SIZE as f32 / icon.width as f32;
                        let sy = ICON_SIZE as f32 / icon.height as f32;
                        let mut paint = PixmapPaint::default();
                        paint.quality = FilterQuality::Bilinear;
                        paint.opacity = if is_dragging { 0.45 } else { 1.0 };
                        let transform =
                            Transform::from_scale(sx, sy).post_translate(icon_x as f32, icon_y as f32);

                        // Clip to body area by compositing only visible vertical rows
                        if icon_y >= clip_top && icon_y + ICON_SIZE <= clip_bottom {
                            pixmap.draw_pixmap(0, 0, src_ref, &paint, transform, None);
                        } else {
                            let mut tmp = Pixmap::new(ICON_SIZE as u32, ICON_SIZE as u32).unwrap();
                            tmp.draw_pixmap(
                                0,
                                0,
                                src_ref,
                                &paint,
                                Transform::from_scale(sx, sy),
                                None,
                            );
                            blit_clipped(&mut pixmap, &tmp, icon_x, icon_y, clip_top, clip_bottom);
                        }
                    }
                }

                // Draw 2-line wrapped label
                let lines = wrap_two_lines(&fonts.regular, &item.name, 11.5, (cell_w - 8) as f32);
                let text_alpha = if is_dragging { 120 } else { 242 };
                for (li, line) in lines.iter().enumerate() {
                    let lw = measure_text(&fonts.regular, line, 11.5);
                    let tx = cx as f32 + ((cell_w as f32 - lw) / 2.0).max(2.0);
                    let ty = (cy + ICON_SIZE + 19 + (li as i32) * 14) as f32;
                    if !is_light {
                        draw_text(
                            &mut pixmap,
                            &fonts.regular,
                            line,
                            11.5,
                            tx,
                            ty + 1.0,
                            [0, 0, 0, 140],
                            Some((clip_top, clip_bottom)),
                        );
                    }
                    draw_text(
                        &mut pixmap,
                        &fonts.regular,
                        line,
                        11.5,
                        tx,
                        ty,
                        [text_rgb[0], text_rgb[1], text_rgb[2], text_alpha],
                        Some((clip_top, clip_bottom)),
                    );
                }
            }
        }

        // Scrollbar indicator if scrollable
        let max_s = max_scroll(group);
        if max_s > 0 {
            let track_y = (HEADER_HEIGHT + 6) as f32;
            let track_h = (h - HEADER_HEIGHT - 18).max(20) as f32;
            let visible_h = (h - HEADER_HEIGHT) as f32;
            let thumb_h = (track_h * (visible_h / (visible_h + max_s as f32))).clamp(22.0, track_h);
            let ratio = state.scroll_offset as f32 / max_s as f32;
            let thumb_y = track_y + (track_h - thumb_h) * ratio;
            if let Some(tp) = rounded_rect_path(w as f32 - 7.0, thumb_y, 3.5, thumb_h, 1.75) {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                paint.set_color(Color::from_rgba8(
                    subtext_rgb[0],
                    subtext_rgb[1],
                    subtext_rgb[2],
                    145,
                ));
                pixmap.fill_path(&tp, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }

        // Resize grip indicator
        if !state.locked {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(Color::from_rgba8(
                subtext_rgb[0],
                subtext_rgb[1],
                subtext_rgb[2],
                125,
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

    // 8. Outer crisp border (or glowing accent border when drag target)
    if let Some(border_path) =
        rounded_rect_path(0.75, 0.75, w as f32 - 1.5, h as f32 - 1.5, CORNER_RADIUS)
    {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        let mut stroke = Stroke::default();
        if state.is_drag_target {
            paint.set_color(Color::from_rgba8(accent_rgb[0], accent_rgb[1], accent_rgb[2], 235));
            stroke.width = 2.0;
        } else {
            paint.set_color(Color::from_rgba8(
                if is_light { 120 } else { 255 },
                if is_light { 130 } else { 255 },
                if is_light { 150 } else { 255 },
                if is_light { 90 } else { 42 },
            ));
            stroke.width = 1.0;
        }
        pixmap.stroke_path(&border_path, &paint, &stroke, Transform::identity(), None);
    }

    // Convert premultiplied RGBA -> premultiplied BGRA for Win32 UpdateLayeredWindow
    let mut bgra = pixmap.take();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

    (w, h, bgra)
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
    _text_rgb: [u8; 3],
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

fn draw_chevron_icon(pixmap: &mut Pixmap, r: (i32, i32, i32, i32), collapsed: bool, rgb: [u8; 3]) {
    let cx = r.0 as f32 + r.2 as f32 / 2.0;
    let cy = r.1 as f32 + r.3 as f32 / 2.0;
    let mut pb = PathBuilder::new();
    if collapsed {
        pb.move_to(cx - 2.5, cy - 4.5);
        pb.line_to(cx + 2.5, cy);
        pb.line_to(cx - 2.5, cy + 4.5);
    } else {
        pb.move_to(cx - 4.5, cy - 2.0);
        pb.line_to(cx, cy + 2.5);
        pb.line_to(cx + 4.5, cy - 2.0);
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        paint.set_color(Color::from_rgba8(rgb[0], rgb[1], rgb[2], 210));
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
    paint.set_color(Color::from_rgba8(rgb[0], rgb[1], rgb[2], 200));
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

    // Try word-boundary split first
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

    // Character split fallback for long unbroken filenames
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
    use crate::model::{Category, GroupColor};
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
        };

        let state = RenderState {
            hover_zone: HitZone::Item(0),
            selected_index: Some(0),
            dragging_index: None,
            is_drag_target: true,
            drop_slot: Some(0),
            scroll_offset: 0,
            locked: false,
            editing_title: None,
        };

        let (w, h, bgra) = render_group(&group, &items, &mut icons, &fonts, &state);
        assert_eq!(w, 340);
        assert_eq!(h, 260);
        assert_eq!(bgra.len(), (w * h * 4) as usize);
        assert!(bgra.iter().any(|&b| b != 0));

        assert_eq!(hit_test(&group, 40, 16, 0, false), HitZone::Header);
        assert_eq!(hit_test(&group, w - 16, 16, 0, false), HitZone::CollapseButton);
        assert_eq!(hit_test(&group, w - 44, 16, 0, false), HitZone::MenuButton);
        assert_eq!(hit_test(&group, w - 4, h - 4, 0, false), HitZone::ResizeCorner);
        assert_eq!(hit_test(&group, 40, HEADER_HEIGHT + 30, 0, false), HitZone::Item(0));
    }
}

