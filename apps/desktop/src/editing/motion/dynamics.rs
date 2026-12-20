use super::*;

// Unit step of m x'' + c x' + k (x - 1) = 0. Blend out residual
// displacement at the end so even short segments land on the next key.
pub(super) fn response([k, c, m]: [u16; 3], t: f64, seconds: f64) -> f64 {
    if t <= 0. || t >= 1. {
        return t;
    }
    let mass = m as f64 / 100.;
    let a = c as f64 / (2. * mass);
    let d = k as f64 / mass - a * a;
    let w = d.abs().sqrt();
    let s = t * seconds;
    let residual = if w < 1e-6 {
        (-a * s).exp() * (1. + a * s)
    } else if d > 0. {
        (-a * s).exp() * ((w * s).cos() + a / w * (w * s).sin())
    } else {
        ((w + a) * ((w - a) * s).exp() + (w - a) * ((-w - a) * s).exp()) / (2. * w)
    };
    let u = ((t - 0.75) * 4.).max(0.);
    1. - residual * (1. - u * u * (3. - 2. * u))
}

fn retime(ed: Editor, delta: i32, scale: i32) {
    let ids: Vec<_> = ed
        .editable_branch()
        .into_iter()
        .filter(|&i| {
            !ed.get(i).locked
                && !ed.ancestors_match(i, |_, p| p.locked)
                && !ed.get(i).style.keys.is_empty()
        })
        .collect();
    let Some(origin) = ids.iter().map(|&i| ed.get(i).style.keys[0].ms).min() else {
        return ed.notify("Add a keyframe first");
    };
    let map = |t: i32| origin + delta + ((t - origin) * scale + 50) / 100;
    let last = ids
        .iter()
        .map(|&i| map(ed.get(i).style.keys.last().unwrap().ms))
        .max()
        .unwrap();
    if map(origin) < 0
        || last > 20000
        || ids.iter().any(|&i| {
            let mut seen = std::collections::HashSet::new();
            ed.get(i)
                .style
                .keys
                .iter()
                .any(|k| !seen.insert((map(k.ms), k.track)))
        })
    {
        return ed.notify("Invalid keyframe range");
    }
    ed.checkpoint();
    let end = duration(ed).max(((last + 999) / 1000) * 1000);
    ed.backgrounds
        .update(|b| b[ed.page.get()].duration_ms = end);
    ed.modify_indexed(ids, |_, l| {
        for k in &mut l.style.keys {
            k.ms = map(k.ms)
        }
    });
    ed.motion.strip.clear();
    ed.motion.seek(map(origin))
}
fn toggle(title: &'static str, value: Signal<bool>) -> View {
    button()
        .h(px(24.))
        .test_id(title)
        .on_press(move || value.update(|v| *v = !*v))
        .child(
            row().child(label(title)).child(spacer()).child(
                text(move || if value.get() { "✓" } else { "○" }).text_color(rgb(tone(BLUE))),
            ),
        )
}
pub(super) fn panel(ed: Editor) -> View {
    let open = signal(false);
    let m = ed.motion;
    view()
        .child(
            button()
                .test_id("Motion settings")
                .h(px(22.))
                .on_press(move || open.update(|v| *v = !*v))
                .child(
                    row()
                        .child(label("Motion settings"))
                        .child(spacer())
                        .child(down()),
                ),
        )
        .child(when(
            move || open.get(),
            move || {
                let current = ed
                    .selected
                    .get()
                    .and_then(|i| {
                        ed.get(i)
                            .style
                            .keys
                            .iter()
                            .find(|k| k.ms == m.time.get() && k.track == m.track.get())
                            .and_then(|k| k.spring)
                    })
                    .unwrap_or([170, 16, 100]);
                let fields = current.map(|n| signal(n.to_string()));
                let mut v = view()
                    .gap(px(5.))
                    .child(toggle("Reduce motion in preview", m.reduced))
                    .child(toggle("Ease all tracks", m.all_tracks));
                for (j, title) in ["Stiffness", "Damping", "Mass × 100"]
                    .into_iter()
                    .enumerate()
                {
                    let field = fields[j];
                    v = v.child(
                        row().child(label(title)).child(spacer()).child(
                            input()
                                .test_id(title)
                                .w(px(64.))
                                .h(px(24.))
                                .rounded(px(5.))
                                .px(px(6.))
                                .bg(rgb(tone(GRAY)))
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .value(move || field.get())
                                .on_change(move |s: &str| field.set(s.to_owned())),
                        ),
                    )
                }
                if let Some(id) = ed.selected.get()
                    && !ed.children_of(id).is_empty()
                {
                    for (j, title) in ["Child delay (ms)", "Child loop (ms)"]
                        .into_iter()
                        .enumerate()
                    {
                        v = v.child(
                            row().child(label(title)).child(spacer()).child(
                                input()
                                    .test_id(title)
                                    .w(px(64.))
                                    .h(px(24.))
                                    .rounded(px(5.))
                                    .px(px(6.))
                                    .bg(rgb(tone(GRAY)))
                                    .text_size(px(11.))
                                    .text_color(rgb(tone(INK)))
                                    .value(move || {
                                        ed.get(id).style.child_clock.unwrap_or_default()[j]
                                            .to_string()
                                    })
                                    .on_submit(move |s: &str| {
                                        let Some(ms) =
                                            s.trim().parse::<u16>().ok().filter(|&n| n <= 20000)
                                        else {
                                            return ed.notify("Invalid value");
                                        };
                                        ed.edit(id, |l| {
                                            let mut clock = l.style.child_clock.unwrap_or_default();
                                            clock[j] = ms;
                                            l.style.child_clock = (clock != [0, 0]).then_some(clock)
                                        })
                                    }),
                            ),
                        )
                    }
                }
                let mut actions = row().gap(px(4.));
                for (title, d, s) in [
                    ("−100 ms", -100, 100),
                    ("+100 ms", 100, 100),
                    ("½×", 0, 200),
                    ("2×", 0, 50),
                ] {
                    actions = actions.child(
                        button()
                            .flex_1()
                            .h(px(24.))
                            .rounded(px(4.))
                            .bg(rgb(tone(GRAY)))
                            .test_id(title)
                            .on_press(move || retime(ed, d, s))
                            .child(label(title)),
                    )
                }
                v.child(
                    outline()
                        .test_id("Apply spring")
                        .h(px(24.))
                        .on_press(move || {
                            let spring =
                                fields.map(|f| f.get().trim().parse::<u16>().unwrap_or_default());
                            if spring
                                .iter()
                                .zip([2000, 200, 10000])
                                .any(|(n, max)| *n == 0 || *n > max)
                            {
                                return ed.notify("Invalid value");
                            }
                            strip::set_interpolation(ed, Some(0), None, Some(spring))
                        })
                        .child(label("Apply spring")),
                )
                .child(label("Selection and descendants"))
                .child(actions)
            },
        ))
}
#[test]
fn spring_regimes_and_endpoints() {
    for p in [[100, 4, 100], [100, 20, 100], [100, 40, 100], [1, 200, 1]] {
        assert_eq!(response(p, 0., 1.), 0.);
        assert_eq!(response(p, 1., 1.), 1.);
        for n in 0..100 {
            assert!(response(p, n as f64 / 100., 20.).is_finite())
        }
    }
    assert!(response([100, 4, 100], 0.35, 1.) > 1.);
    assert!(response([100, 20, 100], 0.35, 1.) < 1.);
}

pub(super) fn local_time(ls: &[Layer], l: &Layer, ms: i32) -> i32 {
    apply_clocks(&clock_stack(ls, l), ms)
}
pub(super) fn clock_stack(ls: &[Layer], l: &Layer) -> Vec<[u16; 2]> {
    // Read clocks from outermost to innermost. Plain groups allocate nothing.
    let mut clocks = Vec::new();
    let mut parent = l.parent;
    while let Some(p) = parent.and_then(|i| ls.get(i)) {
        if let Some(c) = p.style.child_clock {
            clocks.push(c)
        }
        parent = p.parent;
    }
    clocks
}
pub(super) fn apply_clocks(clocks: &[[u16; 2]], mut ms: i32) -> i32 {
    for &[delay, period] in clocks.iter().rev() {
        ms = (ms - i32::from(delay)).max(0);
        if period != 0 {
            ms %= i32::from(period)
        }
    }
    ms
}
#[test]
fn nested_group_clocks_do_not_rewrite_local_keys() {
    let mut outer = Layer::new("Outer", 0);
    outer.kind = 1;
    outer.style.child_clock = Some([100, 1000]);
    let mut inner = Layer::new("Inner", 0);
    inner.kind = 1;
    inner.parent = Some(0);
    inner.style.child_clock = Some([200, 500]);
    let mut child = Layer::new("Child", 0);
    child.parent = Some(1);
    let a = Key::from_layer(&child, 0);
    child.style.keys = vec![
        a,
        Key {
            x: 500,
            ms: 500,
            ..a
        },
    ];
    let ls = [outer, inner, child];
    for (ms, x) in [(50, 0), (550, 250), (800, 0), (1550, 250)] {
        assert_eq!(pose_at(&ls, &ls[2], ms).x, x);
        assert_eq!(poses(&ls, ms).last().unwrap().x, x);
    }
}

pub(super) fn plot(spring: [u16; 3], length: i32) -> View {
    let samples: [f32; 81] =
        std::array::from_fn(|n| response(spring, n as f64 / 80., length as f64 / 1000.) as f32);
    let peak = samples.iter().copied().fold(1., f32::max);
    let y = move |v: f32| relative(0.95 - 0.90 * v / peak);
    view()
        .test_id("Spring curve")
        .h(px(92.))
        .bg(rgb(tone(GRAY)))
        .child(
            view()
                .absolute()
                .w_full()
                .h(px(1.))
                .top(y(1.))
                .bg(rgb(tone(LINE))),
        )
        .children(samples.into_iter().enumerate().map(move |(i, v)| {
            view()
                .absolute()
                .w(px(3.))
                .h(px(3.))
                .rounded(px(2.))
                .bg(rgb(BLUE))
                .left(relative(i as f32 / 80.))
                .top(y(v))
        }))
}

#[test]
fn motion_multi_track_spring_and_retime() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        let mut l = Layer::new("Item", 0);
        let a = Key::from_layer(&l, 0);
        l.style.keys = vec![
            Key { track: 1, ..a },
            Key { track: 4, ..a },
            Key {
                ms: 1000,
                track: 1,
                x: 100,
                ..a
            },
            Key {
                ms: 1000,
                track: 4,
                opacity: 0,
                ..a
            },
        ];
        ed.layers.set(vec![l]);
        ed.order.set(vec![0]);
        ed.focus(0);
        ed.motion.all_tracks.set(true);
        strip::set_interpolation(ed, Some(0), None, Some([100, 4, 100]));
        let l = ed.get(0);
        assert!(
            l.style.keys[..2]
                .iter()
                .all(|k| k.spring == Some([100, 4, 100]))
        );
        let animated = pose_at(std::slice::from_ref(&l), &l, 350);
        assert!(animated.x > 100);
        assert_eq!(animated.opacity, 0);
        let bytes = serde_json::to_vec(&l).unwrap();
        let roundtrip: Layer = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(roundtrip.style.keys, l.style.keys);
        retime(ed, 100, 50);
        assert_eq!(
            ed.get(0)
                .style
                .keys
                .iter()
                .map(|k| k.ms)
                .collect::<Vec<_>>(),
            [100, 100, 600, 600]
        );
        strip::set_easing(ed, Some(3), None);
        assert!(ed.get(0).style.keys[..2].iter().all(|k| k.spring.is_none()));
    });
    owner.dispose()
}
