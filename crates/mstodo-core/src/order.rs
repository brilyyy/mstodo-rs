//! Moving a custom list in the sidebar. Lists are sorted by `OrderDateTime`, so a move is a new
//! timestamp: halfway between the new neighbours, or a whole new sequence when they are too close.
// shortcut: that the web app sorts lists by `OrderDateTime` and takes it in a PATCH is inferred from
// the captured create call; `examples/smoke.rs` checks it against the server.

use jiff::Timestamp;

/// Spacing of a fresh sequence, in seconds: room for later moves between neighbours.
const STEP: i64 = 10;

/// New `OrderDateTime` values after moving list `id` to position `to` (its index in the list
/// as it is now, ascending by order). Only the lists whose value changes are returned.
pub fn reorder(custom: &[(String, Timestamp)], id: &str, to: usize) -> Vec<(String, Timestamp)> {
    let Some(from) = custom.iter().position(|(i, _)| i == id) else {
        return Vec::new();
    };
    let to = to.min(custom.len() - 1);
    if from == to {
        return Vec::new();
    }
    let mut order: Vec<&(String, Timestamp)> = custom.iter().collect();
    let moved = order.remove(from);
    order.insert(to, moved);
    let at = |s: i64| Timestamp::from_second(s).expect("seconds in range");
    let prev = to.checked_sub(1).map(|i| order[i].1.as_second());
    let next = order.get(to + 1).map(|e| e.1.as_second());
    let single = match (prev, next) {
        (Some(p), Some(n)) if n - p >= 2 => Some(p + (n - p) / 2),
        (Some(_), Some(_)) => None,
        (Some(p), None) => Some(p + 1),
        (None, Some(n)) => Some(n - 1),
        (None, None) => None,
    };
    if let Some(s) = single {
        return vec![(id.to_string(), at(s))];
    }
    let base = custom[0].1.as_second();
    order
        .iter()
        .enumerate()
        .map(|(i, (list, old))| (list.clone(), *old, at(base + i as i64 * STEP)))
        .filter(|(_, old, new)| old != new)
        .map(|(list, _, new)| (list, new))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists(times: &[i64]) -> Vec<(String, Timestamp)> {
        times
            .iter()
            .zip(["a", "b", "c", "d"])
            .map(|(t, id)| (id.to_string(), Timestamp::from_second(*t).unwrap()))
            .collect()
    }

    fn secs(changes: &[(String, Timestamp)]) -> Vec<(&str, i64)> {
        changes
            .iter()
            .map(|(i, t)| (i.as_str(), t.as_second()))
            .collect()
    }

    #[test]
    fn one_timestamp_for_a_move_between_neighbours() {
        let l = lists(&[100, 200, 300]);
        assert_eq!(secs(&reorder(&l, "a", 1)), [("a", 250)]); // b, a, c
        assert_eq!(secs(&reorder(&l, "c", 0)), [("c", 99)]); // c, a, b
        assert_eq!(secs(&reorder(&l, "a", 2)), [("a", 301)]); // b, c, a
        assert_eq!(secs(&reorder(&l, "c", 1)), [("c", 150)]); // a, c, b
    }

    #[test]
    fn neighbours_too_close_get_a_fresh_sequence() {
        let l = lists(&[100, 101, 102]);
        // b, a, c: no whole second between 101 and 102.
        assert_eq!(
            secs(&reorder(&l, "a", 1)),
            [("b", 100), ("a", 110), ("c", 120)]
        );
    }

    #[test]
    fn nothing_to_do() {
        let l = lists(&[100, 200]);
        assert!(reorder(&l, "a", 0).is_empty());
        assert!(reorder(&l, "zzz", 0).is_empty());
        assert!(
            reorder(&l, "b", 5).is_empty(),
            "clamped to the last place, where b already is"
        );
        assert!(reorder(&[], "a", 0).is_empty());
        assert_eq!(
            secs(&reorder(&l, "a", 9)),
            [("a", 201)],
            "clamped to the end"
        );
    }
}
