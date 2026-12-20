use super::*;
fn control(id: &'static str, src: &'static str, run: impl Fn() + 'static) -> View {
    button()
        .test_id(id)
        .w(px(24.))
        .h(px(24.))
        .on_press(run)
        .child(icon(src, 16., INK))
}
pub(super) fn play_button(ed: Editor) -> View {
    let m = ed.motion;
    button()
        .test_id("Play motion")
        .tooltip(tip("Play motion"))
        .w(px(24.))
        .h(px(24.))
        .on_press(move || m.toggle(duration(ed)))
        .child(dynamic(move || {
            icon(
                if m.playing.get() {
                    glyph!("pause")
                } else {
                    glyph!("motion-play")
                },
                16.,
                INK,
            )
        }))
}
pub(super) fn playback_options(ed: Editor) -> View {
    let m = ed.motion;
    row()
        .gap(px(4.))
        .child(
            button()
                .test_id("Loop motion")
                .h(px(24.))
                .w(px(79.))
                .flex_row()
                .gap(px(3.))
                .on_press(move |e: &PressEvent| paint::open(ed, e, "Loop motion"))
                .bg(move || {
                    rgb(tone(if m.playback.get() != Playback::Once {
                        SELECT
                    } else {
                        PAPER
                    }))
                })
                .child(
                    text(move || tr(m.playback.get().label()))
                        .font_family("Inter")
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                )
                .child(down()),
        )
        .child(
            button()
                .test_id("Playback speed")
                .w(px(48.))
                .flex_row()
                .gap(px(3.))
                .h(px(24.))
                .on_press(move |e: &PressEvent| paint::open(ed, e, "Playback speed"))
                .child(
                    text(move || SPEEDS[m.speed.get()])
                        .text_color(rgb(tone(INK)))
                        .font_family("Inter")
                        .text_size(px(11.)),
                )
                .child(down()),
        )
}
pub(super) fn step(ed: Editor, forward: bool) -> View {
    control(
        if forward {
            "Next keyframe"
        } else {
            "Previous keyframe"
        },
        if forward {
            glyph!("chevron-right")
        } else {
            glyph!("prev")
        },
        move || {
            let time = ed.motion.time.get();
            let track = ed.motion.track.get();
            let ids = ed.ids();
            let next = ed.layers.with(|layers| {
                ids.iter()
                    .filter_map(|&i| {
                        let keys = &layers.get(i)?.style.keys;
                        if forward {
                            keys.iter().find(|k| k.track == track && k.ms > time)
                        } else {
                            keys.iter().rev().find(|k| k.track == track && k.ms < time)
                        }
                        .copied()
                    })
                    .min_by_key(|k| k.ms.abs_diff(time))
            });
            if let Some(k) = next {
                ed.motion.strip.reveal(duration(ed), k.ms);
                ed.motion.seek(k.ms);
                ed.motion.ease.set(k.ease);
            }
        },
    )
}
// Presentation order follows canvas positions, never the painter's stack.
// Keep loose artwork usable on pages without top-level frames.
pub fn slides(ed: Editor) -> Vec<usize> {
    let mut ids = ed.page_ids();
    ed.layers.with(|layers| {
        ids.retain(|&i| layers[i].parent.is_none() && layers[i].visible);
        if ids
            .iter()
            .any(|&i| layers[i].kind == 1 && !layers[i].is_group)
        {
            ids.retain(|&i| layers[i].kind == 1 && !layers[i].is_group);
        }
        ids.sort_by_key(|&i| (layers[i].y, layers[i].x));
    });
    ids
}
pub fn start_frame(ed: Editor, selected: Option<usize>) -> Option<usize> {
    let ids = slides(ed);
    slide_index(ed, &ids, selected)
        .and_then(|pos| ids.get(pos).copied())
        .or_else(|| ids.first().copied())
}
pub fn restart(ed: Editor, i: usize) {
    prototype::controls::initialize(ed);
    ed.motion.runtime.set(Arc::default());
    ed.motion.overlay.set(None);
    ed.ui.trail.set(Vec::new());
    show_slide(ed, i)
}
pub fn jump(ed: Editor, i: usize) {
    ed.motion.overlay.set(None);
    if ed.preview.get()
        && let Some(old) = ed.selected.get().filter(|&j| j != i)
    {
        ed.ui.trail.update(|v| v.push(old))
    }
    show_slide(ed, i)
}
pub fn back(ed: Editor) {
    if ed.motion.overlay.get().is_some() {
        ed.motion.overlay.set(None);
        return;
    }
    let last = ed.ui.trail.with(|v| v.last().copied());
    if let Some(i) = last {
        ed.ui.trail.update(|v| {
            v.pop();
        });
        if ed.page_ids().contains(&i) {
            show_slide(ed, i)
        }
    }
}
fn show_slide(ed: Editor, i: usize) {
    ed.motion.controls.close();
    ed.motion.stop();
    ed.motion.time.set(0);
    ed.focus(i);
    let branch = ed.branch();
    // Resolve ancestor clocks only when entering a slide.
    ed.motion.clocks.set(Arc::new(ed.layers.with(|ls| {
        branch
            .iter()
            .filter_map(|&id| {
                let l = &ls[id];
                if l.style.keys.is_empty() {
                    return None;
                }
                let stack = dynamics::clock_stack(ls, l);
                (!stack.is_empty()).then_some((id, stack))
            })
            .collect()
    })));
    ed.slide_scroll.set(
        ed.layers
            .with(|ls| prototype::SlideScroll::new(ls, i, &branch)),
    );
    ed.fit(false);
    if !ed.motion.reduced.get()
        && ed
            .layers
            .with(|ls| branch.iter().any(|&j| !ls[j].style.keys.is_empty()))
    {
        ed.motion.toggle(duration(ed))
    }
}
pub fn slide_index(ed: Editor, ids: &[usize], selected: Option<usize>) -> Option<usize> {
    ed.layers.with(|layers| {
        let mut root = selected?;
        while let Some(p) = layers.get(root)?.parent {
            root = p;
        }
        ids.iter().position(|&i| i == root)
    })
}
pub fn neighbor(ed: Editor, current: Option<usize>, delta: i32) -> Option<usize> {
    let ids = slides(ed);
    let index = slide_index(ed, &ids, current)?.checked_add_signed(delta as isize)?;
    ids.get(index).copied()
}
pub fn advance(ed: Editor, delta: i32) {
    if let Some(id) = neighbor(ed, ed.selected.get(), delta) {
        jump(ed, id)
    }
}
pub fn navigation(
    id: &'static str,
    src: &'static str,
    enabled: bool,
    run: impl Fn() + 'static,
) -> View {
    if enabled {
        control(id, src, run)
    } else {
        center()
            .test_id(id)
            .w(px(24.))
            .h(px(26.))
            .opacity(0.35)
            .child(icon(src, 16., INK))
    }
}
pub fn exit(ed: Editor) {
    ed.motion.clocks.set(Arc::default());
    ed.motion.controls.reset();
    ed.slide_scroll.set(Default::default());
    ed.motion.runtime.set(Arc::default());
    ed.motion.overlay.set(None);
    ed.motion.stop();
    ed.ui.prototype.set(false);
    ed.ui.trail.set(vec![]);
    ed.preview.set(false);
    let (cam, z) = ed.motion.saved.get();
    ed.set_magnification(z);
    // Returning to the start should not collapse a multi-selection or
    // select the fallback slide when the canvas was originally deselected.
    let mut selection = Vec::new();
    ed.motion
        .saved_selection
        .update(|ids| selection = std::mem::take(ids));
    if ed.selected.get() == ed.motion.origin.get() {
        let page = ed.page.get();
        ed.layers.with(|layers| {
            selection.retain(|&i| layers.get(i).is_some_and(|l| l.page == page));
        });
        ed.select(selection);
        ed.camera.set(cam)
    } else if let Some(i) = ed.selected.get() {
        ed.focus(i)
    }
}
pub fn player(ed: Editor) -> View {
    let ids = slides(ed);
    let current = slide_index(ed, &ids, ed.selected.get()).map_or(0, |p| p + 1);
    view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone)
        .items_center()
        .child(
            row()
                .w_full()
                .h(px(48.))
                .bg(rgb(0x202020))
                .px(px(18.))
                .gap(px(12.))
                .child(brand_mark())
                .child(
                    text(ed.title.get())
                        .text_color(rgb(PAPER))
                        .text_size(px(13.)),
                )
                .child(spacer())
                .child(
                    text(
                        ed.selected
                            .get()
                            .map(|i| ed.get(i).name.clone())
                            .unwrap_or_default(),
                    )
                    .text_color(rgb(PAPER))
                    .text_size(px(12.)),
                )
                .child(spacer())
                .child(
                    primary_button()
                        .p(px(7.))
                        .on_press(move || exit(ed))
                        .child(label("Exit preview").text_color(rgb(PAPER))),
                ),
        )
        .child(
            row()
                .absolute()
                .bottom(px(20.))
                .bg(rgb(tone(PAPER)))
                .rounded(px(12.))
                .shadow_xs()
                .p(px(9.))
                .gap(px(8.))
                .child(control(
                    "Restart presentation",
                    glyph!("rotate-clockwise"),
                    move || {
                        if let Some(i) = ed.motion.origin.get() {
                            restart(ed, i)
                        }
                    },
                ))
                .child(navigation(
                    "Previous slide",
                    glyph!("prev"),
                    current > 1,
                    move || advance(ed, -1),
                ))
                .child(text(format!("{current} / {}", ids.len())).text_size(px(11.)))
                .child(navigation(
                    "Next slide",
                    glyph!("chevron-right"),
                    current > 0 && current < ids.len(),
                    move || advance(ed, 1),
                ))
                .child(control("Fit slide", glyph!("fit"), move || ed.fit(false)))
                .child(play_button(ed))
                .child(playback_options(ed))
                .child(
                    text(move || format!("{} ms", ed.motion.time.get()))
                        .text_size(px(11.))
                        .w(px(56.)),
                ),
        )
        .child(dynamic(move || prototype::controls::overlay(ed)))
        .child(dynamic(move || {
            ed.motion
                .overlay
                .get()
                .map_or_else(view, |i| prototype::overlay(ed, i))
        }))
}
