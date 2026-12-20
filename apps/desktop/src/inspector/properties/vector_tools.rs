use super::*;

fn adjust(name: &'static str, value: Signal<i32>, min: i32, max: i32) -> View {
    let step = move |delta: i32| {
        button()
            .w(px(24.))
            .h(px(24.))
            .test_id(&format!("{name}-{delta}"))
            .on_press(move || value.update(|n| *n = (*n + delta).clamp(min, max)))
            .child(label(if delta > 0 { "+" } else { "−" }))
    };
    row()
        .gap(px(4.))
        .child(caption(name).flex_1())
        .child(step(-1))
        .child(
            input()
                .test_id(&format!("{name}-value"))
                .value(move || value.get().to_string())
                .select_text_on_focus(true)
                .on_submit(move |s: &str| {
                    if let Ok(n) = s.trim().parse::<i32>() {
                        value.set(n.clamp(min, max))
                    }
                })
                .h(px(24.))
                .w(px(36.))
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
        )
        .child(step(1))
}

pub(super) fn path_type(ed: Editor) -> View {
    view().child(when(
        move || {
            let ids = ed.ids();
            ids.len() == 2 && ids.iter().filter(|&&j| ed.get(j).kind == 4).count() == 1
        },
        move || {
            let offset = signal(0);
            let reverse = signal(false);
            block()
                .child(title("Text on path"))
                .child(adjust("Baseline", offset, -500, 500))
                .child(option(
                    "Reverse direction",
                    move || reverse.get(),
                    move || reverse.update(|v| *v = !*v),
                ))
                .child(
                    button()
                        .test_id("Apply path text")
                        .on_press(move || {
                            drawing::place_path_text(ed, offset.get() as f64, reverse.get())
                        })
                        .child(label("Apply")),
                )
        },
    ))
}
