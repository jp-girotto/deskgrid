use crate::model::{DesktopItem, LayoutConfig};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, IsWindowVisible, PostMessageW, SendMessageW,
    SystemParametersInfoW, SPI_GETWORKAREA, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WM_COMMAND,
};

pub fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn str_to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn desktop_directories() -> Vec<PathBuf> {
    let mut dirs_list = Vec::new();
    if let Some(user_desktop) = dirs::desktop_dir() {
        if user_desktop.exists() {
            dirs_list.push(user_desktop);
        }
    }
    let public_desktop = std::env::var_os("PUBLIC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"))
        .join("Desktop");
    if public_desktop.exists() && !dirs_list.iter().any(|p| p == &public_desktop) {
        dirs_list.push(public_desktop);
    }
    dirs_list
}

fn is_hidden_or_system(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
    if let Ok(meta) = fs::metadata(path) {
        let attrs = meta.file_attributes();
        return (attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)) != 0;
    }
    false
}

fn display_name_for(path: &Path, is_dir: bool) -> String {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());

    if !is_dir {
        let lower = file_name.to_lowercase();
        if lower.ends_with(".lnk") || lower.ends_with(".url") {
            let trim_len = file_name.len().saturating_sub(4);
            return file_name[..trim_len].to_string();
        }
    }
    file_name
}

pub fn scan_desktop() -> Vec<DesktopItem> {
    let mut items = Vec::new();
    let mut seen_keys = HashSet::new();

    for dir in desktop_directories() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = fname.to_lowercase();
            if lower == "desktop.ini" || lower == "thumbs.db" || lower.starts_with("~$") {
                continue;
            }
            if is_hidden_or_system(&path) {
                continue;
            }
            let key = DesktopItem::normalize_key(&path);
            if !seen_keys.insert(key.clone()) {
                continue;
            }
            let is_dir = path.is_dir();
            let extension = if is_dir {
                String::new()
            } else {
                path.extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default()
            };
            let name = display_name_for(&path, is_dir);
            items.push(DesktopItem {
                path,
                key,
                name,
                is_dir,
                extension,
            });
        }
    }

    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    items
}

pub fn open_item(path: &Path) {
    let wide_path = to_wide_null(path.as_os_str());
    unsafe {
        ShellExecuteW(
            HWND(std::ptr::null_mut()),
            w!("open"),
            PCWSTR(wide_path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn open_in_explorer(path: &Path) {
    let _ = Command::new("explorer.exe")
        .arg(format!("/select,{}", path.display()))
        .spawn();
}

pub fn open_folder(path: &Path) {
    let wide = to_wide_null(path.as_os_str());
    unsafe {
        ShellExecuteW(
            HWND(std::ptr::null_mut()),
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn get_primary_work_area() -> (i32, i32, i32, i32) {
    let mut rect = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_ok() && rect.right > rect.left && rect.bottom > rect.top {
        (rect.left, rect.top, rect.right, rect.bottom)
    } else {
        (0, 0, 1920, 1040)
    }
}

unsafe extern "system" fn find_def_view_enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let target = lparam.0 as *mut Option<HWND>;
    if let Ok(def_view) = FindWindowExW(hwnd, HWND(std::ptr::null_mut()), w!("SHELLDLL_DefView"), PCWSTR::null()) {
        if !def_view.0.is_null() {
            *target = Some(def_view);
            return BOOL(0); // stop enumeration
        }
    }
    BOOL(1)
}

pub fn find_desktop_def_view() -> Option<HWND> {
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
            if !progman.0.is_null() {
                if let Ok(def_view) = FindWindowExW(
                    progman,
                    HWND(std::ptr::null_mut()),
                    w!("SHELLDLL_DefView"),
                    PCWSTR::null(),
                ) {
                    if !def_view.0.is_null() {
                        return Some(def_view);
                    }
                }
            }
        }
        let mut found: Option<HWND> = None;
        let _ = EnumWindows(
            Some(find_def_view_enum_proc),
            LPARAM(&mut found as *mut Option<HWND> as isize),
        );
        found
    }
}

pub fn find_desktop_owner_hwnd() -> Option<HWND> {
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
            if !progman.0.is_null() {
                return Some(progman);
            }
        }
    }
    None
}

pub fn are_native_icons_visible() -> bool {
    let Some(def_view) = find_desktop_def_view() else {
        return true;
    };
    unsafe {
        if let Ok(list_view) = FindWindowExW(
            def_view,
            HWND(std::ptr::null_mut()),
            w!("SysListView32"),
            PCWSTR::null(),
        ) {
            if !list_view.0.is_null() {
                return IsWindowVisible(list_view).as_bool();
            }
        }
    }
    true
}

/// Toggles native Windows desktop icons using Explorer's official `WM_COMMAND` 0x7402.
pub fn toggle_native_desktop_icons() -> bool {
    if let Some(def_view) = find_desktop_def_view() {
        unsafe {
            let _ = SendMessageW(def_view, WM_COMMAND, WPARAM(0x7402), LPARAM(0));
        }
    }
    are_native_icons_visible()
}

pub fn start_desktop_watcher(target_hwnd: isize, refresh_msg: u32) -> Option<RecommendedWatcher> {
    let pending = Arc::new(AtomicBool::new(false));
    let pending_cb = Arc::clone(&pending);

    let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
        if res.is_ok() && !pending_cb.swap(true, Ordering::SeqCst) {
            let flag = Arc::clone(&pending_cb);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(350));
                flag.store(false, Ordering::SeqCst);
                unsafe {
                    let _ = PostMessageW(
                        HWND(target_hwnd as *mut _),
                        refresh_msg,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            });
        }
    })
    .ok()?;

    for dir in desktop_directories() {
        let _ = watcher.watch(&dir, RecursiveMode::NonRecursive);
    }

    Some(watcher)
}

pub fn start_css_watcher(target_hwnd: isize, css_msg: u32) -> Option<RecommendedWatcher> {
    let dir = LayoutConfig::config_dir();
    let _ = fs::create_dir_all(&dir);
    let pending = Arc::new(AtomicBool::new(false));
    let pending_cb = Arc::clone(&pending);

    let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
        let Ok(ev) = res else {
            return;
        };
        let is_css = ev.paths.iter().any(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("style.css"))
                .unwrap_or(false)
        });
        if is_css && !pending_cb.swap(true, Ordering::SeqCst) {
            let flag = Arc::clone(&pending_cb);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                flag.store(false, Ordering::SeqCst);
                unsafe {
                    let _ = PostMessageW(
                        HWND(target_hwnd as *mut _),
                        css_msg,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            });
        }
    })
    .ok()?;

    let _ = watcher.watch(&dir, RecursiveMode::NonRecursive);
    Some(watcher)
}

/// Opens a native Windows file picker to select a custom icon or image.
pub fn pick_icon_file(owner: HWND, title: &str) -> Option<PathBuf> {
    let filter: Vec<u16> = "Ícones e Imagens (*.ico;*.png;*.jpg;*.jpeg;*.bmp;*.webp;*.exe)\0*.ico;*.png;*.jpg;*.jpeg;*.bmp;*.webp;*.exe\0Todos os arquivos (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title_w = str_to_wide_null(title);
    let mut file_buf = vec![0u16; 1024];

    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title_w.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    if len == 0 {
        return None;
    }
    let path_str = String::from_utf16_lossy(&file_buf[..len]);
    Some(PathBuf::from(path_str))
}

