use crate::icon_source::{OverrideError, OverrideKind};
use std::io::Cursor;

pub const MAX_DIMENSION: u32 = 2048;
const MAX_DECODED_BYTES: usize = 32 * 1024 * 1024;
const MAX_ICO_FRAMES: usize = 64;
const MAX_ICO_DIMENSION: usize = 256;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

pub fn validate_png(bytes: &[u8]) -> Result<(), OverrideError> {
    let bad = OverrideError::BadContent(OverrideKind::Png);
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: MAX_DECODED_BYTES });
    let mut reader = decoder.read_info().map_err(|_| bad.clone())?;
    let (width, height) = reader.info().size();
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(bad);
    }
    let size = reader.output_buffer_size().filter(|size| *size <= MAX_DECODED_BYTES).ok_or(bad.clone())?;
    let mut buffer = vec![0u8; size];
    reader.next_frame(&mut buffer).map_err(|_| bad.clone())?;
    reader.finish().map_err(|_| bad)?;
    Ok(())
}

fn read_u16(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(bytes.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize)
}

fn read_u32(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

fn read_i32(bytes: &[u8], at: usize) -> Option<i64> {
    Some(i32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?) as i64)
}

struct Frame<'a> {
    area: usize,
    bits: usize,
    data: &'a [u8],
}

fn best_frame(bytes: &[u8]) -> Option<Frame<'_>> {
    if bytes.get(..4)? != [0, 0, 1, 0] {
        return None;
    }
    let count = read_u16(bytes, 4)?;
    if count == 0 || count > MAX_ICO_FRAMES {
        return None;
    }
    let mut best: Option<Frame<'_>> = None;
    for index in 0..count {
        let entry = 6 + index * 16;
        let width = *bytes.get(entry)? as usize;
        let height = *bytes.get(entry + 1)? as usize;
        let (width, height) = (if width == 0 { 256 } else { width }, if height == 0 { 256 } else { height });
        let bits = read_u16(bytes, entry + 6)?;
        let size = read_u32(bytes, entry + 8)?;
        let offset = read_u32(bytes, entry + 12)?;
        let data = bytes.get(offset..offset.checked_add(size)?)?;
        let candidate = Frame { area: width * height, bits, data };
        let better = best.as_ref().is_none_or(|b| (candidate.area, candidate.bits) > (b.area, b.bits));
        if better {
            best = Some(candidate);
        }
    }
    best
}

fn encode_png(rgba: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(out)
}

fn row_stride(width: usize, bits: usize) -> Option<usize> {
    width.checked_mul(bits)?.div_ceil(32).checked_mul(4)
}

fn dib_to_rgba(data: &[u8]) -> Result<(Vec<u8>, usize, usize), OverrideError> {
    let bad = OverrideError::BadContent(OverrideKind::Ico);
    let unsupported = OverrideError::Unsupported(OverrideKind::Ico);
    let header = read_u32(data, 0).ok_or(bad.clone())?;
    if header != 40 {
        return Err(unsupported);
    }
    let width = read_i32(data, 4).ok_or(bad.clone())?;
    let double_height = read_i32(data, 8).ok_or(bad.clone())?;
    let bits = read_u16(data, 14).ok_or(bad.clone())?;
    let compression = read_u32(data, 16).ok_or(bad.clone())?;
    let palette_len = read_u32(data, 32).ok_or(bad.clone())?;
    if compression != 0 || !matches!(bits, 1 | 4 | 8 | 24 | 32) {
        return Err(unsupported);
    }
    if width <= 0 || double_height <= 0 || width as usize > MAX_ICO_DIMENSION {
        return Err(bad);
    }
    let width = width as usize;
    let height = double_height as usize / 2;
    if height == 0 || height > MAX_ICO_DIMENSION {
        return Err(bad);
    }
    let colors = if bits <= 8 { if palette_len == 0 { 1usize << bits } else { palette_len.min(1 << bits) } } else { 0 };
    let palette_at = header;
    let pixels_at = palette_at + colors * 4;
    let stride = row_stride(width, bits).ok_or(bad.clone())?;
    let mask_stride = row_stride(width, 1).ok_or(bad.clone())?;
    let mask_at = pixels_at + stride * height;
    if data.len() < mask_at + mask_stride * height {
        return Err(bad);
    }
    let palette = &data[palette_at..pixels_at];
    let mut rgba = vec![0u8; width * height * 4];
    let mut any_alpha = false;
    for y in 0..height {
        let source_row = &data[pixels_at + (height - 1 - y) * stride..][..stride];
        for x in 0..width {
            let (b, g, r, a) = match bits {
                32 => (source_row[x * 4], source_row[x * 4 + 1], source_row[x * 4 + 2], source_row[x * 4 + 3]),
                24 => (source_row[x * 3], source_row[x * 3 + 1], source_row[x * 3 + 2], 255),
                _ => {
                    let per_byte = 8 / bits;
                    let byte = source_row[x / per_byte];
                    let shift = 8 - bits * (x % per_byte + 1);
                    let index = ((byte >> shift) as usize) & ((1 << bits) - 1);
                    let entry = palette.get(index * 4..index * 4 + 4).ok_or(bad.clone())?;
                    (entry[0], entry[1], entry[2], 255)
                }
            };
            any_alpha |= a != 0;
            let target = (y * width + x) * 4;
            rgba[target..target + 4].copy_from_slice(&[r, g, b, a]);
        }
    }
    let uses_mask = bits != 32 || !any_alpha;
    if uses_mask {
        for y in 0..height {
            let mask_row = &data[mask_at + (height - 1 - y) * mask_stride..][..mask_stride];
            for x in 0..width {
                let transparent = mask_row[x / 8] & (0x80 >> (x % 8)) != 0;
                rgba[(y * width + x) * 4 + 3] = if transparent { 0 } else { 255 };
            }
        }
    }
    Ok((rgba, width, height))
}

pub fn ico_to_png(bytes: &[u8]) -> Result<Vec<u8>, OverrideError> {
    let bad = OverrideError::BadContent(OverrideKind::Ico);
    let frame = best_frame(bytes).ok_or(bad.clone())?;
    if frame.data.starts_with(&PNG_SIGNATURE) {
        validate_png(frame.data).map_err(|_| bad)?;
        return Ok(frame.data.to_vec());
    }
    let (rgba, width, height) = dib_to_rgba(frame.data)?;
    encode_png(&rgba, width, height).ok_or(bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let rgba = vec![200u8; (width * height * 4) as usize];
        encode_png(&rgba, width as usize, height as usize).unwrap()
    }

    fn dib(width: usize, height: usize, bits: usize, fill: u8, transparent: bool) -> Vec<u8> {
        let stride = row_stride(width, bits).unwrap();
        let mask_stride = row_stride(width, 1).unwrap();
        let mut data = Vec::new();
        data.extend_from_slice(&40u32.to_le_bytes());
        data.extend_from_slice(&(width as i32).to_le_bytes());
        data.extend_from_slice(&((height * 2) as i32).to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&(bits as u16).to_le_bytes());
        data.extend_from_slice(&[0; 24]);
        data.extend(std::iter::repeat_n(fill, stride * height));
        data.extend(std::iter::repeat_n(if transparent { 0xFF } else { 0 }, mask_stride * height));
        data
    }

    fn ico(frames: &[(usize, usize, usize, Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![0, 0, 1, 0];
        out.extend_from_slice(&(frames.len() as u16).to_le_bytes());
        let mut offset = 6 + frames.len() * 16;
        for (width, height, bits, data) in frames {
            out.extend_from_slice(&[*width as u8, *height as u8, 0, 0, 1, 0]);
            out.extend_from_slice(&(*bits as u16).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(offset as u32).to_le_bytes());
            offset += data.len();
        }
        for (_, _, _, data) in frames {
            out.extend_from_slice(data);
        }
        out
    }

    #[test]
    fn a_complete_png_validates() {
        assert_eq!(validate_png(&png_bytes(8, 8)), Ok(()));
    }

    #[test]
    fn a_png_with_only_the_signature_or_truncated_data_is_rejected() {
        assert!(validate_png(&PNG_SIGNATURE).is_err());
        let full = png_bytes(32, 32);
        assert!(validate_png(&full[..full.len() / 2]).is_err());
        let mut corrupt = full.clone();
        let middle = corrupt.len() / 2;
        corrupt[middle] ^= 0xFF;
        corrupt[middle + 1] ^= 0xFF;
        assert!(validate_png(&corrupt).is_err());
    }

    #[test]
    fn a_png_over_the_dimension_limit_is_rejected() {
        assert!(validate_png(&png_bytes(MAX_DIMENSION + 1, 1)).is_err());
    }

    #[test]
    fn a_png_frame_inside_an_ico_is_validated_and_passed_through() {
        let inner = png_bytes(16, 16);
        let file = ico(&[(16, 16, 32, inner.clone())]);
        assert_eq!(ico_to_png(&file), Ok(inner));
        let truncated = png_bytes(16, 16)[..30].to_vec();
        assert!(ico_to_png(&ico(&[(16, 16, 32, truncated)])).is_err());
    }

    #[test]
    fn a_32_bit_bitmap_frame_becomes_a_png_with_its_alpha() {
        let file = ico(&[(4, 4, 32, dib(4, 4, 32, 0x80, false))]);
        let converted = ico_to_png(&file).unwrap();
        assert_eq!(validate_png(&converted), Ok(()));
        let decoder = png::Decoder::new(Cursor::new(&converted));
        let mut reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().size(), (4, 4));
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buffer).unwrap();
        assert_eq!(&buffer[..4], &[0x80, 0x80, 0x80, 0x80]);
    }

    #[test]
    fn a_24_bit_frame_takes_transparency_from_the_mask() {
        let converted = ico_to_png(&ico(&[(2, 2, 24, dib(2, 2, 24, 0x40, true))])).unwrap();
        let mut reader = png::Decoder::new(Cursor::new(&converted)).read_info().unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut buffer).unwrap();
        assert_eq!(buffer[3], 0);
    }

    #[test]
    fn the_largest_frame_is_chosen() {
        let file = ico(&[(2, 2, 32, dib(2, 2, 32, 1, false)), (8, 8, 32, dib(8, 8, 32, 1, false))]);
        let reader = png::Decoder::new(Cursor::new(ico_to_png(&file).unwrap())).read_info().unwrap();
        assert_eq!(reader.info().size(), (8, 8));
    }

    #[test]
    fn corrupt_or_hostile_ico_files_are_rejected_without_panicking() {
        assert!(ico_to_png(&[]).is_err());
        assert!(ico_to_png(&[0, 0, 1, 0]).is_err());
        assert!(ico_to_png(&[0, 0, 1, 0, 1, 0]).is_err());
        let mut out_of_range = ico(&[(4, 4, 32, dib(4, 4, 32, 1, false))]);
        out_of_range[18..22].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(ico_to_png(&out_of_range).is_err());
        let cut = ico(&[(4, 4, 32, dib(4, 4, 32, 1, false))]);
        assert!(ico_to_png(&cut[..cut.len() - 20]).is_err());
        let mut huge = ico(&[(4, 4, 32, dib(4, 4, 32, 1, false))]);
        huge[22 + 4..22 + 8].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(ico_to_png(&huge).is_err());
        let mut many = vec![0, 0, 1, 0];
        many.extend_from_slice(&u16::MAX.to_le_bytes());
        assert!(ico_to_png(&many).is_err());
    }

    #[test]
    fn unsupported_encodings_are_reported_as_such() {
        let mut data = dib(4, 4, 32, 1, false);
        data[16..20].copy_from_slice(&3u32.to_le_bytes());
        assert_eq!(ico_to_png(&ico(&[(4, 4, 32, data)])), Err(OverrideError::Unsupported(OverrideKind::Ico)));
    }
}
