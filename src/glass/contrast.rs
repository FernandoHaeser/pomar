pub const TEXT_ON_DARK: [f32; 3] = [0.961, 0.965, 0.973];
pub const TEXT_ON_LIGHT: [f32; 3] = [0.086, 0.094, 0.114];
pub const DARK_TINT: [f32; 3] = [0.07, 0.075, 0.09];
pub const LIGHT_TINT: [f32; 3] = [0.96, 0.97, 0.985];
pub const TARGET_RATIO: f32 = 4.7;
pub const FAINTEST_TEXT_ALPHA: f32 = 0.72;
#[cfg(test)]
pub const MIN_TEXT_RATIO: f32 = 4.5;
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

pub fn faintest_text(glass: [f32; 3], text: [f32; 3]) -> [f32; 3] {
    mix(glass, text, FAINTEST_TEXT_ALPHA)
}

pub fn text_ratio(glass: [f32; 3], text: [f32; 3]) -> f32 {
    contrast_ratio(glass, faintest_text(glass, text))
}

pub fn min_tint_alpha(worst_backdrop: [f32; 3], dark: bool, base_alpha: f32) -> f32 {
    let (tint, text) = if dark { (DARK_TINT, TEXT_ON_DARK) } else { (LIGHT_TINT, TEXT_ON_LIGHT) };
    let base = base_alpha.clamp(0.0, MAX_TINT_ALPHA);
    if text_ratio(mix(worst_backdrop, tint, base), text) >= TARGET_RATIO {
        return base;
    }
    if text_ratio(mix(worst_backdrop, tint, MAX_TINT_ALPHA), text) < TARGET_RATIO {
        return MAX_TINT_ALPHA;
    }
    let (mut low, mut high) = (base, MAX_TINT_ALPHA);
    for _ in 0..20 {
        let middle = (low + high) / 2.0;
        if text_ratio(mix(worst_backdrop, tint, middle), text) >= TARGET_RATIO {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

pub fn required_alpha(worst_backdrop: [f32; 3], dark: bool) -> f32 {
    let (tint, text) = if dark { (DARK_TINT, TEXT_ON_DARK) } else { (LIGHT_TINT, TEXT_ON_LIGHT) };
    if text_ratio(worst_backdrop, text) >= TARGET_RATIO {
        return 0.0;
    }
    if text_ratio(mix(worst_backdrop, tint, MAX_TINT_ALPHA), text) < TARGET_RATIO {
        return MAX_TINT_ALPHA;
    }
    let (mut low, mut high) = (0.0f32, MAX_TINT_ALPHA);
    for _ in 0..20 {
        let middle = (low + high) / 2.0;
        if text_ratio(mix(worst_backdrop, tint, middle), text) >= TARGET_RATIO {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

pub fn legible_opacity(user_opacity: f32, required_alpha: f32, applied_alpha: f32) -> f32 {
    let needed = (required_alpha / applied_alpha.max(0.01)).min(1.0);
    user_opacity.clamp(0.0, 1.0).max(needed)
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
            assert!((0.22..=MAX_TINT_ALPHA).contains(&alpha));
            let result = mix(backdrop, DARK_TINT, alpha);
            assert!(text_ratio(result, TEXT_ON_DARK) >= MIN_TEXT_RATIO, "level {level}");
        }
    }

    #[test]
    fn light_glass_keeps_dark_text_legible_on_every_backdrop() {
        for step in 0..=20 {
            let level = step as f32 / 20.0;
            let backdrop = [level; 3];
            let alpha = min_tint_alpha(backdrop, false, 0.14);
            let result = mix(backdrop, LIGHT_TINT, alpha);
            assert!(text_ratio(result, TEXT_ON_LIGHT) >= MIN_TEXT_RATIO, "level {level}");
        }
    }

    #[test]
    fn colored_backdrops_are_covered_too() {
        for backdrop in [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 1.0], [0.9, 0.5, 0.1]] {
            let dark = min_tint_alpha(backdrop, true, 0.22);
            assert!(text_ratio(mix(backdrop, DARK_TINT, dark), TEXT_ON_DARK) >= MIN_TEXT_RATIO);
            let light = min_tint_alpha(backdrop, false, 0.14);
            assert!(text_ratio(mix(backdrop, LIGHT_TINT, light), TEXT_ON_LIGHT) >= MIN_TEXT_RATIO);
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

    fn css_alpha(css: &str, name: &str, scope_after: &str) -> f32 {
        let start = css.find(scope_after).expect("scope");
        let line = css[start..].lines().find(|l| l.trim_start().starts_with(name)).expect("token");
        let inner = line.split("rgba(").nth(1).expect("rgba").split(')').next().unwrap();
        inner.split(',').nth(3).unwrap().trim().parse().unwrap()
    }

    #[test]
    fn stylesheet_text_tokens_are_not_fainter_than_the_guaranteed_alpha() {
        let css = include_str!("../../ui/shared.css");
        for (scope, _dark) in [(":root {", true), ("html[data-mode=\"light\"] {", false)] {
            for token in ["--fg-dim", "--fg-faint"] {
                let alpha = css_alpha(css, token, scope);
                assert!(alpha >= FAINTEST_TEXT_ALPHA, "{scope} {token} {alpha}");
            }
        }
    }

    #[test]
    fn every_stylesheet_text_color_reaches_the_minimum_ratio_on_light_dark_and_coloured_backdrops() {
        let css = include_str!("../../ui/shared.css");
        let backdrops: Vec<[f32; 3]> = (0..=10)
            .map(|i| [i as f32 / 10.0; 3])
            .chain([[0.2, 0.6, 0.15], [0.8, 0.2, 0.2], [0.1, 0.2, 0.8], [0.95, 0.9, 0.3], [0.3, 0.8, 0.8]])
            .collect();
        for (scope, dark, base, text) in
            [(":root {", true, 0.22, TEXT_ON_DARK), ("html[data-mode=\"light\"] {", false, 0.14, TEXT_ON_LIGHT)]
        {
            for token in ["--fg-dim", "--fg-faint"] {
                let alpha = css_alpha(css, token, scope);
                let tint = if dark { DARK_TINT } else { LIGHT_TINT };
                for backdrop in &backdrops {
                    let tint_alpha = min_tint_alpha(*backdrop, dark, base);
                    let glass = mix(*backdrop, tint, tint_alpha);
                    let ratio = contrast_ratio(glass, mix(glass, text, alpha));
                    assert!(ratio >= MIN_TEXT_RATIO, "{token} on {backdrop:?} dark={dark}: {ratio}");
                }
            }
        }
    }

    fn css_rgba(css: &str, name: &str, scope_after: &str) -> [f32; 4] {
        let start = css.find(scope_after).expect("scope");
        let line = css[start..].lines().find(|l| l.trim_start().starts_with(name)).expect("token");
        let inner = line.split("rgba(").nth(1).expect("rgba").split(')').next().unwrap();
        let parts: Vec<f32> = inner.split(',').map(|v| v.trim().parse().unwrap()).collect();
        [parts[0] / 255.0, parts[1] / 255.0, parts[2] / 255.0, parts[3]]
    }

    #[test]
    fn selected_segment_text_reaches_the_minimum_ratio_on_every_backdrop() {
        let css = include_str!("../../ui/settings.css");
        let backdrops: Vec<[f32; 3]> = (0..=10)
            .map(|i| [i as f32 / 10.0; 3])
            .chain([[0.2, 0.6, 0.15], [0.8, 0.2, 0.2], [0.1, 0.2, 0.8], [0.95, 0.9, 0.3], [0.3, 0.8, 0.8]])
            .collect();
        for (scope, dark, base, text) in
            [(":root {", true, 0.22, TEXT_ON_DARK), ("html[data-mode=\"light\"] {", false, 0.14, TEXT_ON_LIGHT)]
        {
            let segment = css_rgba(css, "--seg-on", scope);
            let tint = if dark { DARK_TINT } else { LIGHT_TINT };
            for backdrop in &backdrops {
                let glass = mix(*backdrop, tint, min_tint_alpha(*backdrop, dark, base));
                let pill = mix(glass, [segment[0], segment[1], segment[2]], segment[3]);
                let ratio = contrast_ratio(pill, text);
                assert!(ratio >= MIN_TEXT_RATIO, "selected segment on {backdrop:?} dark={dark}: {ratio}");
                let track = css_rgba(css, "--seg-track", scope);
                let idle = mix(glass, [track[0], track[1], track[2]], track[3]);
                let idle_ratio = contrast_ratio(idle, text);
                assert!(idle_ratio >= MIN_TEXT_RATIO, "idle segment on {backdrop:?} dark={dark}: {idle_ratio}");
            }
        }
    }

    #[test]
    fn installer_text_reaches_the_minimum_ratio_over_its_dark_scrim() {
        let css = include_str!("../../installer/ui/style.css");
        let scrim = css
            .lines()
            .find(|l| l.contains("--scrim:"))
            .and_then(|l| l.split("rgba(").nth(1))
            .and_then(|l| l.split(')').next())
            .map(|inner| inner.split(',').map(|v| v.trim().parse::<f32>().unwrap()).collect::<Vec<_>>())
            .expect("scrim token");
        let colour = [scrim[0] / 255.0, scrim[1] / 255.0, scrim[2] / 255.0];
        let alpha = scrim[3];
        let faint = css_alpha(css, "--fg-faint", ":root {");
        let dim = css_alpha(css, "--fg-dim", ":root {");
        assert!(faint >= FAINTEST_TEXT_ALPHA && dim >= faint);
        let text = [246.0 / 255.0, 248.0 / 255.0, 244.0 / 255.0];
        for level in 0..=10 {
            let backdrop = [level as f32 / 10.0; 3];
            let glass = mix(backdrop, colour, alpha);
            for token_alpha in [faint, dim, 1.0] {
                let ratio = contrast_ratio(glass, mix(glass, text, token_alpha));
                assert!(ratio >= MIN_TEXT_RATIO, "level {level} alpha {token_alpha}: {ratio}");
            }
        }
    }

    #[test]
    fn translucent_windows_are_raised_until_the_tint_reaches_the_required_strength() {
        let backdrops = [[1.0; 3], [0.0; 3], [0.27, 0.67, 0.24], [0.94, 0.86, 0.24], [0.5; 3]];
        for backdrop in backdrops {
            for dark in [true, false] {
                let base = if dark { 0.14 } else { 0.10 };
                let applied = min_tint_alpha(backdrop, dark, base);
                let required = required_alpha(backdrop, dark);
                let opacity = legible_opacity(0.55, required, applied);
                assert!((0.55..=1.0).contains(&opacity));
                let tint = if dark { DARK_TINT } else { LIGHT_TINT };
                let text = if dark { TEXT_ON_DARK } else { TEXT_ON_LIGHT };
                let glass = mix(backdrop, mix(backdrop, tint, applied), opacity);
                if required < MAX_TINT_ALPHA {
                    assert!(text_ratio(glass, text) >= MIN_TEXT_RATIO - 0.05, "{backdrop:?} dark={dark}");
                }
            }
        }
    }

    #[test]
    fn user_opacity_is_kept_when_the_backdrop_is_already_legible() {
        assert_eq!(required_alpha([0.1; 3], true), 0.0);
        assert_eq!(legible_opacity(0.55, 0.0, 0.14), 0.55);
    }
}
