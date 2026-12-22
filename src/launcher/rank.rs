use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    App,
    Command,
    Setting,
    Folder,
    File,
}

impl Kind {
    pub fn bias(self) -> f64 {
        match self {
            Kind::App => 30.0,
            Kind::Command => 12.0,
            Kind::Setting => 0.0,
            Kind::Folder => -10.0,
            Kind::File => -20.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::App => "Application",
            Kind::Command => "Pomar",
            Kind::Setting => "Settings",
            Kind::Folder => "Folder",
            Kind::File => "File",
        }
    }
}

pub fn normalize(text: &str) -> String {
    text.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            '\u{e1}' | '\u{e0}' | '\u{e2}' | '\u{e3}' | '\u{e4}' => 'a',
            '\u{e9}' | '\u{ea}' | '\u{e8}' | '\u{eb}' => 'e',
            '\u{ed}' | '\u{ee}' | '\u{ec}' | '\u{ef}' => 'i',
            '\u{f3}' | '\u{f4}' | '\u{f5}' | '\u{f2}' | '\u{f6}' => 'o',
            '\u{fa}' | '\u{f9}' | '\u{fc}' | '\u{fb}' => 'u',
            '\u{e7}' => 'c',
            '\u{f1}' => 'n',
            other => other,
        })
        .collect()
}

fn is_separator(c: char) -> bool {
    !c.is_alphanumeric()
}

fn word_starts(text: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut previous_separator = true;
    for (index, c) in text.char_indices() {
        let separator = is_separator(c);
        if previous_separator && !separator {
            starts.push(index);
        }
        previous_separator = separator;
    }
    starts
}

fn single_token_score(query: &str, text: &str) -> Option<f64> {
    if query.is_empty() {
        return None;
    }
    if text == query {
        return Some(1000.0);
    }
    if text.starts_with(query) {
        return Some(850.0 - (text.len() - query.len()) as f64 * 0.5);
    }
    let starts = word_starts(text);
    for (rank, start) in starts.iter().enumerate() {
        if text[*start..].starts_with(query) {
            return Some(650.0 - rank as f64 * 20.0 - (text.len() - query.len()) as f64 * 0.2);
        }
    }
    let initials: String = starts.iter().filter_map(|&s| text[s..].chars().next()).collect();
    if query.len() >= 2 && initials.starts_with(query) {
        return Some(600.0 - (initials.len() - query.len()) as f64 * 5.0);
    }
    if let Some(index) = text.find(query) {
        return Some(400.0 - index as f64 * 2.0);
    }
    if query.chars().count() >= 3 {
        return subsequence_score(query, text);
    }
    None
}

fn subsequence_score(query: &str, text: &str) -> Option<f64> {
    let mut remaining = query.chars().peekable();
    let mut first = None;
    let mut last = 0usize;
    let mut gaps = 0usize;
    let mut previous: Option<usize> = None;
    for (index, c) in text.char_indices() {
        if remaining.peek() == Some(&c) {
            remaining.next();
            first.get_or_insert(index);
            if let Some(p) = previous
                && index > p + 1
            {
                gaps += 1;
            }
            previous = Some(index);
            last = index;
        }
        if remaining.peek().is_none() {
            break;
        }
    }
    if remaining.peek().is_some() {
        return None;
    }
    let span = last - first.unwrap_or(0) + 1;
    Some((220.0 - span as f64 * 2.0 - gaps as f64 * 15.0).max(40.0))
}

pub fn match_score(query: &str, text: &str) -> Option<f64> {
    let query = normalize(query);
    let text = normalize(text);
    let tokens: Vec<&str> = query.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    if tokens.len() == 1 {
        return single_token_score(tokens[0], &text);
    }
    let whole = single_token_score(&query.split_whitespace().collect::<Vec<_>>().join(" "), &text);
    let mut total = 0.0;
    for token in &tokens {
        total += single_token_score(token, &text)?;
    }
    let combined = total / tokens.len() as f64 - 40.0;
    Some(whole.map_or(combined, |w| w.max(combined)))
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub count: u32,
    pub last: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct UsageStore {
    pub entries: HashMap<String, Usage>,
}

impl UsageStore {
    pub fn record(&mut self, id: &str, now: u64) {
        let entry = self.entries.entry(id.to_string()).or_default();
        entry.count = entry.count.saturating_add(1);
        entry.last = now;
        if self.entries.len() > 500 {
            let mut by_age: Vec<(String, u64)> = self.entries.iter().map(|(k, v)| (k.clone(), v.last)).collect();
            by_age.sort_by_key(|(_, last)| *last);
            for (key, _) in by_age.into_iter().take(self.entries.len() - 400) {
                self.entries.remove(&key);
            }
        }
    }

    pub fn boost(&self, id: &str, now: u64) -> f64 {
        match self.entries.get(id) {
            Some(usage) => {
                let age_days = now.saturating_sub(usage.last) as f64 / 86_400.0;
                (1.0 + usage.count as f64).ln() * 45.0 + 70.0 * 0.5f64.powf(age_days / 7.0)
            }
            None => 0.0,
        }
    }

    pub fn recent(&self, limit: usize) -> Vec<String> {
        let mut items: Vec<(&String, &Usage)> = self.entries.iter().collect();
        items.sort_by(|a, b| b.1.last.cmp(&a.1.last).then(b.1.count.cmp(&a.1.count)).then(a.0.cmp(b.0)));
        items.into_iter().take(limit).map(|(id, _)| id.clone()).collect()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub id: String,
    pub title: String,
    pub keywords: String,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scored {
    pub id: String,
    pub score: f64,
}

pub fn rank<'a>(
    query: &str,
    candidates: impl Iterator<Item = &'a Candidate>,
    usage: &UsageStore,
    now: u64,
    limit: usize,
) -> Vec<Scored> {
    let mut scored: Vec<(Scored, usize, &str)> = Vec::new();
    for candidate in candidates {
        let title_score = match_score(query, &candidate.title);
        let keyword_score = if candidate.keywords.is_empty() {
            None
        } else {
            match_score(query, &candidate.keywords).map(|s| s - 120.0)
        };
        let Some(base) = title_score.into_iter().chain(keyword_score).reduce(f64::max) else {
            continue;
        };
        let score = base + candidate.kind.bias() + usage.boost(&candidate.id, now);
        scored.push((Scored { id: candidate.id.clone(), score }, candidate.title.len(), candidate.title.as_str()));
    }
    scored.sort_by(|a, b| {
        b.0.score.partial_cmp(&a.0.score).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)).then(a.2.cmp(b.2))
    });
    scored.into_iter().take(limit).map(|(s, _, _)| s).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, title: &str, kind: Kind) -> Candidate {
        Candidate { id: id.into(), title: title.into(), keywords: String::new(), kind }
    }

    fn order(query: &str, items: &[Candidate], usage: &UsageStore, now: u64) -> Vec<String> {
        rank(query, items.iter(), usage, now, 10).into_iter().map(|s| s.id).collect()
    }

    #[test]
    fn exact_beats_prefix_beats_word_beats_substring() {
        assert!(match_score("code", "code") > match_score("code", "code helper"));
        assert!(match_score("code", "code helper") > match_score("code", "visual studio code"));
        assert!(match_score("code", "visual studio code") > match_score("code", "barcode scanner"));
    }

    #[test]
    fn accents_and_case_are_ignored() {
        assert!(match_score("calculadora", "Calculadora").is_some());
        assert!(match_score("musica", "M\u{fa}sica").is_some());
        assert!(match_score("CONFIG", "configura\u{e7}\u{f5}es").is_some());
    }

    #[test]
    fn acronyms_match_word_initials() {
        assert!(match_score("vsc", "Visual Studio Code").is_some());
        assert!(match_score("vsc", "Visual Studio Code") > match_score("vsc", "Vivaldi Sync Client Tool Extra"));
    }

    #[test]
    fn fuzzy_needs_three_letters_and_order() {
        assert!(match_score("pwr", "PowerShell").is_some());
        assert!(match_score("pw", "Paint").is_none());
        assert!(match_score("tsp", "Paint").is_none());
    }

    #[test]
    fn multiple_words_must_all_match() {
        assert!(match_score("visual code", "Visual Studio Code").is_some());
        assert!(match_score("visual excel", "Visual Studio Code").is_none());
    }

    #[test]
    fn unrelated_text_does_not_match() {
        assert!(match_score("zzz", "Notepad").is_none());
        assert!(match_score("", "Notepad").is_none());
    }

    #[test]
    fn usage_breaks_ties_and_can_promote() {
        let items = [candidate("a", "Notes", Kind::App), candidate("b", "Notepad", Kind::App)];
        let mut usage = UsageStore::default();
        let now = 1_000_000;
        assert_eq!(order("note", &items, &usage, now), ["a", "b"]);
        for _ in 0..8 {
            usage.record("b", now - 60);
        }
        assert_eq!(order("note", &items, &usage, now), ["b", "a"]);
    }

    #[test]
    fn recent_use_decays_over_weeks() {
        let mut usage = UsageStore::default();
        usage.record("x", 0);
        let fresh = usage.boost("x", 60);
        let stale = usage.boost("x", 60 * 86_400);
        assert!(fresh > stale);
        assert!(stale > 0.0);
    }

    #[test]
    fn kind_bias_puts_apps_before_files_for_equal_matches() {
        let items = [candidate("f", "Photos", Kind::File), candidate("a", "Photos", Kind::App)];
        assert_eq!(order("photos", &items, &UsageStore::default(), 0), ["a", "f"]);
    }

    #[test]
    fn keywords_match_with_a_penalty() {
        let mut item = candidate("s", "Display", Kind::Setting);
        item.keywords = "brightness night light resolution".into();
        let items = [item, candidate("n", "Brightness Notes", Kind::Setting)];
        assert_eq!(order("brightness", &items, &UsageStore::default(), 0), ["n", "s"]);
    }

    #[test]
    fn ties_prefer_shorter_then_alphabetical_titles() {
        let items = [candidate("b", "Alpha Beta", Kind::App), candidate("a", "Alpha", Kind::App)];
        assert_eq!(order("alp", &items, &UsageStore::default(), 0), ["a", "b"]);
    }

    #[test]
    fn limit_and_recent_list_are_bounded() {
        let items: Vec<Candidate> =
            (0..20).map(|i| candidate(&format!("{i}"), &format!("Item {i}"), Kind::App)).collect();
        assert_eq!(rank("item", items.iter(), &UsageStore::default(), 0, 5).len(), 5);
        let mut usage = UsageStore::default();
        usage.record("1", 10);
        usage.record("2", 30);
        usage.record("3", 20);
        assert_eq!(usage.recent(2), ["2", "3"]);
    }

    #[test]
    fn usage_store_prunes_old_entries() {
        let mut usage = UsageStore::default();
        for i in 0..520u64 {
            usage.record(&format!("id{i}"), i);
        }
        assert!(usage.entries.len() <= 500);
        assert!(usage.entries.contains_key("id519"));
        assert!(!usage.entries.contains_key("id0"));
    }
}
