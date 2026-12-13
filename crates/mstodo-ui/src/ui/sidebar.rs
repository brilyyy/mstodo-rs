//! The sidebar: smart lists, the service's lists, the user's lists, the new-list field.

use super::icons::icon;
use super::theme::Look;
use super::widgets::{act, field};
use crate::app::State;
use crate::app::view::{LIST_ICONS, NavRow, NavVm};
use rune::tok::radius;
use rune::{Cursor, El, PopupItem, PopupMenu, ScrollSpec, Tx, col, el, row, text};

fn context_menu(index: usize, total: usize) -> PopupMenu {
    let icons = PopupMenu::new().items(
        LIST_ICONS
            .iter()
            .map(|n| PopupItem::new(format!("icon:{n}"), *n)),
    );
    PopupMenu::new()
        .submenu("Icon", icons)
        .separator()
        .item(PopupItem::new("up", "Move up").enabled(index > 0))
        .item(PopupItem::new("down", "Move down").enabled(index + 1 < total))
        .separator()
        .item(PopupItem::new("delete", "Delete list").destructive(true))
}

fn nav_row(r: &NavRow, look: &Look) -> El {
    let pal = &look.pal;
    let accent = pal.legible(pal.accent);
    let view = r.view.clone();
    let tint = pal.legible(pal.hue(r.hue));
    let mut item = row()
        .key(r.key.clone())
        .role("button")
        .label(r.label.clone())
        .w_full()
        .h(34.)
        .px(8.)
        .gap(8.)
        .center_y()
        .radius(radius::SM)
        .cursor(Cursor::Pointer)
        .fill(if r.active {
            pal.active
        } else {
            rune::Color::TRANSPARENT
        })
        .hover_fill(if r.active { pal.active } else { pal.hover })
        .border_sides(
            [0., 0., 0., 2.],
            if r.active {
                accent
            } else {
                rune::Color::TRANSPARENT
            },
        )
        .on_press(act(move |s: &mut State| s.select_view(view.clone())))
        .child(icon(r.icon, 16., tint))
        .child(
            text(crate::app::clock::slug(&r.label))
                .font(look.ty.body)
                .color(if r.active { pal.fg } else { pal.muted })
                .truncate()
                .grow(1.)
                .shrink(),
        );
    if r.count > 0 {
        item = item.child(
            text(r.count.to_string())
                .font(look.ty.small)
                .color(if r.active { accent } else { pal.muted }),
        );
    }
    if let (Some((index, total)), mstodo_core::View::Folder(list)) = (r.custom, r.view.clone()) {
        let key = r.key.clone();
        item = item.on_secondary_press(
            move |_: &mut State, press: rune::PointerPress, tx: &mut Tx| {
                let list = list.clone();
                tx.popup_menu(
                    context_menu(index, total),
                    press,
                    move |s: &mut State, pick: Option<&str>, tx: &mut Tx| {
                        if let Some(id) = pick {
                            s.list_action(&list, index, id);
                            super::fx::drain(s, tx);
                        }
                    },
                );
                let _ = &key;
            },
        );
    }
    item
}

fn head(label: &str, look: &Look) -> El {
    el().px(8.).pt(12.).pb(4.).child(
        text(label.to_string())
            .font(look.ty.small)
            .color(look.pal.muted),
    )
}

pub fn sidebar(state: &State, vm: &NavVm, look: &Look) -> El {
    let pal = &look.pal;
    let mut lists = col()
        .key("sidebar-lists")
        .w_full()
        .padding(8.)
        .gap(2.)
        .child(head("SMART", look));
    for r in &vm.smart {
        lists = lists.child(nav_row(r, look));
    }
    lists = lists.child(head("LISTS", look));
    for r in &vm.system {
        lists = lists.child(nav_row(r, look));
    }
    if !vm.custom.is_empty() {
        lists = lists.child(el().h(1.).mx(8.).my(8.).fill(pal.border));
        for r in &vm.custom {
            lists = lists.child(nav_row(r, look));
        }
    }
    let new_list = row()
        .w_full()
        .px(8.)
        .py(8.)
        .gap(4.)
        .center_y()
        .child(text("+").font(look.ty.title).color(pal.legible(pal.accent)))
        .child(field(
            "new-list",
            &state.inputs.new_list,
            "new-list",
            look,
            |s| &mut s.inputs.new_list,
            act(State::add_list),
        ));
    col()
        .key("sidebar")
        .w(super::layout::SIDEBAR_WIDTH)
        .h_full()
        .fill(pal.sidebar)
        .border_sides([0., 1., 0., 0.], pal.border)
        .child(
            col()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(lists),
        )
        .child(new_list)
}
