use base64::Engine;

const ICONS: [(&[&str], &str); 6] = [
    (&["calc", "calculator", "calculatorapp"], include_str!("../assets/icons/calculator.svg")),
    (&["cmd", "wt", "windowsterminal", "powershell", "pwsh"], include_str!("../assets/icons/terminal.svg")),
    (&["notepad"], include_str!("../assets/icons/notepad.svg")),
    (
        &["systemsettings", "ms-settings", "control", "immersivecontrolpanel"],
        include_str!("../assets/icons/settings.svg"),
    ),
    (&["pomar:settings"], include_str!("../assets/icons/pomar.svg")),
    (&["mspaint", "paint"], include_str!("../assets/icons/paint.svg")),
];

struct GlyphEntry {
    stems: &'static [&'static str],
    packages: &'static [&'static str],
    svg: &'static str,
}

const GLYPHS: [GlyphEntry; 9] = [
    GlyphEntry { stems: &["explorer"], packages: &[], svg: include_str!("../assets/glyphs/explorer.svg") },
    GlyphEntry {
        stems: &["cmd", "wt", "windowsterminal", "powershell", "pwsh"],
        packages: &["microsoft.windowsterminal_", "microsoft.windowsterminalpreview_"],
        svg: include_str!("../assets/glyphs/terminal.svg"),
    },
    GlyphEntry {
        stems: &["notepad"],
        packages: &["microsoft.windowsnotepad_"],
        svg: include_str!("../assets/glyphs/notepad.svg"),
    },
    GlyphEntry {
        stems: &["systemsettings", "ms-settings", "control", "immersivecontrolpanel"],
        packages: &["windows.immersivecontrolpanel_"],
        svg: include_str!("../assets/glyphs/settings.svg"),
    },
    GlyphEntry {
        stems: &["calc", "calculator", "calculatorapp"],
        packages: &["microsoft.windowscalculator_"],
        svg: include_str!("../assets/glyphs/calculator.svg"),
    },
    GlyphEntry {
        stems: &["mspaint", "paint"],
        packages: &["microsoft.paint_"],
        svg: include_str!("../assets/glyphs/paint.svg"),
    },
    GlyphEntry { stems: &["taskmgr"], packages: &[], svg: include_str!("../assets/glyphs/task-manager.svg") },
    GlyphEntry {
        stems: &["shell:recyclebinfolder"],
        packages: &[],
        svg: include_str!("../assets/glyphs/recycle-bin.svg"),
    },
    GlyphEntry { stems: &["pomar:settings"], packages: &[], svg: include_str!("../assets/glyphs/pomar.svg") },
];

const GENERIC_GLYPH: &str = include_str!("../assets/glyphs/app.svg");

fn svg_data_uri(svg: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    format!("data:image/svg+xml;base64,{encoded}")
}

fn normalized_stem(path: &str) -> String {
    let mut stem = stem(path);
    if stem.starts_with("ms-settings") {
        stem = "ms-settings".to_string();
    }
    stem
}

pub fn builtin_glyph(path: &str, aumid: Option<&str>) -> Option<String> {
    let stem = normalized_stem(path);
    let package = aumid.map(str::to_ascii_lowercase);
    let entry = GLYPHS.iter().find(|entry| {
        entry.stems.contains(&stem.as_str())
            || package.as_deref().is_some_and(|id| entry.packages.iter().any(|prefix| id.starts_with(prefix)))
    })?;
    Some(svg_data_uri(entry.svg))
}

fn is_shortcut(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("lnk"))
}

pub fn builtin_glyph_for_item(launch_path: &str, exe_key: &str, aumid: Option<&str>) -> Option<String> {
    let identity = if is_shortcut(launch_path) { exe_key } else { launch_path };
    let identity = if is_shortcut(identity) { "" } else { identity };
    builtin_glyph(identity, aumid)
}

pub fn generic_glyph() -> String {
    svg_data_uri(GENERIC_GLYPH)
}

pub fn stem(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name);
    stem.to_ascii_lowercase()
}

pub fn builtin_icon(path: &str) -> Option<String> {
    let stem = normalized_stem(path);
    let (_, svg) = ICONS.iter().find(|(names, _)| names.contains(&stem.as_str()))?;
    Some(svg_data_uri(svg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_apps_get_own_icons_regardless_of_case_and_folder() {
        assert!(builtin_icon("C:\\Windows\\System32\\calc.exe").is_some());
        assert!(builtin_icon("C:\\WINDOWS\\System32\\CMD.EXE").is_some());
        assert!(builtin_icon("%WINDIR%\\notepad.exe").is_some());
        assert!(builtin_icon("C:\\Windows\\ImmersiveControlPanel\\SystemSettings.exe").is_some());
    }

    #[test]
    fn windows_settings_variants_share_the_own_icon() {
        assert_eq!(builtin_icon("ms-settings:display"), builtin_icon("ms-settings:"));
        assert!(builtin_icon("ms-settings:display").is_some());
        assert!(builtin_icon("C:\\Windows\\System32\\control.exe").is_some());
    }

    #[test]
    fn pomar_item_uses_the_brand_symbol() {
        assert!(builtin_icon("pomar:settings").is_some());
    }

    #[test]
    fn unknown_apps_keep_their_own_icon() {
        assert!(builtin_icon("C:\\Program Files\\App\\app.exe").is_none());
        assert!(builtin_icon("C:\\Windows\\explorer.exe").is_none());
    }

    #[test]
    fn stem_handles_missing_extension() {
        assert_eq!(stem("C:\\x\\Tool"), "tool");
        assert_eq!(stem("a/b/c.EXE"), "c");
    }

    const ALLOWED_TAGS: [&str; 9] = ["svg", "g", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon"];
    const ALLOWED_ATTRIBUTES: [&str; 28] = [
        "xmlns",
        "viewBox",
        "d",
        "x",
        "y",
        "cx",
        "cy",
        "r",
        "rx",
        "ry",
        "width",
        "height",
        "x1",
        "y1",
        "x2",
        "y2",
        "points",
        "transform",
        "fill",
        "stroke",
        "stroke-width",
        "stroke-linecap",
        "stroke-linejoin",
        "fill-rule",
        "clip-rule",
        "opacity",
        "stroke-opacity",
        "fill-opacity",
    ];
    const FORBIDDEN_FRAGMENTS: [&str; 8] =
        ["href", "script", "style", "url(", "image", "foreignobject", "<!entity", "<!doctype"];

    fn glyph_violations(svg: &str) -> Vec<String> {
        let mut problems = Vec::new();
        let lower = svg.to_ascii_lowercase();
        for fragment in FORBIDDEN_FRAGMENTS {
            if lower.contains(fragment) {
                problems.push(format!("forbidden fragment {fragment}"));
            }
        }
        for tag in svg.split('<').skip(1) {
            let body = tag.trim_start_matches('/');
            let name: String = body.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if !ALLOWED_TAGS.contains(&name.as_str()) {
                problems.push(format!("tag {name} not allowed"));
            }
            let head = body.split('>').next().unwrap_or("");
            for part in head.split('=').collect::<Vec<_>>().windows(2) {
                let attribute: String = part[0]
                    .chars()
                    .rev()
                    .take_while(|c| !c.is_whitespace())
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                if attribute.starts_with("on") {
                    problems.push(format!("event attribute {attribute}"));
                } else if !ALLOWED_ATTRIBUTES.contains(&attribute.as_str()) {
                    problems.push(format!("attribute {attribute} not allowed"));
                }
            }
        }
        for attribute in ["fill=\"", "stroke=\""] {
            for piece in svg.split(attribute).skip(1) {
                let value = piece.split('"').next().unwrap_or("");
                if value != "#fff" && value != "none" {
                    problems.push(format!("{attribute}{value}\" is neither #fff nor none"));
                }
            }
        }
        if !svg.contains("viewBox=\"0 0 128 128\"") {
            problems.push("viewBox must be 0 0 128 128".to_string());
        }
        problems
    }

    fn all_glyphs() -> Vec<&'static str> {
        let mut svgs: Vec<&'static str> = GLYPHS.iter().map(|entry| entry.svg).collect();
        svgs.push(GENERIC_GLYPH);
        svgs
    }

    #[test]
    fn every_first_party_glyph_passes_the_allow_list() {
        for svg in all_glyphs() {
            assert_eq!(glyph_violations(svg), Vec::<String>::new(), "{svg}");
        }
        assert_eq!(all_glyphs().len(), 10);
    }

    #[test]
    fn allow_list_rejects_script_and_external_references() {
        let script =
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 128 128\"><script>alert(1)</script></svg>";
        let href = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 128 128\"><use href=\"x.svg#a\"/></svg>";
        let handler =
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 128 128\"><path onload=\"x()\" d=\"M0 0\"/></svg>";
        let color =
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 128 128\"><path d=\"M0 0\" fill=\"red\"/></svg>";
        for bad in [script, href, handler, color] {
            assert!(!glyph_violations(bad).is_empty(), "{bad}");
        }
    }

    #[test]
    fn system_apps_resolve_to_their_glyph_by_stem_and_by_package() {
        for path in [
            "C:\\Windows\\explorer.exe",
            "C:\\Windows\\System32\\cmd.exe",
            "%WINDIR%\\notepad.exe",
            "C:\\Windows\\System32\\calc.exe",
            "C:\\Windows\\System32\\mspaint.exe",
            "C:\\Windows\\System32\\Taskmgr.exe",
            "ms-settings:display",
            "shell:RecycleBinFolder",
            "pomar:settings",
        ] {
            assert!(builtin_glyph(path, None).is_some(), "{path}");
        }
        for id in [
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
            "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
            "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
            "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
            "Microsoft.Paint_8wekyb3d8bbwe!App",
        ] {
            assert!(builtin_glyph("shell:AppsFolder\\x", Some(id)).is_some(), "{id}");
        }
    }

    #[test]
    fn third_party_apps_have_no_first_party_glyph() {
        assert!(builtin_glyph("C:\\Program Files\\App\\app.exe", None).is_none());
        assert!(builtin_glyph("shell:AppsFolder\\x", Some("Vendor.App_abc!App")).is_none());
    }

    #[test]
    fn glyph_and_colored_icons_are_different_assets() {
        assert_ne!(builtin_glyph("calc.exe", None), builtin_icon("calc.exe"));
        assert!(generic_glyph().starts_with("data:image/svg+xml;base64,"));
    }

    #[test]
    fn a_pinned_shortcut_gets_the_glyph_of_its_resolved_target() {
        let shortcut = "C:\\Users\\me\\Pinned\\Calculadora.lnk";
        let via_target = builtin_glyph_for_item(shortcut, "c:\\windows\\system32\\calc.exe", None);
        assert_eq!(via_target, builtin_glyph("C:\\Windows\\System32\\calc.exe", None));
        assert!(via_target.is_some());
        let powershell = builtin_glyph_for_item(
            "C:\\Pinned\\Windows PowerShell.LNK",
            "c:\\windows\\system32\\windowspowershell\\v1.0\\powershell.exe",
            None,
        );
        assert_eq!(powershell, builtin_glyph("powershell.exe", None));
        assert!(powershell.is_some());
    }

    #[test]
    fn a_shortcut_name_never_decides_the_glyph() {
        assert_eq!(builtin_glyph_for_item("C:\\Pinned\\cmd.lnk", "c:\\tools\\other.exe", None), None);
        assert_eq!(builtin_glyph_for_item("C:\\Pinned\\cmd.lnk", "c:\\pinned\\cmd.lnk", None), None);
    }

    #[test]
    fn plain_executables_and_package_ids_keep_resolving() {
        assert_eq!(
            builtin_glyph_for_item("C:\\Windows\\notepad.exe", "c:\\windows\\notepad.exe", None),
            builtin_glyph("notepad.exe", None)
        );
        let package = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
        assert_eq!(
            builtin_glyph_for_item("C:\\Pinned\\Calc.lnk", "aumid:x", Some(package)),
            builtin_glyph("", Some(package))
        );
        assert!(builtin_glyph("", Some(package)).is_some());
    }
}
