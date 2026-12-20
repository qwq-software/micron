use super::*;

#[derive(Copy, Clone, PartialEq, Debug)]
enum Field {
    Opacity,
    Rotation,
    Radius,
    Fill,
    Visibility,
    FlipX,
    FlipY,
}

impl Field {
    const ALL: [Self; 7] = [
        Self::Opacity,
        Self::Rotation,
        Self::Radius,
        Self::Fill,
        Self::Visibility,
        Self::FlipX,
        Self::FlipY,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Opacity => "Opacity",
            Self::Rotation => "Rotation",
            Self::Radius => "Corner radius",
            Self::Fill => "Fill color",
            Self::Visibility => "Visibility",
            Self::FlipX => "Flip horizontal",
            Self::FlipY => "Flip vertical",
        }
    }
    fn allowed(self, l: &Layer) -> bool {
        !l.bindings.contains_key(match self {
            Self::Fill => "Fill",
            Self::Radius => "Radius",
            _ => self.name(),
        }) && match self {
            Self::Fill => l.filled && l.style.gradient == 0 && l.style.paints.is_empty(),
            Self::Radius => matches!(l.kind, 1 | 2 | 5) && l.style.radial.is_none(),
            _ => true,
        }
    }
    fn copy(self, from: &Layer, to: &mut Layer) {
        match self {
            Self::Opacity => to.opacity = from.opacity,
            Self::Rotation => to.angle = from.angle,
            Self::Radius => {
                to.radius = from.radius;
                to.style.corners = from.style.corners;
                to.style.corner_smoothing = from.style.corner_smoothing;
            }
            Self::Fill => to.fill = from.fill,
            Self::Visibility => to.visible = from.visible,
            Self::FlipX => to.flip_x = from.flip_x,
            Self::FlipY => to.flip_y = from.flip_y,
        }
    }
    fn changed(self, old: &Layer, live: &Layer) -> bool {
        if !self.allowed(old) || !self.allowed(live) {
            return false;
        }
        let mut copy = live.clone();
        self.copy(old, &mut copy);
        &copy != live
    }
}

fn eligible(ed: Editor, id: usize, old: &Layer, expected: &Layer) -> bool {
    old.archive_id != 0
        && old.archive_id == expected.archive_id
        && old.kind == expected.kind
        && !expected.locked
        && expected.library_link.is_none()
        && expected.master_part.is_none()
        && ed.order.with(|o| o.contains(&id))
        && ed.layers.with(|ls| ls.get(id) == Some(expected))
        && !ed.ancestors_match(id, |_, p| {
            p.locked || p.library_link.is_some() || p.instance
        })
}

fn apply(
    ed: Editor,
    id: usize,
    old: &Layer,
    expected: &Layer,
    fields: &[Field],
) -> Result<(), &'static str> {
    if fields.is_empty()
        || !eligible(ed, id, old, expected)
        || !fields.iter().all(|f| f.changed(old, expected))
    {
        return Err("Design changed. Review again.");
    }
    let before = ed.snapshot();
    ed.motion.stop();
    ed.switch(expected.page);
    ed.layer_transaction(before, || {
        ed.modify_indexed(vec![id], |_, l| {
            for field in fields {
                field.copy(old, l);
            }
        })
    })?;
    ed.dismiss_popup();
    ed.select(vec![id]);
    ed.reveal_layer(id);
    Ok(())
}

pub(super) fn controls(ed: Editor, id: usize, old: Layer, expected: Layer) -> View {
    if !eligible(ed, id, &old, &expected) {
        return view();
    }
    let fields = Field::ALL
        .into_iter()
        .filter(|f| f.changed(&old, &expected))
        .collect::<Vec<_>>();
    if fields.is_empty() {
        return view();
    }
    let open = signal(false);
    let selected = signal(Vec::<Field>::new());
    view()
        .child(
            inspector_heading("Restore properties", open)
                .test_id(&format!("Restore properties {id}")),
        )
        .child(when(
            move || open.get(),
            move || {
                let old = old.clone();
                let expected = expected.clone();
                view()
                    .gap(px(4.))
                    .children(fields.iter().map(|&f| {
                        let active = move || selected.with(|v| v.contains(&f));
                        button()
                            .h(px(24.))
                            .flex_row()
                            .px(px(6.))
                            .rounded(px(5.))
                            .test_id(&format!("Restore {id} {f:?}"))
                            .bg(move || rgb(tone(if active() { SELECT } else { GRAY })))
                            .on_press(move || {
                                selected.update(|v| {
                                    if v.contains(&f) {
                                        v.retain(|x| *x != f)
                                    } else {
                                        v.push(f)
                                    }
                                })
                            })
                            .child(label(f.name()))
                            .child(spacer())
                            .child(when(active, || icon(glyph!("check"), 12., BLUE)))
                    }))
                    .child(
                        outline()
                            .h(px(26.))
                            .justify_center()
                            .test_id(&format!("Apply restore {id}"))
                            .opacity(move || {
                                if selected.with(Vec::is_empty) {
                                    0.45_f32
                                } else {
                                    1.
                                }
                            })
                            .on_press(move || {
                                let fields = selected.get();
                                if fields.is_empty() {
                                    return;
                                }
                                let valid = ed.ui.versions.viewing.with(|v| {
                                    v.as_ref().is_some_and(|(store, _, d)| {
                                        Store::current(ed).as_ref() == Some(store)
                                            && d.archive_id == ed.archive_id.get()
                                            && d.layers.iter().any(|l| l == &old)
                                    })
                                });
                                if !valid || ed.ui.versions.busy.get() {
                                    ed.notify("Could not restore version");
                                    return;
                                }
                                if let Err(reason) = apply(ed, id, &old, &expected, &fields) {
                                    ed.notify(reason);
                                }
                            })
                            .child(label("Restore selected")),
                    )
            },
        ))
}

#[test]
fn property_restore_validates_identity_and_undo() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        let mut l = Layer::new("card", 0);
        l.kind = 1;
        l.archive_id = 23;
        l.radius = 5;
        ed.layers.set(vec![l.clone()]);
        ed.order.set(vec![0]);
        let mut old = l.clone();
        old.opacity = 48;
        old.radius = 9;
        old.angle = 60;
        let mut other = old.clone();
        other.archive_id = 24;
        assert!(apply(ed, 0, &other, &l, &[Field::Opacity]).is_err());
        ed.layers.update(|ls| ls[0].locked = true);
        assert!(apply(ed, 0, &old, &l, &[Field::Opacity]).is_err());
        ed.layers.set(vec![l.clone()]);
        apply(ed, 0, &old, &l, &[Field::Opacity, Field::Radius]).unwrap();
        let now = ed.get(0);
        assert_eq!((now.opacity, now.radius, now.angle), (48, 9, l.angle));
        ed.history(false);
        assert!(ed.get(0) == l);
        ed.history(true);
        assert!(ed.get(0) == now);
    });
    owner.dispose();
}
