use super::*;

pub(crate) fn field() -> View {
    row()
        .h(px(theme::CONTROL))
        .rounded(px(theme::RADIUS))
        .bg(rgb(tone(theme::FIELD)))
        .border_1()
        .border_color(rgb(tone(theme::FIELD)))
        .hover(|s| s.bg(rgb(tone(theme::FIELD_HOVER))))
        .focus_within(|s| s.border_color(rgb(theme::focus())).bg(rgb(tone(PAPER))))
        .px(px(7.))
        .gap(px(7.))
}
fn text_metric(id: &str) -> Option<document::TextMetric> {
    use document::TextMetric::*;
    Some(match id {
        "Font size" => Size,
        "Letter spacing" => Tracking,
        "Line height" => Line,
        "Paragraph spacing" => Paragraph,
        "First line indent" => Indent,
        _ => return None,
    })
}
fn displayed_metric(l: &Layer, metric: document::TextMetric) -> f32 {
    if metric == document::TextMetric::Line {
        l.leading_px()
    } else {
        l.text_px(metric)
    }
}
pub(crate) fn number(
    ed: Editor,
    i: usize,
    id: &'static str,
    symbol: &'static str,
    read: impl Fn(&Layer) -> i32 + Copy + 'static,
    write: impl Fn(&mut Layer, i32) + Copy + 'static,
) -> View {
    decimal_field(ed, i, id, symbol, read, move |l, raw| {
        if let Some(metric) = text_metric(id) {
            l.set_text_px(metric, raw as f32);
            return;
        }
        write(l, raw.round() as i32);
        if id == "Stroke weight" && raw > 0. {
            l.style.set_stroke_width(raw as f32);
        }
        if let Some(a) = numeric::axis(id) {
            l.set_fraction(a, raw);
        }
    })
}

pub(super) fn decimal_field(
    ed: Editor,
    i: usize,
    id: &'static str,
    symbol: &'static str,
    read: impl Fn(&Layer) -> i32 + Copy + 'static,
    write: impl Fn(&mut Layer, f64) + Copy + 'static,
) -> View {
    let all_sides = id.starts_with("Padding ").then(|| signal(false));
    let draft = signal(None::<String>);
    let invalid = signal(false);
    let bulk = matches!(
        id,
        "Width"
            | "Height"
            | "Opacity"
            | "Corner radius"
            | "Rotation"
            | "Font weight"
            | "Font size"
            | "Corner smoothing"
            | "Miter angle"
            | "Dash length"
            | "Dash gap"
    );
    let marked_axis = move || match id {
        "Width" | "Height" if !ed.motion.recording() && !ed.ui.smart_marks.with(Vec::is_empty) => {
            Some(usize::from(id == "Height"))
        }
        _ => None,
    };
    let display = move || {
        if let Some(axis) = marked_axis() {
            return ed.ui.smart_marks.with(|ids| {
                let value = ed.get(ids[0]).exact(2 + axis);
                if ids
                    .iter()
                    .skip(1)
                    .any(|&j| ed.get(j).exact(2 + axis) != value)
                {
                    tr("Mixed").to_owned()
                } else {
                    numeric::thousandths(value).to_string()
                }
            });
        }
        if invalid.get() {
            return tr("Invalid").to_owned();
        }
        if id == "Line height"
            && ed.motion.mode.get() == 0
            && ed.get(i).text_px(document::TextMetric::Line) == 0.
        {
            return tr("Auto").to_owned();
        }
        if id == "Gap" && ed.get(i).auto_gap() {
            return tr("Auto").to_owned();
        }
        if id == "Padding" && ed.get(i).style.insets.is_some_and(|v| v != [v[0]; 4]) {
            return tr("Mixed").to_owned();
        }
        if bulk
            && ed.others.with(|v| {
                v.iter().any(|&j| {
                    if let Some(metric) = text_metric(id) {
                        return displayed_metric(&ed.get(j), metric)
                            != displayed_metric(&ed.get(i), metric);
                    }
                    numeric::axis(id).map_or_else(
                        || read(&ed.get(j)) != read(&ed.get(i)),
                        |a| ed.get(j).exact(a) != ed.get(i).exact(a),
                    )
                })
            })
        {
            return tr("Mixed").to_owned();
        }

        if let Some(a) = numeric::axis(id)
            && !ed.motion.sampling()
        {
            return numeric::thousandths(ed.display_axis(i, a) - ed.axis_origin(i, a)).to_string();
        }
        if let Some(metric) = text_metric(id) {
            return displayed_metric(&ed.get(i), metric).to_string();
        }
        if id == "Stroke weight" && !ed.motion.sampling() {
            return ed.get(i).style.stroke_width().to_string();
        }
        if id == "Miter angle" {
            return format!("{}°", f64::from(read(&ed.get(i))) / 100.);
        }
        format!(
            "{}{}",
            {
                let l = ed.display_layer(i);
                let pose = ed.motion.preview_pose(i, &l);
                match id {
                    "Rotation" => pose.angle,
                    "Opacity" => pose.opacity,
                    "Corner radius" => pose.radius,
                    "Stroke weight" => pose.weight,
                    "Trim start" => pose.trim_start,
                    "Trim end" => pose.trim_end,
                    "Blur" => pose.blur,
                    "Spread" => pose.spread,
                    "Shadow opacity" => pose.strength,
                    "Gradient angle" => pose.gradient_angle,
                    "Top left" => pose.corners[0],
                    "Top right" => pose.corners[1],
                    "Bottom left" => pose.corners[2],
                    "Bottom right" => pose.corners[3],
                    "Width" => pose.w,
                    "Height" => pose.h,
                    "X" => pose.x - ed.origin(i).0,
                    "Y" => pose.y - ed.origin(i).1,
                    _ => read(&l),
                }
            },
            match id {
                "Rotation" => "°",
                "Opacity" | "Trim start" | "Trim end" | "Corner smoothing" => "%",
                _ => "",
            }
        )
    };
    let commit = move |s: &str| {
        draft.set(None);
        if s.is_empty() || s == tr("Mixed") {
            return;
        }
        if id == "Line height" && (s.trim().eq_ignore_ascii_case("auto") || s.trim() == tr("Auto"))
        {
            invalid.set(false);
            if ed.get(i).text_px(document::TextMetric::Line) != 0. {
                ed.edit(i, |l| l.set_text_px(document::TextMetric::Line, 0.))
            }
            return;
        }
        if id == "Gap"
            && matches!(ed.get(i).flow, 1 | 2)
            && (s.trim().eq_ignore_ascii_case("auto") || s.trim() == tr("Auto"))
        {
            invalid.set(false);
            if !ed.get(i).auto_gap() {
                ed.edit(i, |l| l.set_auto_gap(true))
            }
            return;
        }
        let axis = numeric::axis(id);
        let raw = numeric::decimal(
            if matches!(id, "Trim start" | "Trim end" | "Corner smoothing") {
                s.trim().trim_end_matches('%')
            } else if id == "Miter angle" {
                s.trim().trim_end_matches('°')
            } else {
                s
            },
        );
        invalid.set(raw.is_none());
        if let Some(input) = raw {
            let value = numeric::thousandths(input + axis.map_or(0., |a| ed.axis_origin(i, a)));
            if all_sides.is_some_and(|flag| flag.get()) {
                ed.edit(i, |l| l.set_padding_edges([value.round() as i32; 4]));
                return;
            }
            if ed.motion.recording()
                && matches!(
                    id,
                    "X" | "Y"
                        | "Width"
                        | "Height"
                        | "Rotation"
                        | "Opacity"
                        | "Corner radius"
                        | "Stroke weight"
                        | "Trim start"
                        | "Trim end"
                        | "Blur"
                        | "Spread"
                        | "Shadow opacity"
                        | "Gradient angle"
                        | "Top left"
                        | "Top right"
                        | "Bottom left"
                        | "Bottom right"
                )
            {
                ed.record_pose(if bulk { ed.ids() } else { vec![i] }, true, |l| {
                    write(l, value)
                });
                return;
            }
            if let Some(axis) = marked_axis() {
                if let Err(reason) = ed.set_marked_dimension(axis, value) {
                    ed.notify(reason);
                }
                return;
            }
            if bulk && !ed.others.get().is_empty() {
                ed.mutate(|l| write(l, value))
            } else {
                ed.edit(i, |l| write(l, value));
                if matches!(id, "X" | "Y")
                    && ed.ids() == [i]
                    && let l = ed.get(i)
                    && let Some(p) = l.parent
                    && let parent = ed.get(p)
                    && (!parent.style.container || l.style.absolute)
                    && (l.x + l.w / 2 < parent.x
                        || l.y + l.h / 2 < parent.y
                        || l.x + l.w / 2 >= parent.x + parent.w
                        || l.y + l.h / 2 >= parent.y + parent.h)
                {
                    ed.drop_selection();
                }
            }
        }
    };
    let trim = matches!(id, "Trim start" | "Trim end");
    let mut v = if id == "Corner smoothing" {
        field().w(px(44.)).gap(px(0.)).px(px(4.))
    } else if trim {
        field().flex_1().gap(px(1.)).px(px(2.))
    } else if ed.motion.active()
        && matches!(
            id,
            "X" | "Y"
                | "Rotation"
                | "Opacity"
                | "Corner radius"
                | "Width"
                | "Height"
                | "Top left"
                | "Top right"
                | "Bottom left"
                | "Bottom right"
                | "Stroke weight"
        )
    {
        field().flex_1().gap(px(3.)).px(px(5.))
    } else if matches!(
        id,
        "Font size"
            | "Line height"
            | "Letter spacing"
            | "Paragraph spacing"
            | "Padding"
            | "Columns"
            | "Padding top"
            | "Padding left"
            | "Padding right"
            | "Padding bottom"
    ) {
        field().w_full()
    } else if ed.motion.mode.get() == 1
        && matches!(id, "Opacity" | "Corner radius")
        && ed
            .layers
            .with_untracked(|ls| matches!(ls[i].kind, 1 | 2 | 5))
    {
        field().w(move || px(ed.column())).gap(px(4.)).pr(px(2.))
    } else if id == "Stroke weight" {
        field()
            .w(move || {
                px(if ed.motion.mode.get() == 0 {
                    64.
                } else {
                    ed.column() - 16.
                })
            })
            .gap(px(4.))
            .px(px(5.))
    } else if matches!(id, "Opacity" | "Corner radius") {
        field().w(px(64.)).gap(px(4.)).pr(px(2.))
    } else if matches!(
        id,
        "Font weight"
            | "Crop X"
            | "Crop Y"
            | "Crop zoom"
            | "Shadow X"
            | "Shadow Y"
            | "Blur"
            | "Spread"
            | "Shadow opacity"
            | "Layer offset x"
            | "Layer offset y"
            | "Layer blur"
            | "Layer alpha"
            | "Gradient angle"
            | "Stop position"
    ) {
        field().flex_1()
    } else {
        field().w(move || px(ed.column()))
    };
    if matches!(id, "Width" | "Height") {
        v = v.gap(px(3.)).pl(px(6.)).pr(px(1.))
    }
    let tint = if theme::is_dark() { MUTED } else { 0x888888 };
    let mut handle = view().test_id(&format!("scrub-{id}")).tooltip(tip(id));
    if id == "Corner smoothing" {
        handle = handle.w(px(0.));
    } else if symbol.starts_with("<svg") {
        let side = match id {
            "Corner radius" => 16.,
            "Trim start" | "Trim end" => 12.,
            _ => 14.,
        };
        let glyph = icon(symbol, side, tint);
        handle = handle.child(if matches!(id, "Gap" | "Cross gap") {
            glyph.rotate(move || deg(if ed.get(i).flow == 1 { 90. } else { 0. }))
        } else {
            glyph
        });
    } else if symbol.is_empty() {
        handle = handle.child(icon(
            match id {
                "Rotation" => glyph!("angle"),
                "Opacity" => glyph!("opacity"),
                _ => glyph!("border-corners"),
            },
            14.,
            tint,
        ))
    } else {
        handle = handle.child(label(symbol).text_color(rgb(tone(
            if matches!(id, "Width" | "Height" | "Crop X" | "Crop Y") {
                MUTED
            } else {
                INK
            },
        ))))
    }
    let start = signal(None::<(f32, f64)>);
    v = v
        .border_color(move || {
            rgb(tone(if invalid.get() {
                0xe13b36
            } else {
                theme::FIELD
            }))
        })
        .child(handle.on_touch(move |e: &ui::TouchEvent| {
            use ui::TouchPhase;
            if e.phase == TouchPhase::Cancel {
                start.set(None);
                draft.set(None);
                return;
            }
            let Some(point) = e.points.first() else {
                return;
            };
            let x = point.page.x.0;
            if e.phase == TouchPhase::Start {
                let source = marked_axis().map_or(i, |_| ed.ui.smart_marks.with(|ids| ids[0]));
                let mut l = ed.get(source);
                if ed.motion.recording() {
                    ed.motion.sample_into(&mut l);
                }
                let base = numeric::axis(id).map_or_else(
                    || {
                        if let Some(metric) = text_metric(id) {
                            return f64::from(displayed_metric(&l, metric));
                        }
                        if id == "Stroke weight" && !ed.motion.sampling() {
                            return f64::from(l.style.stroke_width());
                        }
                        if id == "Miter angle" {
                            read(&l) as f64 / 100.
                        } else {
                            read(&l) as f64
                        }
                    },
                    |a| l.exact(a) - ed.axis_origin(i, a),
                );
                start.set(Some((x, base)));
                return;
            }
            let Some((origin, base)) = start.get() else {
                return;
            };
            let step = if e.modifiers.shift {
                ed.settings.nudge_step(true)
            } else {
                1.
            };
            let delta = (x - origin).round() as f64 * step;
            let value = numeric::thousandths(base + delta).to_string();
            if e.phase == TouchPhase::End {
                start.set(None);
                draft.set(None);
                if delta != 0. {
                    commit(&value)
                }
            } else if delta != 0. {
                invalid.set(false);
                draft.set(Some(value))
            }
        }));
    let field = v
        .child(
            input()
                .flex_1()
                .h(px(22.))
                .p(px(0.))
                .text_size(px(if trim { 10. } else { 11. }))
                .text_color(rgb(tone(INK)))
                .font_family("Inter")
                .test_id(id)
                .selection_color(rgb(0x008cff))
                .select_text_on_focus(true)
                .when(id.starts_with("Padding "), |v| {
                    v.on_touch(move |e: &ui::TouchEvent| {
                        if e.phase == ui::TouchPhase::Start
                            && let Some(flag) = all_sides
                        {
                            flag.set(e.modifiers.cmd || e.modifiers.ctrl);
                        }
                    })
                })
                .value(move || draft.get().unwrap_or_else(display))
                .on_change(move |s: &str| {
                    invalid.set(false);
                    draft.set(Some(s.to_string()))
                })
                .on_submit(commit)
                .on_blur(move || {
                    if let Some(s) = draft.get() {
                        commit(&s)
                    }
                    if let Some(flag) = all_sides {
                        flag.set(false);
                    }
                }),
        )
        .when(matches!(id, "Font size" | "Font weight"), |v| {
            let name = if id == "Font size" {
                "Size presets"
            } else {
                "Weight presets"
            };
            v.pr(px(0.)).child(
                button()
                    .w(px(20.))
                    .h(px(22.))
                    .test_id(name)
                    .tooltip(tip(name))
                    .on_press(move |e: &PressEvent| paint::open(ed, e, name))
                    .child(down()),
            )
        })
        .when(matches!(id, "Width" | "Height"), |v| {
            v.child(when(
                move || {
                    position::common_sizing(ed, layout::Size::Hug)
                        || position::common_sizing(ed, layout::Size::Fill)
                },
                move || position::sizing_button(ed, i, usize::from(id == "Height")),
            ))
        });
    if ed.motion.active() {
        let track = match id {
            "Width" | "Height" => 2,
            "Opacity" => 4,
            "Corner radius" => 8,
            "Top left" => 14,
            "Top right" => 15,
            "Bottom left" => 16,
            "Bottom right" => 17,
            "Stroke weight" => 7,
            "Trim start" => 18,
            "Trim end" => 19,
            _ => return field,
        };
        let narrow = matches!(id, "Stroke weight" | "Trim start" | "Trim end");
        return row()
            .rounded(px(5.))
            .overflow_hidden()
            .bg(rgb(tone(theme::FIELD)))
            .w(move || {
                px(ed.column()
                    - if id == "Trim start" {
                        12.
                    } else if narrow {
                        16.
                    } else {
                        0.
                    })
            })
            .child(field.rounded(px(0.)))
            .child(view().w(px(1.)).h(px(24.)).bg(rgb(tone(PAPER))))
            .child(motion::key(ed, i, track, &format!("{id} key")).rounded(px(0.)));
    }
    field
}
