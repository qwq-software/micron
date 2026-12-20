use super::*;
use checks::Profile;

pub(super) const VARIABLE_RULES: [Rule; 3] =
    [Rule::UnboundFill, Rule::UnboundType, Rule::UnboundLayout];
#[derive(Clone, Copy)]
pub(super) struct Options {
    pub profile: Signal<Profile>,
    pub enabled: Signal<[bool; Rule::ALL.len()]>,
    pub query: Signal<String>,
    pub open: Signal<bool>,
}
pub(super) fn defaults() -> [bool; Rule::ALL.len()] {
    Rule::ALL
        .map(|r| !VARIABLE_RULES.contains(&r) && !matches!(r, Rule::Overflow | Rule::MissingFont))
}
impl Options {
    pub fn new() -> Self {
        Self {
            profile: signal(Profile::Standard),
            enabled: signal(defaults()),
            query: signal(String::new()),
            open: signal(false),
        }
    }

    pub fn variables_enabled(self) -> bool {
        self.enabled
            .with(|e| VARIABLE_RULES.iter().any(|r| e[*r as usize]))
    }
    pub fn customized(self) -> bool {
        self.profile.get() != Profile::Standard || self.enabled.get() != defaults()
    }
    pub fn filters(self, category: Signal<usize>) -> View {
        view().child(self.controls()).child(
            row().mx(px(12.)).mb(px(10.)).gap(px(2.)).children(
                ["All", "Accessibility", "Layout", "Structure", "Variables"]
                    .into_iter()
                    .enumerate()
                    .map(move |(i, key)| {
                        button()
                            .flex_1()
                            .h(px(24.))
                            .rounded(px(5.))
                            .test_id(&format!("Checks {key}"))
                            .tooltip(tip(key))
                            .bg(move || rgb(tone(if category.get() == i { GRAY } else { PAPER })))
                            .on_press(move || category.set(i))
                            .child(
                                label(match i {
                                    1 => "A11y",
                                    4 => "Vars",
                                    _ => key,
                                })
                                .number_of_lines(1)
                                .text_color(move || {
                                    rgb(tone(if category.get() == i { INK } else { MUTED }))
                                }),
                            )
                    }),
            ),
        )
    }
    fn controls(self) -> View {
        row()
            .mx(px(16.))
            .mb(px(8.))
            .gap(px(6.))
            .child(
                row()
                    .flex_1()
                    .h(px(theme::CONTROL))
                    .px(px(7.))
                    .rounded(px(5.))
                    .gap(px(5.))
                    .bg(rgb(tone(theme::FIELD)))
                    .hover(|v| v.bg(rgb(tone(theme::FIELD_HOVER))))
                    .child(icon(glyph!("search"), 14., MUTED))
                    .child(
                        input()
                            .flex_1()
                            .test_id("Search checks")
                            .placeholder(tr("Search layers"))
                            .text_color(rgb(tone(INK)))
                            .text_size(px(11.))
                            .value(move || self.query.get())
                            .on_change(move |s: &str| self.query.set(s.to_owned())),
                    ),
            )
            .child(
                button()
                    .w(px(theme::CONTROL))
                    .h(px(theme::CONTROL))
                    .rounded(px(5.))
                    .test_id("Check settings")
                    .bg(move || rgb(tone(if self.customized() { SELECT } else { GRAY })))
                    .tooltip(tip("Check settings"))
                    .on_press(move || self.open.set(true))
                    .child(icon(glyph!("adjustments"), 16., INK)),
            )
    }

    pub fn settings(self) -> View {
        view()
            .px(px(14.))
            .gap(px(6.))
            .child(
                row()
                    .h(px(38.))
                    .gap(px(8.))
                    .child(bold("Check settings"))
                    .child(spacer())
                    .child(
                        button()
                            .test_id("Reset checks")
                            .on_press(move || {
                                self.enabled.set(defaults());
                                self.profile.set(Profile::Standard);
                            })
                            .child(label("Reset")),
                    )
                    .child(
                        button()
                            .test_id("Done checks")
                            .on_press(move || self.open.set(false))
                            .child(bold("Done")),
                    ),
            )
            .child(
                row()
                    .p(px(2.))
                    .rounded(px(6.))
                    .bg(rgb(tone(GRAY)))
                    .children(
                        [
                            (Profile::Compact, "Compact"),
                            (Profile::Standard, "Default"),
                            (Profile::Strict, "Strict"),
                        ]
                        .into_iter()
                        .map(move |(p, key)| {
                            button()
                                .flex_1()
                                .h(px(26.))
                                .rounded(px(4.))
                                .test_id(&format!("Profile {key}"))
                                .on_press(move || self.profile.set(p))
                                .bg(move || {
                                    rgb(tone(if self.profile.get() == p { PAPER } else { GRAY }))
                                })
                                .child(label(key))
                        }),
                    ),
            )
            .child(
                text(move || {
                    let [font, target, depth] = self.profile.get().limits();
                    format!(
                        "{} ≥ {font} px\n{} ≥ {target} px\n{} ≤ {depth}",
                        tr("Font size"),
                        tr("Target size"),
                        tr("Nesting depth")
                    )
                })
                .text_size(px(11.))
                .text_color(rgb(tone(MUTED))),
            )
            .child(
                label("Visible layers only. Contrast requires a known solid background.")
                    .text_color(rgb(tone(MUTED))),
            )
            .child(divider())
            .children(Rule::ALL.into_iter().map(move |r| {
                let on = move || self.enabled.with(|e| e[r as usize]);
                button()
                    .flex_row()
                    .h(px(24.))
                    .gap(px(7.))
                    .rounded(px(4.))
                    .hover(|s| s.bg(rgb(tone(GRAY))))
                    .test_id(&format!("Enable {r:?}"))
                    .on_press(move || self.enabled.update(|e| e[r as usize] = !e[r as usize]))
                    .child(
                        outline()
                            .w(px(15.))
                            .h(px(15.))
                            .justify_center()
                            .bg(move || rgb(if on() { BLUE } else { tone(PAPER) }))
                            .child(when(on, || icon(glyph!("check"), 12., PAPER))),
                    )
                    .child(label(title(r)).number_of_lines(1))
                    .child(spacer())
            }))
    }
}
