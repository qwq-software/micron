mod library_colors;
use crate::*;

pub fn open(ed: Editor, e: &PressEvent, name: &'static str) {
    ed.cursor.set((e.page_position.x.0, e.page_position.y.0));
    ed.popup.set(name)
}
use ui::{TouchEvent, TouchPhase};
pub const EFFECTS: [&str; 10] = [
    "Inner shadow",
    "Drop shadow",
    "Layer blur",
    "Background blur",
    "Noise",
    "Texture",
    "Glass",
    "Shader",
    "3D transform",
    "Perspective",
];
pub fn effect_icon(n: usize) -> &'static str {
    [
        glyph!("inner-shadow"),
        glyph!("drop-shadow"),
        glyph!("fx-layer"),
        glyph!("fx-blur"),
        glyph!("fx-noise"),
        glyph!("fx-texture"),
        glyph!("fx-glass"),
        glyph!("fx-shader"),
        glyph!("fx-cube"),
        glyph!("fx-perspective"),
    ][n]
}
pub const GUIDES: [&str; 3] = ["Grid", "Columns", "Rows"];
const TIPS: [&str; 8] = [
    "None",
    "Round",
    "Square",
    "Line arrow",
    "Triangle arrow",
    "Reversed triangle",
    "Circle arrow",
    "Diamond arrow",
];
pub fn tip_icon(side: usize, n: usize) -> &'static str {
    [
        [
            glyph!("tip-0-0"),
            glyph!("tip-0-1"),
            glyph!("tip-0-2"),
            glyph!("tip-0-3"),
            glyph!("tip-0-4"),
            glyph!("tip-0-5"),
            glyph!("tip-0-6"),
            glyph!("tip-0-7"),
        ],
        [
            glyph!("tip-1-0"),
            glyph!("tip-1-1"),
            glyph!("tip-1-2"),
            glyph!("tip-1-3"),
            glyph!("tip-1-4"),
            glyph!("tip-1-5"),
            glyph!("tip-1-6"),
            glyph!("tip-1-7"),
        ],
    ][side][n]
}
pub const CAPS: [&str; 3] = ["None", "Round", "Square"];
pub const POS: [&str; 3] = ["Inside", "Center", "Outside"];
const FILL_TYPES: [&str; 6] = ["Solid", "Gradient", "Pattern", "Image", "Video", "Shader"];
const STROKE_TYPES: [&str; 3] = ["Basic stroke", "Dynamic stroke", "Brush stroke"];

fn paint_icon(name: &str) -> &'static str {
    match name {
        "Solid" => glyph!("paint-solid"),
        "Gradient" => glyph!("paint-gradient"),
        "Radial" => glyph!("paint-radial"),
        "Pattern" => glyph!("paint-pattern"),
        "Video" => glyph!("player-play"),
        "Image" => glyph!("paint-image"),
        "Shader" => glyph!("fx-shader"),
        "Basic stroke" => glyph!("paint-basic"),
        "Dynamic stroke" => glyph!("paint-dynamic"),
        "Brush stroke" => glyph!("paint-brush"),
        _ => glyph!("droplet"),
    }
}

fn fill_type(l: &Layer) -> usize {
    if let Some(bitmap) = &l.style.bitmap {
        if bitmap.video.is_some() {
            4
        } else if l.style.image_mode == 4 {
            2
        } else {
            3
        }
    } else {
        usize::from(l.style.gradient != 0)
    }
}

fn set_type(ed: Editor, i: usize, name: &str) {
    match name {
        "Video" => media::choose_fill(ed, Some(i), Some(0), Some(true)),
        "Image" | "Pattern" => {
            let mode = if name == "Pattern" { 4 } else { 0 };
            if ed.get(i).style.bitmap.is_some_and(|b| b.video.is_none())
                && ed.get(i).style.image_mode != mode
            {
                ed.popup.set("");
                ed.edit(i, |l| {
                    l.style.image_mode = mode;
                    l.filled = true;
                });
            } else {
                media::choose_fill(ed, Some(i), Some(mode), Some(false))
            }
        }
        "Shader" => {
            let l = ed.get(i);
            let k = if let Some(k) = l.effect_stack().iter().position(|fx| fx.effect == 7) {
                k
            } else {
                if l.style.extra_effects.len() >= 31 {
                    ed.notify("Effect limit reached");
                    return;
                }
                ed.edit(i, |l| l.add_effect(7));
                0
            };
            ed.ui.paint_index.set(Some(k));
            ed.popup.set("Effect settings");
        }
        "Blend mode" => ed.popup.set("Blend mode"),
        "Solid" | "Gradient" | "Radial" => {
            let gradient = match name {
                "Gradient" => 1,
                "Radial" => 2,
                _ => 0,
            };
            let l = ed.get(i);
            if !l.filled
                || l.style.bitmap.is_some()
                || l.style.gradient != gradient
                || !ed.others.with(Vec::is_empty)
            {
                ed.mutate(|l| {
                    l.filled = true;
                    l.style.bitmap = None;
                    l.style.image_mode = 0;
                    if gradient == 0 {
                        l.style.stops.clear()
                    } else {
                        l.bindings.remove("Fill");
                    }
                    l.style.gradient = gradient;
                });
            }
            ed.popup.set("Fill paint");
        }
        _ => {
            ed.popup.set("");
            if let Some(n) = STROKE_TYPES.iter().position(|&t| t == name) {
                set_stroke_type(ed, n)
            }
        }
    }
}

pub(super) fn stroke_type(l: &Layer) -> usize {
    match l.style.width_profile {
        0 => 0,
        3 => 2,
        _ => 1,
    }
}
pub(super) fn set_stroke_type(ed: Editor, n: usize) {
    ed.mutate(|l| {
        if n == 0 || l.supports_profile() {
            l.stroke = true;
            l.style.width_points.clear();
            l.style.width_profile = [0, 4, 3][n];
            l.style.width_reversed = false;
        }
    })
}

pub fn choices(ed: Editor, menu: &'static str) -> View {
    let Some(i) = ed.selected.get() else {
        return view();
    };
    let l = ed.get(i);
    let index = ed.ui.paint_index.get();
    let endpoint = matches!(menu, "Start point" | "End point");
    let side = usize::from(menu == "End point");
    let (opts, current): (&[&'static str], usize) = match menu {
        "Fill type" => (&FILL_TYPES, fill_type(&l)),
        "Stroke type" => (
            if l.supports_profile() {
                &STROKE_TYPES
            } else {
                &STROKE_TYPES[..1]
            },
            stroke_type(&l),
        ),
        "Effect type" => (
            &EFFECTS,
            index
                .and_then(|k| l.style.effect_at(k))
                .map_or(usize::MAX, |fx| fx.effect),
        ),
        "Start point" | "End point" => (&TIPS, l.style.endpoints.unwrap_or([l.style.cap; 2])[side]),
        "End points" => (&CAPS, l.style.cap),
        "Stroke sides" => (
            &["All sides", "Top", "Right", "Bottom", "Left"],
            l.style.stroke_side,
        ),
        "Width profile" => return profile_menu(ed, &l),
        "Font family" => (&layout::FONTS, l.style.family),
        "Canvas stacking" => (
            &["First on top", "Last on top"],
            usize::from(!l.style.first_on_top.unwrap_or(false)),
        ),
        "Stroke position" => (&POS, l.style.stroke_position),
        _ => (&GUIDES, l.style.guide),
    };
    let effects = menu == "Effect type";
    let fonts = menu == "Font family";
    let row_height = if fonts { 28. } else { 24. };
    let types = matches!(menu, "Fill type" | "Stroke type");
    let width = if types {
        156.
    } else if endpoint {
        188.
    } else if fonts {
        216.
    } else if effects {
        204.
    } else {
        136.
    };
    let height = if effects {
        288.
    } else {
        opts.len() as f32 * row_height
            + if endpoint || menu == "Fill type" {
                32.
            } else {
                16.
            }
    };
    let (x, y) = ed.cursor.get();
    chrome::dark(width)
        .absolute()
        .left(px(if effects || types {
            (x - width + 12.).clamp(4., (window().width.0 - width - 4.).max(4.))
        } else {
            (x - 48.).min(window().width.0 - width - 14.).max(4.)
        }))
        .top(px((y - if types {
            if y + height + 16. < window().height.0 {
                -16.
            } else {
                height + 16.
            }
        } else if effects {
            if y < height || y < window().height.0 * 0.5 && y + height < window().height.0 {
                0.
            } else {
                height - 20.
            }
        } else {
            20.
        })
        .clamp(4., (window().height.0 - height - 4.).max(4.))))
        .children(opts.iter().enumerate().map(move |(n, &s)| {
            view()
                .when(
                    (menu == "Fill type" && n == 5)
                        || (endpoint && n == 3)
                        || effects && matches!(n, 7 | 8),
                    |v| v.child(divider().my(px(7.5)).bg(rgb(0x444444))),
                )
                .child(
                    row()
                        .h(px(row_height))
                        .gap(px(6.))
                        .rounded(px(5.))
                        .px(px(6.))
                        .test_id(&format!("{menu}-{n}"))
                        .when(n == current && (!effects || l.shadow), |v| {
                            v.bg(rgb(0x0d8ce9))
                        })
                        .hover(|v| v.bg(rgb(BLUE)))
                        .on_press(move || {
                            if types {
                                set_type(ed, i, s);
                                return;
                            }
                            ed.popup.set("");
                            if menu == "Canvas stacking" {
                                if n != current {
                                    ed.edit(i, |l| l.style.first_on_top = Some(n == 0));
                                }
                                return;
                            }
                            ed.mutate(|l| match menu {
                                "Effect type" => {
                                    if let Some(k) = index {
                                        l.style.edit_effect(k, |fx| {
                                            fx.effect = n;
                                            fx.muted = false;
                                        })
                                    } else {
                                        l.add_effect(n)
                                    }
                                }
                                "Start point" | "End point" => {
                                    let mut tips = l.style.endpoints.unwrap_or([l.style.cap; 2]);
                                    tips[side] = n;
                                    l.style.endpoints = Some(tips);
                                    l.style.cap = 0;
                                }
                                "End points" => {
                                    l.style.cap = n;
                                    l.style.endpoints = None;
                                }
                                "Stroke sides" => l.style.stroke_side = n,

                                "Font family" => l.style.family = n,
                                "Stroke position" => l.style.stroke_position = n,
                                _ => {
                                    l.guide = true;
                                    l.style.guide = n
                                }
                            })
                        })
                        .child(
                            center()
                                .w(px(14.))
                                .when(effects, |v| v.child(icon(effect_icon(n), 14., PAPER)))
                                .when(!effects && current == n, |v| {
                                    v.child(icon(glyph!("check"), 14., PAPER))
                                }),
                        )
                        .when(types, |v| v.child(icon(paint_icon(s), 16., PAPER)))
                        .when(endpoint, |v| v.child(icon(tip_icon(side, n), 16., PAPER)))
                        .child(label(s).text_color(rgb(PAPER)))
                        .child(spacer())
                        .when(fonts, |v| {
                            let sample = match s {
                                "PingFang SC" | "Noto Sans SC" | "Noto Serif SC" => "中文 Aa",
                                _ => "Aa 012",
                            };
                            v.child(
                                text(sample)
                                    .font_family(s)
                                    .text_size(px(14.))
                                    .text_color(rgb(PAPER)),
                            )
                        }),
                )
        }))
}
fn hsv(color: u32) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|n| ((color >> n) & 255) as f32 / 255.);
    let v = r.max(g).max(b);
    let d = v - r.min(g).min(b);
    if d == 0. {
        return (0., 0., v);
    }
    let h = if v == r {
        (g - b) / d
    } else if v == g {
        (b - r) / d + 2.
    } else {
        (r - g) / d + 4.
    };
    (h.rem_euclid(6.) / 6., d / v, v)
}
fn hex((h, s, v): (f32, f32, f32)) -> u32 {
    [5., 3., 1.].into_iter().fold(0, |c, n| {
        let k = (n + h * 6.) % 6.;
        (c << 8) | (255. * v * (1. - s * k.min(4. - k).clamp(0., 1.))).round() as u32
    })
}
fn update(ed: Editor, mode: &str, c: u32, a: i32) {
    if mode == "Brush paint" {
        if let Some(b) = ed.brush() {
            b.update(|v| {
                v.color = c;
                v.alpha = a;
            });
        }
        return;
    }
    if mode == "Page paint" {
        ed.backgrounds.update(|b| {
            let p = &mut b[ed.page.get()];
            p.color = c;
            p.opacity = a as u8;
        });
        return;
    }
    if ed.motion.recording() && matches!(mode, "Stroke paint" | "Fill paint" | "End paint") {
        ed.record_pose(ed.ids(), false, |l| {
            if mode == "End paint" {
                l.style.end_color = c
            } else if mode == "Stroke paint" {
                l.style.stroke_color = c;
                l.style.stroke_alpha = a
            } else {
                l.fill = c;
                l.style.alpha = a
            }
        });
        return;
    }
    ed.modify_selected(|l| apply_layer(l, mode, c, a))
}
fn apply_layer(l: &mut Layer, mode: &str, c: u32, a: i32) {
    match mode {
        "Stroke paint" => {
            l.style.stroke_color = c;
            l.stroke = true;
            l.style.stroke_alpha = a
        }
        "Accent paint" => l.accent = c,
        "End paint" => {
            l.style.end_color = c;
            l.style.alpha = a
        }
        _ => {
            if mode == "Fill paint" && l.style.bitmap.take().is_some() {
                l.style.gradient = 0;
                l.style.stops.clear();
                l.style.image_mode = 0;
            }
            if l.fill != c {
                l.bindings.remove("Fill");
            }
            l.fill = c;
            l.filled = true;
            l.style.alpha = a
        }
    }
}
pub(crate) fn is_picker(menu: &str) -> bool {
    matches!(
        menu,
        "Fill library"
            | "Stroke library"
            | "Stack paint"
            | "Brush paint"
            | "End paint"
            | "Fill paint"
            | "Page paint"
            | "Stroke paint"
            | "Selection paint"
            | "Accent paint"
    )
}

/// A drag changes the painted appearance without invalidating document
/// observers, component instances and layout until the pointer is released.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Preview {
    pub popup: &'static str,
    mode: &'static str,
    stack: Option<(usize, usize)>,
    color: u32,
    alpha: i32,
}
impl Preview {
    pub fn page_color(self) -> Option<(u32, u8)> {
        (self.mode == "Page paint").then_some((self.color, self.alpha as u8))
    }
    pub fn apply(self, i: usize, l: &mut Layer) {
        if self.mode == "Page paint" {
            return;
        }
        if let Some((target, n)) = self.stack {
            if i == target
                && let Some(p) = l.style.paints.get_mut(n)
            {
                (p.color, p.alpha) = (self.color, self.alpha);
            }
        } else {
            apply_layer(l, self.mode, self.color, self.alpha)
        }
    }
}
pub fn picker(ed: Editor, mode: &'static str) -> View {
    let popup = mode;
    let library = signal(matches!(mode, "Fill library" | "Stroke library"));
    let mode = match mode {
        "Fill library" => "Fill paint",
        "Stroke library" => "Stroke paint",
        _ => mode,
    };
    let brush = mode == "Brush paint";
    let checkpoint = move || {
        if !brush {
            ed.checkpoint()
        }
    };
    let selected = ed.selected.get().unwrap_or_default();
    let stack = if mode == "Stack paint" {
        let Some(n) = ed.ui.paint_index.get() else {
            return view();
        };
        Some(n)
    } else {
        None
    };
    let (color, opacity) = if let Some(n) = stack {
        let Some(pair) = ed.layers.with_untracked(|ls| {
            let p = ls.get(selected)?.style.paints.get(n)?;
            Some((p.color, p.alpha))
        }) else {
            return view();
        };
        pair
    } else if mode == "Selection paint" {
        ed.selection_paint.get_untracked()
    } else if brush {
        let Some(b) = ed.brush() else { return view() };
        let style = b.get_untracked();
        (style.color, style.alpha)
    } else if mode == "Page paint" {
        let b = ed.backgrounds.with_untracked(|v| v[ed.page.get()].clone());
        (b.color, b.opacity as i32)
    } else {
        let Some(l) = ed
            .selected
            .get()
            .and_then(|i| ed.layers.with_untracked(|ls| ls.get(i).cloned()))
        else {
            return view();
        };
        match mode {
            "Stroke paint" => (
                ed.motion.preview_pose(selected, &l).stroke_color,
                ed.motion.preview_pose(selected, &l).stroke_alpha,
            ),
            "Accent paint" => (l.accent, 100),
            "End paint" => (
                ed.motion.preview_pose(selected, &l).end_color,
                l.style.alpha,
            ),
            _ => (
                ed.motion.preview_pose(selected, &l).fill,
                ed.motion.preview_pose(selected, &l).fill_alpha,
            ),
        }
    };
    let selected_colors =
        (mode == "Selection paint").then(|| properties::selection::targets(ed, (color, opacity)));
    let write = move |c, a| {
        if let Some(n) = stack {
            ed.modify_layers(vec![selected], |l| {
                if let Some(p) = l.style.paints.get_mut(n) {
                    (p.color, p.alpha) = (c, a);
                }
            });
        } else if let Some(set) = selected_colors {
            set(c, a)
        } else {
            update(ed, mode, c, a)
        }
    };
    let value = signal(hsv(color));
    let alpha = signal(opacity);

    let creating = signal(false);
    let deferred = !brush && selected_colors.is_none();
    let origin = signal(None);
    let track = move |n: usize| {
        let (w, h) = if n == 0 { (208., 208.) } else { (172., 16.) };
        let tint = move || {
            if n == 1 {
                hex((value.get().0, 1., 1.))
            } else {
                hex(value.get())
            }
        };
        let background = [
            glyph!("picker-sv"),
            glyph!("picker-hue"),
            glyph!("picker-alpha"),
        ][n];
        view()
            .w(px(w))
            .h(px(h))
            .test_id(["SV", "Hue", "Alpha"][n])
            .on_touch(move |e: &TouchEvent| {
                batch(|| {
                    if e.phase == TouchPhase::Start {
                        origin.set(Some((value.get(), alpha.get())));
                        if !deferred {
                            checkpoint()
                        }
                    }
                    let Some((initial, a)) = origin.get() else {
                        return;
                    };
                    if e.phase == TouchPhase::Cancel {
                        origin.set(None);
                        value.set(initial);
                        alpha.set(a);
                        if deferred {
                            ed.paint_preview.set(None)
                        } else {
                            write(hex(initial), a)
                        }
                        return;
                    }
                    if let Some(p) = e.points.first() {
                        let inset = if n == 0 { 0. } else { 8. };
                        let x = ((p.location.x.0 - inset) / (w - 2. * inset)).clamp(0., 1.);
                        let y = (p.location.y.0 / h).clamp(0., 1.);
                        match n {
                            0 => value.set((value.get().0, x, 1. - y)),
                            1 => value.update(|v| v.0 = x),
                            _ => alpha.set((x * 100.).round() as i32),
                        }
                    }
                    let pair = (hex(value.get()), alpha.get());
                    let end = e.phase == TouchPhase::End;
                    if end {
                        origin.set(None)
                    }
                    if !deferred {
                        write(pair.0, pair.1)
                    } else if end {
                        ed.paint_preview.set(None);
                        if pair != (hex(initial), a)
                            && ed.popup.get() == popup
                            && (mode == "Page paint" || ed.selected.get() == Some(selected))
                        {
                            checkpoint();
                            write(pair.0, pair.1);
                        }
                    } else {
                        let sample = Some(Preview {
                            popup,
                            mode,
                            stack: stack.map(|n| (selected, n)),
                            color: pair.0,
                            alpha: pair.1,
                        });
                        if ed.paint_preview.get() != sample {
                            ed.paint_preview.set(sample)
                        }
                    }
                })
            })
            .child(
                view()
                    .pointer_events(PointerEvents::None)
                    .rounded(px(if n == 0 { 5. } else { 8. }))
                    .overflow_hidden()
                    .bg(move || {
                        rgb(match n {
                            0 => hex((value.get().0, 1., 1.)),
                            1 => 0xffffff,
                            _ => tint(),
                        })
                    })
                    .child(svg(ImageSrc::svg_markup(background)).w(px(w)).h(px(h))),
            )
            .child(
                center()
                    .absolute()
                    .pointer_events(PointerEvents::None)
                    .left(move || {
                        px(match n {
                            0 => w * value.get().1 - 8.,
                            1 => (w - 16.) * value.get().0,
                            _ => (w - 16.) * alpha.get() as f32 / 100.,
                        })
                    })
                    .top(move || {
                        px(if n == 0 {
                            h * (1. - value.get().2) - 8.
                        } else {
                            0.
                        })
                    })
                    .w(px(16.))
                    .h(px(16.))
                    .rounded(px(8.))
                    .bg(rgb(PAPER))
                    .border_1()
                    .border_color(rgba(0x00000022))
                    .shadow_xs()
                    .child(
                        view()
                            .w(px(9.))
                            .h(px(9.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(rgba(0x00000026))
                            .bg(move || ink(tint(), if n == 2 { alpha.get() } else { 100 })),
                    ),
            )
    };
    let swatch = move |c: u32, opacity: Option<i32>| {
        checkpoint();
        if let Some(a) = opacity {
            alpha.set(a)
        }
        value.set(hsv(c));
        write(c, alpha.get());
    };
    let apply = move |c: u32| swatch(c, None);
    let page = mode == "Page paint";
    let gradient = matches!(mode, "Fill paint" | "End paint");
    let toolbar = gradient || mode == "Stroke paint";
    let source = signal(0usize);
    let kits = computed(move || library_colors::palettes(ed));
    let palette_menu = signal(false);
    let palette = computed(move || {
        if let Some(index) = source.get().checked_sub(2) {
            return kits.with(|all| {
                all.get(index)
                    .map(|(_, colors)| colors.clone())
                    .unwrap_or_default()
            });
        }
        let mut colors = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut add = |c, a| {
            if seen.insert((c, a)) {
                colors.push((c, Some(a)))
            }
        };
        let ids = if source.get() == 1 {
            ed.backgrounds.with(|bs| {
                for b in bs {
                    add(b.color, b.opacity as i32)
                }
            });
            for v in ed.vars.get() {
                if let Some(c) = v.swatch() {
                    add(c, 100)
                }
            }
            ed.order.get()
        } else {
            let b = ed.background();
            add(b.color, b.opacity as i32);
            ed.page_ids()
        };
        ed.layers.with(|ls| {
            for i in ids {
                properties::selection::swatches(&ls[i], &mut add);
            }
        });
        colors
    });
    let rows = computed(move || palette.with(|v| v.len().div_ceil(9).clamp(1, 3)));
    // Derive the popover size from its visible rows. Keep the trigger
    // aligned to the header when switching between solid and gradients.
    let height = move || {
        let toolbar = if toolbar { 41. } else { 0. };
        let stops = if gradient && ed.get(selected).style.gradient != 0 {
            32.
        } else {
            0.
        };
        let desired = if library.get() {
            426.
        } else {
            let controls = if mode == "Accent paint" { 305. } else { 333. };
            41. + toolbar
                + stops
                + controls
                + 52.
                + 24. * rows.get() as f32
                + if palette_menu.get() {
                    8. + 24. * (2 + kits.with(Vec::len)) as f32
                } else {
                    0.
                }
        };
        desired.min((window().height.0 - 16.).max(1.))
    };
    let top =
        move || (ed.cursor.get().1 - 20.).clamp(8., (window().height.0 - height() - 8.).max(8.));
    let show_rgb = signal(false);
    let hex_draft = signal(None::<String>);
    let percent = signal(None::<String>);
    let commit_alpha = move || {
        let raw = percent.get();
        percent.set(None);
        if let Some(s) = raw
            && let Ok(a) = s.trim().trim_end_matches('%').parse::<i32>()
        {
            let a = a.clamp(0, 100);
            if a != alpha.get() {
                checkpoint();
                alpha.set(a);
                write(hex(value.get()), a)
            }
        }
    };
    let fields = row()
        .gap(px(10.))
        .h(px(24.))
        .child(
            outline()
                .test_id("Color format")
                .tooltip(tip("Color format"))
                .h(px(24.))
                .w(px(54.))
                .px(px(7.))
                .on_press(move || show_rgb.update(|v| *v = !*v))
                .child(dynamic(move || {
                    label(if show_rgb.get() { "RGB" } else { "Hex" })
                }))
                .child(spacer())
                .child(down()),
        )
        .child(
            row()
                .flex_1()
                .h(px(24.))
                .rounded(px(5.))
                .bg(rgb(tone(GRAY)))
                .border_1()
                .border_color(rgb(tone(GRAY)))
                .focus_within(|s| s.border_color(rgb(BLUE)))
                .child(
                    when(
                        move || show_rgb.get(),
                        move || {
                            row()
                                .flex_1()
                                .children([16, 8, 0].into_iter().enumerate().map(
                                    move |(a, shift)| {
                                        let draft = signal(None::<String>);
                                        let save = move || {
                                            let current = draft.get();
                                            draft.set(None);
                                            if let Some(s) = current
                                                && let Ok(n) = s.parse::<u8>()
                                            {
                                                apply(
                                                    (hex(value.get()) & !(255 << shift))
                                                        | ((n as u32) << shift),
                                                )
                                            }
                                        };
                                        input()
                                            .test_id(
                                                ["Picker red", "Picker green", "Picker blue"][a],
                                            )
                                            .flex_1()
                                            .h(px(22.))
                                            .p(px(0.))
                                            .pl(px(4.))
                                            .select_text_on_focus(true)
                                            .text_size(px(10.))
                                            .text_color(rgb(tone(INK)))
                                            .value(move || {
                                                draft.get().unwrap_or_else(|| {
                                                    ((hex(value.get()) >> shift) & 255u32)
                                                        .to_string()
                                                })
                                            })
                                            .on_change(move |s: &str| draft.set(Some(s.into())))
                                            .on_submit(move |_: &str| save())
                                            .on_blur(save)
                                    },
                                ))
                        },
                    )
                    .otherwise(move || {
                        input()
                            .test_id("Picker hex")
                            .flex_1()
                            .h(px(22.))
                            .p(px(0.))
                            .pl(px(7.))
                            .selection_color(rgb(0x008cff))
                            .select_text_on_focus(true)
                            .text_size(px(11.))
                            .font_family("Inter")
                            .text_color(rgb(tone(INK)))
                            .value(move || {
                                hex_draft
                                    .get()
                                    .unwrap_or_else(|| format!("{:06X}", hex(value.get())))
                            })
                            .on_change(move |s: &str| {
                                let raw = s.trim().trim_start_matches('#');
                                if raw.len() == 6
                                    && let Ok(c) = u32::from_str_radix(raw, 16)
                                {
                                    hex_draft.set(None);
                                    apply(c)
                                } else {
                                    hex_draft.set(Some(s.to_string()))
                                }
                            })
                            .on_blur(move || hex_draft.set(None))
                            .on_submit(move |_: &str| hex_draft.set(None))
                    }),
                )
                .when(mode != "Accent paint", |v| {
                    v.child(view().h_full().w(px(1.)).bg(rgb(PAPER)))
                        .child(
                            input()
                                .test_id("Picker opacity")
                                .tooltip(tip("Picker opacity"))
                                .w(px(36.))
                                .h(px(22.))
                                .p(px(0.))
                                .pl(px(7.))
                                .select_text_on_focus(true)
                                .font_family("Inter")
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .value(move || {
                                    percent.get().unwrap_or_else(|| alpha.get().to_string())
                                })
                                .on_change(move |s: &str| percent.set(Some(s.into())))
                                .on_submit(move |_: &str| commit_alpha())
                                .on_blur(commit_alpha),
                        )
                        .child(label("%").mr(px(7.)).text_color(rgb(tone(MUTED))))
                }),
        );
    let custom =
        view()
            .when(toolbar, |v| {
                let items: &[&str] = if gradient {
                    &[
                        "Solid",
                        "Gradient",
                        "Radial",
                        "Pattern",
                        "Image",
                        "Video",
                        "Shader",
                        "Blend mode",
                    ]
                } else {
                    &["Solid", "Shader", "Blend mode"]
                };
                v.child(row().h(px(40.)).px(px(8.)).gap(px(4.)).children(
                    items.iter().enumerate().map(move |(n, &name)| {
                        button()
                            .w(px(24.))
                            .h(px(24.))
                            .test_id(&format!("paint-type-{n}"))
                            .tooltip(tip(name))
                            .bg(move || {
                                let current = if !gradient {
                                    0
                                } else {
                                    let l = ed.get(selected);
                                    match fill_type(&l) {
                                        1 => l.style.gradient,
                                        2 => 3,
                                        3 => 4,
                                        4 => 5,
                                        _ => 0,
                                    }
                                };
                                rgb(tone(if current == n { GRAY } else { PAPER }))
                            })
                            .hover(|v| v.bg(rgb(tone(GRAY))))
                            .on_press(move || {
                                if !gradient && name == "Solid" {
                                    ed.popup.set("Stroke paint")
                                } else {
                                    set_type(ed, selected, name)
                                }
                            })
                            .child(icon(paint_icon(name), 16., INK))
                    }),
                ))
                .child(divider())
            })
            .when(gradient, |v| {
                v.child(when(
                    move || ed.get(selected).style.gradient != 0,
                    move || {
                        row().px(px(16.)).pt(px(8.)).gap(px(8.)).children(
                            ["Fill paint", "End paint"].into_iter().enumerate().map(
                                move |(n, key)| {
                                    button()
                                        .flex_1()
                                        .h(px(24.))
                                        .test_id(&format!("stop-{n}"))
                                        .rounded(px(5.))
                                        .bg(rgb(tone(if key == mode { SELECT } else { GRAY })))
                                        .on_press(move || ed.popup.set(key))
                                        .child(
                                            row()
                                                .gap(px(6.))
                                                .child(
                                                    outline()
                                                        .w(px(14.))
                                                        .h(px(14.))
                                                        .rounded(px(3.))
                                                        .bg(move || {
                                                            let pose = ed.motion.preview_pose(
                                                                selected,
                                                                &ed.get(selected),
                                                            );
                                                            rgb(if n == 0 {
                                                                pose.fill
                                                            } else {
                                                                pose.end_color
                                                            })
                                                        }),
                                                )
                                                .child(label(["Start", "End"][n])),
                                        )
                                },
                            ),
                        )
                    },
                ))
            })
            .child(
                view()
                    .p(px(16.))
                    .gap(px(12.))
                    .child(track(0))
                    .child(
                        row()
                            .gap(px(12.))
                            .child(
                                button()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .test_id("Eyedropper")
                                    .tooltip(tip("Eyedropper"))
                                    .opacity(if can_pick_screen_color() {
                                        1_f32
                                    } else {
                                        0.4_f32
                                    })
                                    .on_press(move || {
                                        if can_pick_screen_color() {
                                            spawn(async move {
                                                if let Some(sample) = pick_screen_color().await
                                                    && ed.popup.get() == popup
                                                    && ed.selected.get().unwrap_or_default()
                                                        == selected
                                                {
                                                    apply(u32::from(sample.to_rgb()) >> 8)
                                                }
                                            });
                                        }
                                    })
                                    .child(icon(glyph!("eyedropper"), 17., INK)),
                            )
                            .child(
                                view()
                                    .gap(px(12.))
                                    .child(track(1))
                                    .when(mode != "Accent paint", |v| v.child(track(2))),
                            ),
                    )
                    .child(fields),
            )
            .child(divider());
    view()
        .absolute()
        .right(move || px(ed.right_width().min((window().width.0 - 248.).max(0.))))
        .top(move || px(top()))
        .w(px(240.))
        .h(move || px(height()))
        .bg(rgb(tone(PAPER)))
        .rounded(px(12.))
        .shadow_md()
        .child(
            row()
                .px(px(8.))
                .h(px(40.))
                .flex_shrink_0()
                .gap(px(4.))
                .children(
                    ["Custom", "Libraries"]
                        .into_iter()
                        .take(if page { 1 } else { 2 })
                        .enumerate()
                        .map(move |(i, s)| {
                            button()
                                .h(px(24.))
                                .px(px(8.))
                                .bg(move || {
                                    rgb(tone(if !page && library.get() == (i == 1) {
                                        GRAY
                                    } else {
                                        PAPER
                                    }))
                                })
                                .hover(|v| v.bg(rgb(tone(GRAY))))
                                .on_press(move || {
                                    creating.set(false);
                                    library.set(i == 1)
                                })
                                .child(dynamic(move || {
                                    if library.get() == (i == 1) {
                                        bold(s)
                                    } else {
                                        label(s).text_color(rgb(tone(MUTED)))
                                    }
                                }))
                        }),
                )
                .child(spacer())
                .child(when(
                    move || !page,
                    move || {
                        button()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(5.))
                            .hover(|v| v.bg(rgb(tone(GRAY))))
                            .test_id("Add library color")
                            .tooltip(tip("Add library color"))
                            .on_press(move || {
                                library.set(true);
                                creating.update(|v| *v = !*v)
                            })
                            .child(icon(glyph!("plus"), 16., INK))
                    },
                ))
                .child(
                    button()
                        .w(px(24.))
                        .h(px(24.))
                        .rounded(px(5.))
                        .hover(|v| v.bg(rgb(tone(GRAY))))
                        .test_id("Close color")
                        .tooltip(tip("Close color"))
                        .on_press(move || ed.popup.set(""))
                        .child(icon(glyph!("x"), 16., INK)),
                ),
        )
        .child(divider())
        .child(when(
            move || library.get(),
            move || library_colors::panel(ed, mode, swatch, value, creating),
        ))
        .child(when(
            move || !library.get(),
            move || {
                scroll()
                    .flex_1()
                    .child(view().child(custom.clone()).child(dynamic(move || {
                        let colors = palette.get();
                        view()
                            .px(px(16.))
                            .pt(px(12.))
                            .pb(px(16.))
                            .gap(px(8.))
                            .child(
                                outline()
                                    .h(px(24.))
                                    .px(px(8.))
                                    .test_id("Palette source")
                                    .hover(|v| v.bg(rgb(tone(GRAY))))
                                    .on_press(move || palette_menu.update(|b| *b = !*b))
                                    .child(
                                        text(match source.get() {
                                            0 => tr("On this page").to_owned(),
                                            1 => tr("This file").to_owned(),
                                            n => kits.with(|all| {
                                                all.get(n - 2)
                                                    .map(|(name, _)| name.clone())
                                                    .unwrap_or_default()
                                            }),
                                        })
                                        .number_of_lines(1)
                                        .text_size(px(11.))
                                        .text_color(rgb(tone(INK))),
                                    )
                                    .child(view().flex_1())
                                    .child(icon(glyph!("chevron-down"), 16., INK)),
                            )
                            .when(palette_menu.get(), |v| {
                                v.child(
                                    view().children(
                                        [tr("On this page").to_owned(), tr("This file").to_owned()]
                                            .into_iter()
                                            .chain(kits.with(|all| {
                                                all.iter()
                                                    .map(|(s, _)| s.clone())
                                                    .collect::<Vec<_>>()
                                            }))
                                            .enumerate()
                                            .map(move |(n, name)| {
                                                button()
                                                    .flex_row()
                                                    .h(px(24.))
                                                    .px(px(8.))
                                                    .test_id(&format!("Palette {name}"))
                                                    .when(source.get() == n, |v| {
                                                        v.bg(rgb(tone(SELECT)))
                                                    })
                                                    .on_press(move || {
                                                        source.set(n);
                                                        palette_menu.set(false);
                                                    })
                                                    .child(
                                                        text(name)
                                                            .number_of_lines(1)
                                                            .text_size(px(11.))
                                                            .text_color(rgb(tone(INK))),
                                                    )
                                                    .child(spacer())
                                            }),
                                    ),
                                )
                            })
                            .children(colors.chunks(9).map(move |chunk| {
                                row().gap(px(8.)).children(chunk.iter().map(move |&(c, a)| {
                                    outline()
                                        .test_id(&format!("palette-{c:06X}"))
                                        .w(px(16.))
                                        .h(px(16.))
                                        .rounded(px(3.))
                                        .border_color(rgba(0x0000001a))
                                        .bg(ink(c, a.unwrap_or(100)))
                                        .on_press(move || swatch(c, a))
                                }))
                            }))
                    })))
            },
        ))
}

pub fn ink(c: u32, a: i32) -> Hsla {
    rgba((c << 8) | ((a.clamp(0, 100) * 255 / 100) as u32)).into()
}
use micron_export::grain_seed;
pub fn effect(v: View, l: &Layer, z: f32) -> View {
    if !l.shadow {
        return v;
    }
    let primary = l.style.effect_at(0);
    let stack = l
        .style
        .extra_effects
        .iter()
        .rev()
        .chain(primary.iter())
        .filter(|fx| !fx.muted);
    let mut result = v;
    let mut shadows = Vec::new();
    for s in stack {
        if s.effect < 2 {
            shadows.push(ui::BoxShadow {
                offset_x: px(s.offset_x as f32 * z),
                offset_y: px(s.offset_y as f32 * z),
                blur: px(s.blur as f32 * z),
                spread: px(s.spread as f32 * z),
                color: ink(s.tint, s.strength).into(),
                inset: s.effect == 0,
            });
        } else {
            result = render_effect(result, l, z, s);
        }
    }
    if shadows.is_empty() {
        result
    } else {
        result.shadow(shadows)
    }
}
fn render_effect(v: View, l: &Layer, z: f32, s: &document::Effect) -> View {
    match s.effect {
        2 => v.blur(px(s.blur as f32 * z)),
        3 => v.backdrop_blur(px(s.blur as f32 * z)),
        4 | 5 => {
            let noise = s.effect == 4;
            let opts = &s.effect_options;
            let grain = opts.grain as f32 * z;
            let alpha = (s.strength as u32 * 255 + 50) / 100;
            let mut pen = Painter::new()
                .begin_path()
                .line_width(grain.max(0.5))
                .stroke_color(rgba((s.tint << 8) | alpha));
            let (w, h) = (l.w as f32 * z, l.h as f32 * z);
            for k in 0..if noise {
                ((w * h / (6. * grain.max(0.5).powi(2))) as usize).min(5000) * opts.density as usize
                    / 100
            } else {
                ((h / (grain * 4.).max(0.5)) as usize).min(1200)
            } {
                let seed = grain_seed(k as u32);
                let x = if noise {
                    (seed % 65536) as f32 / 65536. * w
                } else {
                    0.
                };
                let y = if noise {
                    (seed >> 16) as f32 / 65536. * h
                } else {
                    k as f32 * (grain * 4.).max(0.5)
                };
                pen = pen
                    .move_to(x, y)
                    .line_to(if noise { x + grain } else { w }, y);
            }
            v.child(
                view()
                    .absolute()
                    .w_full()
                    .h_full()
                    .pointer_events(PointerEvents::None)
                    .child(canvas(pen.stroke()).w_full().h_full()),
            )
        }
        6 => v
            .backdrop_blur(px(s.effect_options.frost as f32 * z))
            .border_1()
            .border_color(rgba(0xffffff00 | (s.strength as u32 * 255 / 100)))
            .shadow_md(),
        7 => v
            .saturate(s.effect_options.saturation as f32 / 100.)
            .hue_rotate(deg(s.effect_options.hue as f32)),
        8 => {
            let f = &s.effect_options;
            v.perspective(px((2100. - f.depth as f32) * z))
                .rotate_y(deg(f.tilt_y as f32))
                .rotate_x(deg(f.tilt_x as f32))
                .rotate(deg(f.tilt_z as f32))
        }
        _ => v
            .perspective(px(s.effect_options.distance as f32 * z))
            .rotate_y(deg(s.effect_options.yaw as f32)),
    }
}
pub fn guides(l: &Layer, z: f32) -> View {
    let mut v = view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::None);
    let v_id = if l.style.guide == 0 {
        "Grid overlay"
    } else {
        "Track overlay"
    };
    v = v.test_id(v_id);
    let o = &l.style.guide_options;
    let (w, h) = (l.exact(2) as f32 * z, l.exact(3) as f32 * z);
    if l.style.guide == 0 {
        let step = o.size as f32 * z;
        let step = step * (4. / step).ceil().max(1.);
        let mut pen = Painter::new()
            .begin_path()
            .stroke_color(rgba(0xff505042))
            .line_width(1.);
        for i in 1..((w / step).ceil() as usize).min(2000) {
            let x = i as f32 * step;
            pen = pen.move_to(x, 0.).line_to(x, h)
        }
        for i in 1..((h / step).ceil() as usize).min(2000) {
            let y = i as f32 * step;
            pen = pen.move_to(0., y).line_to(w, y)
        }
        v = v.child(canvas(pen.stroke()).w_full().h_full())
    } else {
        let length = if l.style.guide == 1 { w } else { h };
        let gap = o.gutter as f32 * z;
        let margin = o.margin as f32 * z;
        let width = (length - 2. * margin - gap * (o.count - 1) as f32) / o.count as f32;
        if width <= 0. {
            return v;
        }
        for i in 0..o.count {
            let p = px(margin + i as f32 * (width + gap));
            let stripe = view().absolute().bg(rgba(0xff405024));
            v = v.child(if l.style.guide == 1 {
                stripe.left(p).w(px(width)).h_full()
            } else {
                stripe.top(p).h(px(width)).w_full()
            })
        }
    }
    v
}

pub(super) fn profile_preview(style: &document::Style, width: f32, color: u32) -> Svg {
    use std::fmt::Write;
    let mut points = String::new();
    let height = if style.width_profile == 0 { 2. } else { 5. };
    for j in 0..=65 {
        let x = if j <= 32 { j } else { 65 - j };
        let y = 6. + if j <= 32 { -height } else { height } * style.width_at(x as f64 / 32.);
        let _ = write!(points, "{},{y:.2} ", x * 3);
    }
    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 12" preserveAspectRatio="none"><polygon fill="currentColor" points="{points}"/></svg>"#
    );
    icon(&markup, width, color).h(px(12.))
}

fn profile_menu(ed: Editor, l: &Layer) -> View {
    let (x, y) = ed.cursor.get();
    let current = l.style.width_profile;
    let rows = if current == 6 { 7 } else { 6 };
    let options = [
        "Uniform",
        "Wedge",
        "Taper",
        "Quarter taper",
        "Eye",
        "Mirrored taper",
        "Custom",
    ];
    chrome::dark(154.)
        .absolute()
        .left(px((x - 70.).clamp(4., (window().width.0 - 158.).max(4.))))
        .top(px((y - 20. - current as f32 * 24.).clamp(
            4.,
            (window().height.0 - 60. - rows as f32 * 24.).max(4.),
        )))
        .children(options.into_iter().take(rows).enumerate().map(|(n, name)| {
            let style = document::Style {
                width_profile: n,
                width_samples: l.style.width_samples,
                width_reversed: n == current && l.style.width_reversed,
                ..Default::default()
            };
            row()
                .h(px(24.))
                .gap(px(6.))
                .px(px(5.))
                .rounded(px(5.))
                .test_id(&format!("Width profile-{n}"))
                .tooltip(tip(name))
                .when(n == current, |v| v.bg(rgb(0x0d8ce9)))
                .hover(|v| v.bg(rgb(BLUE)))
                .child(
                    center()
                        .w(px(13.))
                        .when(n == current, |v| v.child(icon(glyph!("check"), 13., PAPER))),
                )
                .child(profile_preview(&style, 90., PAPER))
                .on_press(move || {
                    ed.popup.set("");
                    if n != current || !ed.others.with(Vec::is_empty) {
                        ed.mutate(|l| {
                            if l.supports_profile() {
                                l.style.width_points.clear();
                                l.style.width_profile = n;
                                l.style.width_reversed = false;
                            }
                        })
                    }
                })
        }))
        .child(divider().my(px(7.5)).bg(rgb(0x444444)))
        .child(
            row()
                .h(px(24.))
                .pl(px(24.))
                .rounded(px(5.))
                .hover(|v| v.bg(rgb(BLUE)))
                .test_id("Edit width profile")
                .child(label("Edit width profile").text_color(rgb(PAPER)))
                .on_press(move || ed.popup.set("Edit width profile")),
        )
}
