use crate::desktop::to_wide_null;
use std::collections::HashMap;
use std::mem::size_of;
use std::path::Path;
use std::ptr::{copy_nonoverlapping, null_mut};
use tiny_skia::{
    Color, FillRule, FilterQuality, Paint, PathBuilder, Pixmap, PixmapPaint, PixmapRef, Rect,
    Transform,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GENERIC_READ, HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDIBits,
    GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPRGBA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, IBindCtx, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON,
    SHGFI_LARGEICON, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetIconInfo, HICON, ICONINFO,
};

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

    pub fn get_or_load(
        &mut self,
        key: &str,
        path: &Path,
        is_dir: bool,
        custom_icon_path: Option<&str>,
    ) -> &IconImage {
        if let Some(custom_str) = custom_icon_path {
            let ckey = format!("custom::{}", custom_str.to_lowercase());
            if !self.cache.contains_key(&ckey) {
                let cpath = Path::new(custom_str);
                if let Some(img) = load_custom_image(cpath, 64) {
                    self.cache.insert(ckey.clone(), img);
                }
            }
            if self.cache.contains_key(&ckey) {
                return self.cache.get(&ckey).unwrap();
            }
        }

        if !self.cache.contains_key(key) {
            let img = extract_icon(path, 64).unwrap_or_else(|| fallback_icon(is_dir, 48));
            self.cache.insert(key.to_string(), img);
        }
        self.cache.get(key).unwrap()
    }

    pub fn get_custom_only(&mut self, custom_str: &str) -> Option<&IconImage> {
        let ckey = format!("custom::{}", custom_str.to_lowercase());
        if !self.cache.contains_key(&ckey) {
            let cpath = Path::new(custom_str);
            if let Some(img) = load_custom_image(cpath, 64) {
                self.cache.insert(ckey.clone(), img);
            }
        }
        self.cache.get(&ckey)
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }
}

/// Loads any custom icon or image (`.png`, `.jpg`, `.bmp`, `.webp`, `.gif`, `.ico`, `.exe`, `.lnk`).
pub fn load_custom_image(path: &Path, max_size: u32) -> Option<IconImage> {
    if !path.exists() {
        return None;
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    if matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "tif" | "tiff" | "ico"
    ) {
        if let Some(img) = load_via_wic(path, max_size) {
            return Some(img);
        }
    }
    extract_icon(path, max_size as i32)
}

fn load_via_wic(path: &Path, max_size: u32) -> Option<IconImage> {
    let wide = to_wide_null(path.as_os_str());
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = factory
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let mut src_w = 0u32;
        let mut src_h = 0u32;
        frame.GetSize(&mut src_w, &mut src_h).ok()?;
        if src_w == 0 || src_h == 0 {
            return None;
        }

        let (dst_w, dst_h) = if src_w > max_size || src_h > max_size {
            let scale = (max_size as f32 / src_w as f32).min(max_size as f32 / src_h as f32);
            (
                ((src_w as f32 * scale).round() as u32).max(1),
                ((src_h as f32 * scale).round() as u32).max(1),
            )
        } else {
            (src_w, src_h)
        };

        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPRGBA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;

        let mut pixels = vec![0u8; (dst_w * dst_h * 4) as usize];
        let stride = dst_w * 4;

        if dst_w != src_w || dst_h != src_h {
            let scaler = factory.CreateBitmapScaler().ok()?;
            scaler
                .Initialize(&converter, dst_w, dst_h, WICBitmapInterpolationModeFant)
                .ok()?;
            scaler.CopyPixels(null_mut(), stride, &mut pixels).ok()?;
        } else {
            converter.CopyPixels(null_mut(), stride, &mut pixels).ok()?;
        }

        Some(IconImage {
            width: dst_w,
            height: dst_h,
            pixels,
        })
    }
}

/// Converts an `IconImage` into a 32x32 Win32 `HICON` (useful for custom tray icons).
pub fn icon_image_to_hicon(img: &IconImage) -> Option<HICON> {
    let size = 32u32;
    let mut pixmap = Pixmap::new(size, size)?;
    let src_ref = PixmapRef::from_bytes(&img.pixels, img.width, img.height)?;

    let scale = (size as f32 / img.width as f32).min(size as f32 / img.height as f32);
    let draw_w = img.width as f32 * scale;
    let draw_h = img.height as f32 * scale;
    let tx = (size as f32 - draw_w) / 2.0;
    let ty = (size as f32 - draw_h) / 2.0;

    let mut paint = PixmapPaint::default();
    paint.quality = FilterQuality::Bilinear;
    pixmap.draw_pixmap(
        0,
        0,
        src_ref,
        &paint,
        Transform::from_scale(scale, scale).post_translate(tx, ty),
        None,
    );

    let mut bgra = pixmap.take();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

    unsafe {
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = size as i32;
        bmi.bmiHeader.biHeight = -(size as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let mut bits: *mut std::ffi::c_void = null_mut();
        let hdc = CreateCompatibleDC(None);
        let color_bmp: HBITMAP =
            match CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(b) => b,
                Err(_) => {
                    let _ = DeleteDC(hdc);
                    return None;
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

        let hicon = CreateIconIndirect(&icon_info).ok();
        let _ = DeleteObject(HGDIOBJ(color_bmp.0));
        let _ = DeleteObject(HGDIOBJ(mask_bmp.0));
        hicon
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
    bmi.bmiHeader.biHeight = -h;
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
            let af = a as u16;
            dst[0] = ((r as u16 * af + 127) / 255) as u8;
            dst[1] = ((g as u16 * af + 127) / 255) as u8;
            dst[2] = ((b as u16 * af + 127) / 255) as u8;
            dst[3] = a;
        }
    }

    let _ = HWND(null_mut());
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
