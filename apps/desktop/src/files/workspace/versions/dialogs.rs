use super::*;

pub(crate) fn filters(ed: Editor) -> View {
    let state = ed.ui.versions;
    let choice = move |title: &'static str, checked: bool| {
        row()
            .test_id(title)
            .h(px(24.))
            .rounded(px(5.))
            .px(px(6.))
            .gap(px(6.))
            .hover(|s| s.bg(rgb(MENU_ACTIVE)))
            .child(
                center()
                    .w(px(14.))
                    .when(checked, |s| s.child(icon(glyph!("check"), 14., PAPER))),
            )
            .child(label(title).text_color(rgb(PAPER)))
    };
    view()
        .absolute()
        .w_full()
        .h_full()
        .child(
            view()
                .absolute()
                .w_full()
                .h_full()
                .on_press(move || ed.dismiss_popup()),
        )
        .child(
            chrome::dark(182.)
                .absolute()
                .right(px(64.))
                .top(px(80.))
                .child(choice("All", !state.mine.get()).on_press(move || {
                    state.mine.set(false);
                    ed.dismiss_popup()
                }))
                .child(choice("Only yours", state.mine.get()).on_press(move || {
                    state.mine.set(true);
                    ed.dismiss_popup()
                }))
                .child(view().h(px(1.)).my(px(6.)).bg(rgba(0xffffff22)))
                .child(
                    choice("Show autosave versions", !state.manual.get()).on_press(move || {
                        state.manual.update(|v| *v = !*v);
                        ed.dismiss_popup()
                    }),
                ),
        )
}

pub(crate) fn form(ed: Editor) -> View {
    let state = ed.ui.versions;
    let cancel = move || ed.dismiss_popup();
    let ready = move || !state.busy.get() && !state.title.get().trim().is_empty();
    let submit = move || {
        if ready() {
            ed.popup.set("");
            request(ed, None, false);
        }
    };
    let field = move |id: &'static str, hint: &'static str, value: Signal<String>, max: usize| {
        input()
            .test_id(id)
            .px(px(8.))
            .rounded(px(5.))
            .bg(rgb(tone(GRAY)))
            .text_color(rgb(tone(INK)))
            .text_size(px(11.))
            .placeholder(tr(hint))
            .value(move || value.get())
            .on_change(move |s: &str| value.set(s.chars().take(max).collect()))
    };
    center()
        .absolute()
        .w_full()
        .h_full()
        .child(
            view()
                .absolute()
                .w_full()
                .h_full()
                .bg(rgba(0x00000077))
                .on_press(cancel),
        )
        .child(
            view()
                .w(move || px((window().width.0 - 32.).clamp(1., 480.)))
                .rounded(px(12.))
                .bg(rgb(tone(PAPER)))
                .shadow_xl()
                .child(
                    row()
                        .h(px(48.))
                        .px(px(16.))
                        .child(bold(if state.editing.get().is_some() {
                            "Edit version"
                        } else {
                            "Add to version history"
                        }))
                        .child(spacer())
                        .child(button().w(px(24.)).h(px(24.)).on_press(cancel).child(icon(
                            glyph!("x"),
                            16.,
                            INK,
                        ))),
                )
                .child(
                    view()
                        .px(px(16.))
                        .pb(px(16.))
                        .gap(px(8.))
                        .child(
                            field("Version name", "Title", state.title, 96)
                                .h(px(28.))
                                .auto_focus(true)
                                .on_submit(move |_: &str| submit()),
                        )
                        .child(
                            field(
                                "Version description",
                                "Describe what changed",
                                state.description,
                                256,
                            )
                            .h(px(56.))
                            .multiline(true),
                        ),
                )
                .child(divider())
                .child(
                    row()
                        .h(px(56.))
                        .px(px(16.))
                        .gap(px(8.))
                        .child(spacer())
                        .child(
                            button()
                                .test_id("Cancel version edit")
                                .px(px(12.))
                                .h(px(32.))
                                .on_press(cancel)
                                .child(label("Cancel")),
                        )
                        .child(
                            primary_button()
                                .test_id("Save version")
                                .px(px(16.))
                                .h(px(32.))
                                .opacity(move || if ready() { 1_f32 } else { 0.4 })
                                .on_press(submit)
                                .child(label("Save").text_color(rgb(PAPER))),
                        ),
                ),
        )
}
