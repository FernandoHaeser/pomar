use crate::apps::MAX_ORDER_ENTRIES;

pub fn reconcile(order: &mut Vec<String>, present: &[String]) {
    order.retain(|key| present.contains(key));
    for key in present {
        if !order.contains(key) {
            order.push(key.clone());
        }
    }
}

pub fn apply_request(order: &mut Vec<String>, requested: Vec<String>) -> bool {
    let mut next: Vec<String> = Vec::new();
    for key in requested {
        if order.contains(&key) && !next.contains(&key) {
            next.push(key);
        }
    }
    for key in order.iter() {
        if !next.contains(key) {
            next.push(key.clone());
        }
    }
    next.truncate(MAX_ORDER_ENTRIES);
    if next == *order {
        return false;
    }
    *order = next;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|k| k.to_string()).collect()
    }

    #[test]
    fn new_apps_open_at_the_end() {
        let mut order = keys(&["a", "b"]);
        reconcile(&mut order, &keys(&["a", "b", "c"]));
        assert_eq!(order, keys(&["a", "b", "c"]));
    }

    #[test]
    fn closing_an_app_frees_its_slot() {
        let mut order = keys(&["a", "b", "c"]);
        reconcile(&mut order, &keys(&["a", "c"]));
        assert_eq!(order, keys(&["a", "c"]));
    }

    #[test]
    fn manual_order_survives_enumeration_order_changes() {
        let mut order = keys(&["c", "a", "b"]);
        reconcile(&mut order, &keys(&["a", "b", "c"]));
        assert_eq!(order, keys(&["c", "a", "b"]));
    }

    #[test]
    fn reopened_app_goes_to_the_end() {
        let mut order = keys(&["a", "b", "c"]);
        reconcile(&mut order, &keys(&["a", "c"]));
        reconcile(&mut order, &keys(&["a", "b", "c"]));
        assert_eq!(order, keys(&["a", "c", "b"]));
    }

    #[test]
    fn app_that_becomes_pinned_leaves_the_list() {
        let mut order = keys(&["a", "b", "c"]);
        reconcile(&mut order, &keys(&["a", "c"]));
        assert_eq!(order, keys(&["a", "c"]));
    }

    #[test]
    fn request_reorders() {
        let mut order = keys(&["a", "b", "c"]);
        assert!(apply_request(&mut order, keys(&["c", "a", "b"])));
        assert_eq!(order, keys(&["c", "a", "b"]));
    }

    #[test]
    fn request_ignores_unknown_and_duplicate_keys() {
        let mut order = keys(&["a", "b"]);
        assert!(apply_request(&mut order, keys(&["b", "zzz", "b", "a"])));
        assert_eq!(order, keys(&["b", "a"]));
    }

    #[test]
    fn request_keeps_apps_that_opened_during_the_drag() {
        let mut order = keys(&["a", "b", "c"]);
        assert!(apply_request(&mut order, keys(&["b", "a"])));
        assert_eq!(order, keys(&["b", "a", "c"]));
    }

    #[test]
    fn unchanged_request_reports_no_change() {
        let mut order = keys(&["a", "b"]);
        assert!(!apply_request(&mut order, keys(&["a", "b"])));
    }
}
