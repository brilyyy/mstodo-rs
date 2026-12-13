//! Layout by window width (ADR-022).

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Layout {
    /// Sidebar, task list and the detail pane side by side.
    Wide,
    /// Sidebar and one main column; the details replace the list.
    Medium,
    /// One column; the sidebar is a drawer from the title bar.
    Narrow,
}

/// Sidebar 260 + list 380 fit from 640; adding the 360 detail pane needs 1040.
pub fn layout_for(width: f32) -> Layout {
    match width {
        w if w >= 1040. => Layout::Wide,
        w if w >= 640. => Layout::Medium,
        _ => Layout::Narrow,
    }
}

pub const SIDEBAR_WIDTH: f32 = 260.;
pub const DETAIL_WIDTH: f32 = 380.;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakpoints() {
        assert_eq!(layout_for(360.), Layout::Narrow);
        assert_eq!(layout_for(639.), Layout::Narrow);
        assert_eq!(layout_for(640.), Layout::Medium);
        assert_eq!(layout_for(1039.), Layout::Medium);
        assert_eq!(layout_for(1040.), Layout::Wide);
    }
}
