use super::*;
mod browser;
mod styles;
use serde::Deserialize;
pub(crate) use styles::{Composite, animation_styles};

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Slide,
    Scale,
    Rotate,
    Size,
    Fade,
}
use Kind::*;
const KINDS: [Kind; 5] = [Slide, Scale, Rotate, Size, Fade];
impl Kind {
    fn track(self) -> usize {
        match self {
            Slide => 1,
            Scale | Size => 2,
            Rotate => 3,
            Fade => 4,
        }
    }
    fn title(self) -> &'static str {
        if self == Scale {
            "Scale"
        } else {
            TRACKS[self.track()]
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Slide => glyph!("motion-position"),
            Scale => glyph!("motion-scale"),
            Rotate => glyph!("motion-rotate"),
            Size => glyph!("motion-size"),
            Fade => glyph!("opacity"),
        }
    }
    fn amount(self) -> i32 {
        match self {
            Slide => 200,
            Scale => 120,
            Rotate => 90,
            _ => 0,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Direction {
    Left,
    Right,
    Up,
    Down,
}
use Direction::*;
#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preset {
    kind: Kind,
    amount: Option<i32>,
    direction: Option<Direction>,
    width: Option<i32>,
    height: Option<i32>,
    #[serde(default)]
    out: bool,
    #[serde(default)]
    replace: bool,
    #[serde(default)]
    delay_ms: i32,
    duration_ms: Option<i32>,
    ease: Option<usize>,
}
impl Preset {
    pub(crate) fn apply(self, l: &mut Layer, end: i32) -> Result<(), &'static str> {
        let track = self.kind.track();
        let duration = self.duration_ms.unwrap_or(500);
        let finish = self
            .delay_ms
            .checked_add(duration)
            .ok_or("Invalid duration")?;
        if l.locked
            || self.delay_ms < 0
            || duration <= 0
            || finish > end
            || self.ease.unwrap_or(2) > 3
        {
            return Err("Check layer lock, easing and timeline range");
        }
        if !self.replace && l.style.keys.iter().any(|k| k.track == track) {
            return Err("Track already has keys");
        }
        if (self.kind != Slide && self.direction.is_some())
            || (self.kind != Size && (self.width.is_some() || self.height.is_some()))
            || (self.kind == Size && self.amount.is_some())
        {
            return Err("Unexpected animation parameter");
        }
        let mut base = Key::capture(l, self.delay_ms);
        base.track = track;
        if !base.valid() {
            return Err("Invalid animation value");
        }
        let mut other = base;
        let n = self.amount.unwrap_or(self.kind.amount());
        match self.kind {
            Slide if (1..=1_000_000).contains(&n) => match self.direction.unwrap_or(Left) {
                Left => other.x -= n,
                Right => other.x += n,
                Up => other.y -= n,
                Down => other.y += n,
            },
            Scale if (1..=10000).contains(&n) => {
                other.w = scaled(l.w, n);
                other.h = scaled(l.h, n)
            }
            Rotate if (-3600..=3600).contains(&n) => {
                other.angle = l.angle.checked_add(n).ok_or("Invalid rotation")?
            }
            Fade => other.opacity = n,
            Size => {
                other.w = self.width.ok_or("Missing width")?;
                other.h = self.height.ok_or("Missing height")?
            }
            _ => return Err("Invalid animation amount"),
        }
        let (mut a, mut b) = if self.out {
            (base, other)
        } else {
            (other, base)
        };
        a.ease = self.ease.unwrap_or(2);
        b.ms = finish;
        if !a.valid() || !b.valid() {
            return Err("Invalid animation value");
        }
        let keys = &mut l.style.keys;
        keys.retain(|k| k.track != track);
        keys.extend([a, b]);
        keys.sort_by_key(|k| (k.ms, k.track));
        Ok(())
    }
}
fn scaled(v: i32, n: i32) -> i32 {
    ((i64::from(v) * i64::from(n) + 50) / 100).max(1) as i32
}

// Recover editable pairs from ordinary keys, without introducing a second timeline format.
fn pair(l: &Layer, t: usize) -> Option<Preset> {
    let mut keys = l.style.keys.iter().filter(|k| k.track == t);
    let a = keys.next()?;
    let b = keys.next()?;
    if keys.next().is_some()
        || a.curve.is_some()
        || b.curve.is_some()
        || a.spring.is_some()
        || b.spring.is_some()
    {
        return None;
    }
    let base = |k: &Key| match t {
        1 => (k.x, k.y) == (l.x, l.y),
        2 => (k.w, k.h) == (l.w, l.h),
        3 => k.angle == l.angle,
        4 => k.opacity == l.opacity,
        _ => false,
    };
    let out = base(a);
    let k = if out {
        b
    } else if base(b) {
        a
    } else {
        return None;
    };
    let mut direction = None;
    let (kind, n) = match t {
        1 => {
            let (x, y) = (k.x - l.x, k.y - l.y);
            direction = Some(match (x, y) {
                (0, y) if y < 0 => Up,
                (0, _) => Down,
                (x, 0) if x < 0 => Left,
                (_, 0) => Right,
                _ => return None,
            });
            (Slide, x.abs() + y.abs())
        }
        2 => {
            let n = if l.w >= l.h {
                (k.w * 100 + l.w / 2) / l.w.max(1)
            } else {
                (k.h * 100 + l.h / 2) / l.h.max(1)
            };
            if (1..=10000).contains(&n) && (scaled(l.w, n), scaled(l.h, n)) == (k.w, k.h) {
                (Scale, n)
            } else {
                (Size, 0)
            }
        }
        3 => (Rotate, k.angle.checked_sub(l.angle)?),
        4 => (Fade, k.opacity),
        _ => return None,
    };
    Some(Preset {
        kind,
        amount: (kind != Size).then_some(n),
        direction,
        width: (kind == Size).then_some(k.w),
        height: (kind == Size).then_some(k.h),
        out,
        replace: true,
        delay_ms: a.ms,
        duration_ms: Some(b.ms - a.ms),
        ease: Some(a.ease),
    })
}
fn tool(id: &'static str, src: &'static str, run: impl Fn() + 'static) -> View {
    button()
        .test_id(id)
        .tooltip(tip(id))
        .w(px(24.))
        .h(px(24.))
        .rounded(px(5.))
        .hover(|v| v.bg(rgb(tone(GRAY))))
        .on_press(run)
        .child(icon(src, 16., INK))
}
fn section(title: &'static str) -> View {
    row()
        .h(px(40.))
        .child(bold(title).text_size(px(12.)))
        .child(spacer())
}
fn block() -> View {
    view()
        .pl(px(16.))
        .pr(px(8.))
        .pb(px(10.))
        .border_b_1()
        .border_color(rgb(tone(LINE)))
}
fn select(ed: Editor, t: usize) {
    ed.motion.strip.clear();
    ed.motion.track.set(t);
}
pub(crate) fn animations(ed: Editor, i: usize) -> View {
    let m = ed.motion;
    let tracks = computed(move || {
        ed.layers.with(|ls| {
            let mut active = [false; TRACKS.len()];
            if let Some(l) = ls.get(i) {
                for k in &l.style.keys {
                    active[k.track] = true;
                }
            }
            active
        })
    });
    block()
        .pb(px(0.))
        .child(
            section("Animations")
                .child(
                    button()
                        .test_id("Animation presets")
                        .tooltip(tip("Animation presets"))
                        .w(px(24.))
                        .h(px(24.))
                        .rounded(px(5.))
                        .hover(|v| v.bg(rgb(tone(GRAY))))
                        .child(dynamic(move || {
                            icon(
                                glyph!("paint-styles"),
                                16.,
                                if ed.popup.get() == "Animation presets" {
                                    BLUE
                                } else {
                                    INK
                                },
                            )
                        }))
                        .on_press(move || {
                            if ed.popup.get() == "Animation presets" {
                                ed.dismiss_popup();
                                return;
                            }
                            ed.motion.browser_origin.set(
                                (ed.popup.get() == "Transform origin").then(|| ed.cursor.get().1),
                            );
                            ed.popup.set("Animation presets")
                        })
                        .bg(move || {
                            rgb(tone(if ed.popup.get() == "Animation presets" {
                                SELECT
                            } else {
                                PAPER
                            }))
                        }),
                )
                .child(tool("Add animation", glyph!("plus"), move || {
                    ed.popup.set("Add animation")
                })),
        )
        .child(dynamic(move || {
            let active = tracks.get();
            view()
                .gap(px(4.))
                .children((0..TRACKS.len()).filter(move |&t| active[t]).map(move |t| {
                    let kind = pair(&ed.get(i), t).map(|p| p.kind);
                    row()
                        .gap(px(4.))
                        .child(
                            button()
                                .test_id(&format!("Animation {t}"))
                                .flex_1()
                                .rounded(px(5.))
                                .h(px(28.))
                                .px(px(8.))
                                .bg(move || {
                                    rgb(tone(if m.track.get() == t { SELECT } else { GRAY }))
                                })
                                .on_press(move || {
                                    select(ed, t);
                                    if let Some(k) =
                                        ed.get(i).style.keys.iter().find(|k| k.track == t)
                                    {
                                        seek_to(ed, k.ms);
                                    }
                                    if pair(&ed.get(i), t).is_some() {
                                        ed.popup.set("Animation settings")
                                    }
                                })
                                .child(
                                    row()
                                        .gap(px(8.))
                                        .child(icon(
                                            kind.map_or(glyph!("diamond"), Kind::glyph),
                                            14.,
                                            INK,
                                        ))
                                        .child(label(kind.map_or(TRACKS[t], Kind::title)))
                                        .child(spacer()),
                                ),
                        )
                        .child(
                            button()
                                .test_id(&format!("Preview track {t}"))
                                .w(px(24.))
                                .h(px(24.))
                                .on_press(move || {
                                    m.mute_track(i, t, m.muted_tracks(i) & (1 << t) == 0)
                                })
                                .child(dynamic(move || {
                                    icon(
                                        if m.muted_tracks(i) & (1 << t) == 0 {
                                            glyph!("eye")
                                        } else {
                                            glyph!("eye-off")
                                        },
                                        15.,
                                        INK,
                                    )
                                })),
                        )
                        .child(tool("Remove animation", glyph!("minus"), move || {
                            ed.edit(i, |l| l.style.keys.retain(|k| k.track != t));
                            m.strip.clear()
                        }))
                }))
        }))
}
pub(crate) fn key(ed: Editor, i: usize, t: usize, id: &str) -> View {
    button()
        .test_id(id)
        .tooltip(tip("Toggle keyframe"))
        .bg(rgb(tone(GRAY)))
        .rounded(px(4.))
        .w(px(24.))
        .h(px(24.))
        .on_press(move || {
            select(ed, t);
            toggle_key(ed)
        })
        .child(dynamic(move || {
            let at = (ed.motion.time.get(), t);
            let set = ed.layers.with(|ls| {
                ls.get(i).is_some_and(|l| {
                    l.style
                        .keys
                        .binary_search_by_key(&at, |k| (k.ms, k.track))
                        .is_ok()
                })
            });
            icon(glyph!("keyframe"), 16., if set { BLUE } else { INK })
        }))
}
pub(crate) fn transform(ed: Editor, i: usize) -> View {
    let key = move |t| key(ed, i, t, &format!("Transform key {t}"));

    let linked = signal(true);
    let scale = move |x| {
        properties::field()
            .flex_1()
            .child(icon(
                if x {
                    glyph!("motion-horizontal")
                } else {
                    glyph!("motion-vertical")
                },
                14.,
                MUTED,
            ))
            .child(
                input()
                    .test_id(if x { "Scale X" } else { "Scale Y" })
                    .flex_1()
                    .text_size(px(11.))
                    .text_color(rgb(tone(INK)))
                    .select_text_on_focus(true)
                    .value(move || {
                        let l = ed.get(i);
                        let k = ed.motion.preview_pose(i, &l);
                        let (v, b) = if x { (k.w, l.w) } else { (k.h, l.h) };
                        format!("{}%", (v * 100 + b / 2) / b.max(1))
                    })
                    .on_submit(move |s: &str| {
                        if let Ok(n @ 1..=10000) = s.trim_end_matches('%').parse::<i32>() {
                            let l = ed.get(i);
                            let value = scaled(if x { l.w } else { l.h }, n);
                            if value <= 100000 {
                                select(ed, 2);
                                ed.motion.seek(ed.motion.time.get());
                                ed.record_pose(vec![i], true, |v| {
                                    if x {
                                        v.w = value
                                    } else {
                                        v.h = value
                                    }
                                    if linked.get() {
                                        v.w = scaled(l.w, n).clamp(1, 100000);
                                        v.h = scaled(l.h, n).clamp(1, 100000);
                                    }
                                });
                            }
                        }
                    }),
            )
    };
    let caption = |s| label(s).text_size(px(10.)).text_color(rgb(tone(MUTED)));
    block()
        .child(
            section("Transform").child(
                button()
                    .test_id("Transform origin")
                    .tooltip(tip("Transform origin"))
                    .w(px(24.))
                    .h(px(24.))
                    .on_press(move |e: &PressEvent| {
                        if ed.popup.get() == "Animation presets" {
                            ed.motion.browser_origin.update(|pos| {
                                *pos = if pos.is_none() {
                                    Some(e.page_position.y.0)
                                } else {
                                    None
                                }
                            });
                        } else if ed.popup.get() == "Transform origin" {
                            ed.dismiss_popup()
                        } else {
                            paint::open(ed, e, "Transform origin")
                        }
                    })
                    .child(icon(origin::TARGET, 16., INK)),
            ),
        )
        .child(
            view()
                .gap(px(6.))
                .child(caption("Position"))
                .child(
                    row()
                        .w(move || px(ed.column() * 2. + 8.))
                        .gap(px(1.))
                        .child(properties::number(
                            ed,
                            i,
                            "X",
                            glyph!("motion-x"),
                            |l| l.x,
                            |l, n| l.x = n,
                        ))
                        .child(properties::number(
                            ed,
                            i,
                            "Y",
                            glyph!("motion-y"),
                            |l| l.y,
                            |l, n| l.y = n,
                        ))
                        .child(key(1)),
                )
                .child(caption("Scale"))
                .child(
                    row()
                        .gap(px(1.))
                        .child(scale(true))
                        .child(scale(false))
                        .child(key(2))
                        .child(
                            tool("Link scale", glyph!("motion-link"), move || {
                                linked.update(|b| *b = !*b)
                            })
                            .ml(px(7.))
                            .bg(move || rgb(tone(if linked.get() { SELECT } else { PAPER }))),
                        ),
                )
                .child(caption("Rotation"))
                .child(
                    row()
                        .w(move || px(ed.column()))
                        .gap(px(1.))
                        .child(properties::number(
                            ed,
                            i,
                            "Rotation",
                            glyph!("motion-angle"),
                            |l| l.angle,
                            move |l, n| ed.write_rotation(l, n),
                        ))
                        .child(key(3)),
                ),
        )
}
fn field(name: &'static str, value: Signal<String>, unit: &'static str) -> View {
    row().child(label(name)).child(spacer()).child(
        properties::field()
            .w(px(112.))
            .child(
                input()
                    .test_id(&format!("Animation {name}"))
                    .flex_1()
                    .text_size(px(11.))
                    .text_color(rgb(tone(INK)))
                    .select_text_on_focus(true)
                    .value(move || value.get())
                    .on_change(move |s: &str| value.set(s.into())),
            )
            .child(label(unit).text_color(rgb(tone(MUTED)))),
    )
}
fn choice(
    open: Signal<&'static str>,
    name: &'static str,
    items: &'static [&'static str],
    index: Signal<usize>,
) -> View {
    view()
        .child(
            row().child(label(name)).child(spacer()).child(
                button()
                    .test_id(&format!("Animation {name}"))
                    .on_press(move || open.set(if open.get() == name { "" } else { name }))
                    .child(
                        properties::field()
                            .w(px(112.))
                            .child(
                                text(move || tr(items[index.get()]))
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK)))
                                    .flex_1(),
                            )
                            .child(down()),
                    ),
            ),
        )
        .child(when(
            move || open.get() == name,
            move || {
                view()
                    .rounded(px(6.))
                    .bg(rgb(tone(GRAY)))
                    .p(px(4.))
                    .children(items.chunks(2).enumerate().map(move |(r, pair)| {
                        row().gap(px(4.)).children(pair.iter().enumerate().map(
                            move |(c, &title)| {
                                let n = r * 2 + c;
                                button()
                                    .test_id(&format!("Animation option {title}"))
                                    .flex_1()
                                    .rounded(px(4.))
                                    .h(px(24.))
                                    .bg(move || {
                                        rgb(tone(if index.get() == n { SELECT } else { GRAY }))
                                    })
                                    .on_press(move || {
                                        index.set(n);
                                        open.set("")
                                    })
                                    .child(label(title))
                            },
                        ))
                    }))
            },
        ))
}
pub(crate) fn palette(ed: Editor, menu: &'static str) -> View {
    let Some(i) = ed.selected.get() else {
        return view();
    };
    let l = ed.get(i);
    let t = ed.motion.track.get();
    let initial = if menu != "Animation settings" {
        None
    } else {
        Some(pair(&l, t).map_or_else(
            || KINDS.into_iter().find(|k| k.track() == t).unwrap_or(Slide),
            |p| p.kind,
        ))
    };
    let selected = signal(initial);
    let quick = signal(menu == "Add animation");
    let source = signal(None::<Preset>);
    let size = window();
    view()
        .absolute()
        .right(move || {
            px(if quick.get() {
                8.
            } else {
                ed.right_width().min((size.width.0 - 240.).max(0.))
            })
        })
        .top(move || {
            px(if quick.get() {
                154_f32.min((size.height.0 - 140.).max(4.))
            } else {
                138_f32.min((size.height.0 - 496.).max(4.))
            })
        })
        .child(dynamic(move || {
            if quick.get() {
                return browser::menu(selected, quick);
            }
            let panel = view()
                .w(px(240.))
                .rounded(px(12.))
                .bg(rgb(tone(PAPER)))
                .shadow_md();
            let Some(kind) = selected.get() else {
                return panel.child(browser::browser(ed, i, selected, source, quick));
            };
            panel.p(px(12.)).child({
                let title = |name| {
                    section(name).child(tool("Close animations", glyph!("x"), move || {
                        ed.dismiss_popup()
                    }))
                };

                let layer = ed.get(i);
                let track = kind.track();
                let old = source
                    .get()
                    .or_else(|| pair(&layer, track).filter(|p| p.kind == kind));
                let occupied = layer.style.keys.iter().any(|k| k.track == track);
                let num = |n: i32| signal(n.to_string());
                let amount = num(old.and_then(|p| p.amount).unwrap_or(kind.amount()));
                let width = num(old.and_then(|p| p.width).unwrap_or(layer.w));
                let height = num(old.and_then(|p| p.height).unwrap_or(layer.h));
                let delay = num(old.map_or_else(|| ed.motion.time.get(), |p| p.delay_ms));
                let length = num(old.and_then(|p| p.duration_ms).unwrap_or(500));
                let ease = signal(old.and_then(|p| p.ease).unwrap_or(2));
                let out = signal(usize::from(old.is_some_and(|p| p.out)));
                let direction = signal(old.and_then(|p| p.direction).unwrap_or(Left) as usize);
                let error = signal("");
                let open = signal("");
                let apply = move || -> Result<(), &'static str> {
                    let parse = |s: Signal<String>| {
                        s.get()
                            .trim()
                            .parse::<i32>()
                            .map_err(|_| "Invalid animation value")
                    };
                    let p = Preset {
                        kind,
                        amount: if kind == Size {
                            None
                        } else {
                            Some(parse(amount)?)
                        },
                        direction: (kind == Slide)
                            .then(|| [Left, Right, Up, Down][direction.get()]),
                        width: if kind == Size {
                            Some(parse(width)?)
                        } else {
                            None
                        },
                        height: if kind == Size {
                            Some(parse(height)?)
                        } else {
                            None
                        },
                        delay_ms: parse(delay)?,
                        duration_ms: Some(parse(length)?),
                        ease: Some(ease.get()),
                        out: out.get() == 1,
                        replace: old.is_some(),
                    };
                    let mut l = ed.get(i);
                    p.apply(&mut l, duration(ed))?;
                    ed.edit(i, |v| v.style.keys = l.style.keys.clone());
                    select(ed, track);
                    seek_to(ed, p.delay_ms);
                    ed.dismiss_popup();
                    Ok(())
                };
                view()
                    .gap(px(10.))
                    .child(title(kind.title()).child(tool(
                        "Browse animations",
                        glyph!("layout-grid"),
                        move || {
                            selected.set(None);
                            source.set(None)
                        },
                    )))
                    .child(choice(
                        open,
                        "Type",
                        match kind {
                            Slide => &["Slide in", "Slide out"],
                            Scale => &["Scale in", "Scale out"],
                            Rotate => &["Rotate in", "Rotate out"],
                            Fade => &["Fade in", "Fade out"],
                            Size => &["Size in", "Size out"],
                        },
                        out,
                    ))
                    .when(kind == Slide, |v| {
                        v.child(choice(
                            open,
                            "Direction",
                            &["Left", "Right", "Top", "Bottom"],
                            direction,
                        ))
                    })
                    .when(kind == Size, |v| {
                        v.child(field("Width", width, "px"))
                            .child(field("Height", height, "px"))
                    })
                    .when(kind != Size, |v| {
                        v.child(field(
                            if kind == Slide { "Distance" } else { "Amount" },
                            amount,
                            match kind {
                                Slide => "px",
                                Rotate => "°",
                                _ => "%",
                            },
                        ))
                    })
                    .child(divider())
                    .child(field("Delay", delay, "ms"))
                    .child(field("Duration", length, "ms"))
                    .child(choice(
                        open,
                        "Easing",
                        &["Linear", "Ease in", "Ease out", "Ease in-out"],
                        ease,
                    ))
                    .child(
                        text(move || tr(error.get()))
                            .text_size(px(11.))
                            .text_color(rgb(0xd34732)),
                    )
                    .child(
                        button()
                            .test_id("Apply animation")
                            .rounded(px(6.))
                            .bg(rgb(tone(BLUE)))
                            .h(px(28.))
                            .on_press(move || {
                                if let Err(e) = apply() {
                                    error.set(e)
                                }
                            })
                            .child(
                                label(if occupied && old.is_some() {
                                    "Update animation"
                                } else {
                                    "Apply"
                                })
                                .text_color(rgb(PAPER)),
                            ),
                    )
            })
        }))
}

#[test]
fn presets_round_trip_through_ordinary_keys() {
    for kind in KINDS {
        for out in [true, false] {
            let mut layer = Layer::new("Card", 0);
            layer.w = 200;
            layer.h = 100;
            layer.opacity = 90;
            let p = Preset {
                kind,
                amount: None,
                direction: (kind == Slide).then_some(Up),
                width: (kind == Size).then_some(170),
                height: (kind == Size).then_some(55),
                out,
                replace: false,
                delay_ms: 100,
                duration_ms: Some(450),
                ease: Some(3),
            };
            p.apply(&mut layer, 1000).unwrap();
            let before = layer.style.keys.clone();
            let decoded = pair(&layer, kind.track()).unwrap();
            assert!(decoded.kind == kind);
            assert_eq!(decoded.out, out);
            decoded.apply(&mut layer, 1000).unwrap();
            assert_eq!(layer.style.keys, before);
            layer.style.keys[0].curve = Some([50, 100, 600, 800]);
            assert!(pair(&layer, kind.track()).is_none());
        }
    }
}
