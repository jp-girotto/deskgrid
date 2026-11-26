use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupColor {
    Slate,
    Ocean,
    Violet,
    Emerald,
    Amber,
    Rose,
    Cyan,
    Frost,
    Transparent,
}

impl GroupColor {
    pub const ALL: [GroupColor; 9] = [
        GroupColor::Slate,
        GroupColor::Ocean,
        GroupColor::Violet,
        GroupColor::Emerald,
        GroupColor::Amber,
        GroupColor::Rose,
        GroupColor::Cyan,
        GroupColor::Frost,
        GroupColor::Transparent,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            GroupColor::Slate => "Grafite Escuro",
            GroupColor::Ocean => "Azul Oceano",
            GroupColor::Violet => "Roxo Violeta",
            GroupColor::Emerald => "Verde Esmeralda",
            GroupColor::Amber => "Âmbar Dourado",
            GroupColor::Rose => "Rosa Rubi",
            GroupColor::Cyan => "Ciano Gelo",
            GroupColor::Frost => "Claro Translúcido",
            GroupColor::Transparent => "Sem cor (Transparente)",
        }
    }

    /// Returns (body_rgb, header_rgb, accent_rgb, text_rgb, subtext_rgb)
    pub fn palette(&self) -> ([u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3]) {
        match self {
            GroupColor::Slate => (
                [22, 25, 32],
                [30, 34, 44],
                [110, 145, 255],
                [242, 245, 252],
                [168, 176, 194],
            ),
            GroupColor::Ocean => (
                [16, 28, 44],
                [22, 42, 68],
                [66, 165, 245],
                [240, 248, 255],
                [162, 194, 224],
            ),
            GroupColor::Violet => (
                [28, 20, 44],
                [44, 30, 68],
                [167, 118, 255],
                [246, 242, 255],
                [190, 175, 220],
            ),
            GroupColor::Emerald => (
                [16, 34, 28],
                [22, 50, 40],
                [52, 211, 153],
                [238, 252, 246],
                [160, 210, 192],
            ),
            GroupColor::Amber => (
                [38, 28, 16],
                [56, 40, 20],
                [251, 191, 36],
                [255, 249, 236],
                [222, 198, 156],
            ),
            GroupColor::Rose => (
                [40, 18, 28],
                [60, 26, 40],
                [251, 113, 133],
                [255, 242, 246],
                [224, 176, 190],
            ),
            GroupColor::Cyan => (
                [15, 34, 40],
                [22, 50, 58],
                [34, 211, 238],
                [238, 252, 255],
                [162, 208, 218],
            ),
            GroupColor::Frost => (
                [238, 242, 248],
                [222, 228, 238],
                [59, 130, 246],
                [24, 28, 36],
                [84, 92, 108],
            ),
            GroupColor::Transparent => (
                [18, 20, 28],
                [24, 28, 38],
                [110, 168, 254],
                [250, 252, 255],
                [200, 210, 226],
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CollapseDirection {
    #[default]
    Up,
    Down,
    Left,
    Right,
    Center,
}

impl CollapseDirection {
    pub const ALL: [CollapseDirection; 5] = [
        CollapseDirection::Up,
        CollapseDirection::Down,
        CollapseDirection::Left,
        CollapseDirection::Right,
        CollapseDirection::Center,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            CollapseDirection::Up => "Para cima (↑)",
            CollapseDirection::Down => "Para baixo (↓)",
            CollapseDirection::Left => "Para a esquerda (←)",
            CollapseDirection::Right => "Para a direita (→)",
            CollapseDirection::Center => "Centro / Zoom (⤢)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AnimationSpeed {
    Instant,
    Fast,
    #[default]
    Smooth,
    Slow,
}

impl AnimationSpeed {
    pub const ALL: [AnimationSpeed; 4] = [
        AnimationSpeed::Instant,
        AnimationSpeed::Fast,
        AnimationSpeed::Smooth,
        AnimationSpeed::Slow,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            AnimationSpeed::Instant => "Instantânea (sem animação)",
            AnimationSpeed::Fast => "Rápida (150 ms)",
            AnimationSpeed::Smooth => "Suave (260 ms)",
            AnimationSpeed::Slow => "Lenta (420 ms)",
        }
    }

    pub fn duration_ms(&self) -> f32 {
        match self {
            AnimationSpeed::Instant => 0.0,
            AnimationSpeed::Fast => 150.0,
            AnimationSpeed::Smooth => 260.0,
            AnimationSpeed::Slow => 420.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HeaderMode {
    #[default]
    Always,
    Hover,
    Transparent,
}

impl HeaderMode {
    pub const ALL: [HeaderMode; 3] = [
        HeaderMode::Always,
        HeaderMode::Hover,
        HeaderMode::Transparent,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            HeaderMode::Always => "Sempre visível",
            HeaderMode::Hover => "Mostrar ao passar o mouse",
            HeaderMode::Transparent => "Cabeçalho sem fundo",
        }
    }
}

/// CSS-like per-group style overrides (editable via right-click menus or style.css).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GroupStyle {
    #[serde(default)]
    pub background: Option<[u8; 4]>,
    #[serde(default)]
    pub header_background: Option<[u8; 4]>,
    #[serde(default)]
    pub border_color: Option<[u8; 4]>,
    #[serde(default)]
    pub border_width: Option<f32>,
    #[serde(default)]
    pub border_radius: Option<f32>,
    #[serde(default)]
    pub accent_color: Option<[u8; 4]>,
    #[serde(default)]
    pub text_color: Option<[u8; 4]>,
    #[serde(default)]
    pub subtext_color: Option<[u8; 4]>,
    #[serde(default)]
    pub opacity: Option<f32>,
    #[serde(default)]
    pub padding: Option<i32>,
    #[serde(default)]
    pub icon_size: Option<i32>,
    #[serde(default)]
    pub font_size: Option<f32>,
    #[serde(default)]
    pub header_mode: Option<HeaderMode>,
    #[serde(default)]
    pub show_count_badge: Option<bool>,
    #[serde(default)]
    pub show_accent_pill: Option<bool>,
    #[serde(default)]
    pub text_shadow: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    Apps,
    Folders,
    Documents,
    Media,
    Other,
}

impl Category {
    pub fn default_title(&self) -> &'static str {
        match self {
            Category::Apps => "Aplicativos & Jogos",
            Category::Folders => "Pastas",
            Category::Documents => "Documentos",
            Category::Media => "Imagens & Mídia",
            Category::Other => "Outros",
        }
    }

    pub fn default_color(&self) -> GroupColor {
        match self {
            Category::Apps => GroupColor::Ocean,
            Category::Folders => GroupColor::Amber,
            Category::Documents => GroupColor::Emerald,
            Category::Media => GroupColor::Violet,
            Category::Other => GroupColor::Slate,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DesktopItem {
    pub path: PathBuf,
    pub key: String,
    pub name: String,
    pub is_dir: bool,
    pub extension: String,
}

impl DesktopItem {
    pub fn normalize_key(path: &Path) -> String {
        path.to_string_lossy().to_lowercase()
    }

    pub fn category(&self) -> Category {
        if self.is_dir {
            return Category::Folders;
        }
        match self.extension.as_str() {
            "lnk" | "url" | "exe" | "msi" | "bat" | "cmd" | "ps1" | "appref-ms" => Category::Apps,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "rtf"
            | "csv" | "odt" | "ods" | "epub" | "json" | "xml" | "yaml" | "yml" | "toml" => {
                Category::Documents
            }
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "mp4" | "mkv"
            | "avi" | "mov" | "webm" | "mp3" | "wav" | "flac" | "ogg" | "psd" | "ai" => {
                Category::Media
            }
            _ => Category::Other,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: u64,
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub collapsed: bool,
    pub color: GroupColor,
    #[serde(default = "default_opacity")]
    pub opacity: u8,
    pub items: Vec<String>,
    #[serde(default)]
    pub auto_category: Option<Category>,
    #[serde(default)]
    pub collapse_direction: CollapseDirection,
    #[serde(default)]
    pub show_all_icons: bool,
    #[serde(default)]
    pub custom_icon: Option<String>,
    #[serde(default)]
    pub style: GroupStyle,
}

fn default_opacity() -> u8 {
    212
}

pub const ALL_ICONS_GROUP_ID: u64 = 999_999;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutConfig {
    pub next_group_id: u64,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "default_true")]
    pub pin_to_desktop: bool,
    #[serde(default = "default_true")]
    pub snap_to_grid: bool,
    #[serde(default)]
    pub animation_speed: AnimationSpeed,
    #[serde(default)]
    pub default_collapse_direction: CollapseDirection,
    #[serde(default)]
    pub show_all_mode: bool,
    #[serde(default)]
    pub all_icons_group: Option<Group>,
    #[serde(default)]
    pub custom_icons: HashMap<String, String>,
    #[serde(default)]
    pub custom_tray_icon: Option<String>,
    pub groups: Vec<Group>,
}

fn default_true() -> bool {
    true
}

impl LayoutConfig {
    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("DeskGrid")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("layout.json")
    }

    pub fn css_path() -> PathBuf {
        Self::config_dir().join("style.css")
    }

    pub fn load_or_create(items: &[DesktopItem], work_area: (i32, i32, i32, i32)) -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<LayoutConfig>(&raw) {
                if !cfg.groups.is_empty() {
                    cfg.sync_with_desktop(items, work_area);
                    let _ = cfg.save();
                    return cfg;
                }
            }
        }

        let mut cfg = LayoutConfig {
            next_group_id: 1,
            locked: false,
            pin_to_desktop: true,
            snap_to_grid: true,
            animation_speed: AnimationSpeed::Smooth,
            default_collapse_direction: CollapseDirection::Up,
            show_all_mode: false,
            all_icons_group: None,
            custom_icons: HashMap::new(),
            custom_tray_icon: None,
            groups: Vec::new(),
        };
        cfg.auto_organize(items, work_area);
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = Self::config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Falha ao criar pasta de config: {e}"))?;
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Falha ao serializar config: {e}"))?;
        fs::write(Self::config_path(), data)
            .map_err(|e| format!("Falha ao salvar config: {e}"))?;
        Ok(())
    }

    pub fn ensure_all_icons_group(
        &mut self,
        items: &[DesktopItem],
        work_area: (i32, i32, i32, i32),
    ) {
        let (wa_left, wa_top, wa_right, wa_bottom) = work_area;
        let wa_w = (wa_right - wa_left).max(800);
        let wa_h = (wa_bottom - wa_top).max(600);
        let keys: Vec<String> = items.iter().map(|i| i.key.clone()).collect();

        if let Some(ref mut g) = self.all_icons_group {
            // Preserve user ordering for items that still exist, append new items
            let valid: HashSet<&str> = keys.iter().map(|s| s.as_str()).collect();
            g.items.retain(|k| valid.contains(k.as_str()));
            let existing: HashSet<String> = g.items.iter().cloned().collect();
            for k in keys {
                if !existing.contains(&k) {
                    g.items.push(k);
                }
            }
        } else {
            let w = (wa_w - 64).clamp(480, 1120);
            let h = (wa_h - 80).clamp(320, 760);
            self.all_icons_group = Some(Group {
                id: ALL_ICONS_GROUP_ID,
                title: "Todos os Ícones".to_string(),
                x: wa_left + 32,
                y: wa_top + 28,
                width: w,
                height: h,
                collapsed: false,
                color: GroupColor::Slate,
                opacity: default_opacity(),
                items: keys,
                auto_category: None,
                collapse_direction: self.default_collapse_direction,
                show_all_icons: true,
                custom_icon: None,
                style: GroupStyle::default(),
            });
        }
    }

    /// Returns the currently displayed groups (either all custom groups or the unified All Icons group).
    pub fn active_groups(&self) -> Vec<&Group> {
        if self.show_all_mode {
            self.all_icons_group.iter().collect()
        } else {
            self.groups.iter().collect()
        }
    }

    pub fn sync_with_desktop(&mut self, items: &[DesktopItem], work_area: (i32, i32, i32, i32)) {
        let valid_keys: HashSet<&str> = items.iter().map(|i| i.key.as_str()).collect();
        let mut assigned: HashSet<String> = HashSet::new();

        for group in &mut self.groups {
            let mut seen_in_group = HashSet::new();
            group.items.retain(|key| {
                let keep = valid_keys.contains(key.as_str())
                    && !assigned.contains(key)
                    && seen_in_group.insert(key.clone());
                if keep {
                    assigned.insert(key.clone());
                }
                keep
            });
        }

        if self.groups.is_empty() {
            self.auto_organize(items, work_area);
        } else {
            for item in items {
                if assigned.contains(&item.key) {
                    continue;
                }
                let cat = item.category();
                if let Some(target) = self
                    .groups
                    .iter_mut()
                    .find(|g| g.auto_category == Some(cat))
                {
                    target.items.push(item.key.clone());
                } else if let Some(target) = self
                    .groups
                    .iter_mut()
                    .find(|g| g.auto_category == Some(Category::Other))
                {
                    target.items.push(item.key.clone());
                } else if let Some(first) = self.groups.first_mut() {
                    first.items.push(item.key.clone());
                }
                assigned.insert(item.key.clone());
            }
        }

        if self.show_all_mode || self.all_icons_group.is_some() {
            self.ensure_all_icons_group(items, work_area);
        }
    }

    pub fn auto_organize(&mut self, items: &[DesktopItem], work_area: (i32, i32, i32, i32)) {
        let (wa_left, wa_top, wa_right, wa_bottom) = work_area;
        let wa_w = (wa_right - wa_left).max(800);
        let wa_h = (wa_bottom - wa_top).max(600);

        let order = [
            Category::Apps,
            Category::Folders,
            Category::Documents,
            Category::Media,
            Category::Other,
        ];

        let mut buckets: HashMap<Category, Vec<String>> = HashMap::new();
        for item in items {
            buckets
                .entry(item.category())
                .or_default()
                .push(item.key.clone());
        }

        let mut new_groups = Vec::new();
        let margin = 24;
        let gap = 18;
        let default_w = 340;
        let default_h = 270;
        let cols = ((wa_w - margin * 2 + gap) / (default_w + gap)).clamp(1, 4);

        let mut idx = 0i32;
        for cat in order {
            let list = buckets.remove(&cat).unwrap_or_default();
            if list.is_empty() {
                continue;
            }
            let col = idx % cols;
            let row = idx / cols;
            let x = wa_left + margin + col * (default_w + gap);
            let y = wa_top + margin + row * (default_h + gap);
            let h = default_h.min(wa_h - margin * 2);

            let id = self.next_group_id;
            self.next_group_id += 1;
            new_groups.push(Group {
                id,
                title: cat.default_title().to_string(),
                x,
                y,
                width: default_w,
                height: h,
                collapsed: false,
                color: cat.default_color(),
                opacity: default_opacity(),
                items: list,
                auto_category: Some(cat),
                collapse_direction: self.default_collapse_direction,
                show_all_icons: false,
                custom_icon: None,
                style: GroupStyle::default(),
            });
            idx += 1;
        }

        if new_groups.is_empty() {
            for (i, (title, color, cat)) in [
                ("Aplicativos", GroupColor::Ocean, Some(Category::Apps)),
                ("Documentos", GroupColor::Emerald, Some(Category::Documents)),
            ]
            .into_iter()
            .enumerate()
            {
                let id = self.next_group_id;
                self.next_group_id += 1;
                new_groups.push(Group {
                    id,
                    title: title.to_string(),
                    x: wa_left + margin + (i as i32) * (default_w + gap),
                    y: wa_top + margin,
                    width: default_w,
                    height: default_h,
                    collapsed: false,
                    color,
                    opacity: default_opacity(),
                    items: Vec::new(),
                    auto_category: cat,
                    collapse_direction: self.default_collapse_direction,
                    show_all_icons: false,
                    custom_icon: None,
                    style: GroupStyle::default(),
                });
            }
        }

        self.groups = new_groups;
    }

    pub fn add_group(&mut self, title: String, work_area: (i32, i32, i32, i32)) -> u64 {
        let (wa_left, wa_top, wa_right, wa_bottom) = work_area;
        let offset = ((self.groups.len() as i32) % 6) * 32;
        let width = 330;
        let height = 250;
        let x = (wa_left + 48 + offset).min((wa_right - width - 16).max(wa_left));
        let y = (wa_top + 48 + offset).min((wa_bottom - height - 16).max(wa_top));
        let color = GroupColor::ALL[self.groups.len() % 8];

        let id = self.next_group_id;
        self.next_group_id += 1;
        self.groups.push(Group {
            id,
            title,
            x,
            y,
            width,
            height,
            collapsed: false,
            color,
            opacity: default_opacity(),
            items: Vec::new(),
            auto_category: None,
            collapse_direction: self.default_collapse_direction,
            show_all_icons: false,
            custom_icon: None,
            style: GroupStyle::default(),
        });
        id
    }

    pub fn delete_group(&mut self, group_id: u64) -> bool {
        if group_id == ALL_ICONS_GROUP_ID || self.groups.len() <= 1 {
            return false;
        }
        let Some(pos) = self.groups.iter().position(|g| g.id == group_id) else {
            return false;
        };
        let removed = self.groups.remove(pos);
        if let Some(first) = self.groups.first_mut() {
            for item in removed.items {
                if !first.items.contains(&item) {
                    first.items.push(item);
                }
            }
        }
        true
    }

    pub fn move_item(
        &mut self,
        item_key: &str,
        from_group_id: u64,
        to_group_id: u64,
        insert_index: Option<usize>,
    ) -> bool {
        if from_group_id == to_group_id {
            let Some(group) = self.get_group_mut(from_group_id) else {
                return false;
            };
            let Some(old_idx) = group.items.iter().position(|k| k == item_key) else {
                return false;
            };
            let target = insert_index
                .unwrap_or(group.items.len().saturating_sub(1))
                .min(group.items.len().saturating_sub(1));
            if old_idx == target {
                return false;
            }
            let item = group.items.remove(old_idx);
            let adjusted = target.min(group.items.len());
            group.items.insert(adjusted, item);
            return true;
        }

        let mut extracted = None;
        if let Some(src) = self.get_group_mut(from_group_id) {
            if let Some(pos) = src.items.iter().position(|k| k == item_key) {
                extracted = Some(src.items.remove(pos));
            }
        }

        let Some(item) = extracted else {
            return false;
        };

        if let Some(dst) = self.get_group_mut(to_group_id) {
            if !dst.items.contains(&item) {
                let idx = insert_index.unwrap_or(dst.items.len()).min(dst.items.len());
                dst.items.insert(idx, item);
            }
            return true;
        }
        false
    }

    pub fn sort_group(&mut self, group_id: u64, item_map: &HashMap<String, DesktopItem>) {
        if let Some(group) = self.get_group_mut(group_id) {
            group.items.sort_by(|a, b| {
                let na = item_map
                    .get(a)
                    .map(|i| i.name.to_lowercase())
                    .unwrap_or_else(|| a.clone());
                let nb = item_map
                    .get(b)
                    .map(|i| i.name.to_lowercase())
                    .unwrap_or_else(|| b.clone());
                na.cmp(&nb)
            });
        }
    }

    pub fn get_group(&self, group_id: u64) -> Option<&Group> {
        if group_id == ALL_ICONS_GROUP_ID {
            return self.all_icons_group.as_ref();
        }
        self.groups.iter().find(|g| g.id == group_id)
    }

    pub fn get_group_mut(&mut self, group_id: u64) -> Option<&mut Group> {
        if group_id == ALL_ICONS_GROUP_ID {
            return self.all_icons_group.as_mut();
        }
        self.groups.iter_mut().find(|g| g.id == group_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_item(name: &str, ext: &str, is_dir: bool) -> DesktopItem {
        let path = PathBuf::from(format!("C:\\Users\\Test\\Desktop\\{name}.{ext}"));
        DesktopItem {
            key: DesktopItem::normalize_key(&path),
            path,
            name: name.to_string(),
            is_dir,
            extension: ext.to_string(),
        }
    }

    #[test]
    fn categorizes_items_correctly() {
        assert_eq!(fake_item("Chrome", "lnk", false).category(), Category::Apps);
        assert_eq!(fake_item("Projetos", "", true).category(), Category::Folders);
        assert_eq!(
            fake_item("Relatorio", "pdf", false).category(),
            Category::Documents
        );
        assert_eq!(fake_item("Foto", "png", false).category(), Category::Media);
        assert_eq!(fake_item("Backup", "zip", false).category(), Category::Other);
    }

    #[test]
    fn auto_organize_and_move_between_groups() {
        let items = vec![
            fake_item("Chrome", "lnk", false),
            fake_item("Notas", "txt", false),
        ];
        let mut cfg = LayoutConfig {
            next_group_id: 1,
            locked: false,
            pin_to_desktop: true,
            snap_to_grid: true,
            animation_speed: AnimationSpeed::Smooth,
            default_collapse_direction: CollapseDirection::Up,
            show_all_mode: false,
            all_icons_group: None,
            custom_icons: HashMap::new(),
            custom_tray_icon: None,
            groups: Vec::new(),
        };
        cfg.auto_organize(&items, (0, 0, 1920, 1040));
        assert_eq!(cfg.groups.len(), 2);

        let g1 = cfg.groups[0].id;
        let g2 = cfg.groups[1].id;
        let key = items[0].key.clone();
        assert!(cfg.move_item(&key, g1, g2, Some(0)));
        assert!(cfg.groups[0].items.is_empty());
        assert_eq!(cfg.groups[1].items.len(), 2);
        assert_eq!(cfg.groups[1].items[0], key);
    }
}
