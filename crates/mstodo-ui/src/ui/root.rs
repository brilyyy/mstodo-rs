//! The root view: bars, the columns for the current layout, the open dialog.

use super::chrome::{drawer, notice, status_bar, title_bar};
use super::detail::detail;
use super::dialogs;
use super::layout::{Layout, layout_for};
use super::sidebar::sidebar;
use super::task_list::main_column;
use super::theme::Look;
use crate::app::State;
use rune::{Cx, El, col, el, row};

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    let look = Look::new(state, cx.system_dark(), cx.window_size());
    let layout = layout_for(cx.window_size().0);
    let narrow = layout == Layout::Narrow;
    let nav = state.nav_vm();
    let main = state.main_vm();
    let detail_vm = state.detail_vm();

    let mut body = row()
        .key("body")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .fill(look.pal.bg);
    if !narrow {
        body = body.child(sidebar(state, &nav, &look));
    }
    body = match (&detail_vm, layout) {
        (Some(d), Layout::Wide) => body
            .child(main_column(state, &main, false, &look))
            .child(detail(state, d, false, &look)),
        (Some(d), _) => body.child(detail(state, d, true, &look)),
        (None, _) => body.child(main_column(state, &main, narrow, &look)),
    };
    if narrow && state.drawer_open {
        body = body.child(drawer(state, &nav, &look));
    }

    let typing = state.typing;
    let mut root = el()
        .key("root")
        .focusable(true)
        .w_full()
        .h_full()
        .fill(look.pal.bg)
        .child(
            col()
                .w_full()
                .h_full()
                .child(title_bar(state, layout, &look))
                .child(body)
                .child(status_bar(state, layout, typing, &look)),
        );
    if let Some(n) = notice(state, &look) {
        root = root.child(n);
    }
    if let Some(dialog) = dialogs::open(state, &look) {
        root = root.child(dialog);
    }
    root
}
