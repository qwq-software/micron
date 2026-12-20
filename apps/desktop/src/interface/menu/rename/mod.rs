use super::*;
use std::rc::Rc;
mod plan;
use plan::{Hit, Selection};

fn writable(ed: Editor) -> bool {
    ed.project_open.get()
        && !ed.preview.get()
        && ed.motion.mode.get() != 3
        && ed.editing.get().is_none()
        && ed.vector.get().is_none()
}

pub(crate) fn start(ed: Editor) {
    if !writable(ed) {
        return;
    }
    if ed.others.with(Vec::is_empty) {
        ed.renaming.set(ed.selected.get());
    } else {
        ed.renaming.set(None);
        ed.popup.set("Rename layers");
    }
}

fn capture(ed: Editor) -> Selection {
    let ids = ed.ids();
    ed.stacking.with(|order| {
        ed.layers
            .with(|ls| plan::snapshot(ls, order, &ids, ed.page.get()))
    })
}

fn apply(
    ed: Editor,
    source: &Selection,
    hits: &[Hit],
    template: &str,
    first: u64,
) -> Result<(), &'static str> {
    if !writable(ed) || ed.popup.get() != "Rename layers" || &capture(ed) != source {
        return Err("Design changed. Review again.");
    }
    if hits.is_empty() {
        return Err("No results");
    }
    let mut remaining = document::MAX_PROJECT_BYTES;
    let mut changes = Vec::new();
    for (index, hit) in hits.iter().enumerate() {
        let layer = &source.items[hit.index];
        let next = plan::expand(
            &layer.name,
            hit,
            template,
            first,
            index,
            hits.len(),
            remaining,
        )?;
        if next != layer.name {
            remaining -= next.len();
            changes.push((layer.id, next));
        }
    }
    if changes.is_empty() {
        return Err("No changes");
    }
    let before = ed.snapshot();
    ed.motion.stop();
    ed.layer_transaction(before, || {
        ed.layers.update(|ls| {
            for (id, name) in changes {
                ls[id].override_fields(|l| l.name = name)
            }
        })
    })?;
    ed.dismiss_popup();
    Ok(())
}

#[derive(Clone, Copy)]
struct Form {
    query: Signal<String>,
    template: Signal<String>,
    number: Signal<String>,
    regex: Signal<bool>,
    case: Signal<bool>,
    spatial: Signal<bool>,
    page: Signal<usize>,
    error: Signal<&'static str>,
}
impl Form {
    fn reset(self) {
        self.page.set(0);
        self.error.set("")
    }
    fn first(self) -> Result<u64, &'static str> {
        self.number
            .with(|v| v.trim().parse().map_err(|_| "Invalid start number"))
    }
    fn toggle(self, key: &'static str, value: Signal<bool>) -> View {
        button()
            .h(px(26.))
            .px(px(8.))
            .rounded(px(5.))
            .test_id(key)
            .bg(move || rgb(tone(if value.get() { SELECT } else { GRAY })))
            .on_press(move || {
                value.update(|v| *v = !*v);
                self.reset()
            })
            .child(label(key))
    }
    fn field(
        self,
        key: &'static str,
        value: Signal<String>,
        focus: bool,
        submit: impl Fn() + 'static,
    ) -> View {
        row()
            .gap(px(8.))
            .child(view().w(px(90.)).child(label(key)))
            .child(
                input()
                    .test_id(&format!("Batch {key}"))
                    .flex_1()
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .auto_focus(focus)
                    .select_text_on_focus(focus)
                    .text_size(px(12.))
                    .text_color(rgb(tone(INK)))
                    .bg(rgb(tone(GRAY)))
                    .value(move || value.get())
                    .on_change(move |v: &str| {
                        value.set(v.into());
                        self.reset()
                    })
                    .on_submit(move |_: &str| submit()),
            )
    }
}

fn notice(key: &'static str) -> View {
    view()
        .h(px(32.))
        .justify_center()
        .child(label(key).text_color(rgb(tone(MUTED))))
}
fn preview(ed: Editor, f: Form, source: &Selection, hits: &[Hit]) -> View {
    if hits.is_empty() {
        return notice("No results");
    }
    let Ok(first) = f.first() else {
        return notice("Invalid start number");
    };
    let template = f.template.get();
    let size = (((window().height.0 - 368.) / 30.).floor() as usize).clamp(1, 6);
    let pages = hits.len().div_ceil(size);
    let page = f.page.get().min(pages - 1);
    let mut v = view().gap(px(2.)).child(
        row()
            .h(px(28.))
            .gap(px(6.))
            .child(bold("Preview"))
            .child(
                text(hits.len().to_string())
                    .text_size(px(11.))
                    .text_color(rgb(tone(MUTED))),
            )
            .child(spacer())
            .when(pages > 1, |v| {
                v.child(
                    button()
                        .w(px(24.))
                        .h(px(24.))
                        .tooltip(tip("Previous result"))
                        .on_press(move || f.page.set((page + pages - 1) % pages))
                        .child(icon(glyph!("chevron-right"), 14., INK).rotate(deg(180.))),
                )
                .child(
                    text(format!("{} / {}", page + 1, pages))
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                )
                .child(
                    button()
                        .w(px(24.))
                        .h(px(24.))
                        .tooltip(tip("Next result"))
                        .on_press(move || f.page.set((page + 1) % pages))
                        .child(icon(glyph!("chevron-right"), 14., INK)),
                )
            }),
    );
    for (i, h) in hits.iter().enumerate().skip(page * size).take(size) {
        let t = &source.items[h.index];
        let id = t.id;
        let next = plan::expand(
            &t.name,
            h,
            &template,
            first,
            i,
            hits.len(),
            document::MAX_PROJECT_BYTES,
        );
        let color = match &next {
            Err(_) => 0xd04436,
            Ok(s) if s == &t.name => MUTED,
            _ => INK,
        };
        let next = next.unwrap_or_else(|e| tr(e).to_string());
        v = v.child(
            button()
                .flex_row()
                .h(px(28.))
                .gap(px(8.))
                .px(px(6.))
                .rounded(px(5.))
                .test_id(&format!("Rename preview {id}"))
                .hover(|s| s.bg(rgb(tone(GRAY))))
                .on_press(move || ed.center_layer(id))
                .child(
                    text(t.name.clone())
                        .number_of_lines(1)
                        .flex_1()
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                )
                .child(icon(glyph!("chevron-right"), 14., MUTED))
                .child(
                    text(next)
                        .number_of_lines(1)
                        .flex_1()
                        .text_size(px(11.))
                        .text_color(rgb(tone(color))),
                ),
        );
    }
    v
}

pub(super) fn dialog(ed: Editor) -> View {
    let source = Rc::new(ui::element::untracked(|| capture(ed)));
    let f = Form {
        query: signal(String::new()),
        template: signal("$&".to_owned()),
        number: signal("1".to_owned()),
        regex: signal(false),
        case: signal(false),
        spatial: signal(false),
        page: signal(0),
        error: signal(""),
    };
    let base = source.clone();
    let hits = computed(move || {
        plan::matches(
            &base,
            &f.query.get(),
            f.regex.get(),
            f.case.get(),
            f.spatial.get(),
        )
        .map(Rc::new)
    });
    let current = source.clone();
    let submit = move || {
        let result = hits
            .get()
            .and_then(|h| apply(ed, &current, &h, &f.template.get(), f.first()?));
        if let Err(e) = result {
            f.error.set(e)
        }
    };
    let body = view()
        .p(px(16.))
        .gap(px(9.))
        .child(f.field("Find", f.query, false, submit.clone()))
        .child(
            row()
                .gap(px(6.))
                .child(f.toggle("Match case", f.case))
                .child(f.toggle("Regular expression", f.regex)),
        )
        .child(f.field("Rename to", f.template, true, submit.clone()))
        .child(
            row().gap(px(5.)).children(
                [
                    ("$&", "Original name"),
                    ("$nn", "Ascending"),
                    ("$NN", "Descending"),
                    ("$1", "Capture group"),
                ]
                .into_iter()
                .map(move |(token, key)| {
                    button()
                        .flex_row()
                        .flex_1()
                        .tooltip(tip(key))
                        .h(px(25.))
                        .rounded(px(5.))
                        .px(px(6.))
                        .gap(px(4.))
                        .bg(rgb(tone(GRAY)))
                        .test_id(&format!("Insert {token}"))
                        .on_press(move || {
                            f.template.update(|s| s.push_str(token));
                            f.reset()
                        })
                        .child(text(token).text_size(px(11.)).text_color(rgb(tone(BLUE))))
                        .child(label(key).flex_1().number_of_lines(1))
                }),
            ),
        )
        .child(
            row()
                .gap(px(10.))
                .child(view().flex_1().child(f.field(
                    "Start number",
                    f.number,
                    false,
                    submit.clone(),
                )))
                .child(f.toggle("Canvas order", f.spatial)),
        )
        .child(divider())
        .when(source.skipped > 0, |v| {
            v.child(
                row().gap(px(5.)).child(label("Skipped layers")).child(
                    text(source.skipped.to_string())
                        .text_size(px(11.))
                        .text_color(rgb(tone(MUTED))),
                ),
            )
        })
        .child(dynamic(move || match hits.get() {
            Ok(h) => preview(ed, f, &source, &h),
            Err(e) => notice(e),
        }))
        .child(divider())
        .child(
            row()
                .gap(px(8.))
                .child(
                    view().flex_1().child(
                        text(move || {
                            if f.error.get().is_empty() {
                                String::new()
                            } else {
                                tr(f.error.get()).to_string()
                            }
                        })
                        .text_size(px(11.))
                        .text_color(rgb(0xd04436)),
                    ),
                )
                .child(
                    button()
                        .h(px(30.))
                        .px(px(12.))
                        .on_press(move || ed.dismiss_popup())
                        .child(label("Cancel")),
                )
                .child(
                    primary_button()
                        .test_id("Apply batch rename")
                        .h(px(30.))
                        .px(px(14.))
                        .on_press(submit)
                        .child(label("Rename").text_color(rgb(PAPER))),
                ),
        );
    modal(ed, "Rename layers", 480., "Close rename", body)
}

#[test]
fn batch_rechecks_selection_and_undo_restores_names() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        ed.layers
            .set(vec![Layer::new("First", 0), Layer::new("Second", 0)]);
        ed.order.set(vec![0, 1]);
        ed.select(vec![1, 0]);
        start(ed);
        assert_eq!(ed.popup.get(), "Rename layers");
        let source = capture(ed);
        let hits = plan::matches(&source, "", false, false, false).unwrap();
        ed.layers.update(|ls| ls[1].locked = true);
        assert!(apply(ed, &source, &hits, "Item $nn", 1).is_err());
        assert_eq!(ed.get(0).name, "First");
        ed.layers.update(|ls| ls[1].locked = false);
        apply(ed, &source, &hits, "Item $nn", 1).unwrap();
        assert_eq!(ed.get(1).name, "Item 01");
        assert_eq!(ed.get(0).name, "Item 02");
        ed.history(false);
        assert_eq!(ed.get(0).name, "First");
        assert_eq!(ed.get(1).name, "Second");
    });
    owner.dispose();
}
