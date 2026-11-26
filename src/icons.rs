use crate::desktop::to_wide_null;
use std::collections::HashMap;
use std::mem::size_of;
use std::path::Path;
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::IBindCtx;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON,
    SHGFI_LARGEICON, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

/// Premultiplied RGBA8 image ready to composite with `tiny-skia`.
#[derive(Clone)]
pub struct IconImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub struct IconCache {
    cache: HashMap<String, IconImage>,
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    pub fn get_or_load(&mut self, key: &str, path: &Path, is_dir: bool) -> &IconImage {
        if !self.cache.contains_key(key) {
            let img = extract_icon(path, 48).unwrap_or_else(|| fallback_icon(is_dir, 48));
            self.cache.insert(key.to_string(), img);
        }
        self.cache.get(key).unwrap()
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }
}

fn extract_icon(path: &Path, size: i32) -> Option<IconImage> {
    if let Some(img) = extract_via_shell_image_factory(path, size) {
        return Some(img);
    }
    extract_via_shgetfileinfo(path)
}

fn extract_via_shell_image_factory(path: &Path, size: i32) -> Option<IconImage> {
    let wide = to_wide_null(path.as_os_str());
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None::<&IBindCtx>).ok()?;
        let hbm: HBITMAP = factory
            .GetImage(
                SIZE { cx: size, cy: size },
                SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
            )
            .ok()?;
        let result = hbitmap_to_premultiplied_rgba(hbm, None);
        let _ = DeleteObject(HGDIOBJ(hbm.0));
        result
    }
}

fn extract_via_shgetfileinfo(path: &Path) -> Option<IconImage> {
    let wide = to_wide_null(path.as_os_str());
    unsafe {
        let mut sfi = SHFILEINFOW::default();
        let ret = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut sfi),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ret == 0 || sfi.hIcon.0.is_null() {
            return None;
        }
        let mut info = ICONINFO::default();
        let got = GetIconInfo(sfi.hIcon, &mut info).is_ok();
        let img = if got && !info.hbmColor.0.is_null() {
            let mask = if !info.hbmMask.0.is_null() {
                Some(info.hbmMask)
            } else {
                None
            };
            hbitmap_to_premultiplied_rgba(info.hbmColor, mask)
        } else {
            None
        };
        if !info.hbmColor.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        }
        if !info.hbmMask.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        }
        let _ = DestroyIcon(sfi.hIcon);
        img
    }
}

unsafe fn read_bitmap_bgra(hbm: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut bm = BITMAP::default();
    if GetObjectW(
        HGDIOBJ(hbm.0),
        size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut BITMAP as *mut _),
    ) == 0
    {
        return None;
    }
    let w = bm.bmWidth;
    let h = bm.bmHeight.abs();
    if w <= 0 || h <= 0 || w > 512 || h > 512 {
        return None;
    }

    let hdc = CreateCompatibleDC(None);
    if hdc.0.is_null() {
        return None;
    }

    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h; // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB.0;

    let mut buf = vec![0u8; (w * h * 4) as usize];
    let lines = GetDIBits(
        hdc,
        hbm,
        0,
        h as u32,
        Some(buf.as_mut_ptr() as *mut _),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let _ = DeleteDC(hdc);
    if lines == 0 {
        return None;
    }
    Some((w as u32, h as u32, buf))
}

unsafe fn hbitmap_to_premultiplied_rgba(
    hbm: HBITMAP,
    mask_hbm: Option<HBITMAP>,
) -> Option<IconImage> {
    let (w, h, bgra) = read_bitmap_bgra(hbm)?;
    let has_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
    let already_premultiplied = has_alpha
        && bgra
            .chunks_exact(4)
            .all(|px| px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);

    let mask_bgra = if !has_alpha {
        mask_hbm.and_then(|m| read_bitmap_bgra(m).map(|(_, _, b)| b))
    } else {
        None
    };

    let mut rgba = vec![0u8; bgra.len()];
    for (idx, (src, dst)) in bgra
        .chunks_exact(4)
        .zip(rgba.chunks_exact_mut(4))
        .enumerate()
    {
        let b = src[0];
        let g = src[1];
        let r = src[2];
        let a = if has_alpha {
            src[3]
        } else if let Some(ref mask) = mask_bgra {
            // In Windows icon masks, white (255) = transparent, black (0) = opaque
            let m_idx = idx * 4;
            if m_idx < mask.len() && mask[m_idx] > 127 {
                0
            } else {
                255
            }
        } else if r == 0 && g == 0 && b == 0 {
            0
        } else {
            255
        };

        if already_premultiplied {
            dst[0] = r;
            dst[1] = g;
            dst[2] = b;
            dst[3] = a;
        } else {
            // Premultiply for tiny-skia
            let af = a as u16;
            dst[0] = ((r as u16 * af + 127) / 255) as u8;
            dst[1] = ((g as u16 * af + 127) / 255) as u8;
            dst[2] = ((b as u16 * af + 127) / 255) as u8;
            dst[3] = a;
        }
    }

    let _ = HWND(std::ptr::null_mut());
    Some(IconImage {
        width: w,
        height: h,
        pixels: rgba,
    })
}

fn fallback_icon(is_dir: bool, size: u32) -> IconImage {
    let mut pixmap = Pixmap::new(size, size).unwrap();
    let s = size as f32;
    let mut paint = Paint::default();
    paint.anti_alias = true;

    if is_dir {
        paint.set_color(Color::from_rgba8(245, 190, 65, 255));
        let mut pb = PathBuilder::new();
        pb.move_to(s * 0.12, s * 0.24);
        pb.line_to(s * 0.44, s * 0.24);
        pb.line_to(s * 0.52, s * 0.34);
        pb.line_to(s * 0.88, s * 0.34);
        pb.line_to(s * 0.88, s * 0.82);
        pb.line_to(s * 0.12, s * 0.82);
        pb.close();
        if let Some(path) = pb.finish() {
            pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    } else {
        paint.set_color(Color::from_rgba8(148, 175, 220, 255));
        if let Some(r) = Rect::from_xywh(s * 0.2, s * 0.12, s * 0.6, s * 0.76) {
            pixmap.fill_rect(r, &paint, Transform::identity(), None);
        }
    }

    IconImage {
        width: size,
        height: size,
        pixels: pixmap.take(),
    }
}
