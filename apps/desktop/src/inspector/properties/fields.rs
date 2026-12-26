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
pub(super) const PROFILE_SAMPLES: [&str; 5] = ["0%", "25%", "50%", "75%", "100%"];
pub(super) const CORNER_FIELDS: [&str; 4] =
    ["Top left", "Top right", "Bottom left", "Bottom right"];

pub(super) fn corner_value(ed: Editor, i: usize, l: &Layer, corner: Option<usize>) -> Option<i32> {
    let radii = if ed.motion.sampling() {
        ed.motion.preview_pose(i, l).corners
    } else {
        l.style.corners.unwrap_or([l.radius; 4])
    };
    match corner {
        Some(k) => Some(radii[k]),
        None => (radii == [radii[0]; 4]).then_some(radii[0]),
    }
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
    let unit = match id {
        "Rotation" | "Miter angle" | "Gradient angle" | "Tilt X" | "Tilt Y" | "Tilt Z" | "Yaw" => {
            "°"
        }
        "Opacity" | "Trim start" | "Trim end" | "Corner smoothing" | "Crop zoom" => "%",
        _ if matches!(symbol, "%" | "°") => symbol,
        "X" | "Y" | "Width" | "Height" | "Gap" | "Cross gap" | "Padding" | "Corner radius"
        | "Top left" | "Top right" | "Bottom left" | "Bottom right" | "Stroke weight"
        | "Dash length" | "Dash gap" | "Grid size" | "Guide gutter" | "Guide margin" | "Blur"
        | "Spread" | "Shadow X" | "Shadow Y" | "Layer blur" | "Layer offset x"
        | "Layer offset y" | "Offset X" | "Offset Y" | "Distance" => "px",
        _ if id.starts_with("Padding ") || text_metric(id).is_some() => "px",
        _ => "",
    };
    let all_sides = id.starts_with("Padding ").then(|| signal(false));
    let draft = signal(None::<String>);
    let invalid = signal(false);
    let corner = CORNER_FIELDS.iter().position(|&name| name == id);
    let sample = PROFILE_SAMPLES.iter().position(|&name| name == id);
    let bulk = corner.is_some()
        || (sample.is_some() && ed.selected.get_untracked() == Some(i))
        || matches!(
            id,
            "Width"
                | "Height"
                | "Stroke weight"
                | "Opacity"
                | "Corner radius"
                | "Rotation"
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
        if let Some(metric) = text_metric(id) {
            let l = ed.get(i);
            // Auto and a fixed height stay distinct even when their pixels coincide.
            if text::mixed(ed, i, |l| l.text_px(metric)) {
                return tr("Mixed").to_owned();
            }
            if metric == document::TextMetric::Line
                && ed.motion.mode.get() == 0
                && l.text_px(metric) == 0.
            {
                return tr("Auto").to_owned();
            }
            return displayed_metric(&l, metric).to_string();
        }
        if id == "Maximum lines" {
            return text::TextLayout::MaxLines
                .common(ed, i)
                .map_or_else(|| tr("Mixed").to_owned(), |n| n.to_string());
        }
        if id == "Font weight" && text::mixed(ed, i, Layer::weight) {
            return tr("Mixed").to_owned();
        }
        if id == "Gap" && ed.get(i).auto_gap() {
            return tr("Auto").to_owned();
        }
        if id == "Padding" && ed.get(i).style.insets.is_some_and(|v| v != [v[0]; 4]) {
            return tr("Mixed").to_owned();
        }
        if corner.is_some() || id == "Corner radius" {
            return ed.layers.with(|layers| {
                let value = |j: usize| corner_value(ed, j, layers.get(j)?, corner);
                match value(i) {
                    Some(n)
                        if ed
                            .others
                            .with(|ids| ids.iter().all(|&j| value(j) == Some(n))) =>
                    {
                        n.to_string()
                    }
                    _ => tr("Mixed").to_owned(),
                }
            });
        }
        if id == "Stroke weight" {
            let accepts = paint::stroke_filter(ed);
            // The integer animation track can mask distinct subpixel widths.
            return ed.layers.with(|layers| {
                let sampling = ed.motion.sampling();
                let width = |j: usize| {
                    let layer = layers.get(j).filter(|l| accepts(l))?;
                    Some(if sampling {
                        ed.motion.preview_pose(j, layer).weight as f32
                    } else {
                        layer.style.stroke_width()
                    })
                };
                let Some(current) = width(i) else {
                    return String::new();
                };
                if ed
                    .others
                    .with(|ids| ids.iter().any(|&j| width(j).is_some_and(|w| w != current)))
                {
                    tr("Mixed").to_owned()
                } else {
                    current.to_string()
                }
            });
        }
        if id == "Gradient angle" {
            return ed.layers.with(|layers| {
                let angle = |j: usize| {
                    let l = layers.get(j)?;
                    paint::active_linear_gradient(l)
                        .then(|| ed.motion.preview_pose(j, l).gradient_angle.rem_euclid(360))
                };
                let Some(current) = angle(i) else {
                    return String::new();
                };
                if ed
                    .others
                    .with(|ids| ids.iter().any(|&j| angle(j).is_some_and(|a| a != current)))
                {
                    tr("Mixed").to_owned()
                } else {
                    current.to_string()
                }
            });
        }
        let displayed_value = |j: usize| {
            let l = ed.display_layer(j);
            let pose = ed.motion.preview_pose(j, &l);
            match id {
                "Rotation" => pose.angle,
                "Opacity" => pose.opacity,
                "Trim start" => pose.trim_start,
                "Trim end" => pose.trim_end,
                "Blur" => pose.blur,
                "Spread" => pose.spread,
                "Shadow opacity" => pose.strength,
                "Width" => pose.w,
                "Height" => pose.h,
                "X" => pose.x - ed.origin(j).0,
                "Y" => pose.y - ed.origin(j).1,
                _ => read(&l),
            }
        };
        if bulk
            && ed.others.with(|v| {
                if ed.motion.sampling() && matches!(id, "Opacity" | "Rotation" | "Width" | "Height")
                {
                    let current = displayed_value(i);
                    return v.iter().any(|&j| displayed_value(j) != current);
                }
                let stroke_field =
                    sample.is_some() || matches!(id, "Dash length" | "Dash gap" | "Miter angle");
                let filter = stroke_field.then(|| paint::stroke_filter(ed));
                v.iter().any(|&j| {
                    if filter.is_some_and(|accepts| !accepts(&ed.get(j))) {
                        return false;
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
        if id == "Miter angle" {
            return format!("{}°", f64::from(read(&ed.get(i))) / 100.);
        }
        format!(
            "{}{}",
            displayed_value(i),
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
            text::edit_metric(ed, document::TextMetric::Line, 0.);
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
        let raw = numeric::decimal(s, unit);
        invalid.set(raw.is_none());
        if let Some(input) = raw {
            let value = numeric::thousandths(input + axis.map_or(0., |a| ed.axis_origin(i, a)));
            if let Some(metric) = text_metric(id) {
                text::edit_metric(ed, metric, value as f32);
                return;
            }
            if id == "Maximum lines" {
                text::TextLayout::MaxLines.apply(ed, value.round().clamp(0., 10000.) as usize);
                return;
            }
            if id == "Font weight" {
                text::edit_weight(ed, value.round() as i32);
                return;
            }
            if all_sides.is_some_and(|flag| flag.get()) {
                ed.edit(i, |l| l.set_padding_edges([value.round() as i32; 4]));
                return;
            }
            if let Some(k) = sample
                && bulk
            {
                paint::edit_strokes(
                    ed,
                    |l| {
                        if !l.supports_profile() {
                            return false;
                        }
                        let style = &l.style;
                        let points = style.width_profile == 6 && !style.width_points.is_empty();
                        let t = if style.width_reversed { 4 - k } else { k } as u16 * 2500;
                        let limit = if points { 400 } else { 100 };
                        (!points
                            || style.width_points.len() < document::Style::MAX_WIDTH_POINTS
                            || style.width_points.contains_key(&t))
                            && read(l) != (value.round() as i32).clamp(0, limit)
                    },
                    |l| write(l, value),
                );
                return;
            }
            if id == "Gradient angle" {
                let angle = (value.round() as i32).rem_euclid(360);
                paint::apply_gradient_angle(ed, |current| {
                    if current.rem_euclid(360) == angle {
                        current
                    } else {
                        angle
                    }
                });
                return;
            }
            if id == "Opacity" {
                paint_fields::apply_opacity(ed, value.round() as i32);
                return;
            }
            if id == "Stroke weight" {
                draw_stroke::apply_weight(ed, value, |l| write(l, value));
                return;
            }
            if matches!(id, "Dash length" | "Dash gap") {
                let n = (value.round() as i32).clamp(1, 10000);
                paint::edit_strokes(
                    ed,
                    |l| l.style.stroke_dash.is_some() && read(l) != n,
                    |l| write(l, value),
                );
                return;
            }
            if id == "Miter angle" {
                let angle = (value.clamp(1., 180.) * 100.).round() as i32;
                paint::edit_strokes(ed, |l| read(l) != angle, |l| write(l, value));
                return;
            }
            if id == "Corner smoothing" {
                paint_fields::apply_smoothing(ed, value.round() as i32);
                return;
            }
            if corner.is_some() || id == "Corner radius" {
                paint_fields::apply_radius(ed, corner, value.round() as i32, |l| write(l, value));
                return;
            }
            if ed.motion.recording()
                && matches!(
                    id,
                    "X" | "Y"
                        | "Width"
                        | "Height"
                        | "Rotation"
                        | "Trim start"
                        | "Trim end"
                        | "Blur"
                        | "Spread"
                        | "Shadow opacity"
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
                        if id == "Corner radius" {
                            return f64::from(corner_value(ed, i, &l, None).unwrap_or(l.radius));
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
