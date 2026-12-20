//! Controls are mounted only in Present. Layer IDs, not element lifetimes,
//! own session values, so clipping and slide navigation preserve typed input.
use crate::*;
use document::behavior::{BehaviorKind as Kind, ComponentBehavior as Definition};
use std::collections::HashMap;
#[derive(Clone, Copy)]
pub(crate) struct Runtime {
    values: Signal<HashMap<usize, String>>,
    radios: Signal<HashMap<String, usize>>,
    popup: Signal<Option<(usize, f32, f32)>>,
    pub focus: Signal<Option<usize>>,
}
impl Runtime {
    pub fn new() -> Self {
        Self {
            values: signal(Default::default()),
            radios: signal(Default::default()),
            popup: signal(None),
            focus: signal(None),
        }
    }
    pub fn dismiss(self) -> bool {
        let open = self.popup.get().is_some();
        if open {
            self.popup.set(None)
        }
        open
    }
    pub fn close(self) {
        self.dismiss();
        self.focus.set(None)
    }
    pub fn reset(self) {
        self.close();
        self.values.set(Default::default());
        self.radios.set(Default::default())
    }
    fn set(self, i: usize, s: String) {
        self.values.update(|m| {
            m.insert(i, s);
        })
    }
}
fn group_key(l: &Layer, b: &Definition) -> String {
    if b.group.is_empty() {
        format!("parent:{:?}", l.parent)
    } else {
        format!("group:{}", b.group)
    }
}
pub fn initialize(ed: Editor) {
    let rt = ed.motion.controls;
    rt.reset();
    let defaults = ed.layers.with(|layers| {
        let mut groups = HashMap::new();
        for (i, l) in layers.iter().enumerate() {
            if let Some(b) = &l.style.behavior
                && b.kind == Kind::Radio
                && matches!(b.initial.as_str(), "on" | "true" | "1")
            {
                groups.entry(group_key(l, b)).or_insert(i);
            }
        }
        groups
    });
    rt.radios.set(defaults)
}
fn field(
    ed: Editor,
    i: usize,
    key: &'static str,
    initial: String,
    edit: fn(&mut Definition, &str),
) -> View {
    let draft = signal(initial);
    let save = move || {
        let Some(mut next) = ed.get(i).style.behavior.clone() else {
            return;
        };
        edit(&mut next, &draft.get());
        if !next.valid() {
            ed.notify("Invalid value");
            return;
        }
        if ed.get(i).style.behavior.as_ref() != Some(&next) {
            ed.edit(i, |l| l.style.behavior = Some(next))
        }
    };
    view()
        .gap(px(4.))
        .child(label(key).text_color(rgb(tone(MUTED))))
        .child(
            input()
                .test_id(key)
                .h(px(theme::CONTROL))
                .px(px(6.))
                .rounded(px(5.))
                .bg(rgb(tone(GRAY)))
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .value(move || draft.get())
                .on_change(move |s: &str| draft.set(s.to_string()))
                .on_submit(move |_: &str| save())
                .on_blur(save),
        )
}
pub fn panel(ed: Editor, i: usize) -> View {
    let expanded = signal(false);
    let def = computed(move || ed.get(i).style.behavior.clone());
    view()
        .px(px(16.))
        .py(px(12.))
        .gap(px(8.))
        .child(
            row().child(bold("Behaviour")).child(spacer()).child(
                outline()
                    .test_id("Choose behaviour")
                    .h(px(theme::CONTROL))
                    .gap(px(6.))
                    .px(px(7.))
                    .hover(|s| s.bg(rgb(tone(GRAY))))
                    .on_press(move || expanded.update(|s| *s = !*s))
                    .child(
                        text(move || tr(def.get().map_or("None", |v| v.kind.label())))
                            .number_of_lines(1)
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    )
                    .child(dynamic(move || {
                        icon(glyph!("chevron-down"), 12., MUTED).rotate(deg(if expanded.get() {
                            180.
                        } else {
                            0.
                        }))
                    })),
            ),
        )
        .child(when(
            move || expanded.get(),
            move || {
                let current = def.get().map(|b| b.kind);
                let mut list = view()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(tone(LINE)))
                    .p(px(3.));
                for &k in Kind::ALL.iter() {
                    let selected = current == Some(k);
                    list = list.child(
                        button()
                            .flex_row()
                            .justify_start()
                            .px(px(8.))
                            .h(px(theme::CONTROL))
                            .test_id(&format!("behaviour-{}", k.label()))
                            .when(selected, |v| v.bg(rgb(tone(SELECT))))
                            .on_press(move || {
                                expanded.set(false);
                                if !selected {
                                    ed.edit(i, |l| l.style.behavior = Some(Definition::new(k)))
                                }
                            })
                            .child(label(k.label()).number_of_lines(1)),
                    );
                }
                if current.is_some() {
                    list = list.child(divider().my(px(3.))).child(
                        button()
                            .flex_row()
                            .justify_start()
                            .px(px(8.))
                            .h(px(theme::CONTROL))
                            .test_id("Remove behaviour")
                            .on_press(move || {
                                expanded.set(false);
                                ed.edit(i, |l| l.style.behavior = None)
                            })
                            .child(label("Remove").text_color(rgb(tone(MUTED)))),
                    );
                }
                list
            },
        ))
        .child(dynamic(move || {
            let Some(b) = def.get() else { return view() };
            let mut v = view().gap(px(8.));
            if !matches!(b.kind, Kind::ScrollArea | Kind::Button | Kind::Dialog) {
                let key = match b.kind {
                    Kind::Tooltip => "Tooltip text",
                    Kind::Slider => "Initial value (0–100)",
                    Kind::Radio | Kind::Checkbox | Kind::Switch => {
                        "Initial state (on / off / mixed)"
                    }
                    _ => "Initial value",
                };
                v = v.child(field(ed, i, key, b.initial, |b, s| b.initial = s.into()))
            }
            if b.kind == Kind::Radio {
                v = v.child(field(ed, i, "Radio group", b.group, |b, s| {
                    b.group = s.trim().into()
                }))
            }
            if b.kind == Kind::Slider {
                v = v.child(field(ed, i, "Step", b.step.to_string(), |b, s| {
                    b.step = s.parse().unwrap_or(0)
                }))
            }
            if matches!(
                b.kind,
                Kind::Tabs | Kind::Select | Kind::Accordion | Kind::ScrollArea | Kind::Dialog
            ) {
                v = v.child(field(
                    ed,
                    i,
                    "Child names (comma separated)",
                    b.slots.join(", "),
                    |b, s| {
                        b.slots = s
                            .split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(String::from)
                            .collect()
                    },
                ))
            }
            for (key, on) in [("Disabled", b.disabled), ("Required", b.required)] {
                if key == "Required" && b.kind != Kind::Input {
                    continue;
                }
                v = v.child(
                    row()
                        .h(px(23.))
                        .gap(px(6.))
                        .test_id(key)
                        .on_press(move || {
                            ed.edit(i, |l| {
                                if let Some(d) = &mut l.style.behavior {
                                    if key == "Required" {
                                        d.required ^= true
                                    } else {
                                        d.disabled ^= true
                                    }
                                }
                            })
                        })
                        .child(label(if on { "☑" } else { "☐" }))
                        .child(label(key)),
                )
            }
            v.child(
                button()
                    .test_id("Copy behaviour JSON")
                    .h(px(24.))
                    .on_press(move || {
                        if let Ok(json) = serde_json::to_string_pretty(&def.get()) {
                            menu::copy_text(ed, json, "Copied")
                        }
                    })
                    .child(label("Copy behaviour JSON")),
            )
        }))
}
#[derive(Clone)]
pub(crate) struct Slot {
    pub(crate) name: String,
    id: Option<usize>,
}
fn slots(ed: Editor, i: usize, b: &Definition) -> Vec<Slot> {
    let ids = ed.children_of(i);
    let mut items: Vec<_> = ids
        .into_iter()
        .filter_map(|j| {
            let l = ed.get(j);
            l.visible.then(|| Slot {
                name: l.name.clone(),
                id: Some(j),
            })
        })
        .collect();
    if !b.slots.is_empty() {
        items = b
            .slots
            .iter()
            .map(|s| Slot {
                name: s.clone(),
                id: items.iter().find(|a| &a.name == s).and_then(|a| a.id),
            })
            .collect()
    }
    items
}
fn picture(ed: Editor, slot: &Slot, w: f32, h: f32) -> View {
    let Some(id) = slot.id else {
        return center().child(
            text(slot.name.clone())
                .text_color(rgb(tone(INK)))
                .text_size(px(13.)),
        );
    };
    let ids = ed.branch_of(vec![id]);
    library::thumbnail(&export::compact_selection(ed, &ids), w.max(1.), h.max(1.))
        .pointer_events(PointerEvents::None)
}
fn step_value(f: f32, step: u8) -> u8 {
    ((f / step as f32).round() * step as f32).clamp(0., 100.) as u8
}
fn click(ed: Editor, i: usize) {
    super::trigger(ed, i, document::Trigger::Click)
}
pub(crate) fn bindings(
    ed: Editor,
    i: usize,
    l: &Layer,
    b: &Definition,
) -> (Vec<Slot>, String, String) {
    use Kind::*;
    let k = b.kind;
    let items = slots(ed, i, b);
    let find = |name: &str| {
        items
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .cloned()
    };
    let content = |name: &str| {
        find(name).and_then(|slot| slot.id).and_then(|id| {
            let layer = ed.get(id);
            (layer.kind == 4).then(|| layer.content.clone())
        })
    };
    let initial = if b.initial.is_empty() && matches!(k, Input | Slider | Select | Tabs) {
        content("Value").unwrap_or_default()
    } else {
        b.initial.clone()
    };
    let title = content("Label").unwrap_or_else(|| {
        if l.kind == 4 {
            l.content.clone()
        } else {
            l.name.clone()
        }
    });
    (items, title, initial)
}
pub fn control(ed: Editor, i: usize, l: &Layer, b: Definition) -> View {
    use Kind::*;
    let rt = ed.motion.controls;
    let z = ed.zoom_factor();
    let (w, h) = ((l.w as f32 * z).max(1.), (l.h as f32 * z).max(1.));
    let k = b.kind;
    let (items, title, initial) = bindings(ed, i, l, &b);
    let find = |name: &str| {
        items
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .cloned()
    };
    let disabled = find("Disabled");
    if b.disabled {
        let alpha = if disabled.is_some() { 1.0 } else { 0.45 };
        return view()
            .size_full()
            .opacity(alpha)
            .pointer_events(PointerEvents::None)
            .child(picture(
                ed,
                &disabled.unwrap_or(Slot {
                    name: l.name.clone(),
                    id: Some(i),
                }),
                w,
                h,
            ));
    }
    let normal = find("Default").or_else(|| find("Off"));
    let over = find("Hover");
    let down = find("Pressed");
    let checked = find("On").or_else(|| find("Selected"));
    let mixed = find("Mixed");
    let value = computed(move || {
        rt.values
            .with(|vs| vs.get(&i).cloned().unwrap_or_else(|| initial.clone()))
    });
    let color = if l.filled { l.fill } else { tone(GRAY) };
    let ink = if ((color >> 16) * 3 + ((color >> 8) & 255) * 6 + (color & 255)) < 1280 {
        0xffffff
    } else {
        0x161616
    };
    let name = l.name.clone();

    let step = b.step;
    let count = items.len();
    let names: Vec<_> = items.iter().map(|s| s.name.clone()).collect();
    let current = computed(move || names.iter().position(|s| s == &value.get()).unwrap_or(0));
    let base = view()
        .size_full()
        .test_id(&format!("control-{i}"))
        .rounded(px(l.radius as f32 * z))
        .bg(rgb(color));

    let focus = move || rt.focus.set(Some(i));
    let blur = move || {
        if rt.focus.get() == Some(i) {
            rt.focus.set(None)
        }
    };
    let active = move || matches!(value.get().as_str(), "true" | "on" | "1");
    match k {
        Input => {
            let required = b.required;
            base.justify_center()
                .px(px(6.))
                .border_1()
                .border_color(move || {
                    rgb(if required && value.get().trim().is_empty() {
                        0xdf4040
                    } else if rt.focus.get() == Some(i) {
                        BLUE
                    } else {
                        tone(LINE)
                    })
                })
                .child(
                    input()
                        .test_id(&format!("input-{i}"))
                        .w_full()
                        .h_full()
                        .text_size(px((l.font_size as f32 * z).clamp(11., 72.)))
                        .text_color(rgb(ink))
                        .placeholder(title)
                        .value(move || value.get())
                        .on_focus(focus)
                        .on_blur(blur)
                        .on_change(move |s: &str| rt.set(i, s.into()))
                        .on_submit(move |s: &str| {
                            if !required || !s.trim().is_empty() {
                                click(ed, i)
                            }
                        }),
                )
        }
        Slider => {
            let pos = move || value.get().parse::<u8>().unwrap_or(0).min(100);
            base.justify_center()
                .focusable(!b.disabled)
                .on_focus(focus)
                .on_blur(blur)
                .on_key_down(move |e: &ui::KeyEvent| {
                    let n = match e.key.as_ref() {
                        "ArrowLeft" | "ArrowDown" => pos().saturating_sub(step),
                        "ArrowRight" | "ArrowUp" => pos().saturating_add(step).min(100),
                        "Home" => 0,
                        "End" => 100,
                        _ => return,
                    };
                    rt.set(i, n.to_string())
                })
                .on_touch(move |e: &ui::TouchEvent| {
                    if let Some(p) = e.points.first() {
                        let n = step_value((p.location.x.0 - 7.) / (w - 14.).max(1.) * 100., step);
                        if n != pos() {
                            rt.set(i, n.to_string())
                        }
                    }
                    if e.phase == ui::TouchPhase::End {
                        click(ed, i)
                    }
                })
                .child(
                    view()
                        .mx(px(7.))
                        .h(px(4.))
                        .rounded(px(2.))
                        .bg(rgb(tone(LINE)))
                        .child(
                            view()
                                .h_full()
                                .w(move || px((w - 14.).max(0.) * pos() as f32 / 100.))
                                .bg(rgb(BLUE)),
                        ),
                )
                .child(
                    view()
                        .absolute()
                        .left(move || px((w - 14.).max(0.) * pos() as f32 / 100.))
                        .w(px(14.))
                        .h(px(14.))
                        .rounded(px(7.))
                        .bg(rgb(BLUE))
                        .tooltip(
                            view().p(px(6.)).bg(rgb(MENU_BG)).child(
                                text(move || pos().to_string())
                                    .text_color(rgb(PAPER))
                                    .text_size(px(11.)),
                            ),
                        ),
                )
        }
        Tabs => {
            let mut bar = row().h(px(30.)).gap(px(3.));
            for (n, s) in items.iter().enumerate() {
                let key = s.name.clone();
                bar = bar.child(
                    button()
                        .flex_1()
                        .h_full()
                        .test_id(&format!("tab-{i}-{n}"))
                        .rounded(px(4.))
                        .bg(move || rgb(if n == current.get() { BLUE } else { tone(GRAY) }))
                        .on_focus(focus)
                        .on_blur(blur)
                        .on_press(move || {
                            rt.set(i, key.clone());
                            click(ed, i)
                        })
                        .child(text(s.name.clone()).text_size(px(12.)).text_color(move || {
                            rgb(if n == current.get() {
                                0xffffff
                            } else {
                                tone(INK)
                            })
                        })),
                )
            }
            let keys = items.clone();
            base.on_key_down(move |e: &ui::KeyEvent| {
                if count == 0 {
                    return;
                }
                let n = match e.key.as_ref() {
                    "ArrowLeft" => (current.get() + count - 1) % count,
                    "ArrowRight" => (current.get() + 1) % count,
                    "Home" => 0,
                    "End" => count - 1,
                    _ => return,
                };
                rt.set(i, keys[n].name.clone())
            })
            .child(bar)
            .child(dynamic(move || {
                items
                    .get(current.get())
                    .map_or_else(view, |s| picture(ed, s, w, h - 30.))
            }))
        }
        ScrollArea | Accordion => {
            let mut body = view().gap(px(4.));
            for (n, item) in items.into_iter().enumerate() {
                let height = item.id.map_or(30., |id| ed.get(id).h as f32 * z);
                if k == ScrollArea {
                    body = body.child(picture(ed, &item, w, height));
                    continue;
                }
                let key = item.name.clone();
                let label = key.clone();
                body = body.child(
                    button()
                        .test_id(&format!("accordion-{i}-{n}"))
                        .h(px(28.))
                        .w_full()
                        .bg(rgb(tone(GRAY)))
                        .on_press(move || {
                            rt.set(
                                i,
                                if value.get() == key {
                                    String::new()
                                } else {
                                    key.clone()
                                },
                            );
                            click(ed, i)
                        })
                        .child(
                            text(move || {
                                format!(
                                    "{} {}",
                                    if value.get() == label { "▾" } else { "▸" },
                                    label
                                )
                            })
                            .text_size(px(12.))
                            .text_color(rgb(tone(INK))),
                        ),
                );
                let key = item.name.clone();
                body = body.child(when(
                    move || value.get() == key,
                    move || picture(ed, &item, w, height),
                ))
            }
            base.child(scroll().size_full().child(body))
        }
        _ => {
            let group = group_key(l, &b);
            let selected = move || rt.radios.with(|m| m.get(&group) == Some(&i));
            let group = group_key(l, &b);
            let pressed = signal(false);
            let hover = signal(false);
            let mut hit = button()
                .size_full()
                .test_id(&format!("activate-{i}"))
                .focusable(!b.disabled)
                .on_focus(focus)
                .on_blur(blur)
                .on_mouse_enter(move |_: &ui::MouseEvent| hover.set(true))
                .on_mouse_leave(move |_: &ui::MouseEvent| {
                    hover.set(false);
                    pressed.set(false)
                })
                .on_press_down(move |_: &ui::PressEvent| pressed.set(true))
                .on_press_up(move |_: &ui::PressEvent| pressed.set(false))
                .on_press(move |e: &ui::PressEvent| {
                    if b.disabled {
                        return;
                    }
                    match k {
                        Checkbox | Switch => rt.set(i, if active() { "off" } else { "on" }.into()),
                        Radio => rt.radios.update(|m| {
                            m.insert(group.clone(), i);
                        }),
                        Dialog | Select => {
                            rt.popup.set(Some((
                                i,
                                e.page_position.x.0 - e.position.x.0,
                                e.page_position.y.0 - e.position.y.0 + h,
                            )));
                            return;
                        }
                        _ => {}
                    }
                    click(ed, i)
                });
            if k == Tooltip {
                hit = hit.tooltip(
                    view().p(px(6.)).rounded(px(5.)).bg(rgb(MENU_BG)).child(
                        text(if b.initial.is_empty() {
                            name.clone()
                        } else {
                            b.initial
                        })
                        .text_size(px(11.))
                        .text_color(rgb(PAPER)),
                    ),
                )
            }
            if normal.is_some() && matches!(k, Button | Tooltip | Radio | Switch | Checkbox) {
                hit = hit.child(dynamic(move || {
                    let state = if pressed.get() && down.is_some() {
                        down.as_ref()
                    } else if hover.get() && over.is_some() {
                        over.as_ref()
                    } else if k == Radio && selected() || matches!(k, Checkbox | Switch) && active()
                    {
                        checked.as_ref()
                    } else if k == Checkbox && value.get() == "mixed" {
                        mixed.as_ref()
                    } else {
                        None
                    };
                    picture(ed, state.or(normal.as_ref()).unwrap(), w, h)
                }));
            } else if k == Switch {
                hit = hit.child(
                    view()
                        .w(px(36.))
                        .h(px(20.))
                        .rounded(px(10.))
                        .bg(move || rgb(if active() { BLUE } else { 0x999999 }))
                        .child(
                            view()
                                .absolute()
                                .top(px(2.))
                                .left(move || px(if active() { 18. } else { 2. }))
                                .w(px(16.))
                                .h(px(16.))
                                .rounded(px(8.))
                                .bg(rgb(0xffffff)),
                        ),
                );
            } else if k == Button || k == Tooltip {
                let layer = Slot {
                    name: title,
                    id: Some(i),
                };
                hit = hit.child(picture(ed, &layer, w, h)).opacity(move || {
                    if pressed.get() {
                        0.58
                    } else if hover.get() {
                        0.8
                    } else {
                        1.0f32
                    }
                });
            } else {
                hit = hit.child(
                    text(move || match k {
                        Checkbox => format!(
                            "{} {title}",
                            if active() {
                                "☑"
                            } else if value.get() == "mixed" {
                                "⊟"
                            } else {
                                "☐"
                            }
                        ),
                        Radio => format!("{} {title}", if selected() { "◉" } else { "○" }),

                        Select => format!(
                            "{}   ▾",
                            if value.get().is_empty() {
                                title.clone()
                            } else {
                                value.get()
                            }
                        ),
                        _ => title.clone(),
                    })
                    .text_color(rgb(ink))
                    .text_size(px(13.)),
                )
            }
            base.child(hit)
        }
    }
}
pub fn overlay(ed: Editor) -> View {
    let rt = ed.motion.controls;
    let Some((i, x, y)) = rt.popup.get() else {
        return view();
    };
    let l = ed.get(i);
    let Some(b) = &l.style.behavior else {
        return view();
    };
    let items = slots(ed, i, b);
    let close = move || rt.popup.set(None);
    if b.kind == Kind::Dialog {
        let mut body = view()
            .gap(px(12.))
            .p(px(18.))
            .rounded(px(12.))
            .bg(rgb(tone(PAPER)))
            .w(px(340.))
            .child(
                text(l.name.clone())
                    .text_size(px(16.))
                    .text_color(rgb(tone(INK))),
            );
        for item in items {
            body = body.child(picture(
                ed,
                &item,
                304.,
                item.id.map_or(32., |j| ed.get(j).h as f32),
            ))
        }
        return view().child(
            ui::element::modal()
                .auto_focus(true)
                .close_on_escape(true)
                .on_cancel(close)
                .child(
                    center().size_full().child(
                        body.child(
                            primary_button()
                                .h(px(32.))
                                .test_id("Close dialog")
                                .on_press(move || {
                                    close();
                                    click(ed, i)
                                })
                                .child(label("Close").text_color(rgb(PAPER))),
                        ),
                    ),
                ),
        );
    }
    let w = (l.w as f32 * ed.zoom_factor()).clamp(140., 320.);
    let h = (items.len() as f32 * 30. + 8.).min(240.);
    let mut list = view().p(px(4.));
    for (n, item) in items.into_iter().enumerate() {
        let caption = item.name.clone();
        list = list.child(
            button()
                .test_id(&format!("option-{i}-{n}"))
                .h(px(30.))
                .rounded(px(5.))
                .hover(|s| s.bg(rgb(tone(GRAY))))
                .on_press(move || {
                    rt.set(i, item.name.clone());
                    close();
                    click(ed, i)
                })
                .child(text(caption).text_size(px(12.)).text_color(rgb(tone(INK)))),
        )
    }
    view()
        .absolute()
        .size_full()
        .child(view().absolute().size_full().on_press(close))
        .child(
            view()
                .absolute()
                .left(px(x.clamp(0., (window().width.0 - w).max(0.))))
                .top(px(y.clamp(0., (window().height.0 - h).max(0.))))
                .w(px(w))
                .h(px(h))
                .rounded(px(8.))
                .shadow_md()
                .bg(rgb(tone(PAPER)))
                .child(scroll().size_full().child(list)),
        )
}
