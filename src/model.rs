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
            CollapseDirection::Up => "Fechar para cima (↑) / Abrir para baixo",
            CollapseDirection::Down => "Fechar para baixo (↓) / Abrir para cima",
            CollapseDirection::Left => "Fechar para esquerda (←) / Abrir para direita",
            CollapseDirection::Right => "Fechar para direita (→) / Abrir para esquerda",
            CollapseDirection::Center => "Fechar no centro (⤢) / Abrir do centro",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HeaderSide {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl HeaderSide {
    pub const ALL: [HeaderSide; 4] = [
        HeaderSide::Top,
        HeaderSide::Bottom,
        HeaderSide::Left,
        HeaderSide::Right,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            HeaderSide::Top => "Em cima (padrão)",
            HeaderSide::Bottom => "Embaixo (abre para cima)",
            HeaderSide::Left => "Na esquerda (abre para direita)",
            HeaderSide::Right => "Na direita (abre para esquerda)",
        }
    }

    pub fn is_vertical(&self) -> bool {
        matches!(self, HeaderSide::Left | HeaderSide::Right)
    }

    pub fn natural_collapse_direction(&self) -> CollapseDirection {
        match self {
            HeaderSide::Top => CollapseDirection::Up,
            HeaderSide::Bottom => CollapseDirection::Down,
            HeaderSide::Left => CollapseDirection::Left,
            HeaderSide::Right => CollapseDirection::Right,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HeaderLabelMode {
    #[default]
    IconAndName,
    IconOnly,
    NameOnly,
}

impl HeaderLabelMode {
    pub const ALL: [HeaderLabelMode; 3] = [
        HeaderLabelMode::IconAndName,
        HeaderLabelMode::IconOnly,
        HeaderLabelMode::NameOnly,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            HeaderLabelMode::IconAndName => "Ícone + Nome",
            HeaderLabelMode::IconOnly => "Só ícone (sem nome)",
            HeaderLabelMode::NameOnly => "Só nome (sem ícone)",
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

/// Recursive virtual folder nested inside a group (or inside another virtual folder).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualFolder {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub expanded: bool,
    #[serde(default)]
    pub custom_icon: Option<String>,
    #[serde(default)]
    pub items: Vec<String>,
    #[serde(default)]
    pub subfolders: Vec<VirtualFolder>,
}

impl VirtualFolder {
    pub fn total_entries(&self) -> usize {
        self.items.len() + self.subfolders.len()
    }

    fn sync_recursive(&mut self, valid_keys: &HashSet<&str>, assigned: &mut HashSet<String>) {
        let mut seen = HashSet::new();
        self.items.retain(|key| {
            let keep = valid_keys.contains(key.as_str())
                && !assigned.contains(key)
                && seen.insert(key.clone());
            if keep {
                assigned.insert(key.clone());
            }
            keep
        });
        for sf in &mut self.subfolders {
            sf.sync_recursive(valid_keys, assigned);
        }
    }

    fn sort_items_recursive(&mut self, item_map: &HashMap<String, DesktopItem>) {
        self.subfolders
            .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        self.items.sort_by(|a, b| {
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

    fn collect_all_items(&self, out: &mut Vec<String>) {
        out.extend(self.items.iter().cloned());
        for sf in &self.subfolders {
            sf.collect_all_items(out);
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
    pub subfolders: Vec<VirtualFolder>,
    #[serde(default)]
    pub auto_category: Option<Category>,
    #[serde(default)]
    pub collapse_direction: CollapseDirection,
    #[serde(default)]
    pub header_side: HeaderSide,
    #[serde(default)]
    pub header_label_mode: HeaderLabelMode,
    /// Custom "Before (Closed)" geometry `(x, y, width, height)` for Before/After animation.
    #[serde(default)]
    pub closed_rect: Option<(i32, i32, i32, i32)>,
    /// When true, locks the Before ↔ After animation geometry so accidental drags don't shift it.
    #[serde(default)]
    pub animation_locked: bool,
    #[serde(default)]
    pub show_all_icons: bool,
    #[serde(default)]
    pub custom_icon: Option<String>,
    #[serde(default)]
    pub style: GroupStyle,
}

impl Group {
    /// Returns `(subfolders, items)` at the requested nested `folder_path`.
    /// If any segment in `folder_path` no longer exists, returns `None`.
    pub fn entries_at<'a>(&'a self, folder_path: &[u64]) -> Option<(&'a [VirtualFolder], &'a [String])> {
        let mut cur_folders = self.subfolders.as_slice();
        let mut cur_items = self.items.as_slice();
        for &fid in folder_path {
            let found = cur_folders.iter().find(|f| f.id == fid)?;
            cur_folders = found.subfolders.as_slice();
            cur_items = found.items.as_slice();
        }
        Some((cur_folders, cur_items))
    }

    pub fn entries_at_mut<'a>(
        &'a mut self,
        folder_path: &[u64],
    ) -> Option<(&'a mut Vec<VirtualFolder>, &'a mut Vec<String>)> {
        if folder_path.is_empty() {
            return Some((&mut self.subfolders, &mut self.items));
        }
        let mut cur = self.subfolders.iter_mut().find(|f| f.id == folder_path[0])?;
        for &fid in &folder_path[1..] {
            cur = cur.subfolders.iter_mut().find(|f| f.id == fid)?;
        }
        Some((&mut cur.subfolders, &mut cur.items))
    }

    #[cfg(test)]
    pub fn current_folder_title(&self, folder_path: &[u64]) -> String {
        if folder_path.is_empty() {
            return self.title.clone();
        }
        let mut names = vec![self.title.clone()];
        let mut cur = self.subfolders.as_slice();
        for &fid in folder_path {
            if let Some(f) = cur.iter().find(|sf| sf.id == fid) {
                names.push(f.name.clone());
                cur = f.subfolders.as_slice();
            } else {
                break;
            }
        }
        if names.len() <= 2 {
            names.join(" › ")
        } else {
            format!("{} › … › {}", names[0], names[names.len() - 1])
        }
    }
}

fn default_opacity() -> u8 {
    212
}

fn default_next_folder_id() -> u64 {
    1
}

pub const ALL_ICONS_GROUP_ID: u64 = 999_999;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutConfig {
    pub next_group_id: u64,
    #[serde(default = "default_next_folder_id")]
    pub next_folder_id: u64,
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
            next_folder_id: 1,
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
            let valid: HashSet<&str> = keys.iter().map(|s| s.as_str()).collect();
            let mut assigned = HashSet::new();
            let mut seen = HashSet::new();
            g.items.retain(|k| {
                let keep = valid.contains(k.as_str()) && seen.insert(k.clone());
                if keep {
                    assigned.insert(k.clone());
                }
                keep
            });
            for sf in &mut g.subfolders {
                sf.sync_recursive(&valid, &mut assigned);
            }
            for k in keys {
                if !assigned.contains(&k) {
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
                subfolders: Vec::new(),
                auto_category: None,
                collapse_direction: self.default_collapse_direction,
                header_side: HeaderSide::Top,
                header_label_mode: HeaderLabelMode::IconAndName,
                closed_rect: None,
                animation_locked: false,
                show_all_icons: true,
                custom_icon: None,
                style: GroupStyle::default(),
            });
        }
    }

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
            for sf in &mut group.subfolders {
                sf.sync_recursive(&valid_keys, &mut assigned);
            }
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
                subfolders: Vec::new(),
                auto_category: Some(cat),
                collapse_direction: self.default_collapse_direction,
                header_side: HeaderSide::Top,
                header_label_mode: HeaderLabelMode::IconAndName,
                closed_rect: None,
                animation_locked: false,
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
                    subfolders: Vec::new(),
                    auto_category: cat,
                    collapse_direction: self.default_collapse_direction,
                    header_side: HeaderSide::Top,
                    header_label_mode: HeaderLabelMode::IconAndName,
                    closed_rect: None,
                    animation_locked: false,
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
            subfolders: Vec::new(),
            auto_category: None,
            collapse_direction: self.default_collapse_direction,
            header_side: HeaderSide::Top,
            header_label_mode: HeaderLabelMode::IconAndName,
            closed_rect: None,
            animation_locked: false,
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
        let mut rescued = removed.items;
        for sf in &removed.subfolders {
            sf.collect_all_items(&mut rescued);
        }
        if let Some(first) = self.groups.first_mut() {
            for item in rescued {
                if !first.items.contains(&item) {
                    first.items.push(item);
                }
            }
        }
        true
    }

    // --- Nested Virtual Folder Operations ---

    pub fn create_subfolder(
        &mut self,
        group_id: u64,
        folder_path: &[u64],
        name: String,
    ) -> Option<u64> {
        let new_id = self.next_folder_id;
        self.next_folder_id += 1;
        let group = self.get_group_mut(group_id)?;
        let (subfolders, _) = group.entries_at_mut(folder_path)?;
        subfolders.push(VirtualFolder {
            id: new_id,
            name,
            expanded: true,
            custom_icon: None,
            items: Vec::new(),
            subfolders: Vec::new(),
        });
        Some(new_id)
    }

    pub fn toggle_subfolder_expanded(
        &mut self,
        group_id: u64,
        parent_path: &[u64],
        folder_id: u64,
    ) -> Option<bool> {
        let group = self.get_group_mut(group_id)?;
        let (subfolders, _) = group.entries_at_mut(parent_path)?;
        let sf = subfolders.iter_mut().find(|f| f.id == folder_id)?;
        sf.expanded = !sf.expanded;
        Some(sf.expanded)
    }

    pub fn set_subfolder_expanded(
        &mut self,
        group_id: u64,
        parent_path: &[u64],
        folder_id: u64,
        expanded: bool,
    ) -> bool {
        let Some(group) = self.get_group_mut(group_id) else {
            return false;
        };
        let Some((subfolders, _)) = group.entries_at_mut(parent_path) else {
            return false;
        };
        if let Some(sf) = subfolders.iter_mut().find(|f| f.id == folder_id) {
            sf.expanded = expanded;
            return true;
        }
        false
    }

    pub fn rename_subfolder(
        &mut self,
        group_id: u64,
        folder_path: &[u64],
        folder_id: u64,
        new_name: String,
    ) -> bool {
        let Some(group) = self.get_group_mut(group_id) else {
            return false;
        };
        let Some((subfolders, _)) = group.entries_at_mut(folder_path) else {
            return false;
        };
        if let Some(sf) = subfolders.iter_mut().find(|f| f.id == folder_id) {
            sf.name = new_name;
            return true;
        }
        false
    }

    pub fn set_subfolder_icon(
        &mut self,
        group_id: u64,
        folder_path: &[u64],
        folder_id: u64,
        icon: Option<String>,
    ) -> bool {
        let Some(group) = self.get_group_mut(group_id) else {
            return false;
        };
        let Some((subfolders, _)) = group.entries_at_mut(folder_path) else {
            return false;
        };
        if let Some(sf) = subfolders.iter_mut().find(|f| f.id == folder_id) {
            sf.custom_icon = icon;
            return true;
        }
        false
    }

    /// Deletes a subfolder and safely moves its child items and subfolders up into its parent.
    pub fn delete_subfolder(
        &mut self,
        group_id: u64,
        folder_path: &[u64],
        folder_id: u64,
    ) -> bool {
        let Some(group) = self.get_group_mut(group_id) else {
            return false;
        };
        let Some((subfolders, parent_items)) = group.entries_at_mut(folder_path) else {
            return false;
        };
        let Some(pos) = subfolders.iter().position(|f| f.id == folder_id) else {
            return false;
        };
        let removed = subfolders.remove(pos);
        for item in removed.items {
            if !parent_items.contains(&item) {
                parent_items.push(item);
            }
        }
        for child_sf in removed.subfolders {
            subfolders.push(child_sf);
        }
        true
    }

    /// Moves an item between any `(group_id, folder_path)` pair (including nesting into subfolders!).
    pub fn move_item_nested(
        &mut self,
        item_key: &str,
        from_group_id: u64,
        from_path: &[u64],
        to_group_id: u64,
        to_path: &[u64],
        insert_index: Option<usize>,
    ) -> bool {
        if from_group_id == to_group_id && from_path == to_path {
            let Some(group) = self.get_group_mut(from_group_id) else {
                return false;
            };
            let Some((_, items)) = group.entries_at_mut(from_path) else {
                return false;
            };
            let Some(old_idx) = items.iter().position(|k| k == item_key) else {
                return false;
            };
            let target = insert_index
                .unwrap_or(items.len().saturating_sub(1))
                .min(items.len().saturating_sub(1));
            if old_idx == target {
                return false;
            }
            let item = items.remove(old_idx);
            let adjusted = target.min(items.len());
            items.insert(adjusted, item);
            return true;
        }

        let mut extracted = None;
        if let Some(src_g) = self.get_group_mut(from_group_id) {
            if let Some((_, src_items)) = src_g.entries_at_mut(from_path) {
                if let Some(pos) = src_items.iter().position(|k| k == item_key) {
                    extracted = Some(src_items.remove(pos));
                }
            }
        }

        let Some(item) = extracted else {
            return false;
        };

        if let Some(dst_g) = self.get_group_mut(to_group_id) {
            if let Some((_, dst_items)) = dst_g.entries_at_mut(to_path) {
                if !dst_items.contains(&item) {
                    let idx = insert_index.unwrap_or(dst_items.len()).min(dst_items.len());
                    dst_items.insert(idx, item);
                }
                return true;
            }
        }
        // Rollback if destination path vanished
        if let Some(src_g) = self.get_group_mut(from_group_id) {
            if let Some((_, src_items)) = src_g.entries_at_mut(from_path) {
                src_items.push(item_key.to_string());
            }
        }
        false
    }

    /// Moves a virtual subfolder into another folder path or group (preventing cycles).
    pub fn move_subfolder_nested(
        &mut self,
        folder_id: u64,
        from_group_id: u64,
        from_path: &[u64],
        to_group_id: u64,
        to_path: &[u64],
    ) -> bool {
        // Prevent moving a folder into itself or its own descendant
        if from_group_id == to_group_id && to_path.contains(&folder_id) {
            return false;
        }
        if from_group_id == to_group_id && from_path == to_path {
            return false;
        }

        let mut extracted = None;
        if let Some(src_g) = self.get_group_mut(from_group_id) {
            if let Some((src_folders, _)) = src_g.entries_at_mut(from_path) {
                if let Some(pos) = src_folders.iter().position(|f| f.id == folder_id) {
                    extracted = Some(src_folders.remove(pos));
                }
            }
        }

        let Some(folder) = extracted else {
            return false;
        };

        if let Some(dst_g) = self.get_group_mut(to_group_id) {
            if let Some((dst_folders, _)) = dst_g.entries_at_mut(to_path) {
                dst_folders.push(folder);
                return true;
            }
        }
        false
    }

    pub fn sort_folder(
        &mut self,
        group_id: u64,
        folder_path: &[u64],
        item_map: &HashMap<String, DesktopItem>,
    ) {
        if let Some(group) = self.get_group_mut(group_id) {
            if let Some((subfolders, items)) = group.entries_at_mut(folder_path) {
                subfolders.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                items.sort_by(|a, b| {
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
                for sf in subfolders.iter_mut() {
                    sf.sort_items_recursive(item_map);
                }
            }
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
    fn nested_subfolders_move_and_sync_cleanly() {
        let items = vec![
            fake_item("Steam", "lnk", false),
            fake_item("Minecraft", "lnk", false),
            fake_item("Notas", "txt", false),
        ];
        let mut cfg = LayoutConfig {
            next_group_id: 1,
            next_folder_id: 1,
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
        let g1 = cfg.groups[0].id;

        // Create nested folders: Jogos -> RPG
        let f_jogos = cfg.create_subfolder(g1, &[], "Jogos".into()).unwrap();
        let f_rpg = cfg.create_subfolder(g1, &[f_jogos], "RPG".into()).unwrap();

        // Move Steam into Jogos -> RPG
        let steam_key = items[0].key.clone();
        assert!(cfg.move_item_nested(&steam_key, g1, &[], g1, &[f_jogos, f_rpg], None));

        // Verify breadcrumb and item placement
        let grp = cfg.get_group(g1).unwrap();
        assert_eq!(grp.entries_at(&[f_jogos, f_rpg]).unwrap().1, &[steam_key.clone()]);
        assert!(grp.current_folder_title(&[f_jogos, f_rpg]).contains("RPG"));

        // Sync must preserve nested item without duplicating it at root
        cfg.sync_with_desktop(&items, (0, 0, 1920, 1040));
        let grp = cfg.get_group(g1).unwrap();
        assert!(!grp.items.contains(&steam_key));
        assert_eq!(grp.entries_at(&[f_jogos, f_rpg]).unwrap().1.len(), 1);

        // Deleting subfolder rescues its items to parent
        assert!(cfg.delete_subfolder(g1, &[f_jogos], f_rpg));
        let grp = cfg.get_group(g1).unwrap();
        assert_eq!(grp.entries_at(&[f_jogos]).unwrap().1, &[steam_key]);
    }
}
