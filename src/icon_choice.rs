use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IconMode {
    #[default]
    Raw,
    Glyph,
}

impl IconMode {
    pub fn is_raw(&self) -> bool {
        *self == IconMode::Raw
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub icon: Option<String>,
    pub mode: IconMode,
}

impl Chosen {
    fn raw(icon: Option<String>) -> Chosen {
        Chosen { icon, mode: IconMode::Raw }
    }

    fn glyph(icon: String) -> Chosen {
        Chosen { icon: Some(icon), mode: IconMode::Glyph }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Extracted {
    pub key: String,
    pub uri: String,
}

pub trait IconSources {
    fn override_icon(&mut self) -> Option<String>;
    fn first_party_glyph(&mut self) -> Option<String>;
    fn extracted(&mut self) -> Option<Extracted>;
    fn automatic_glyph(&mut self, extracted: &Extracted) -> Option<String>;
    fn generic_glyph(&mut self) -> String;
}

pub fn choose(glass: bool, sources: &mut impl IconSources) -> Chosen {
    if let Some(icon) = sources.override_icon() {
        return Chosen::raw(Some(icon));
    }
    if !glass {
        return Chosen::raw(sources.extracted().map(|found| found.uri));
    }
    if let Some(icon) = sources.first_party_glyph() {
        return Chosen::glyph(icon);
    }
    match sources.extracted() {
        Some(found) => match sources.automatic_glyph(&found) {
            Some(icon) => Chosen::glyph(icon),
            None => Chosen::raw(Some(found.uri)),
        },
        None => Chosen::glyph(sources.generic_glyph()),
    }
}

#[derive(Default)]
pub struct GlyphStore {
    entries: HashMap<(String, u32), Option<String>>,
    pub computed: u32,
    pub rejected: u32,
}

pub struct Lookup {
    pub glyph: Option<String>,
    pub rejection: Option<String>,
}

impl GlyphStore {
    pub fn get_or_compute(
        &mut self,
        key: &str,
        version: u32,
        compute: impl FnOnce() -> Result<String, String>,
    ) -> Lookup {
        let slot = (key.to_string(), version);
        if let Some(hit) = self.entries.get(&slot) {
            return Lookup { glyph: hit.clone(), rejection: None };
        }
        self.computed += 1;
        let (glyph, rejection) = match compute() {
            Ok(glyph) => (Some(glyph), None),
            Err(reason) => {
                self.rejected += 1;
                (None, Some(reason))
            }
        };
        self.entries.insert(slot, glyph.clone());
        Lookup { glyph, rejection }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn prune(&mut self, limit: usize) {
        if self.entries.len() > limit {
            self.entries.clear();
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        override_icon: Option<String>,
        first_party: Option<String>,
        extracted: Option<Extracted>,
        automatic: Option<String>,
        calls: Vec<&'static str>,
    }

    impl IconSources for Fake {
        fn override_icon(&mut self) -> Option<String> {
            self.calls.push("override");
            self.override_icon.clone()
        }

        fn first_party_glyph(&mut self) -> Option<String> {
            self.calls.push("first_party");
            self.first_party.clone()
        }

        fn extracted(&mut self) -> Option<Extracted> {
            self.calls.push("extracted");
            self.extracted.clone()
        }

        fn automatic_glyph(&mut self, _extracted: &Extracted) -> Option<String> {
            self.calls.push("automatic");
            self.automatic.clone()
        }

        fn generic_glyph(&mut self) -> String {
            self.calls.push("generic");
            "generic".to_string()
        }
    }

    fn full() -> Fake {
        Fake {
            override_icon: Some("override".into()),
            first_party: Some("first".into()),
            extracted: Some(Extracted { key: "app".into(), uri: "raw".into() }),
            automatic: Some("auto".into()),
            calls: Vec::new(),
        }
    }

    #[test]
    fn original_mode_without_override_uses_extracted_and_never_touches_glyph_sources() {
        let mut fake = full();
        fake.override_icon = None;
        let chosen = choose(false, &mut fake);
        assert_eq!(chosen, Chosen { icon: Some("raw".into()), mode: IconMode::Raw });
        assert_eq!(fake.calls, vec!["override", "extracted"]);
    }

    #[test]
    fn original_mode_with_nothing_returns_no_icon_and_raw() {
        let mut fake = Fake::default();
        assert_eq!(choose(false, &mut fake), Chosen { icon: None, mode: IconMode::Raw });
    }

    #[test]
    fn original_mode_override_wins() {
        let mut fake = full();
        assert_eq!(choose(false, &mut fake), Chosen { icon: Some("override".into()), mode: IconMode::Raw });
        assert_eq!(fake.calls, vec!["override"]);
    }

    #[test]
    fn glass_precedence_override_then_first_party_then_automatic_then_raw_then_generic() {
        let mut fake = full();
        assert_eq!(choose(true, &mut fake), Chosen { icon: Some("override".into()), mode: IconMode::Raw });
        assert_eq!(fake.calls, vec!["override"]);

        let mut fake = full();
        fake.override_icon = None;
        assert_eq!(choose(true, &mut fake), Chosen { icon: Some("first".into()), mode: IconMode::Glyph });
        assert_eq!(fake.calls, vec!["override", "first_party"]);

        let mut fake = full();
        fake.override_icon = None;
        fake.first_party = None;
        assert_eq!(choose(true, &mut fake), Chosen { icon: Some("auto".into()), mode: IconMode::Glyph });
        assert_eq!(fake.calls, vec!["override", "first_party", "extracted", "automatic"]);

        let mut fake = full();
        fake.override_icon = None;
        fake.first_party = None;
        fake.automatic = None;
        assert_eq!(choose(true, &mut fake), Chosen { icon: Some("raw".into()), mode: IconMode::Raw });

        let mut fake = Fake::default();
        assert_eq!(choose(true, &mut fake), Chosen { icon: Some("generic".into()), mode: IconMode::Glyph });
        assert_eq!(fake.calls, vec!["override", "first_party", "extracted", "generic"]);
    }

    #[test]
    fn glass_override_never_gets_a_glyph() {
        let mut fake = full();
        let chosen = choose(true, &mut fake);
        assert_eq!(chosen.mode, IconMode::Raw);
        assert!(!fake.calls.contains(&"automatic"));
    }

    #[test]
    fn invalid_override_falls_into_the_glass_chain_not_original() {
        let mut fake = full();
        fake.override_icon = None;
        fake.first_party = None;
        let chosen = choose(true, &mut fake);
        assert_eq!(chosen.mode, IconMode::Glyph);
        assert_eq!(chosen.icon.as_deref(), Some("auto"));
    }

    #[test]
    fn style_toggling_reuses_the_store_without_recomputing() {
        let mut store = GlyphStore::default();
        let compute_calls = std::cell::Cell::new(0u32);
        for _ in 0..4 {
            for glass in [true, false] {
                if glass {
                    let lookup = store.get_or_compute("app", 1, || {
                        compute_calls.set(compute_calls.get() + 1);
                        Ok("glyph".into())
                    });
                    assert_eq!(lookup.glyph.as_deref(), Some("glyph"));
                }
            }
        }
        assert_eq!(compute_calls.get(), 1);
        assert_eq!(store.computed, 1);
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn rejection_is_reported_once_and_cached_as_none() {
        let mut store = GlyphStore::default();
        let first = store.get_or_compute("app", 1, || Err("PlainPlate".into()));
        assert_eq!(first.glyph, None);
        assert_eq!(first.rejection.as_deref(), Some("PlainPlate"));
        assert_eq!(store.rejected, 1);
        let second = store.get_or_compute("app", 1, || panic!("must not recompute"));
        assert_eq!(second.glyph, None);
        assert_eq!(second.rejection, None);
        assert_eq!(store.computed, 1);
        assert_eq!(store.rejected, 1);
    }

    #[test]
    fn algorithm_version_change_invalidates_the_key() {
        let mut store = GlyphStore::default();
        store.get_or_compute("app", 1, || Ok("old".into()));
        let renewed = store.get_or_compute("app", 2, || Ok("new".into()));
        assert_eq!(renewed.glyph.as_deref(), Some("new"));
        assert_eq!(store.computed, 2);
        assert_eq!(store.len(), 2);
    }

    #[test]
    fn prune_clears_only_above_the_limit() {
        let mut store = GlyphStore::default();
        for index in 0..3 {
            store.get_or_compute(&format!("app{index}"), 1, || Ok("g".into()));
        }
        store.prune(3);
        assert_eq!(store.len(), 3);
        store.prune(2);
        assert_eq!(store.len(), 0);
        store.get_or_compute("app", 1, || Ok("g".into()));
        store.clear();
        assert_eq!(store.len(), 0);
    }

    #[derive(Serialize)]
    struct View {
        id: &'static str,
        icon: Option<String>,
        #[serde(skip_serializing_if = "IconMode::is_raw")]
        icon_mode: IconMode,
    }

    #[test]
    fn raw_mode_is_absent_from_json_and_glyph_is_lowercase() {
        let raw = serde_json::to_string(&View { id: "a", icon: None, icon_mode: IconMode::Raw }).unwrap();
        assert_eq!(raw, r#"{"id":"a","icon":null}"#);
        let glyph = serde_json::to_string(&View { id: "a", icon: None, icon_mode: IconMode::Glyph }).unwrap();
        assert_eq!(glyph, r#"{"id":"a","icon":null,"icon_mode":"glyph"}"#);
    }
}
