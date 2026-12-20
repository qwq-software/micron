use super::*;

pub(super) const TARGET: &str = glyph!("motion-origin");

// Apply only at composition time. Recording an already displaced key would
// double the offset each time the user edits that key.
pub(super) fn apply(l: &Layer, mut k: Key) -> Key {
    if (l.w, l.h, l.angle) == (k.w, k.h, k.angle) {
        return k;
    }
    let [x, y] = l.style.motion_origin.map(|n| n as f64 / 100. - 0.5);
    let pivot = |w: i32, h: i32, a: i32| {
        let (s, c) = (a as f64).to_radians().sin_cos();
        (
            c * x * w as f64 - s * y * h as f64,
            s * x * w as f64 + c * y * h as f64,
        )
    };
    let before = pivot(l.w, l.h, l.angle);
    let after = pivot(k.w, k.h, k.angle);
    k.x += ((l.w - k.w) as f64 / 2. + before.0 - after.0).round() as i32;
    k.y += ((l.h - k.h) as f64 / 2. + before.1 - after.1).round() as i32;
    k
}
pub(crate) fn panel(ed: Editor, y: f32) -> View {
    let Some(i) = ed.selected.get() else {
        return view();
    };
    let set = move |p: [u8; 2]| {
        if ed.get(i).style.motion_origin != p {
            let at = ed.motion.time.get();
            ed.edit(i, |l| l.style.motion_origin = p);
            ed.motion.seek(at)
        }
    };
    let axis = move |a: usize, name: &'static str| {
        properties::field().flex_1().child(label(name)).child(
            input()
                .flex_1()
                .test_id(&format!("Origin {name}"))
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .select_text_on_focus(true)
                .value(move || format!("{}%", ed.get(i).style.motion_origin[a]))
                .on_submit(move |s: &str| {
                    if let Ok(n @ 0..=100) = s.trim().trim_end_matches('%').parse::<u8>() {
                        let mut p = ed.get(i).style.motion_origin;
                        p[a] = n;
                        set(p)
                    }
                }),
        )
    };
    view()
        .absolute()
        .right(px(8.))
        .top(px((y + 16.).min(window().height.0 - 120.).max(0.)))
        .w(px(212.))
        .rounded(px(12.))
        .bg(rgb(tone(PAPER)))
        .shadow_xs()
        .p(px(8.))
        .gap(px(4.))
        .child(
            view()
                .bg(rgb(tone(GRAY)))
                .rounded(px(5.))
                .p(px(3.))
                .children([0, 50, 100].map(move |y| {
                    row().justify_between().children([0, 50, 100].map(move |x| {
                        button()
                            .test_id(&format!("Origin {x} {y}"))
                            .w(px(20.))
                            .h(px(20.))
                            .on_press(move || set([x, y]))
                            .child(dynamic(move || {
                                let on = ed.get(i).style.motion_origin == [x, y];
                                let size = if on { 10. } else { 2. };
                                view()
                                    .rounded(px(2.))
                                    .w(px(size))
                                    .h(px(size))
                                    .bg(rgb(tone(if on { BLUE } else { MUTED })))
                            }))
                    }))
                })),
        )
        .child(row().gap(px(1.)).child(axis(0, "X")).child(axis(1, "Y")))
}

#[test]
fn top_left_pivot_is_stable_in_seek_and_export() {
    let mut l = Layer::new("Card", 2);
    l.w = 100;
    l.h = 60;
    l.x = 20;
    l.y = 10;
    l.style.motion_origin = [0, 0];
    let key = Key::capture(&l, 0);
    l.style.keys.push(Key {
        angle: 90,
        w: 200,
        h: 120,
        ..key
    });
    let ls = [l];
    let k = pose_at(&ls, &ls[0], 0);
    assert_eq!((k.x, k.y), (-140, 50));
    assert_eq!(poses(&ls, 0).next(), Some(k));
    assert_eq!(sample_layer(&ls[0], 0).x, 20);
}
