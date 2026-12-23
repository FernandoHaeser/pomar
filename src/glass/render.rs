#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    High,
    Balanced,
    Simple,
    Flat,
}

pub const VEIL_FADE_START: f32 = 0.78;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub quality: Quality,
    pub intensity: f32,
    pub blur: f32,
    pub radius: f32,
    pub pad: i32,
    pub tint_strength: f32,
    pub dark: bool,
    pub veil: bool,
    pub frost: f32,
    pub min_tint_alpha: f32,
}

pub struct Rgb {
    pub width: usize,
    pub height: usize,
    pub data: Vec<f32>,
}

impl Rgb {
    pub fn new(width: usize, height: usize) -> Rgb {
        Rgb { width, height, data: vec![0.0; width * height * 3] }
    }

    pub fn from_bgra(bytes: &[u8], width: usize, height: usize) -> Rgb {
        let mut image = Rgb::new(width, height);
        for i in 0..width * height {
            image.data[i * 3] = bytes[i * 4 + 2] as f32 / 255.0;
            image.data[i * 3 + 1] = bytes[i * 4 + 1] as f32 / 255.0;
            image.data[i * 3 + 2] = bytes[i * 4] as f32 / 255.0;
        }
        image
    }

    pub fn filled(width: usize, height: usize, color: [f32; 3]) -> Rgb {
        let mut image = Rgb::new(width, height);
        for i in 0..width * height {
            image.data[i * 3..i * 3 + 3].copy_from_slice(&color);
        }
        image
    }

    pub fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        let max_x = (self.width - 1) as f32;
        let max_y = (self.height - 1) as f32;
        let x = x.clamp(0.0, max_x);
        let y = y.clamp(0.0, max_y);
        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;
        let at = |xx: usize, yy: usize, c: usize| self.data[(yy * self.width + xx) * 3 + c];
        let mut out = [0.0; 3];
        for (c, slot) in out.iter_mut().enumerate() {
            let top = at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx;
            let bottom = at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx;
            *slot = top * (1.0 - fy) + bottom * fy;
        }
        out
    }

    pub fn subimage(&self, x0: usize, y0: usize, width: usize, height: usize) -> Rgb {
        let mut out = Rgb::new(width, height);
        for y in 0..height {
            let source_y = (y0 + y).min(self.height.saturating_sub(1));
            let from = (source_y * self.width + x0.min(self.width.saturating_sub(1))) * 3;
            let take = width.min(self.width.saturating_sub(x0)) * 3;
            let to = y * width * 3;
            out.data[to..to + take].copy_from_slice(&self.data[from..from + take]);
        }
        out
    }

    pub fn extreme_color(&self, x0: usize, y0: usize, x1: usize, y1: usize, brightest: bool) -> [f32; 3] {
        let mut best = [0.5; 3];
        let mut best_value = if brightest { -1.0 } else { 2.0 };
        for y in (y0..y1.min(self.height)).step_by(2) {
            for x in (x0..x1.min(self.width)).step_by(2) {
                let i = (y * self.width + x) * 3;
                let color = [self.data[i], self.data[i + 1], self.data[i + 2]];
                let value = crate::glass::contrast::relative_luminance(color);
                if (brightest && value > best_value) || (!brightest && value < best_value) {
                    best_value = value;
                    best = color;
                }
            }
        }
        best
    }
}

pub fn extend_edges(image: &mut Rgb, x0: i32, y0: i32, x1: i32, y1: i32) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let width = image.width as i32;
    let height = image.height as i32;
    if x0 <= 0 && y0 <= 0 && x1 >= width && y1 >= height {
        return;
    }
    for y in 0..height {
        for x in 0..width {
            let cx = x.clamp(x0, x1 - 1);
            let cy = y.clamp(y0, y1 - 1);
            if cx != x || cy != y {
                let from = ((cy * width + cx) * 3) as usize;
                let to = ((y * width + x) * 3) as usize;
                let pixel = [image.data[from], image.data[from + 1], image.data[from + 2]];
                image.data[to..to + 3].copy_from_slice(&pixel);
            }
        }
    }
}

pub fn downsample2(image: &Rgb) -> Rgb {
    let width = (image.width / 2).max(1);
    let height = (image.height / 2).max(1);
    let mut out = Rgb::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let sx = (x * 2).min(image.width - 1);
            let sy = (y * 2).min(image.height - 1);
            let sx1 = (sx + 1).min(image.width - 1);
            let sy1 = (sy + 1).min(image.height - 1);
            for c in 0..3 {
                let at = |xx: usize, yy: usize| image.data[(yy * image.width + xx) * 3 + c];
                out.data[(y * width + x) * 3 + c] = (at(sx, sy) + at(sx1, sy) + at(sx, sy1) + at(sx1, sy1)) * 0.25;
            }
        }
    }
    out
}

pub fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn box_blur_axis(src: &[f32], dst: &mut [f32], width: usize, height: usize, radius: usize, horizontal: bool) {
    let (outer, inner) = if horizontal { (height, width) } else { (width, height) };
    let stride_inner = if horizontal { 3 } else { width * 3 };
    let stride_outer = if horizontal { width * 3 } else { 3 };
    let window = (radius * 2 + 1) as f32;
    for o in 0..outer {
        let base = o * stride_outer;
        for c in 0..3 {
            let at = |i: isize| -> f32 {
                let clamped = i.clamp(0, inner as isize - 1) as usize;
                src[base + clamped * stride_inner + c]
            };
            let mut sum = 0.0;
            for k in -(radius as isize)..=(radius as isize) {
                sum += at(k);
            }
            for i in 0..inner {
                dst[base + i * stride_inner + c] = sum / window;
                sum += at(i as isize + radius as isize + 1) - at(i as isize - radius as isize);
            }
        }
    }
}

pub fn blur(image: &Rgb, radius: usize, passes: usize) -> Rgb {
    if radius == 0 || passes == 0 {
        return Rgb { width: image.width, height: image.height, data: image.data.clone() };
    }
    let mut a = image.data.clone();
    let mut b = vec![0.0; a.len()];
    for _ in 0..passes {
        box_blur_axis(&a, &mut b, image.width, image.height, radius, true);
        box_blur_axis(&b, &mut a, image.width, image.height, radius, false);
    }
    Rgb { width: image.width, height: image.height, data: a }
}

pub struct Shape {
    pub center: (f32, f32),
    pub half: (f32, f32),
    pub radius: f32,
}

impl Shape {
    pub fn distance(&self, x: f32, y: f32) -> f32 {
        let qx = (x - self.center.0).abs() - (self.half.0 - self.radius);
        let qy = (y - self.center.1).abs() - (self.half.1 - self.radius);
        let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
        outside + qx.max(qy).min(0.0) - self.radius
    }

    pub fn outward_normal(&self, x: f32, y: f32) -> (f32, f32) {
        let dx = x - self.center.0;
        let dy = y - self.center.1;
        let qx = dx.abs() - (self.half.0 - self.radius);
        let qy = dy.abs() - (self.half.1 - self.radius);
        let sx = if dx < 0.0 { -1.0 } else { 1.0 };
        let sy = if dy < 0.0 { -1.0 } else { 1.0 };
        if qx > 0.0 && qy > 0.0 {
            let len = (qx * qx + qy * qy).sqrt().max(1e-6);
            (sx * qx / len, sy * qy / len)
        } else if qx > qy {
            (sx, 0.0)
        } else {
            (0.0, sy)
        }
    }
}

fn saturate(c: [f32; 3], amount: f32) -> [f32; 3] {
    let l = luminance(c);
    [l + (c[0] - l) * amount, l + (c[1] - l) * amount, l + (c[2] - l) * amount]
}

pub fn render(blurred: &Rgb, inv_scale: f32, size: (usize, usize), style: &Style, out: &mut [u8]) {
    let (width, height) = size;
    assert_eq!(out.len(), width * height * 4);
    let pad = style.pad as f32;
    let panel_w = width as f32 - pad * 2.0;
    let panel_h = height as f32 - pad * 2.0;
    let radius = style.radius.min(panel_w / 2.0).min(panel_h / 2.0).max(1.0);
    let shape =
        Shape { center: (width as f32 / 2.0, height as f32 / 2.0), half: (panel_w / 2.0, panel_h / 2.0), radius };
    let bezel = (style.radius * 0.75).clamp(6.0, 18.0).min(panel_h / 2.0);
    let refract = match style.quality {
        Quality::High | Quality::Balanced => bezel * 0.85 * style.intensity,
        _ => 0.0,
    };
    let dispersion = if style.quality == Quality::High { 0.07 } else { 0.0 };
    let (tint, tint_alpha) = if style.dark { ([0.07, 0.075, 0.09], 0.22) } else { ([0.96, 0.97, 0.985], 0.14) };
    let tint_alpha = (tint_alpha * style.tint_strength * style.frost).max(style.min_tint_alpha).min(0.9);
    let flat = style.quality == Quality::Flat;
    let light_dir = (-0.62f32, -0.78f32);
    let shadow_reach = pad.max(1.0);
    let shadow_strength = if style.dark { 0.24 } else { 0.14 } * style.intensity.min(1.5);

    for y in 0..height {
        for x in 0..width {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let d = shape.distance(px, py);
            let coverage = (0.5 - d).clamp(0.0, 1.0);
            let shadow_d = shape.distance(px, py - pad * 0.3);
            let shadow = if shadow_d > 0.0 {
                let t = (1.0 - shadow_d / shadow_reach).clamp(0.0, 1.0);
                t * t * shadow_strength
            } else {
                shadow_strength
            };
            let o = (y * width + x) * 4;
            if style.veil {
                if coverage <= 0.0 {
                    out[o..o + 4].copy_from_slice(&[0, 0, 0, 0]);
                    continue;
                }
                let mut color = saturate(blurred.sample(px * inv_scale, py * inv_scale), 1.06);
                let (veil_tint, veil_alpha) =
                    if style.dark { ([0.06, 0.07, 0.09], 0.14) } else { ([0.97, 0.975, 0.99], 0.10) };
                let veil_alpha = (veil_alpha * style.tint_strength * style.frost).max(style.min_tint_alpha).min(0.9);
                for c in 0..3 {
                    color[c] = color[c] * (1.0 - veil_alpha) + veil_tint[c] * veil_alpha;
                }
                let t = ((py - pad) / panel_h.max(1.0)).clamp(0.0, 1.0);
                let ramp = ((t - VEIL_FADE_START) / (1.0 - VEIL_FADE_START)).clamp(0.0, 1.0);
                let fade = 1.0 - ramp.powi(2) * (3.0 - 2.0 * ramp);
                let alpha = coverage * fade;
                out[o] = (color[2] * alpha * 255.0).round() as u8;
                out[o + 1] = (color[1] * alpha * 255.0).round() as u8;
                out[o + 2] = (color[0] * alpha * 255.0).round() as u8;
                out[o + 3] = (alpha * 255.0).round() as u8;
                continue;
            }
            if coverage <= 0.0 {
                let a = (shadow * 255.0) as u8;
                out[o..o + 4].copy_from_slice(&[0, 0, 0, a]);
                continue;
            }
            let depth = (-d).max(0.0);
            let (nx, ny) = shape.outward_normal(px, py);
            let edge_t = if depth < bezel { 1.0 - depth / bezel } else { 0.0 };
            let shift = refract * edge_t * edge_t;
            let mut color = if flat {
                [0.5, 0.5, 0.5]
            } else if shift > 0.01 {
                let r = blurred.sample(
                    (px - nx * shift * (1.0 + dispersion)) * inv_scale,
                    (py - ny * shift * (1.0 + dispersion)) * inv_scale,
                )[0];
                let g = blurred.sample((px - nx * shift) * inv_scale, (py - ny * shift) * inv_scale)[1];
                let b = blurred.sample(
                    (px - nx * shift * (1.0 - dispersion)) * inv_scale,
                    (py - ny * shift * (1.0 - dispersion)) * inv_scale,
                )[2];
                [r, g, b]
            } else {
                blurred.sample(px * inv_scale, py * inv_scale)
            };
            if !flat {
                let boost = match style.quality {
                    Quality::High | Quality::Balanced => 1.0 + 0.14 * style.intensity,
                    _ => 1.06,
                };
                color = saturate(color, boost);
            }
            let alpha_tint = if flat { 0.82 } else { tint_alpha };
            for c in 0..3 {
                color[c] = color[c] * (1.0 - alpha_tint) + tint[c] * alpha_tint;
            }

            let glow = edge_t * edge_t * 0.03 * style.intensity;
            let top_gloss = (1.0 - (py - pad) / (panel_h * 0.55)).clamp(0.0, 1.0) * 0.02 * style.intensity;
            let facing = (nx * light_dir.0 + ny * light_dir.1).max(0.0);
            let backing = (-(nx * light_dir.0 + ny * light_dir.1)).max(0.0);
            let rim_width = 1.4;
            let rim = (1.0 - depth / rim_width).clamp(0.0, 1.0);
            let specular = rim * (0.10 + 0.34 * facing + 0.10 * backing) * style.intensity.min(1.4);
            let lift = glow + top_gloss + specular + 0.01 * style.tint_strength.min(1.0);
            for value in color.iter_mut() {
                *value = (*value + lift * (1.0 - *value * 0.35)).clamp(0.0, 1.0);
            }

            let panel_a = coverage;
            let out_a = panel_a + shadow * (1.0 - panel_a);
            out[o] = (color[2] * panel_a * 255.0).round() as u8;
            out[o + 1] = (color[1] * panel_a * 255.0).round() as u8;
            out[o + 2] = (color[0] * panel_a * 255.0).round() as u8;
            out[o + 3] = (out_a * 255.0).round() as u8;
        }
    }
}

pub fn hash_sampled(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x100000001b3);
        i += 29;
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(quality: Quality) -> Style {
        Style {
            quality,
            intensity: 1.0,
            blur: 12.0,
            radius: 20.0,
            pad: 10,
            tint_strength: 1.0,
            dark: true,
            veil: false,
            frost: 1.0,
            min_tint_alpha: 0.0,
        }
    }

    fn gradient(width: usize, height: usize) -> Rgb {
        let mut image = Rgb::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let v = x as f32 / width as f32;
                let i = (y * width + x) * 3;
                image.data[i] = v;
                image.data[i + 1] = 1.0 - v;
                image.data[i + 2] = 0.5;
            }
        }
        image
    }

    #[test]
    fn distance_is_negative_inside_and_positive_outside() {
        let shape = Shape { center: (50.0, 20.0), half: (40.0, 15.0), radius: 10.0 };
        assert!(shape.distance(50.0, 20.0) < 0.0);
        assert!(shape.distance(0.0, 0.0) > 0.0);
        assert!((shape.distance(10.0, 20.0)).abs() < 1e-3);
    }

    #[test]
    fn normal_points_outward() {
        let shape = Shape { center: (50.0, 20.0), half: (40.0, 15.0), radius: 10.0 };
        assert_eq!(shape.outward_normal(95.0, 20.0), (1.0, 0.0));
        assert_eq!(shape.outward_normal(50.0, 2.0), (0.0, -1.0));
        let (nx, ny) = shape.outward_normal(88.0, 33.0);
        assert!(nx > 0.0 && ny > 0.0);
    }

    #[test]
    fn blur_keeps_constant_image() {
        let image = Rgb::filled(20, 10, [0.3, 0.6, 0.9]);
        let blurred = blur(&image, 3, 3);
        for value in blurred.data.chunks(3) {
            assert!((value[0] - 0.3).abs() < 1e-4 && (value[2] - 0.9).abs() < 1e-4);
        }
    }

    #[test]
    fn blur_smooths_a_step() {
        let mut image = Rgb::filled(30, 3, [0.0, 0.0, 0.0]);
        for y in 0..3 {
            for x in 15..30 {
                image.data[(y * 30 + x) * 3] = 1.0;
            }
        }
        let blurred = blur(&image, 4, 2);
        let edge = blurred.data[(15) * 3];
        assert!(edge > 0.2 && edge < 0.8);
    }

    #[test]
    fn render_has_opaque_center_clear_corner_and_soft_shadow() {
        let image = gradient(120, 60);
        let mut out = vec![0u8; 120 * 60 * 4];
        render(&image, 1.0, (120, 60), &style(Quality::High), &mut out);
        let center = (30 * 120 + 60) * 4;
        assert_eq!(out[center + 3], 255);
        let corner = 3;
        assert!(out[corner] < 40);
        let below_panel = ((60 - 4) * 120 + 60) * 4;
        assert!(out[below_panel + 3] > 0 && out[below_panel + 3] < 255);
    }

    fn center_luminance(backdrop: f32, dark: bool, veil: bool) -> f32 {
        let image = Rgb::filled(200, 120, [backdrop; 3]);
        let mut out = vec![0u8; 200 * 120 * 4];
        let mut s = style(Quality::High);
        s.dark = dark;
        s.veil = veil;
        render(&image, 1.0, (200, 120), &s, &mut out);
        let i = (60 * 200 + 100) * 4;
        luminance([out[i + 2] as f32 / 255.0, out[i + 1] as f32 / 255.0, out[i] as f32 / 255.0])
    }

    #[test]
    fn glass_interior_stays_close_to_the_backdrop_brightness() {
        assert!(center_luminance(0.2, true, false) - 0.2 < 0.06);
        assert!(center_luminance(0.5, false, false) - 0.5 < 0.09);
        assert!(center_luminance(0.5, false, true) - 0.5 < 0.09);
        assert!(center_luminance(0.85, false, false) < 0.9);
    }

    #[test]
    fn veil_stays_opaque_through_the_band_where_bar_text_sits() {
        let image = Rgb::filled(200, 60, [0.5; 3]);
        let mut out = vec![0u8; 200 * 60 * 4];
        let mut s = style(Quality::Simple);
        s.veil = true;
        s.radius = 0.0;
        s.pad = 8;
        render(&image, 1.0, (200, 60), &s, &mut out);
        let panel_h = 60.0 - 16.0;
        let alpha_at = |t: f32| out[((8.0 + panel_h * t) as usize * 200 + 100) * 4 + 3];
        let top = alpha_at(0.05);
        assert!(alpha_at(0.72) >= top - 2);
        assert!(alpha_at(0.98) < top / 2);
    }

    #[test]
    fn refraction_changes_edge_pixels_only() {
        let image = gradient(160, 80);
        let mut high = vec![0u8; 160 * 80 * 4];
        let mut simple = vec![0u8; 160 * 80 * 4];
        render(&image, 1.0, (160, 80), &style(Quality::High), &mut high);
        render(&image, 1.0, (160, 80), &style(Quality::Simple), &mut simple);
        let edge = (40 * 160 + 16) * 4;
        let middle = (40 * 160 + 80) * 4;
        let diff =
            |i: usize| (high[i] as i32 - simple[i] as i32).abs() + (high[i + 2] as i32 - simple[i + 2] as i32).abs();
        assert!(diff(edge) > diff(middle));
    }

    #[test]
    fn flat_quality_ignores_backdrop() {
        let a = Rgb::filled(100, 50, [1.0, 0.0, 0.0]);
        let b = Rgb::filled(100, 50, [0.0, 0.0, 1.0]);
        let mut out_a = vec![0u8; 100 * 50 * 4];
        let mut out_b = vec![0u8; 100 * 50 * 4];
        render(&a, 1.0, (100, 50), &style(Quality::Flat), &mut out_a);
        render(&b, 1.0, (100, 50), &style(Quality::Flat), &mut out_b);
        assert_eq!(out_a, out_b);
    }

    #[test]
    fn extend_edges_replicates_visible_pixels() {
        let mut image = Rgb::filled(10, 10, [0.0, 0.0, 0.0]);
        for y in 2..10 {
            for x in 0..10 {
                let i = (y * 10 + x) * 3;
                image.data[i] = 0.8;
            }
        }
        extend_edges(&mut image, 0, 2, 10, 10);
        assert!((image.data[0] - 0.8).abs() < 1e-6);
        assert!((image.data[(10 + 5) * 3] - 0.8).abs() < 1e-6);
    }

    #[test]
    fn half_resolution_render_matches_full_size_output_dimensions() {
        let image = gradient(160, 80);
        let half = downsample2(&image);
        assert_eq!((half.width, half.height), (80, 40));
        let mut out = vec![0u8; 160 * 80 * 4];
        render(&half, 0.5, (160, 80), &style(Quality::High), &mut out);
        assert_eq!(out[((40 * 160) + 80) * 4 + 3], 255);
    }

    #[test]
    fn hash_changes_with_content() {
        let a = vec![0u8; 1000];
        let mut b = a.clone();
        b[29] = 5;
        assert_ne!(hash_sampled(&a), hash_sampled(&b));
    }
}
