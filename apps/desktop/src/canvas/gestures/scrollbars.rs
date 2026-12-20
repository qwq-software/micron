use super::*;
// Map the viewport and content to a common track, including negative coordinates.
// Freeze the mapping on pointer-down so dragging beyond the content never accelerates.
#[derive(Clone, Copy, PartialEq)]
struct Track {
    start: f32,
    length: f32,
    world_per_px: f32,
}
fn scroll_track(camera: f32, viewport: f32, zoom: f32, lo: f32, hi: f32) -> Track {
    let viewport = viewport.max(1.);
    let length_world = viewport / zoom;
    let start = camera - length_world * 0.5;
    let margin = length_world * 0.5;
    let left = (lo - margin).min(start);
    let right = (hi + margin).max(start + length_world);
    let range = (right - left - length_world).max(0.);
    let available = (viewport - 12.).max(1.);
    let length =
        (available * length_world / (length_world + range)).clamp(24_f32.min(available), available);
    let travel = available - length;
    let ratio = if travel > 0. && range > 0. {
        range / travel
    } else {
        0.
    };
    Track {
        start: 6.
            + if ratio > 0. {
                ((start - left) / ratio).clamp(0., travel)
            } else {
                0.
            },
        length,
        world_per_px: ratio,
    }
}
pub fn scrollbars(
    ed: Editor,
    extent: ui::element::Memo<Option<Bounds>>,
    moving: Signal<bool>,
) -> View {
    view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone)
        .children([false, true].into_iter().map(move |vertical| {
            let track = computed(move || {
                let b = extent.get()?;
                let (x, y) = ed.camera.get();
                let (c, v, a, d) = if vertical {
                    (y, ed.canvas_height(), b.y, b.h)
                } else {
                    (x, ed.canvas_width(), b.x, b.w)
                };
                let t = scroll_track(c, v, ed.zoom_factor(), a as f32, a as f32 + d as f32);
                (!ed.preview.get() && t.world_per_px > 0.).then_some(t)
            });
            let drag = signal(None::<(f32, f32, f32)>);
            let bar = center()
                .absolute()
                .test_id(if vertical {
                    "Scroll canvas vertically"
                } else {
                    "Scroll canvas horizontally"
                })
                .cursor(move || {
                    if drag.get().is_some() {
                        Cursor::Grabbing
                    } else {
                        Cursor::Grab
                    }
                })
                .pointer_events(move || {
                    if track.with(Option::is_some) {
                        PointerEvents::Auto
                    } else {
                        PointerEvents::None
                    }
                })
                .on_touch(move |e: &TouchEvent| {
                    if e.phase == TouchPhase::Cancel {
                        drag.set(None);
                        return;
                    }
                    let Some(p) = e.points.first() else { return };
                    let pos = if vertical { p.page.y.0 } else { p.page.x.0 };
                    if e.phase == TouchPhase::Start {
                        let (x, y) = ed.camera.get();
                        drag.set(
                            track
                                .get()
                                .map(|t| (pos, if vertical { y } else { x }, t.world_per_px)),
                        );
                    } else if let Some((from, center, k)) = drag.get() {
                        let new = center + (pos - from) * k;
                        ed.camera_gesture();
                        ed.camera
                            .update(|c| if vertical { c.1 = new } else { c.0 = new });
                        if e.phase == TouchPhase::End {
                            drag.set(None)
                        }
                    }
                });
            let start = move || px(track.get().map_or(0., |t| t.start));
            // AppKit walks the whole window when a scrollbar changes its
            // native frame. During gestures keep a fixed layout box and use
            // the same transform for the thumb and its hit target.
            let length = move || track.get().map_or(0., |t| t.length);
            let last = std::cell::Cell::new(48.);
            let rest = computed(move || {
                if !moving.get() {
                    last.set(length().max(1.));
                }
                last.get()
            });
            let size = move || px(rest.get());
            let scale = move || length() / rest.get();
            let thumb = view()
                .rounded(px(3.))
                .bg(move || {
                    rgba(if drag.with(Option::is_some) {
                        0x777777cc
                    } else {
                        0x88888899
                    })
                })
                .pointer_events(PointerEvents::None);
            if vertical {
                bar.right(px(0.))
                    .w(px(10.))
                    .top(px(0.))
                    .origin_top_left()
                    .translate_y(start)
                    .scale_y(scale)
                    .h(size)
                    .child(thumb.w(px(4.)).h_full())
            } else {
                bar.bottom(px(0.))
                    .h(px(10.))
                    .left(px(0.))
                    .origin_top_left()
                    .translate_x(start)
                    .scale_x(scale)
                    .w(size)
                    .child(thumb.h(px(4.)).w_full())
            }
        }))
}
#[test]
fn scroll_mapping_handles_negative_coordinates_and_zoom() {
    let a = scroll_track(-100., 800., 2., -600., 400.);
    let b = scroll_track(-100. + 10. * a.world_per_px, 800., 2., -600., 400.);
    assert!((b.start - a.start - 10.).abs() < 0.001);
    assert!((a.start + a.length * 0.5 - 400.).abs() < 0.001);
    assert!(scroll_track(-100., 800., 4., -600., 400.).length < a.length);
    assert!(scroll_track(0., 100., 64., -9900000., 9900000.).length >= 24.);
}
