pub const TEXT_ON_DARK: [f32; 3] = [0.961, 0.965, 0.973];
pub const TEXT_ON_LIGHT: [f32; 3] = [0.086, 0.094, 0.114];
pub const DARK_TINT: [f32; 3] = [0.07, 0.075, 0.09];
pub const LIGHT_TINT: [f32; 3] = [0.96, 0.97, 0.985];
pub const TARGET_RATIO: f32 = 5.5;
pub const MAX_TINT_ALPHA: f32 = 0.9;

fn linear(channel: f32) -> f32 {
    let c = channel.clamp(0.0, 1.0);
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn relative_luminance(rgb: [f32; 3]) -> f32 {
    0.2126 * linear(rgb[0]) + 0.7152 * linear(rgb[1]) + 0.0722 * linear(rgb[2])
}

pub fn contrast_ratio(a: [f32; 3], b: [f32; 3]) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn mix(base: [f32; 3], over: [f32; 3], alpha: f32) -> [f32; 3] {
    [
        base[0] * (1.0 - alpha) + over[0] * alpha,
        base[1] * (1.0 - alpha) + over[1] * alpha,
        base[2] * (1.0 - alpha) + over[2] * alpha,
    ]
}

pub fn min_tint_alpha(worst_backdrop: [f32; 3], dark: bool, base_alpha: f32) -> f32 {
    let (tint, text) = if dark { (DARK_TINT, TEXT_ON_DARK) } else { (LIGHT_TINT, TEXT_ON_LIGHT) };
    let base = base_alpha.clamp(0.0, MAX_TINT_ALPHA);
    if contrast_ratio(mix(worst_backdrop, tint, base), text) >= TARGET_RATIO {
        return base;
    }
    if contrast_ratio(mix(worst_backdrop, tint, MAX_TINT_ALPHA), text) < TARGET_RATIO {
        return MAX_TINT_ALPHA;
    }
    let (mut low, mut high) = (base, MAX_TINT_ALPHA);
    for _ in 0..20 {
        let middle = (low + high) / 2.0;
        if contrast_ratio(mix(worst_backdrop, tint, middle), text) >= TARGET_RATIO {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

pub fn smooth(previous: Option<f32>, target: f32, rate: f32) -> f32 {
    match previous {
        None => target,
        Some(value) => {
            let step = (target - value) * rate;
            if step.abs() < 0.002 { target } else { value + step }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_21_to_1() {
        assert!((contrast_ratio([0.0; 3], [1.0; 3]) - 21.0).abs() < 0.01);
    }

    #[test]
    fn dark_glass_keeps_light_text_legible_on_every_backdrop() {
        for step in 0..=20 {
            let level = step as f32 / 20.0;
            let backdrop = [level; 3];
            let alpha = min_tint_alpha(backdrop, true, 0.22);
            assert!(alpha >= 0.22 && alpha <= MAX_TINT_ALPHA);
            let result = mix(backdrop, DARK_TINT, alpha);
            assert!(contrast_ratio(result, TEXT_ON_DARK) >= 4.5, "level {level}");
        }
    }

    #[test]
    fn light_glass_keeps_dark_text_legible_on_every_backdrop() {
        for step in 0..=20 {
            let level = step as f32 / 20.0;
            let backdrop = [level; 3];
            let alpha = min_tint_alpha(backdrop, false, 0.14);
            let result = mix(backdrop, LIGHT_TINT, alpha);
            assert!(contrast_ratio(result, TEXT_ON_LIGHT) >= 4.5, "level {level}");
        }
    }

    #[test]
    fn colored_backdrops_are_covered_too() {
        for backdrop in [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 1.0], [0.9, 0.5, 0.1]] {
            let dark = min_tint_alpha(backdrop, true, 0.22);
            assert!(contrast_ratio(mix(backdrop, DARK_TINT, dark), TEXT_ON_DARK) >= 4.5);
            let light = min_tint_alpha(backdrop, false, 0.14);
            assert!(contrast_ratio(mix(backdrop, LIGHT_TINT, light), TEXT_ON_LIGHT) >= 4.5);
        }
    }

    #[test]
    fn base_alpha_is_kept_when_already_legible() {
        assert_eq!(min_tint_alpha([0.1; 3], true, 0.22), 0.22);
    }

    #[test]
    fn smoothing_converges_without_overshoot() {
        let mut value = Some(0.2);
        for _ in 0..60 {
            value = Some(smooth(value, 0.8, 0.25));
            assert!(value.unwrap() <= 0.8 + 1e-6);
        }
        assert_eq!(value, Some(0.8));
        assert_eq!(smooth(None, 0.5, 0.25), 0.5);
    }
}
