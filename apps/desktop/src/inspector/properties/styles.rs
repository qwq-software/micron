use super::*;

fn picker(ed: Editor, title: &'static str, query: Signal<String>, creating: Signal<bool>) -> View {
    let y = ed.cursor.get().1;
    let size = window();
    let height = (size.height.0 - 16.).clamp(120., 346.);
    view()
        .absolute()
        .right(px(
            (ed.right_width() + 1.).min((size.width.0 - 228.).max(0.))
        ))
        .top(px(
            (y - 20.).clamp(4., (size.height.0 - height - 4.).max(4.))
        ))
        .w(px(216.))
        .h(px(height))
        .rounded(px(12.))
        .shadow_md()
        .bg(rgb(tone(PAPER)))
        .child(
            row()
                .pl(px(16.))
                .pr(px(8.))
                .h(px(40.))
                .child(bold(title))
                .child(spacer())
                .when(title == "Effect styles", |v| {
                    let add = action("Save effect style", glyph!("plus"), move || {
                        creating.update(|b| *b = !*b)
                    })
                    .test_id("New effect style");
                    v.child(
                        add.when(!ed.selected.get().is_some_and(|i| ed.get(i).shadow), |v| {
                            v.opacity(0.35).pointer_events(PointerEvents::None)
                        }),
                    )
                })
                .child(action("Close settings", glyph!("x"), move || {
                    ed.popup.set("")
                })),
        )
        .child(divider())
        .child(
            row()
                .px(px(14.))
                .h(px(40.))
                .gap(px(6.))
                .child(icon(glyph!("search"), 14., MUTED))
                .child(
                    input()
                        .flex_1()
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK)))
                        .placeholder(tr("Search"))
                        .auto_focus(true)
                        .test_id("Style search")
                        .value(move || query.get())
                        .on_change(move |v: &str| query.set(v.into())),
                ),
        )
        .child(divider())
}

fn name_label(name: String) -> Text {
    text(name)
        .number_of_lines(1)
        .flex_1()
        .text_size(px(11.))
        .text_color(rgb(tone(INK)))
}

pub(crate) fn styles(ed: Editor, stroke: bool) -> View {
    let query = signal(String::new());
    let creating = signal(false);
    let name = signal(String::new());
    let save = move || {
        let Some(i) = ed.selected.get() else { return };
        let stack = ed.get(i).effect_stack();
        if stack.is_empty() {
            ed.notify("Add an effect first");
            return;
        }
        let key = name.get().trim().to_owned();
        if key.is_empty() || key.len() > 128 {
            ed.notify("Invalid");
            return;
        }
        let bg = ed.background();
        if bg.effect_styles.contains_key(&key) {
            ed.notify("Style name already exists");
            return;
        }
        if bg.effect_styles.len() >= 128 {
            ed.notify("Effect limit reached");
            return;
        }
        ed.set_background(|b| {
            b.effect_styles.insert(key, stack);
        });
        name.set(String::new());
        query.set(String::new());
        creating.set(false);
    };
    picker(
        ed,
        if stroke {
            "Stroke variables"
        } else {
            "Effect styles"
        },
        query,
        creating,
    )
    .child(when(
        move || !stroke && creating.get(),
        move || {
            view()
                .child(
                    row()
                        .px(px(10.))
                        .h(px(38.))
                        .gap(px(6.))
                        .child(
                            field().flex_1().child(
                                input()
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK)))
                                    .flex_1()
                                    .auto_focus(true)
                                    .test_id("Style name")
                                    .placeholder(tr("Style name"))
                                    .value(move || name.get())
                                    .on_change(move |s: &str| name.set(s.into()))
                                    .on_submit(move |_: &str| save()),
                            ),
                        )
                        .child(action("Save effect style", glyph!("check"), save)),
                )
                .child(divider())
        },
    ))
    .child(scroll().flex_1().child(dynamic(move || {
        let q = query.get().trim().to_lowercase();
        let mut list = view().p(px(8.));
        let mut any = false;
        if stroke {
            for token in ed
                .vars
                .get()
                .into_iter()
                .filter(|t| t.property() == "Stroke" && t.name.to_lowercase().contains(&q))
            {
                any = true;
                let id = token.id;
                list = list.child(
                    button()
                        .flex_row()
                        .h(px(32.))
                        .px(px(6.))
                        .gap(px(8.))
                        .hover(|v| v.bg(rgb(tone(GRAY))))
                        .test_id(&format!("Stroke variable-{id}"))
                        .child(icon(glyph!("nav-vars"), 14., INK))
                        .child(name_label(token.name))
                        .child(
                            text(token.value)
                                .text_size(px(11.))
                                .text_color(rgb(tone(MUTED))),
                        )
                        .on_press(move || variables::apply_suggestion(ed, id, "Stroke")),
                );
            }
        } else {
            let mut previous = None;
            for (key, stack) in ed
                .background()
                .effect_styles
                .into_iter()
                .filter(|(k, _)| k.to_lowercase().contains(&q))
            {
                any = true;
                let Some(first) = stack.first() else { continue };
                let (group, title) = key
                    .rsplit_once('/')
                    .filter(|(_, s)| !s.trim().is_empty())
                    .unwrap_or((tr("This file"), &key));
                if previous.as_deref() != Some(group) {
                    list = list.child(
                        row()
                            .px(px(8.))
                            .h(px(32.))
                            .child(name_label(group.to_owned()).font_weight(FontWeight::MEDIUM)),
                    );
                    previous = Some(group.to_owned());
                }
                let hover = signal(false);
                let remove = key.clone();
                list = list.child(
                    row()
                        .h(px(32.))
                        .on_mouse_enter(move |_: &MouseEvent| hover.set(true))
                        .on_mouse_leave(move |_: &MouseEvent| hover.set(false))
                        .hover(|v| v.bg(rgb(tone(GRAY))))
                        .child(
                            button()
                                .hover(|v| v.bg(rgb(tone(GRAY))))
                                .flex_1()
                                .flex_row()
                                .h(px(30.))
                                .px(px(6.))
                                .gap(px(8.))
                                .test_id(&format!("Apply effect style-{key}"))
                                .child(icon(paint::effect_icon(first.effect), 14., INK))
                                .child(name_label(title.trim().to_owned()))
                                .on_press(move || {
                                    ed.popup.set("");
                                    ed.mutate(|l| l.apply_effect_style(&stack))
                                }),
                        )
                        .child(
                            action("Remove effect style", glyph!("minus"), move || {
                                ed.set_background(|b| {
                                    b.effect_styles.remove(&remove);
                                })
                            })
                            .opacity(move || if hover.get() { 1. } else { 0_f32 }),
                        ),
                );
            }
        }
        if !any {
            list = list.child(label("No matching styles").text_color(rgb(tone(MUTED))))
        }
        list
    })))
}
