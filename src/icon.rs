use super::*;
use std::{mem::{size_of, zeroed}, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON}, WindowsAndMessaging::{DestroyIcon, DrawIconEx, DI_NORMAL}},
};

pub fn load(ctx: &Context, path: &Path) -> Option<TextureHandle> {
    if path.as_os_str().is_empty() { return None; }
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let mut info: SHFILEINFOW = zeroed();
        if SHGetFileInfoW(wide.as_ptr(), 0, &mut info, size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON) == 0 { return None; }
        let icon = info.hIcon;
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() { DestroyIcon(icon); return None; }
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = 32;
        bmi.bmiHeader.biHeight = -32;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut texture = None;
        if !bitmap.is_null() {
            let old = SelectObject(dc, bitmap);
            bits.cast::<u8>().write_bytes(0, 4096);
            if DrawIconEx(dc, 0, 0, icon, 32, 32, 0, null_mut(), DI_NORMAL) != 0 {
                GdiFlush();
                let mut pixels = std::slice::from_raw_parts(bits.cast::<u8>(), 4096).to_vec();
                if pixels.chunks_exact(4).any(|p| p[3] > 0) {
                    for pixel in pixels.chunks_exact_mut(4) { pixel.swap(0, 2); }
                    texture = Some(ctx.load_texture(path.display().to_string(),
                        ColorImage::from_rgba_premultiplied([32,32], &pixels), TextureOptions::LINEAR));
                }
            }
            SelectObject(dc, old);
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        DestroyIcon(icon);
        texture
    }
}
