use crate::icon_glyph::{Glyph, glyph_from_rgba};
use base64::Engine;
use std::io::Cursor;

const PNG_DATA_URI_PREFIX: &str = "data:image/png;base64,";
const MAX_DIMENSION: u32 = 2048;
const MAX_DECODED_BYTES: usize = 32 * 1024 * 1024;

pub fn glyph_data_uri(raw_data_uri: &str) -> Result<String, String> {
    let (rgba, width, height) = decode_data_uri(raw_data_uri)?;
    let glyph = glyph_from_rgba(&rgba, width, height).map_err(|rejection| format!("{rejection:?}"))?;
    let png = encode_glyph(&glyph)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    Ok(format!("{PNG_DATA_URI_PREFIX}{encoded}"))
}

fn decode_data_uri(uri: &str) -> Result<(Vec<u8>, usize, usize), String> {
    let payload = uri.strip_prefix(PNG_DATA_URI_PREFIX).ok_or("not a png data uri")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(payload).map_err(|_| "bad base64")?;
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: MAX_DECODED_BYTES });
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| "bad png header")?;
    let (width, height) = reader.info().size();
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err("png dimensions out of range".into());
    }
    let mut buffer = vec![0; reader.output_buffer_size().ok_or("png too large")?];
    let frame = reader.next_frame(&mut buffer).map_err(|_| "bad png data")?;
    buffer.truncate(frame.buffer_size());
    let rgba = to_rgba(&buffer, frame.color_type, frame.bit_depth)?;
    Ok((rgba, width as usize, height as usize))
}

fn to_rgba(data: &[u8], color: png::ColorType, depth: png::BitDepth) -> Result<Vec<u8>, String> {
    if depth != png::BitDepth::Eight {
        return Err("unsupported png depth".into());
    }
    match color {
        png::ColorType::Rgba => Ok(data.to_vec()),
        png::ColorType::Rgb => Ok(data.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect()),
        png::ColorType::GrayscaleAlpha => {
            Ok(data.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect())
        }
        png::ColorType::Grayscale => Ok(data.iter().flat_map(|g| [*g, *g, *g, 255]).collect()),
        png::ColorType::Indexed => Err("unsupported png color type".into()),
    }
}

fn encode_glyph(glyph: &Glyph) -> Result<Vec<u8>, String> {
    let side = crate::icon_glyph::SIZE as u32;
    let pixels: Vec<u8> =
        glyph.shade.iter().zip(glyph.mask.iter()).flat_map(|(shade, mask)| [*shade, *shade, *shade, *mask]).collect();
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, side, side);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|_| "png header")?;
        writer.write_image_data(&pixels).map_err(|_| "png data")?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 128;

    fn cross_rgba(foreground: [u8; 3], background: Option<[u8; 3]>) -> Vec<u8> {
        let mut pixels = vec![0u8; SIDE * SIDE * 4];
        for y in 0..SIDE {
            for x in 0..SIDE {
                let on_cross = ((54..74).contains(&y) && (20..108).contains(&x))
                    || ((54..74).contains(&x) && (20..108).contains(&y));
                let offset = (y * SIDE + x) * 4;
                if on_cross {
                    pixels[offset..offset + 4].copy_from_slice(&[foreground[0], foreground[1], foreground[2], 255]);
                } else if let Some(bg) = background {
                    pixels[offset..offset + 4].copy_from_slice(&[bg[0], bg[1], bg[2], 255]);
                }
            }
        }
        pixels
    }

    fn encode(data: &[u8], color: png::ColorType, depth: png::BitDepth, side: u32) -> String {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, side, side);
            encoder.set_color(color);
            encoder.set_depth(depth);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(data).unwrap();
        }
        format!("{PNG_DATA_URI_PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(out))
    }

    fn decoded(uri: &str) -> (Vec<u8>, usize, usize) {
        decode_data_uri(uri).unwrap()
    }

    #[test]
    fn transparent_cross_becomes_a_gray_mask_png() {
        let source = encode(&cross_rgba([220, 90, 30], None), png::ColorType::Rgba, png::BitDepth::Eight, SIDE as u32);
        let glyph = glyph_data_uri(&source).unwrap();
        assert!(glyph.starts_with(PNG_DATA_URI_PREFIX));
        let (pixels, width, height) = decoded(&glyph);
        assert_eq!((width, height), (SIDE, SIDE));
        assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[0] == p[1] && p[1] == p[2]));
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 200));
        assert!(pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).all(|p| p[0] >= 150));
    }

    #[test]
    fn opaque_rgb_cross_on_plate_is_accepted() {
        let rgba = cross_rgba([240, 240, 240], Some([30, 60, 140]));
        let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        let source = encode(&rgb, png::ColorType::Rgb, png::BitDepth::Eight, SIDE as u32);
        let glyph = glyph_data_uri(&source).unwrap();
        let (pixels, _, _) = decoded(&glyph);
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 200));
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
    }

    #[test]
    fn sixteen_bit_input_is_stripped_to_eight() {
        let rgba = cross_rgba([220, 90, 30], None);
        let wide: Vec<u8> = rgba.iter().flat_map(|v| [*v, *v]).collect();
        let source = encode(&wide, png::ColorType::Rgba, png::BitDepth::Sixteen, SIDE as u32);
        assert!(glyph_data_uri(&source).is_ok());
    }

    #[test]
    fn grayscale_alpha_input_is_accepted() {
        let rgba = cross_rgba([200, 200, 200], None);
        let gray: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[3]]).collect();
        let source = encode(&gray, png::ColorType::GrayscaleAlpha, png::BitDepth::Eight, SIDE as u32);
        assert!(glyph_data_uri(&source).is_ok());
    }

    #[test]
    fn flat_square_is_rejected_with_a_reason() {
        let flat = vec![200u8; SIDE * SIDE * 4];
        let source = encode(&flat, png::ColorType::Rgba, png::BitDepth::Eight, SIDE as u32);
        assert!(glyph_data_uri(&source).is_err());
    }

    #[test]
    fn malformed_inputs_never_panic() {
        assert!(glyph_data_uri("").is_err());
        assert!(glyph_data_uri("data:image/svg+xml;base64,AAAA").is_err());
        assert!(glyph_data_uri("data:image/png;base64,@@@@").is_err());
        assert!(glyph_data_uri("data:image/png;base64,AAAA").is_err());
        let truncated = encode(&cross_rgba([1, 2, 3], None), png::ColorType::Rgba, png::BitDepth::Eight, SIDE as u32);
        assert!(glyph_data_uri(&truncated[..truncated.len() - 40]).is_err());
    }

    #[test]
    fn oversized_dimensions_are_refused_before_processing() {
        let side = MAX_DIMENSION + 1;
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, side, 1);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&vec![0u8; side as usize]).unwrap();
        }
        let uri = format!("{PNG_DATA_URI_PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(out));
        assert_eq!(glyph_data_uri(&uri), Err("png dimensions out of range".to_string()));
    }

    #[test]
    fn tiny_indexed_png_is_rejected() {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, 2, 2);
            encoder.set_color(png::ColorType::Indexed);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_palette(vec![0, 0, 0, 255, 255, 255]);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[0, 1, 1, 0]).unwrap();
        }
        let uri = format!("{PNG_DATA_URI_PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(out));
        assert!(glyph_data_uri(&uri).is_err());
    }
}
