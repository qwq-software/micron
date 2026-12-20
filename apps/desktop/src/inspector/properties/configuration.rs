use super::*;

pub(super) fn body(ed: Editor, i: usize, layer: &Layer) -> View {
    let content = view()
        .px(px(16.))
        .py(px(12.))
        .gap(px(12.))
        .child(editor(ed, i, false, layer.style.description.clone()))
        .child(editor(ed, i, true, layer.style.link.clone()))
        .when(layer.component && !layer.instance, |v| {
            v.child(
                view()
                    .child(divider())
                    .child(structure::preferred_editor(ed, i)),
            )
        });
    view().child(
        scroll()
            .max_h(move || px((window().height.0 - 136.).max(1.)))
            .child(content),
    )
}

fn editor(ed: Editor, i: usize, link: bool, initial: String) -> View {
    let id = if link { "Link" } else { "Description" };
    let draft = signal(initial);
    let selection = signal((0usize, 0usize));
    let save = move || {
        let val = draft.get();
        let layer = ed.get(i);
        let current = if link {
            &layer.style.link
        } else {
            &layer.style.description
        };
        if &val != current {
            ed.edit(i, |l| {
                if link {
                    l.style.link = val
                } else {
                    l.style.description = val
                }
            });
        }
    };
    let input = input()
        .multiline(!link)
        .on_selection_change(move |s: &ui::element::Selection| {
            selection.set((s.start as usize, s.end as usize))
        })
        .text_color(rgb(tone(INK)))
        .test_id(id)
        .text_size(px(11.))
        .auto_focus(!link)
        .placeholder(tr(if link {
            "Link to documentation"
        } else {
            "How to use this component"
        }))
        .value(move || draft.get())
        .on_change(move |s: &str| draft.set(s.to_owned()))
        .on_submit(move |_: &str| save())
        .on_blur(save);
    let section = view().gap(px(6.)).child(bold(id));
    if link {
        return section.child(
            field()
                .child(icon(glyph!("format-link"), 14., MUTED))
                .child(input.flex_1()),
        );
    }
    let mut tools = row().h(px(34.)).px(px(5.)).gap(px(2.)).bg(rgb(tone(PAPER)));
    for (name, hint, symbol, prefix, suffix) in [
        ("B", "Bold", glyph!("format-bold"), "**", "**"),
        ("I", "Italic", glyph!("format-italic"), "*", "*"),
        ("S", "Strike", glyph!("format-strike"), "~~", "~~"),
        ("H₁", "Title", glyph!("format-heading"), "# ", ""),
        ("•", "Bullets", glyph!("list"), "- ", ""),
        ("1.", "Numbered list", glyph!("format-ordered"), "1. ", ""),
        ("↗", "Link", glyph!("format-link"), "[", "](https://)"),
        ("<>", "Inline code", glyph!("code"), "`", "`"),
        ("{ }", "Code block", glyph!("braces"), "```\n", "\n```"),
    ] {
        if matches!(name, "H₁" | "↗") {
            tools = tools.child(view().mx(px(3.)).w(px(1.)).h(px(14.)).bg(rgb(tone(LINE))));
        }
        tools = tools.child(
            button()
                .flex_1()
                .h(px(theme::CONTROL))
                .tooltip(tip(hint))
                .test_id(&format!("Description {name}"))
                .child(icon(symbol, 16., INK))
                .on_press(move || {
                    let old = draft.get();
                    let (a, b) = selection.get();
                    let offset = |n: usize| {
                        let mut units = 0;
                        for (at, c) in old.char_indices() {
                            if units >= n {
                                return at;
                            }
                            units += c.len_utf16();
                        }
                        old.len()
                    };
                    let (a, b) = (offset(a.min(b)), offset(a.max(b)));
                    let val = format!("{}{prefix}{}{suffix}{}", &old[..a], &old[a..b], &old[b..]);
                    if val.len() <= 4096 {
                        draft.set(val);
                        save();
                    }
                }),
        );
    }
    section.child(
        view()
            .rounded(px(theme::RADIUS))
            .border_1()
            .border_color(rgb(tone(LINE)))
            .bg(rgb(tone(theme::FIELD)))
            .overflow_hidden()
            .hover(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
            .focus_within(|v| v.border_color(rgb(theme::focus())).bg(rgb(tone(PAPER))))
            .child(input.p(px(8.)).h(px(88.)))
            .child(divider())
            .child(tools),
    )
}
