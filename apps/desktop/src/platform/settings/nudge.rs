use super::*;

const DEFAULTS: [f64; 2] = [1., 10.];

fn valid(step: f64) -> bool {
    (0.001..=10000.).contains(&step)
}

impl Settings {
    pub(crate) fn nudge_step(self, big: bool) -> f64 {
        let i = usize::from(big);
        self.saved.with(|p| {
            p.nudges
                .map(|v| v[i])
                .filter(|&v| valid(v))
                .unwrap_or(DEFAULTS[i])
        })
    }

    fn save_nudge(self, ed: Editor, big: bool, step: f64) {
        if self.nudge_step(big) == step {
            return;
        }
        let mut values = [self.nudge_step(false), self.nudge_step(true)];
        values[usize::from(big)] = step;
        let failed = preferences()
            .and_then(|mut p| {
                p.nudges = Some(values);
                persist(&p)
            })
            .is_err();
        if failed {
            ed.notify("Cannot save settings");
        } else {
            self.saved.update(|p| p.nudges = Some(values));
        }
    }
}

pub(crate) fn nudge_fields(ed: Editor) -> View {
    view()
        .p(px(8.))
        .gap(px(8.))
        .children(
            [(false, "Small nudge"), (true, "Big nudge")].map(|(big, name)| {
                let draft = signal(None::<String>);
                let commit = move |s: &str| {
                    draft.set(None);
                    if let Ok(step) = s.trim().parse::<f64>()
                        && valid(step)
                    {
                        ed.settings
                            .save_nudge(ed, big, (step * 1000.).round() / 1000.);
                    }
                };
                row().gap(px(6.)).child(label(name).flex_1()).child(
                    field().w(px(76.)).child(
                        input()
                            .test_id(name)
                            .select_text_on_focus(true)
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(rgb(tone(INK)))
                            .value(move || {
                                draft
                                    .get()
                                    .unwrap_or_else(|| ed.settings.nudge_step(big).to_string())
                            })
                            .on_change(move |v: &str| draft.set(Some(v.to_owned())))
                            .on_submit(commit)
                            .on_blur(move || {
                                if let Some(v) = draft.get() {
                                    commit(&v)
                                }
                            }),
                    ),
                )
            }),
        )
}
