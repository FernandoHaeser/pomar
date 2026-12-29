use std::collections::BTreeMap;

pub const SIZE: usize = 128;
pub const MAX_INPUT_SIDE: usize = 2048;
pub const ALGO_VERSION: u32 = 1;

const SOLID_ALPHA: f32 = 200.0;
const PLATE_FILL: f32 = 0.70;
const SHADE_FLOOR: f32 = 0.62;
const MIN_COVERAGE: f32 = 0.04;
const MAX_COVERAGE: f32 = 0.80;
const MIN_FOREGROUND: f32 = 0.03;
const MAX_FOREGROUND: f32 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rejection {
    BadInput,
    Empty,
    NoPlateModel,
    PlainPlate,
    ForegroundFillsPlate,
    Coverage(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub mask: Vec<u8>,
    pub shade: Vec<u8>,
}

struct Image {
    r: Vec<f32>,
    g: Vec<f32>,
    b: Vec<f32>,
    a: Vec<f32>,
    luma: Vec<f32>,
}

struct Extracted {
    mask: Vec<f32>,
    shade: Vec<f32>,
}

fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn median(values: &mut [f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    values[values.len() / 2]
}

fn luma(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn color_distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    0.3 * (a[0] - b[0]).abs() + 0.59 * (a[1] - b[1]).abs() + 0.11 * (a[2] - b[2]).abs()
}

fn median_color(colors: &[[f32; 3]]) -> [f32; 3] {
    let channel = |index: usize| median(&mut colors.iter().map(|c| c[index]).collect::<Vec<_>>());
    [channel(0), channel(1), channel(2)]
}

fn bilinear(data: &[f32], width: usize, height: usize, fx: f32, fy: f32) -> f32 {
    let at = |x: i64, y: i64| -> f32 {
        if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height {
            data[y as usize * width + x as usize]
        } else {
            0.0
        }
    };
    let inside = fx >= 0.0 && fy >= 0.0 && fx <= (width - 1) as f32 && fy <= (height - 1) as f32;
    let x0 = fx.floor();
    let y0 = fy.floor();
    let tx = fx - x0;
    let ty = fy - y0;
    let (xi, yi) = (x0 as i64, y0 as i64);
    if inside {
        let x1 = (xi + 1).min(width as i64 - 1);
        let y1 = (yi + 1).min(height as i64 - 1);
        let top = at(xi, yi) * (1.0 - tx) + at(x1, yi) * tx;
        let bottom = at(xi, y1) * (1.0 - tx) + at(x1, y1) * tx;
        return top * (1.0 - ty) + bottom * ty;
    }
    let top = at(xi, yi) * (1.0 - tx) + at(xi + 1, yi) * tx;
    let bottom = at(xi, yi + 1) * (1.0 - tx) + at(xi + 1, yi + 1) * tx;
    top * (1.0 - ty) + bottom * ty
}

fn blur(data: &[f32], size: usize, sigma: f32) -> Vec<f32> {
    let radius = ((sigma * 3.0) as i64).max(1);
    let mut kernel: Vec<f32> = (-radius..=radius).map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp()).collect();
    let total: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|k| *k /= total);
    let clamp = |v: i64| v.clamp(0, size as i64 - 1) as usize;
    let mut horizontal = vec![0.0f32; size * size];
    for y in 0..size {
        for x in 0..size {
            let mut acc = 0.0;
            for (i, weight) in kernel.iter().enumerate() {
                acc += data[y * size + clamp(x as i64 + i as i64 - radius)] * weight;
            }
            horizontal[y * size + x] = acc;
        }
    }
    let mut out = vec![0.0f32; size * size];
    for y in 0..size {
        for x in 0..size {
            let mut acc = 0.0;
            for (i, weight) in kernel.iter().enumerate() {
                acc += horizontal[clamp(y as i64 + i as i64 - radius) * size + x] * weight;
            }
            out[y * size + x] = acc;
        }
    }
    out
}

fn resample_to_size(rgba: &[u8], width: usize, height: usize) -> Vec<f32> {
    let channel = |index: usize| -> Vec<f32> { (0..width * height).map(|i| rgba[i * 4 + index] as f32).collect() };
    let planes = [channel(0), channel(1), channel(2), channel(3)];
    let mut out = vec![0.0f32; SIZE * SIZE * 4];
    let scale_x = width as f32 / SIZE as f32;
    let scale_y = height as f32 / SIZE as f32;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let fx = ((x as f32 + 0.5) * scale_x - 0.5).clamp(0.0, (width - 1) as f32);
            let fy = ((y as f32 + 0.5) * scale_y - 0.5).clamp(0.0, (height - 1) as f32);
            for (index, plane) in planes.iter().enumerate() {
                out[(y * SIZE + x) * 4 + index] = bilinear(plane, width, height, fx, fy);
            }
        }
    }
    out
}

fn load(rgba: &[u8], width: usize, height: usize) -> Result<Image, Rejection> {
    if width == 0 || width != height || width > MAX_INPUT_SIDE {
        return Err(Rejection::BadInput);
    }
    let needed = width.checked_mul(height).and_then(|pixels| pixels.checked_mul(4)).ok_or(Rejection::BadInput)?;
    if rgba.len() < needed {
        return Err(Rejection::BadInput);
    }
    let interleaved: Vec<f32> = if width == SIZE {
        rgba[..SIZE * SIZE * 4].iter().map(|v| *v as f32).collect()
    } else {
        resample_to_size(rgba, width, height)
    };
    let plane = |index: usize| -> Vec<f32> { (0..SIZE * SIZE).map(|i| interleaved[i * 4 + index]).collect() };
    let (r, g, b, a) = (plane(0), plane(1), plane(2), plane(3));
    let luma = (0..SIZE * SIZE).map(|i| luma(r[i], g[i], b[i])).collect();
    Ok(Image { r, g, b, a, luma })
}

fn shade_from(image: &Image, mask: &[f32]) -> Vec<f32> {
    let mut values: Vec<f32> = (0..SIZE * SIZE).filter(|i| mask[*i] > 0.5).map(|i| image.luma[i]).collect();
    if values.is_empty() {
        values = vec![0.0, 255.0];
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let low = values[(values.len() as f32 * 0.05) as usize];
    let high = values[((values.len() as f32 * 0.95) as usize).min(values.len() - 1)];
    let span = (high - low).max(1.0);
    image.luma.iter().map(|l| SHADE_FLOOR + (1.0 - SHADE_FLOOR) * ((l - low) / span).clamp(0.0, 1.0)).collect()
}

struct Spans {
    rows: Vec<Option<(usize, usize)>>,
    columns: Vec<Option<(usize, usize)>>,
}

fn spans(solid: &[bool]) -> Spans {
    let mut rows = vec![None; SIZE];
    let mut columns = vec![None; SIZE];
    for y in 0..SIZE {
        for x in 0..SIZE {
            if solid[y * SIZE + x] {
                rows[y] = Some(rows[y].map_or((x, x), |(first, _)| (first, x)));
                columns[x] = Some(columns[x].map_or((y, y), |(first, _)| (first, y)));
            }
        }
    }
    Spans { rows, columns }
}

fn remove_small_components(mask: &mut [f32], minimum: f32) {
    let mut seen = vec![false; SIZE * SIZE];
    for start in 0..SIZE * SIZE {
        if mask[start] <= 0.3 || seen[start] {
            continue;
        }
        let mut component = vec![start];
        seen[start] = true;
        let mut cursor = 0;
        while cursor < component.len() {
            let index = component[cursor];
            cursor += 1;
            let (cx, cy) = ((index % SIZE) as i64, (index / SIZE) as i64);
            for dy in -1..=1i64 {
                for dx in -1..=1i64 {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if nx < 0 || ny < 0 || nx >= SIZE as i64 || ny >= SIZE as i64 {
                        continue;
                    }
                    let neighbor = ny as usize * SIZE + nx as usize;
                    if mask[neighbor] > 0.3 && !seen[neighbor] {
                        seen[neighbor] = true;
                        component.push(neighbor);
                    }
                }
            }
        }
        if (component.len() as f32) < minimum {
            for index in component {
                mask[index] = 0.0;
            }
        }
    }
}

fn plate_colors_by_row(
    image: &Image,
    solid: &[bool],
    spans: &Spans,
    bounds: (usize, usize, usize, usize),
) -> Result<BTreeMap<usize, [f32; 3]>, Rejection> {
    let (x0, x1, y0, y1) = bounds;
    let width = x1 - x0;
    let margin = ((width as f32 * 0.10) as usize).max(3);
    let mut samples_by_row: BTreeMap<usize, Vec<[f32; 3]>> = BTreeMap::new();
    for y in y0..y1 {
        let Some((first, last)) = spans.rows[y] else { continue };
        if ((last - first + 1) as f32) < width as f32 * 0.45 {
            continue;
        }
        let candidates = (first + margin..first + margin + 3)
            .chain((last.saturating_sub(margin + 2))..=(last.saturating_sub(margin)));
        let samples: Vec<[f32; 3]> = candidates
            .filter(|x| *x < SIZE && solid[y * SIZE + *x])
            .map(|x| [image.r[y * SIZE + x], image.g[y * SIZE + x], image.b[y * SIZE + x]])
            .collect();
        if samples.len() >= 3 {
            samples_by_row.insert(y, samples);
        }
    }
    if samples_by_row.is_empty() {
        return Err(Rejection::NoPlateModel);
    }
    let mut bins: BTreeMap<[i32; 3], Vec<[f32; 3]>> = BTreeMap::new();
    for sample in samples_by_row.values().flatten() {
        let key = [(sample[0] / 40.0) as i32, (sample[1] / 40.0) as i32, (sample[2] / 40.0) as i32];
        bins.entry(key).or_default().push(*sample);
    }
    let top = bins.values().fold(None::<&Vec<[f32; 3]>>, |best, bin| match best {
        Some(current) if current.len() >= bin.len() => Some(current),
        _ => Some(bin),
    });
    let top = top.ok_or(Rejection::NoPlateModel)?;
    let count = top.len() as f32;
    let modal = [
        top.iter().map(|c| c[0]).sum::<f32>() / count,
        top.iter().map(|c| c[1]).sum::<f32>() / count,
        top.iter().map(|c| c[2]).sum::<f32>() / count,
    ];
    let mut kept = BTreeMap::new();
    for (y, samples) in &samples_by_row {
        let good: Vec<[f32; 3]> = samples.iter().copied().filter(|c| color_distance(*c, modal) < 70.0).collect();
        if good.len() >= 2 {
            kept.insert(*y, median_color(&good));
        }
    }
    if kept.is_empty() {
        return Err(Rejection::NoPlateModel);
    }
    Ok(kept)
}

fn smoothed_plate_colors(rows: &BTreeMap<usize, [f32; 3]>) -> BTreeMap<usize, [f32; 3]> {
    let all: Vec<[f32; 3]> = rows.values().copied().collect();
    let global = median_color(&all);
    let mut lumas: Vec<f32> = all.iter().map(|c| luma(c[0], c[1], c[2])).collect();
    lumas.sort_by(|a, b| a.total_cmp(b));
    let low = lumas[(lumas.len() as f32 * 0.1) as usize];
    let high = lumas[((lumas.len() as f32 * 0.9) as usize).min(lumas.len() - 1)];
    let flat = high - low < 30.0;
    rows.keys()
        .map(|&y| {
            if flat {
                return (y, global);
            }
            let window: Vec<[f32; 3]> =
                rows.iter().filter(|(j, _)| j.abs_diff(y) <= 10).map(|(_, color)| *color).collect();
            (y, median_color(&window))
        })
        .collect()
}

fn extract_plate(
    image: &Image,
    solid: &[bool],
    spans: &Spans,
    bounds: (usize, usize, usize, usize),
) -> Result<Extracted, Rejection> {
    let rows = plate_colors_by_row(image, solid, spans, bounds)?;
    let smoothed = smoothed_plate_colors(&rows);
    let first_key = *smoothed.keys().next().unwrap_or(&0);
    let last_key = *smoothed.keys().next_back().unwrap_or(&0);
    let plate_at = |y: usize| -> [f32; 3] {
        let y = y.clamp(first_key, last_key);
        if let Some(color) = smoothed.get(&y) {
            return *color;
        }
        let nearest = smoothed.keys().min_by_key(|k| k.abs_diff(y)).copied().unwrap_or(first_key);
        smoothed[&nearest]
    };
    let width = bounds.1 - bounds.0;
    let mut mask = vec![0.0f32; SIZE * SIZE];
    for y in 0..SIZE {
        let plate = plate_at(y);
        for x in 0..SIZE {
            let i = y * SIZE + x;
            if image.a[i] < 10.0 {
                continue;
            }
            let distance = color_distance([image.r[i], image.g[i], image.b[i]], plate);
            mask[i] = smooth(10.0, 45.0, distance) * smooth(0.3 * 255.0, 0.9 * 255.0, image.a[i]);
        }
    }
    for y in 0..SIZE {
        for x in 0..SIZE {
            let i = y * SIZE + x;
            let edge = match (spans.rows[y], spans.columns[x]) {
                (Some((first, last)), Some((top, bottom))) => {
                    let dx = (x as i64 - first as i64).min(last as i64 - x as i64);
                    let dy = (y as i64 - top as i64).min(bottom as i64 - y as i64);
                    dx.min(dy) as f32
                }
                _ => -1.0,
            };
            mask[i] *= smooth(0.025 * width as f32, 0.060 * width as f32, edge);
        }
    }
    let plate_area = solid.iter().filter(|s| **s).count() as f32;
    remove_small_components(&mut mask, 0.004 * plate_area);
    let foreground = mask.iter().filter(|v| **v > 0.5).count() as f32 / plate_area;
    if foreground < MIN_FOREGROUND {
        return Err(Rejection::PlainPlate);
    }
    if foreground > MAX_FOREGROUND {
        return Err(Rejection::ForegroundFillsPlate);
    }
    let shade = shade_from(image, &mask);
    Ok(Extracted { mask, shade })
}

fn extract_shape(image: &Image) -> Extracted {
    let mut mask: Vec<f32> = image.a.iter().map(|a| a / 255.0).collect();
    let mut inside: Vec<f32> = (0..SIZE * SIZE).filter(|i| image.a[*i] > 128.0).map(|i| image.luma[i]).collect();
    let inside_count = inside.len().max(1) as f32;
    let middle = median(&mut inside);
    let deviation: Vec<f32> = image.luma.iter().map(|l| (l - middle).abs() / 255.0).collect();
    let carved = (0..SIZE * SIZE).filter(|i| image.a[*i] > 128.0 && deviation[*i] > 0.18).count() as f32 / inside_count;
    if carved < 0.35 {
        for i in 0..SIZE * SIZE {
            mask[i] *= 1.0 - 0.65 * smooth(0.18, 0.45, deviation[i]);
        }
    }
    let shade = shade_from(image, &mask);
    Extracted { mask, shade }
}

fn extract(image: &Image) -> Result<Extracted, Rejection> {
    let solid: Vec<bool> = image.a.iter().map(|a| *a > SOLID_ALPHA).collect();
    let spans = spans(&solid);
    let mut x0 = SIZE;
    let mut x1 = 0;
    let mut y0 = SIZE;
    let mut y1 = 0;
    for (y, row) in spans.rows.iter().enumerate() {
        if let Some((first, last)) = *row {
            x0 = x0.min(first);
            x1 = x1.max(last + 1);
            y0 = y0.min(y);
            y1 = y1.max(y + 1);
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return Err(Rejection::Empty);
    }
    let bounds = (x0, x1, y0, y1);
    let fill = solid.iter().filter(|s| **s).count() as f32 / ((x1 - x0) * (y1 - y0)) as f32;
    if fill >= PLATE_FILL { extract_plate(image, &solid, &spans, bounds) } else { Ok(extract_shape(image)) }
}

fn normalize(extracted: &Extracted) -> Result<Glyph, Rejection> {
    let mut x0 = SIZE;
    let mut x1 = 0;
    let mut y0 = SIZE;
    let mut y1 = 0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            if extracted.mask[y * SIZE + x] > 16.0 / 255.0 {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return Err(Rejection::Empty);
    }
    let (box_width, box_height) = ((x1 - x0) as f32, (y1 - y0) as f32);
    let scale = SIZE as f32 / box_width.max(box_height);
    let offset_x = (SIZE as f32 - box_width * scale) / 2.0;
    let offset_y = (SIZE as f32 - box_height * scale) / 2.0;
    let mut mask = vec![0.0f32; SIZE * SIZE];
    let mut shade = vec![0.0f32; SIZE * SIZE];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let sx = (x as f32 + 0.5 - offset_x) / scale + x0 as f32 - 0.5;
            let sy = (y as f32 + 0.5 - offset_y) / scale + y0 as f32 - 0.5;
            mask[y * SIZE + x] = bilinear(&extracted.mask, SIZE, SIZE, sx, sy);
            shade[y * SIZE + x] = bilinear(&extracted.shade, SIZE, SIZE, sx, sy);
        }
    }
    let mask: Vec<f32> = blur(&mask, SIZE, 0.6).into_iter().map(|v| smooth(0.05, 0.95, v)).collect();
    let coverage = mask.iter().sum::<f32>() / (box_width * scale * box_height * scale);
    if !(MIN_COVERAGE..=MAX_COVERAGE).contains(&coverage) {
        return Err(Rejection::Coverage(coverage));
    }
    let to_byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    Ok(Glyph {
        mask: mask.iter().map(|v| to_byte(*v)).collect(),
        shade: shade.iter().map(|v| to_byte(v.clamp(SHADE_FLOOR, 1.0))).collect(),
    })
}

pub fn glyph_from_rgba(rgba: &[u8], width: usize, height: usize) -> Result<Glyph, Rejection> {
    let image = load(rgba, width, height)?;
    let extracted = extract(&image)?;
    normalize(&extracted)
}

#[cfg(test)]
mod tests {
    use super::*;

    type Pixel = [u8; 4];

    fn render(mut draw: impl FnMut(f32, f32) -> Pixel) -> Vec<u8> {
        let mut out = Vec::with_capacity(SIZE * SIZE * 4);
        for y in 0..SIZE {
            for x in 0..SIZE {
                out.extend_from_slice(&draw(x as f32, y as f32));
            }
        }
        out
    }

    fn inside_rounded_square(x: f32, y: f32, inset: f32, radius: f32) -> bool {
        let center = (SIZE as f32 - 1.0) / 2.0;
        let half = center - inset;
        let qx = (x - center).abs() - (half - radius);
        let qy = (y - center).abs() - (half - radius);
        let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
        outside + qx.max(qy).min(0.0) - radius <= 0.0
    }

    fn plate(color: impl Fn(f32, f32) -> [u8; 3], logo: impl Fn(f32, f32) -> Option<[u8; 3]>) -> Vec<u8> {
        render(|x, y| {
            if !inside_rounded_square(x, y, 4.0, 28.0) {
                return [0, 0, 0, 0];
            }
            let [r, g, b] = logo(x, y).unwrap_or_else(|| color(x, y));
            [r, g, b, 255]
        })
    }

    fn distance(x: f32, y: f32, cx: f32, cy: f32) -> f32 {
        ((x - cx).powi(2) + (y - cy).powi(2)).sqrt()
    }

    fn glyph(rgba: &[u8]) -> Result<Glyph, Rejection> {
        glyph_from_rgba(rgba, SIZE, SIZE)
    }

    fn at(glyph: &Glyph, x: usize, y: usize) -> u8 {
        glyph.mask[y * SIZE + x]
    }

    fn mean_mask(glyph: &Glyph) -> f32 {
        glyph.mask.iter().map(|v| *v as f32).sum::<f32>() / (SIZE * SIZE) as f32 / 255.0
    }

    #[test]
    fn flat_disc_is_not_a_glyph() {
        let disc = render(|x, y| if distance(x, y, 63.5, 63.5) < 62.0 { [40, 110, 230, 255] } else { [0, 0, 0, 0] });
        assert_eq!(glyph(&disc), Err(Rejection::PlainPlate));
    }

    #[test]
    fn flat_square_gradient_without_logo_and_noise_are_not_glyphs() {
        let flat = render(|_, _| [40, 110, 230, 255]);
        let gradient = render(|_, y| [(40.0 + y * 0.8) as u8, 110, (230.0 - y * 0.8) as u8, 255]);
        let mut state = 12345u32;
        let noise = render(|_, _| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let v = (state >> 24) as u8;
            [v, v.wrapping_mul(3), v.wrapping_mul(7), 255]
        });
        assert_eq!(glyph(&flat), Err(Rejection::PlainPlate));
        assert_eq!(glyph(&gradient), Err(Rejection::PlainPlate));
        assert!(matches!(glyph(&noise), Err(Rejection::ForegroundFillsPlate | Rejection::NoPlateModel)));
    }

    #[test]
    fn thin_cross_on_a_plate_becomes_the_glyph_and_the_plate_does_not() {
        let image = plate(
            |_, _| [30, 90, 200],
            |x, y| {
                let on_vertical = (x - 63.5).abs() < 3.0 && (y - 63.5).abs() < 30.0;
                let on_horizontal = (y - 63.5).abs() < 3.0 && (x - 63.5).abs() < 30.0;
                (on_vertical || on_horizontal).then_some([255, 255, 255])
            },
        );
        let result = glyph(&image).expect("cross is a glyph");
        assert!(at(&result, 64, 64) > 200);
        assert!(at(&result, 64, 10) > 200);
        assert!(at(&result, 10, 64) > 200);
        assert_eq!(at(&result, 20, 20), 0);
        assert_eq!(at(&result, 110, 110), 0);
        assert!(mean_mask(&result) < 0.4);
    }

    #[test]
    fn vertical_gradient_plate_leaves_no_horizontal_bands() {
        let image = plate(
            |_, y| [(30.0 + y * 0.9) as u8, (80.0 + y * 0.4) as u8, 190],
            |x, y| (distance(x, y, 63.5, 63.5) < 24.0).then_some([255, 255, 255]),
        );
        let extracted = extract(&load(&image, SIZE, SIZE).unwrap()).expect("logo found");
        for y in 0..SIZE {
            let row = &extracted.mask[y * SIZE..(y + 1) * SIZE];
            let lit = row.iter().filter(|v| **v > 0.5).count();
            let in_logo_rows = (y as f32 - 63.5).abs() < 26.0;
            if !in_logo_rows {
                assert_eq!(lit, 0, "row {y} has {lit} lit pixels outside the logo");
            } else {
                assert!(lit <= 52, "row {y} is wider than the logo: {lit}");
            }
        }
    }

    #[test]
    fn dark_plate_with_a_green_disc_and_dark_waves_keeps_the_disc_only() {
        let image = plate(
            |_, _| [18, 18, 20],
            |x, y| {
                if distance(x, y, 63.5, 63.5) >= 40.0 {
                    return None;
                }
                let wave = [48.0, 64.0, 80.0].iter().any(|center| (y - center).abs() < 3.0);
                if wave { Some([18, 18, 20]) } else { Some([30, 215, 96]) }
            },
        );
        let extracted = extract(&load(&image, SIZE, SIZE).unwrap()).expect("disc found");
        assert!(extracted.mask[56 * SIZE + 64] > 0.9);
        assert!(extracted.mask[90 * SIZE + 64] > 0.9);
        assert!(extracted.mask[64 * SIZE + 64] < 0.1);
        assert_eq!(extracted.mask[16 * SIZE + 16], 0.0);
        assert_eq!(extracted.mask[64 * SIZE + 110], 0.0);
        assert!(glyph(&image).is_ok());
    }

    #[test]
    fn ghost_border_of_a_gradient_plate_is_removed() {
        let image = plate(
            |x, y| {
                let center = (SIZE as f32 - 1.0) / 2.0;
                let edge = (x - center).abs().max((y - center).abs());
                if edge > 58.0 { [120, 160, 230] } else { [30, 90, 200] }
            },
            |x, y| (distance(x, y, 63.5, 63.5) < 18.0).then_some([255, 255, 255]),
        );
        let extracted = extract(&load(&image, SIZE, SIZE).unwrap()).expect("logo found");
        for y in 0..SIZE {
            for x in 0..SIZE {
                let center = (SIZE as f32 - 1.0) / 2.0;
                if (x as f32 - center).abs().max((y as f32 - center).abs()) > 50.0 {
                    assert_eq!(extracted.mask[y * SIZE + x], 0.0, "pixel {x},{y}");
                }
            }
        }
    }

    #[test]
    fn thin_ring_on_transparent_background_is_a_glyph_with_an_empty_center() {
        let ring = render(|x, y| {
            let d = distance(x, y, 63.5, 63.5);
            if d > 44.0 && d < 52.0 { [255, 255, 255, 255] } else { [0, 0, 0, 0] }
        });
        let result = glyph(&ring).expect("ring is a glyph");
        assert_eq!(at(&result, 64, 64), 0);
        assert!(result.mask.iter().any(|v| *v > 200));
    }

    #[test]
    fn dark_and_light_logos_on_transparent_give_the_same_mask() {
        let make = |value: u8| {
            render(move |x, y| {
                let d = distance(x, y, 63.5, 63.5);
                if d > 30.0 && d < 56.0 { [value, value, value, 255] } else { [0, 0, 0, 0] }
            })
        };
        assert_eq!(glyph(&make(10)).unwrap().mask, glyph(&make(245)).unwrap().mask);
    }

    #[test]
    fn small_solid_block_on_a_plate_is_a_blob_and_is_refused() {
        let image = plate(
            |_, _| [30, 90, 200],
            |x, y| ((x - 63.5).abs() < 20.0 && (y - 63.5).abs() < 20.0).then_some([255, 255, 255]),
        );
        assert!(matches!(glyph(&image), Err(Rejection::Coverage(_))));
    }

    #[test]
    fn output_is_square_centered_and_fills_its_longest_side() {
        let image = plate(
            |_, _| [30, 90, 200],
            |x, y| {
                let bar = (y - 63.5).abs() < 4.0 && (x - 63.5).abs() < 36.0;
                let stem = (x - 63.5).abs() < 4.0 && (y - 63.5).abs() < 36.0;
                (bar || stem).then_some([255, 255, 255])
            },
        );
        let result = glyph(&image).unwrap();
        assert_eq!(result.mask.len(), SIZE * SIZE);
        assert_eq!(result.shade.len(), SIZE * SIZE);
        let mut x0 = SIZE;
        let mut x1 = 0;
        let mut y0 = SIZE;
        let mut y1 = 0;
        for y in 0..SIZE {
            for x in 0..SIZE {
                if at(&result, x, y) > 16 {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        assert!(x1 - x0 >= SIZE - 4 && y1 - y0 >= SIZE - 4);
        assert!(((x0 + x1) as i64 - (SIZE as i64 - 1)).abs() <= 2);
        assert!(((y0 + y1) as i64 - (SIZE as i64 - 1)).abs() <= 2);
    }

    #[test]
    fn shade_stays_between_the_floor_and_one() {
        let image = plate(
            |_, _| [30, 90, 200],
            |x, y| {
                let d = distance(x, y, 63.5, 63.5);
                if d < 30.0 {
                    Some([255, 255, 255])
                } else if d < 40.0 {
                    Some([150, 190, 255])
                } else {
                    None
                }
            },
        );
        let result = glyph(&image).unwrap();
        let floor = (SHADE_FLOOR * 255.0).round() as u8;
        assert!(result.shade.iter().all(|v| *v >= floor));
        assert!(result.shade.contains(&255));
        assert!(result.shade.iter().any(|v| *v < 255));
    }

    #[test]
    fn corners_choose_the_plate_or_the_shape_path() {
        let squircle =
            plate(|_, _| [30, 90, 200], |x, y| (distance(x, y, 63.5, 63.5) < 22.0).then_some([255, 255, 255]));
        let opaque_square =
            render(|x, y| if distance(x, y, 63.5, 63.5) < 22.0 { [255, 255, 255, 255] } else { [30, 90, 200, 255] });
        let loose =
            render(
                |x, y| {
                    if (x - 63.5).abs() < 8.0 || (y - 63.5).abs() < 8.0 { [255, 255, 255, 255] } else { [0, 0, 0, 0] }
                },
            );
        assert!(glyph(&squircle).is_ok());
        assert!(glyph(&opaque_square).is_ok());
        let cross = glyph(&loose).unwrap();
        assert_eq!(at(&cross, 10, 10), 0);
        assert!(at(&cross, 64, 10) > 200);
    }

    #[test]
    fn other_input_sizes_are_resampled_and_bad_input_is_rejected() {
        let small = {
            let mut out = Vec::new();
            for y in 0..64usize {
                for x in 0..64usize {
                    let on = (x as f32 - 31.5).abs() < 4.0 || (y as f32 - 31.5).abs() < 4.0;
                    out.extend_from_slice(&if on { [255u8, 255, 255, 255] } else { [0, 0, 0, 0] });
                }
            }
            out
        };
        assert!(glyph_from_rgba(&small, 64, 64).is_ok());
        assert_eq!(glyph_from_rgba(&small, 64, 32), Err(Rejection::BadInput));
        assert_eq!(glyph_from_rgba(&[0u8; 8], 64, 64), Err(Rejection::BadInput));
    }

    #[test]
    fn absurd_dimensions_are_bad_input_and_never_overflow_or_allocate() {
        assert_eq!(glyph_from_rgba(&[], 1usize << 32, 1usize << 32), Err(Rejection::BadInput));
        assert_eq!(glyph_from_rgba(&[], usize::MAX, usize::MAX), Err(Rejection::BadInput));
        assert_eq!(glyph_from_rgba(&[], usize::MAX / 2 + 1, usize::MAX / 2 + 1), Err(Rejection::BadInput));
        assert_eq!(glyph_from_rgba(&[], 0, 0), Err(Rejection::BadInput));
        assert_eq!(glyph_from_rgba(&[0u8; 16], MAX_INPUT_SIDE + 1, MAX_INPUT_SIDE + 1), Err(Rejection::BadInput));
        assert_eq!(glyph_from_rgba(&[], 1usize << 31, 1), Err(Rejection::BadInput));
    }

    #[test]
    fn the_largest_accepted_side_is_still_processed() {
        let side = MAX_INPUT_SIDE;
        let mut pixels = vec![0u8; side * side * 4];
        for y in 0..side {
            for x in 0..side {
                if (x as isize - side as isize / 2).abs() < 120 || (y as isize - side as isize / 2).abs() < 120 {
                    let offset = (y * side + x) * 4;
                    pixels[offset..offset + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
        assert!(glyph_from_rgba(&pixels, side, side).is_ok());
        assert_eq!(glyph(&render(|_, _| [0, 0, 0, 0])), Err(Rejection::Empty));
    }

    #[test]
    fn algorithm_version_is_exported() {
        assert_eq!(ALGO_VERSION, 1);
    }
}
