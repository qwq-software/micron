use super::*;

pub(super) fn valid_name(name: &str) -> bool {
    (1..=40).contains(&name.trim().chars().count()) && !name.chars().any(char::is_control)
}
fn initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .unwrap_or('M')
        .to_uppercase()
        .take(1)
        .collect()
}
impl Settings {
    pub(crate) fn avatar(self) -> Text {
        text(move || self.saved.with(|p| initial(&p.name)))
            .text_size(px(12.))
            .text_color(rgb(INK))
    }
}

pub(super) fn name_field(name: Signal<String>, submit: impl Fn() + 'static) -> View {
    field().child(
        input()
            .test_id("Display name")
            .flex_1()
            .text_size(px(13.))
            .text_color(rgb(tone(INK)))
            .value(move || name.get())
            .on_submit(move |_: &str| submit())
            .on_change(move |s: &str| name.set(s.to_owned())),
    )
}

pub(crate) fn welcome() -> View {
    let prefs = preferences().unwrap_or_default();
    if valid_name(&prefs.name) {
        return workspace_view(None);
    }
    let ui = signal(prefs.ui);
    let name = signal(String::new());
    let status = signal("");
    let done = signal(false);
    let save = move || {
        let input = name.get();
        if !valid_name(&input) {
            status.set("Enter a name (1–40 characters)");
            return;
        }
        let result = preferences().and_then(|mut p| {
            p.name = input.trim().to_owned();
            p.ui = ui.get();
            persist(&p)
        });
        if result.is_ok() {
            done.set(true)
        } else {
            status.set("Cannot save settings")
        }
    };
    view().flex_1().child(
        when(move || done.get(), || workspace_view(None)).otherwise(move || {
            dynamic(move || {
                provide_context(ui.get());
                center().flex_1().bg(rgb(tone(GRAY))).child(
                    view()
                        .w(px(392.))
                        .rounded(px(16.))
                        .bg(rgb(tone(PAPER)))
                        .border_1()
                        .border_color(rgb(tone(LINE)))
                        .p(px(28.))
                        .gap(px(10.))
                        .child(
                            row()
                                .gap(px(10.))
                                .pb(px(10.))
                                .child(brand_mark().w(px(26.)).h(px(26.)))
                                .child(bold("Welcome to Micron").text_size(px(18.))),
                        )
                        .child(label("Display name"))
                        .child(
                            row()
                                .gap(px(10.))
                                .child(
                                    center()
                                        .w(px(32.))
                                        .h(px(32.))
                                        .rounded(px(16.))
                                        .bg(rgb(0xffcd29))
                                        .child(
                                            text(move || name.with(|n| initial(n)))
                                                .text_size(px(14.))
                                                .text_color(rgb(INK)),
                                        ),
                                )
                                .child(name_field(name, save).flex_1()),
                        )
                        .child(label("Language").pt(px(4.)))
                        .child(languages(ui))
                        .child(
                            text(move || tr(status.get()))
                                .text_size(px(11.))
                                .text_color(rgb(0xdc4242)),
                        )
                        .child(
                            primary_button()
                                .test_id("Get started")
                                .h(px(36.))
                                .on_press(save)
                                .child(
                                    bold("Get started")
                                        .text_color(rgb(PAPER))
                                        .text_size(px(13.)),
                                ),
                        ),
                )
            })
        }),
    )
}

#[test]
fn local_display_name_is_bounded_and_unicode_aware() {
    assert!(!valid_name("   "));
    assert!(!valid_name("A\nB"));
    assert!(!valid_name(&"文".repeat(41)));
    assert!(valid_name("  あい  "));
    assert_eq!(initial("  あい "), "あ");
    assert_eq!(initial("я"), "Я");
    assert_eq!(initial("alice"), "A");
}
