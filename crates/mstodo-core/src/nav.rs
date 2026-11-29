//! Keyboard navigation over what is on screen, without any UI.

use crate::store::{Store, View};

/// The id after (`forward`) or before `current` in `rows`, stopping at the ends. Without a current
/// row (none, or one no longer shown) it is the first row going forward and the last going back.
pub fn step<'a>(rows: &'a [String], current: Option<&str>, forward: bool) -> Option<&'a String> {
    let at = current.and_then(|id| rows.iter().position(|r| r == id));
    match (at, forward) {
        (None, true) => rows.first(),
        (None, false) => rows.last(),
        (Some(i), true) => rows.get(i + 1).or(rows.last()),
        (Some(i), false) => rows.get(i.saturating_sub(1)),
    }
}

impl Store {
    /// The sidebar top to bottom: the three smart lists, then the lists. Ctrl+N picks index N-1.
    pub fn nav_views(&self) -> Vec<View> {
        [View::MyDay, View::Important, View::Planned]
            .into_iter()
            .chain(
                self.sidebar_folders()
                    .into_iter()
                    .map(|f| View::Folder(f.id.clone())),
            )
            .collect()
    }

    /// The view a saved `default_list` names; My Day for none, or for a list that is gone.
    pub fn view_for(&self, key: Option<&str>) -> View {
        match key {
            Some("important") => View::Important,
            Some("planned") => View::Planned,
            Some(id) if self.folder(id).is_some() => View::Folder(id.into()),
            _ => View::MyDay,
        }
    }

    /// The `default_list` value that names `view`; the inverse of `view_for`.
    pub fn view_key(view: &View) -> Option<String> {
        match view {
            View::MyDay => None,
            View::Important => Some("important".into()),
            View::Planned => Some("planned".into()),
            View::Folder(id) => Some(id.clone()),
        }
    }

    /// The view `delta` places from `current` in the sidebar, stopping at the ends.
    pub fn view_offset(&self, current: &View, delta: isize) -> Option<View> {
        let views = self.nav_views();
        let at = views.iter().position(|v| v == current).unwrap_or(0);
        views
            .get(at.saturating_add_signed(delta).min(views.len() - 1))
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mstodo_api::Folder;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn step_moves_and_stops_at_the_ends() {
        let rows = ids(&["a", "b", "c"]);
        assert_eq!(step(&rows, Some("a"), true).map(String::as_str), Some("b"));
        assert_eq!(step(&rows, Some("c"), true).map(String::as_str), Some("c"));
        assert_eq!(step(&rows, Some("a"), false).map(String::as_str), Some("a"));
        assert_eq!(step(&rows, Some("c"), false).map(String::as_str), Some("b"));
    }

    #[test]
    fn step_without_a_shown_current_row_starts_at_an_end() {
        let rows = ids(&["a", "b"]);
        assert_eq!(step(&rows, None, true).map(String::as_str), Some("a"));
        assert_eq!(
            step(&rows, Some("gone"), false).map(String::as_str),
            Some("b")
        );
        assert_eq!(step(&[], Some("a"), true), None);
    }

    #[test]
    fn views_follow_the_sidebar_and_offsets_stop_at_the_ends() {
        let folder = |id: &str, default: bool| -> Folder {
            serde_json::from_value(serde_json::json!(
                {"Id": id, "Name": id, "IsDefaultFolder": default}
            ))
            .unwrap()
        };
        let store = Store {
            folders: vec![folder("x", false), folder("inbox", true)],
            ..Default::default()
        };
        let views = store.nav_views();
        assert_eq!(views.len(), 5);
        assert_eq!(views[3], View::Folder("inbox".into()));
        assert_eq!(store.view_offset(&View::MyDay, -1), Some(View::MyDay));
        assert_eq!(store.view_offset(&View::Planned, 1), Some(views[3].clone()));
        assert_eq!(store.view_offset(&views[4], 1), Some(views[4].clone()));

        for v in &views {
            assert_eq!(store.view_for(Store::view_key(v).as_deref()), *v);
        }
        assert_eq!(store.view_for(Some("deleted")), View::MyDay);
    }
}
