use crate::icon_source::{self, OverrideError, OverrideKind, ResolvedOverride};
use base64::Engine;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HGDIOBJ,
    ReleaseDC,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::core::HSTRING;

const EXTRACT_SIZE: i32 = 128;

pub fn icon_data_uri(path: &str) -> Option<String> {
    let png = icon_png(path)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    Some(format!("data:image/png;base64,{encoded}"))
}

pub fn override_data_uri(resolved: &ResolvedOverride) -> Result<String, OverrideError> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(&resolved.path)
        .and_then(|file| file.take(icon_source::MAX_OVERRIDE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| OverrideError::Unreadable)?;
    if bytes.len() as u64 > icon_source::MAX_OVERRIDE_BYTES {
        return Err(OverrideError::TooLarge(bytes.len() as u64));
    }
    if !icon_source::content_matches(resolved.kind, &bytes) {
        return Err(OverrideError::BadContent(resolved.kind));
    }
    if resolved.kind == OverrideKind::Ico {
        return icon_data_uri(&resolved.path.to_string_lossy()).ok_or(OverrideError::BadContent(OverrideKind::Ico));
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{};base64,{encoded}", icon_source::mime_type(resolved.kind)))
}

fn icon_png(path: &str) -> Option<Vec<u8>> {
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let bitmap = factory
            .GetImage(SIZE { cx: EXTRACT_SIZE, cy: EXTRACT_SIZE }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
            .ok()?;

        let mut info = BITMAP::default();
        let got =
            GetObjectW(HGDIOBJ(bitmap.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as *mut _));
        if got == 0 || info.bmWidth <= 0 || info.bmHeight <= 0 {
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            return None;
        }
        let (width, height) = (info.bmWidth, info.bmHeight);

        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let dc = GetDC(None);
        let lines =
            GetDIBits(dc, bitmap, 0, height as u32, Some(pixels.as_mut_ptr() as *mut _), &mut header, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        if lines == 0 {
            return None;
        }
        encode_png(&mut pixels, width as u32, height as u32)
    }
}

fn encode_png(bgra: &mut [u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let has_alpha = bgra.as_chunks::<4>().0.iter().any(|px| px[3] != 0);
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        if !has_alpha {
            px[3] = 255;
        }
    }
    round_square_corners(bgra, width as usize, height as usize);
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(bgra).ok()?;
    }
    Some(out)
}

fn square_corner_opaque(rgba: &[u8], width: usize, height: usize) -> bool {
    let alpha = |x: usize, y: usize| rgba[(y * width + x) * 4 + 3];
    let inset = (width / 64).max(1);
    [(inset, inset), (width - 1 - inset, inset), (inset, height - 1 - inset), (width - 1 - inset, height - 1 - inset)]
        .iter()
        .all(|&(x, y)| alpha(x, y) > 240)
}

pub fn round_square_corners(rgba: &mut [u8], width: usize, height: usize) {
    if width < 16 || height < 16 || rgba.len() < width * height * 4 || !square_corner_opaque(rgba, width, height) {
        return;
    }
    let radius = width.min(height) as f32 * 0.225;
    for y in 0..height {
        for x in 0..width {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let cx = px.clamp(radius, width as f32 - radius);
            let cy = py.clamp(radius, height as f32 - radius);
            let distance = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - radius;
            let coverage = (0.5 - distance).clamp(0.0, 1.0);
            if coverage < 1.0 {
                let index = (y * width + x) * 4 + 3;
                rgba[index] = (rgba[index] as f32 * coverage).round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opaque(size: usize) -> Vec<u8> {
        vec![255; size * size * 4]
    }

    #[test]
    fn opaque_square_gets_transparent_corners_and_solid_center() {
        let mut image = opaque(64);
        round_square_corners(&mut image, 64, 64);
        assert_eq!(image[3], 0);
        assert_eq!(image[(32 * 64 + 32) * 4 + 3], 255);
    }

    #[test]
    fn icons_that_already_have_transparent_corners_are_untouched() {
        let mut image = opaque(64);
        image[(64 + 1) * 4 + 3] = 0;
        let before = image.clone();
        round_square_corners(&mut image, 64, 64);
        assert_eq!(image, before);
    }
}
