use crate::model::{Group, GroupColor, GroupStyle, HeaderMode};
use std::fs;
use std::path::Path;

/// Fully resolved visual style for rendering a single group window.
#[derive(Debug, Clone)]
pub struct ResolvedStyle {
    pub background: [u8; 4],
    pub header_background: [u8; 4],
    pub border_color: [u8; 4],
    pub border_width: f32,
    pub border_radius: f32,
    pub accent_color: [u8; 4],
    pub text_color: [u8; 4],
    pub subtext_color: [u8; 4],
    pub padding: i32,
    pub icon_size: i32,
    pub font_size: f32,
    pub header_mode: HeaderMode,
    pub show_count_badge: bool,
    pub show_accent_pill: bool,
    pub text_shadow: bool,
    pub is_light: bool,
}

#[derive(Debug, Clone)]
enum Selector {
    All,
    GroupId(u64),
    GroupTitle(String),
}

#[derive(Debug, Clone)]
struct CssRule {
    selector: Selector,
    style: GroupStyle,
}

#[derive(Debug, Clone, Default)]
pub struct StyleSheet {
    rules: Vec<CssRule>,
}

impl StyleSheet {
    pub fn load_or_create(path: &Path) -> Self {
        if !path.exists() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, DEFAULT_CSS_TEMPLATE);
        }
        match fs::read_to_string(path) {
            Ok(raw) => Self::parse(&raw),
            Err(_) => Self::default(),
        }
    }

    pub fn parse(input: &str) -> Self {
        let stripped = strip_comments(input);
        let mut rules = Vec::new();

        let mut rest = stripped.as_str();
        while let Some(open_idx) = rest.find('{') {
            let sel_raw = rest[..open_idx].trim();
            let after_open = &rest[open_idx + 1..];
            let Some(close_idx) = after_open.find('}') else {
                break;
            };
            let body = &after_open[..close_idx];
            rest = &after_open[close_idx + 1..];

            let parsed_style = parse_declarations(body);
            for single_sel in sel_raw.split(',') {
                if let Some(selector) = parse_selector(single_sel.trim()) {
                    rules.push(CssRule {
                        selector,
                        style: parsed_style.clone(),
                    });
                }
            }
        }

        Self { rules }
    }

    pub fn resolve_for_group(&self, group: &Group) -> ResolvedStyle {
        let (body_rgb, header_rgb, accent_rgb, text_rgb, subtext_rgb) = group.color.palette();
        let is_light = group.color == GroupColor::Frost;
        let is_transparent_preset = group.color == GroupColor::Transparent;

        let base_body_alpha = if is_transparent_preset {
            0
        } else {
            group.opacity
        };
        let base_header_alpha = if is_transparent_preset {
            0
        } else if group.opacity == 0 {
            0
        } else {
            group.opacity.saturating_add(18).min(252)
        };

        let mut resolved = ResolvedStyle {
            background: [body_rgb[0], body_rgb[1], body_rgb[2], base_body_alpha],
            header_background: [header_rgb[0], header_rgb[1], header_rgb[2], base_header_alpha],
            border_color: if is_transparent_preset {
                [255, 255, 255, 0]
            } else if is_light {
                [120, 130, 150, 90]
            } else {
                [255, 255, 255, 42]
            },
            border_width: if is_transparent_preset { 0.0 } else { 1.0 },
            border_radius: 12.0,
            accent_color: [accent_rgb[0], accent_rgb[1], accent_rgb[2], 235],
            text_color: [text_rgb[0], text_rgb[1], text_rgb[2], 250],
            subtext_color: [subtext_rgb[0], subtext_rgb[1], subtext_rgb[2], 235],
            padding: 12,
            icon_size: 38,
            font_size: 11.5,
            header_mode: if is_transparent_preset {
                HeaderMode::Hover
            } else {
                HeaderMode::Always
            },
            show_count_badge: true,
            show_accent_pill: true,
            text_shadow: !is_light,
            is_light,
        };

        // 1. Apply per-group UI overrides
        apply_style_override(&mut resolved, &group.style);

        // 2. Apply global `.group` CSS rules
        for rule in &self.rules {
            if matches!(rule.selector, Selector::All) {
                apply_style_override(&mut resolved, &rule.style);
            }
        }

        // 3. Apply specific `#group-id` or `.group[title="..."]` CSS rules
        let title_lower = group.title.to_lowercase();
        for rule in &self.rules {
            let matches_specific = match &rule.selector {
                Selector::GroupId(id) => *id == group.id,
                Selector::GroupTitle(t) => t == &title_lower,
                Selector::All => false,
            };
            if matches_specific {
                apply_style_override(&mut resolved, &rule.style);
            }
        }

        // Keep light-theme text shadow heuristic sensible if custom light background was set
        if resolved.header_mode == HeaderMode::Transparent {
            resolved.header_background[3] = 0;
        }

        resolved
    }
}

fn apply_style_override(dst: &mut ResolvedStyle, src: &GroupStyle) {
    if let Some(bg) = src.background {
        dst.background = bg;
    }
    if let Some(hbg) = src.header_background {
        dst.header_background = hbg;
    }
    if let Some(bc) = src.border_color {
        dst.border_color = bc;
    }
    if let Some(bw) = src.border_width {
        dst.border_width = bw.clamp(0.0, 8.0);
    }
    if let Some(br) = src.border_radius {
        dst.border_radius = br.clamp(0.0, 32.0);
    }
    if let Some(ac) = src.accent_color {
        dst.accent_color = ac;
    }
    if let Some(tc) = src.text_color {
        dst.text_color = tc;
    }
    if let Some(sc) = src.subtext_color {
        dst.subtext_color = sc;
    }
    if let Some(op) = src.opacity {
        let f = op.clamp(0.0, 1.0);
        dst.background[3] = ((dst.background[3] as f32) * f).round() as u8;
        dst.header_background[3] = ((dst.header_background[3] as f32) * f).round() as u8;
    }
    if let Some(pad) = src.padding {
        dst.padding = pad.clamp(0, 32);
    }
    if let Some(sz) = src.icon_size {
        dst.icon_size = sz.clamp(24, 64);
    }
    if let Some(fs) = src.font_size {
        dst.font_size = fs.clamp(9.0, 18.0);
    }
    if let Some(hm) = src.header_mode {
        dst.header_mode = hm;
    }
    if let Some(badge) = src.show_count_badge {
        dst.show_count_badge = badge;
    }
    if let Some(pill) = src.show_accent_pill {
        dst.show_accent_pill = pill;
    }
    if let Some(shadow) = src.text_shadow {
        dst.text_shadow = shadow;
    }
}

fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn parse_selector(sel: &str) -> Option<Selector> {
    let s = sel.trim();
    if s.is_empty() {
        return None;
    }
    if s == ".group" || s == "*" || s == "group" {
        return Some(Selector::All);
    }
    if let Some(rest) = s.strip_prefix("#group-") {
        if let Ok(id) = rest.trim().parse::<u64>() {
            return Some(Selector::GroupId(id));
        }
    }
    if let Some(start) = s.find("[title=") {
        let after = &s[start + 7..];
        if let Some(end) = after.find(']') {
            let raw_title = after[..end].trim().trim_matches('"').trim_matches('\'');
            if !raw_title.is_empty() {
                return Some(Selector::GroupTitle(raw_title.to_lowercase()));
            }
        }
    }
    None
}

fn parse_declarations(body: &str) -> GroupStyle {
    let mut style = GroupStyle::default();
    for decl in body.split(';') {
        let decl = decl.trim();
        let Some((prop, val)) = decl.split_once(':') else {
            continue;
        };
        let prop = prop.trim().to_lowercase();
        let val = val.trim();
        if val.is_empty() {
            continue;
        }
        match prop.as_str() {
            "background" | "background-color" => {
                if let Some(c) = parse_color(val) {
                    style.background = Some(c);
                }
            }
            "header-background" | "header-background-color" => {
                if let Some(c) = parse_color(val) {
                    style.header_background = Some(c);
                }
            }
            "border-color" => {
                if let Some(c) = parse_color(val) {
                    style.border_color = Some(c);
                }
            }
            "border-width" => {
                if let Some(v) = parse_px(val) {
                    style.border_width = Some(v);
                }
            }
            "border-radius" => {
                if let Some(v) = parse_px(val) {
                    style.border_radius = Some(v);
                }
            }
            "accent-color" => {
                if let Some(c) = parse_color(val) {
                    style.accent_color = Some(c);
                }
            }
            "color" | "text-color" => {
                if let Some(c) = parse_color(val) {
                    style.text_color = Some(c);
                }
            }
            "subtext-color" => {
                if let Some(c) = parse_color(val) {
                    style.subtext_color = Some(c);
                }
            }
            "opacity" => {
                if let Some(v) = parse_alpha(val) {
                    style.opacity = Some(v);
                }
            }
            "padding" => {
                if let Some(v) = parse_px(val) {
                    style.padding = Some(v.round() as i32);
                }
            }
            "icon-size" => {
                if let Some(v) = parse_px(val) {
                    style.icon_size = Some(v.round() as i32);
                }
            }
            "font-size" => {
                if let Some(v) = parse_px(val) {
                    style.font_size = Some(v);
                }
            }
            "header-mode" => match val.to_lowercase().as_str() {
                "always" | "visible" => style.header_mode = Some(HeaderMode::Always),
                "hover" | "auto" => style.header_mode = Some(HeaderMode::Hover),
                "transparent" | "none" | "clear" => {
                    style.header_mode = Some(HeaderMode::Transparent)
                }
                _ => {}
            },
            "show-count-badge" => {
                if let Some(b) = parse_bool(val) {
                    style.show_count_badge = Some(b);
                }
            }
            "show-accent-pill" => {
                if let Some(b) = parse_bool(val) {
                    style.show_accent_pill = Some(b);
                }
            }
            "text-shadow" => {
                if let Some(b) = parse_bool(val) {
                    style.text_shadow = Some(b);
                }
            }
            _ => {}
        }
    }
    style
}

fn parse_px(val: &str) -> Option<f32> {
    let cleaned = val.trim().trim_end_matches("px").trim();
    cleaned.parse::<f32>().ok()
}

fn parse_alpha(val: &str) -> Option<f32> {
    let v = val.trim();
    if let Some(pct) = v.strip_suffix('%') {
        let n = pct.trim().parse::<f32>().ok()?;
        return Some((n / 100.0).clamp(0.0, 1.0));
    }
    let n = v.parse::<f32>().ok()?;
    if n > 1.0 {
        Some((n / 255.0).clamp(0.0, 1.0))
    } else {
        Some(n.clamp(0.0, 1.0))
    }
}

fn parse_bool(val: &str) -> Option<bool> {
    match val.trim().to_lowercase().as_str() {
        "true" | "1" | "yes" | "on" | "show" => Some(true),
        "false" | "0" | "no" | "off" | "none" | "hidden" => Some(false),
        _ => None,
    }
}

pub fn parse_color(val: &str) -> Option<[u8; 4]> {
    let s = val.trim().to_lowercase();
    if s == "transparent" || s == "none" {
        return Some([0, 0, 0, 0]);
    }
    if let Some(hex) = s.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some([r, g, b, 255])
            }
            4 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                let a = u8::from_str_radix(&hex[3..4], 16).ok()? * 17;
                Some([r, g, b, a])
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some([r, g, b, 255])
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some([r, g, b, a])
            }
            _ => None,
        };
    }

    if let Some(inner) = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))
        .and_then(|x| x.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() == 3 || parts.len() == 4 {
            let r = parts[0].parse::<f32>().ok()?.clamp(0.0, 255.0) as u8;
            let g = parts[1].parse::<f32>().ok()?.clamp(0.0, 255.0) as u8;
            let b = parts[2].parse::<f32>().ok()?.clamp(0.0, 255.0) as u8;
            let a = if parts.len() == 4 {
                (parse_alpha(parts[3])? * 255.0).round() as u8
            } else {
                255
            };
            return Some([r, g, b, a]);
        }
    }
    None
}

pub const DEFAULT_CSS_TEMPLATE: &str = r#"/*
 * DeskGrid — Personalização estilo CSS (com recarregamento automático!)
 *
 * Basta editar e SALVAR este arquivo para aplicar as mudanças na hora.
 *
 * Seletores suportados:
 *   .group                 -> aplica em todos os grupos
 *   #group-1               -> aplica apenas no grupo com ID 1
 *   .group[title="Pastas"] -> aplica no grupo com o título "Pastas"
 *
 * Propriedades suportadas:
 *   background:        transparent | #161920 | rgba(22, 25, 32, 0.75)
 *   header-background: transparent | rgba(30, 34, 44, 0.85)
 *   border-color:      transparent | rgba(255, 255, 255, 0.18)
 *   border-width:      0px .. 6px
 *   border-radius:     0px .. 32px
 *   accent-color:      #6e91ff
 *   color:             #f2f5fc
 *   subtext-color:     #a8b0c2
 *   opacity:           0.0 .. 1.0  (ou 0% .. 100%)
 *   padding:           0px .. 32px
 *   icon-size:         24px .. 64px
 *   font-size:         9px .. 18px
 *   header-mode:       always | hover | transparent
 *   show-count-badge:  true | false
 *   show-accent-pill:  true | false
 *   text-shadow:       true | false
 */

.group {
  /* Descomente as linhas abaixo para testar: */
  /* background: transparent; */
  /* header-background: transparent; */
  /* border-color: rgba(255, 255, 255, 0.20); */
  /* border-width: 1px; */
  /* border-radius: 14px; */
  /* opacity: 0.85; */
  /* icon-size: 40px; */
  /* header-mode: always; */
}

/* Exemplo para personalizar só um grupo específico pelo título:
.group[title="Aplicativos & Jogos"] {
  background: rgba(10, 14, 24, 0.45);
  border-color: rgba(96, 165, 250, 0.5);
  border-width: 1.5px;
  border-radius: 18px;
}
*/
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CollapseDirection;

    #[test]
    fn parses_css_rules_and_transparent_overrides() {
        let css = r#"
            /* Global rule */
            .group {
                background: transparent;
                border-radius: 18px;
                border-width: 0px;
                icon-size: 48px;
                header-mode: hover;
            }
            .group[title="Jogos"] {
                background: rgba(10, 20, 30, 0.5);
                accent-color: #ff5500;
            }
        "#;
        let sheet = StyleSheet::parse(css);
        let group = Group {
            id: 1,
            title: "Jogos".to_string(),
            x: 0,
            y: 0,
            width: 320,
            height: 240,
            collapsed: false,
            color: GroupColor::Slate,
            opacity: 212,
            items: vec![],
            subfolders: vec![],
            auto_category: None,
            collapse_direction: CollapseDirection::Up,
            header_side: crate::model::HeaderSide::Top,
            header_label_mode: crate::model::HeaderLabelMode::IconAndName,
            closed_rect: None,
            animation_locked: false,
            show_all_icons: false,
            custom_icon: None,
            style: GroupStyle::default(),
        };
        let resolved = sheet.resolve_for_group(&group);
        assert_eq!(resolved.background, [10, 20, 30, 128]);
        assert_eq!(resolved.border_radius, 18.0);
        assert_eq!(resolved.border_width, 0.0);
        assert_eq!(resolved.icon_size, 48);
        assert_eq!(resolved.header_mode, HeaderMode::Hover);
        assert_eq!(resolved.accent_color, [255, 85, 0, 255]);
    }
}
