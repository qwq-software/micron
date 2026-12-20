use crate::*;
mod layers;
use layers::{ChildIndex, layer, visible_rows};
pub(crate) use layers::{prompt_icon, stack_icon};
mod pages;
use pages::file;

const NAV: [(&str, &str); 5] = [
    ("File", glyph!("file")),
    ("Agents", glyph!("nav-agents")),
    ("Assets", glyph!("circle-plus")),
    ("Tools", glyph!("nav-tools")),
    ("Variables", glyph!("nav-vars")),
];

impl Editor {
    pub(crate) fn rail_width(self) -> f32 {
        if self.options.compact_nav.get() {
            41.
        } else {
            57.
        }
    }
}
fn rail(ed: Editor) -> View {
    let tab = ed.tab;
    let catalog = ed.catalog;
    view()
        .w(move || px(ed.rail_width()))
        .border_r_1()
        .border_color(rgb(tone(LINE)))
        .items_center()
        .pt(px(7.))
        .children(NAV.iter().enumerate().map(move |(i, &(title, svg))| {
            view()
                .items_center()
                .when(i == 4, |v| {
                    v.child(divider().w(px(16.)).mt(px(4.)).mb(px(10.)))
                })
                .child(
                    view()
                        .items_center()
                        .test_id(&format!("rail-{i}"))
                        .tooltip(tip(title))
                        .w(move || px(ed.rail_width() - 1.))
                        .pt(px(4.))
                        .h(move || px(ed.rail_width() - 1.))
                        .on_press(move || {
                            catalog.detail.set(None);
                            tab.set(i)
                        })
                        .child(
                            center()
                                .rounded(px(8.))
                                .test_id(&format!("rail-icon-{i}"))
                                .w(px(32.))
                                .h(px(32.))
                                .bg(move || rgb(tone(if tab.get() == i { SELECT } else { PAPER })))
                                .child(dynamic(move || {
                                    icon(svg, 18., if tab.get() == i { 0x007aff } else { MUTED })
                                })),
                        )
                        .child(when(
                            move || !ed.options.compact_nav.get(),
                            move || label(title).text_size(px(9.)).mt(px(3.)),
                        )),
                )
        }))
}
pub(crate) fn sidebar(collapsed: Signal<bool>, ed: Editor) -> View {
    let tab = ed.tab;
    view()
        .w(move || px(ed.expanded_left_width()))
        .flex_shrink_0()
        .border_r_1()
        .border_color(rgb(tone(LINE)))
        .child(
            row()
                .h(px(65.))
                .border_b_1()
                .border_color(rgb(tone(LINE)))
                .child(
                    center()
                        .w(move || px(ed.rail_width()))
                        .child(chrome::logo(ed)),
                )
                .child(when(
                    move || !collapsed.get(),
                    move || {
                        row()
                            .flex_1()
                            .h(px(32.))
                            .border_l_1()
                            .border_color(rgb(tone(LINE)))
                            .pl(px(16.))
                            .pr(px(8.))
                            .child(
                                view().gap(px(6.)).child(chrome::title(ed)).child(
                                    row().child(
                                        button()
                                            .test_id("Open projects")
                                            .tooltip(tip("Open projects"))
                                            .on_press(move || workspace::show(ed))
                                            .child(
                                                text(move || tr("Personal projects"))
                                                    .text_size(px(11.))
                                                    .text_color(rgb(tone(MUTED))),
                                            ),
                                    ),
                                ),
                            )
                            .child(spacer())
                            .child(
                                button()
                                    .w(px(32.))
                                    .mb(px(16.))
                                    .h(px(32.))
                                    .test_id("Minimize UI")
                                    .tooltip(tip("Minimize UI"))
                                    .on_press(move || {
                                        if ed.tab.get() == 4 {
                                            ed.tab.set(0)
                                        }
                                        collapsed.set(true)
                                    })
                                    .child(icon(glyph!("layout-sidebar"), 18., INK)),
                            )
                    },
                )),
        )
        .child(view().flex_row().flex_1().child(rail(ed)).child(
            view().overflow_hidden().flex_1().child(dynamic(move || {
                let i = tab.get();
                if i == 0 { file(ed) } else { panel(ed, i) }
            })),
        ))
}

fn panel(ed: Editor, index: usize) -> View {
    match index {
        1 => panels::agents(ed),
        2 => library::assets(ed),
        3 => panels::tools(ed),
        _ => variables::sidebar(ed),
    }
}

fn rename(ed: Editor, i: usize, page: bool, name: String) -> View {
    let draft = signal(name.clone());
    let commit = move || {
        let editing = if page { ed.page_rename } else { ed.renaming };
        if editing.get() != Some(i) {
            return;
        }
        let name = draft.get().trim().to_string();
        editing.set(None);
        if !name.is_empty()
            && if page {
                ed.pages.with(|pages| pages.get(i) != Some(&name))
            } else {
                ed.get(i).name != name
            }
        {
            if page {
                ed.checkpoint();
                ed.pages.update(|p| p[i] = name)
            } else {
                ed.edit(i, |l| l.name = name)
            }
        }
    };
    view()
        .when(!page, |v| v.flex_1())
        .h(px(24.))
        .rounded(px(5.))
        .border_1()
        .border_color(rgb(BLUE))
        .bg(rgb(tone(PAPER)))
        .px(px(if page { 7. } else { 3. }))
        .child(
            input()
                .text_color(rgb(tone(INK)))
                .flex_1()
                .p(px(0.))
                .font_family("Inter")
                .test_id("rename")
                .default_value(name)
                .auto_focus(true)
                .selection_color(rgb(0x008cff))
                .select_text_on_focus(true)
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .on_change(move |s: &str| draft.set(s.into()))
                .on_submit(move |_: &str| commit())
                .on_blur(commit),
        )
}

#[test]
fn collapsed_branches_are_excluded_from_drag_and_range_selection() {
    let children = std::collections::HashMap::from([(3, vec![1, 2]), (1, vec![0])]);
    assert_eq!(visible_rows(&[3, 4], &children, &[1]), [3, 4]);
    assert_eq!(visible_rows(&[3, 4], &children, &[3]), [3, 1, 2, 4]);
    assert_eq!(visible_rows(&[3, 4], &children, &[3, 1]), [3, 1, 0, 2, 4]);
}
