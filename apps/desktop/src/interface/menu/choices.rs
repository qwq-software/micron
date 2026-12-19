use super::*;

// Align the selected row with the invoking control, including at the bottom timeline.
pub(crate) fn choices(
    ed: Editor,
    titles: &'static [&'static str],
    selected: Option<usize>,
    choose: impl Fn(usize) + Copy + 'static,
) -> View {
    let (x, y) = ed.cursor.get();
    let size = window();
    let width = 188_f32.min((size.width.0 - 8.).max(1.));
    let height = (16. + 24. * titles.len() as f32).min((size.height.0 - 8.).max(1.));
    let top = (y - 20. - 24. * selected.unwrap_or(0) as f32)
        .clamp(4., (size.height.0 - height - 4.).max(4.));
    let left = (x - width * 0.5).clamp(4., (size.width.0 - width - 4.).max(4.));
    chrome::dark(width)
        .absolute()
        .top(px(top))
        .left(px(left))
        .h(px(height))
        .child(
            scroll()
                .flex_1()
                .child(choice_rows(ed.popup, titles, selected, choose)),
        )
}
pub(crate) fn choice_rows(
    open: Signal<&'static str>,
    titles: &'static [&'static str],
    selected: Option<usize>,
    choose: impl Fn(usize) + Copy + 'static,
) -> View {
    let menu = open.get();
    let focus = signal(selected);
    let accept = move |index: usize| {
        if open.get() != menu {
            return;
        }
        open.set("");
        if selected != Some(index) {
            choose(index);
        }
    };
    // These bindings belong to the open menu and are released with its view.
    for (key, step) in [("up", -1_isize), ("down", 1)] {
        on_key(key, move |_| {
            let next = focus
                .get()
                .map_or(0, |i| i.saturating_add_signed(step).min(titles.len() - 1));
            focus.set(Some(next));
        });
    }
    on_key("enter", move |_| {
        if let Some(index) = focus.get() {
            accept(index)
        }
    });
    view().children(titles.iter().enumerate().map(move |(index, &title)| {
        let active = selected == Some(index);
        row()
            .test_id(&format!("{menu}-{index}"))
            .h(px(24.))
            .px(px(6.))
            .gap(px(6.))
            .rounded(px(5.))
            .bg(move || {
                rgb(if focus.get() == Some(index) {
                    MENU_ACTIVE
                } else {
                    MENU_BG
                })
            })
            .on_mouse_enter(move |_: &MouseEvent| focus.set(Some(index)))
            .on_press(move || accept(index))
            .child(
                center()
                    .w(px(14.))
                    .when(active, |v| v.child(icon(glyph!("check"), 14., PAPER))),
            )
            .child(
                label(if menu == "Weight presets" && title == "Light" {
                    "Light weight"
                } else {
                    title
                })
                .text_color(rgb(PAPER))
                .number_of_lines(1)
                .flex_1(),
            )
    }))
}
