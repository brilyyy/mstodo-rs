//! The window, drawn with Rune. Thin: every view reads plain data from `crate::app` (see
//! `app::view`) and wires events to `State` methods through `widgets::act`.

pub mod chrome;
pub mod detail;
pub mod dialogs;
pub mod fx;
pub mod hooks;
pub mod icons;
pub mod layout;
pub mod root;
pub mod sidebar;
pub mod task_list;
pub mod theme;
pub mod titles;
pub mod widgets;

pub use root::view;

#[cfg(test)]
mod tests;
