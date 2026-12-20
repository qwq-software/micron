//! Copy appearance and its live tokens, never geometry, component links or text ranges.
use super::*;

fn apply(source: &Layer, target: &mut Layer) {
    macro_rules! copy {
        ($($field:ident $(.$sub:ident)?),+ $(,)?) => {
            $(target.$field$(.$sub)? = source.$field$(.$sub)?.clone();)+
        };
    }
    copy!(
        fill,
        filled,
        accent,
        opacity,
        radius,
        stroke,
        shadow,
        style.blend,
        style.alpha,
        style.corners,
        style.corner_smoothing,
        style.paints,
        style.gradient,
        style.gradient_angle,
        style.gradient_space,
        style.stops,
        style.stop_alpha,
        style.end_color,
        style.bitmap,
        style.image_mode,
        style.crop_zoom,
        style.crop_position,
        style.stroke_color,
        style.stroke_alpha,
        style.weight,
        style.stroke_milli,
        style.cap,
        style.endpoints,
        style.stroke_position,
        style.stroke_join,
        style.stroke_dash,
        style.miter_angle,
        style.width_profile,
        style.width_reversed,
        style.width_samples,
        style.width_points,
        style.stroke_side,
        style.trim_start,
        style.trim_end,
        style.effect,
        style.effect_options,
        style.extra_effects,
        style.offset_x,
        style.offset_y,
        style.blur,
        style.spread,
        style.tint,
        style.strength,
        style.muted
    );
    let text = source.kind == 4 && target.kind == 4;
    for field in [
        "Fill",
        "Stroke",
        "Radius",
        "Weight",
        "Font Size",
        "Line Height",
    ] {
        if !text && matches!(field, "Weight" | "Font Size" | "Line Height") {
            continue;
        }
        if let Some(&id) = source.bindings.get(field) {
            target.bindings.insert(field.into(), id);
        } else {
            target.bindings.remove(field);
        }
    }
    if text {
        copy!(
            font_size,
            bold,
            style.family,
            style.typography,
            style.font_weight,
            style.line_height,
            style.tracking,
            style.paragraph,
            style.decoration,
            style.text_align
        );
        target.style.runs.clear();
    }
}
impl Editor {
    pub(crate) fn copy_properties(self) {
        if let [i] = self.ids().as_slice() {
            let source = self.get(*i);
            let mut sample = Layer::new("", 0);
            sample.kind = source.kind;
            apply(&source, &mut sample);
            self.properties_clipboard.set(Some(sample));
        }
    }
    pub(crate) fn paste_properties(self) {
        let Some(mut source) = self.properties_clipboard.get() else {
            return;
        };
        use variables::VariableBinding;
        let vars = self.vars.with(|vs| {
            vs.iter()
                .filter(|v| source.bindings.get(v.property()) == Some(&v.id))
                .cloned()
                .collect::<Vec<_>>()
        });
        source
            .bindings
            .retain(|key, id| vars.iter().any(|v| v.id == *id && v.property() == key));
        let mut ids = self.movable_selection();
        let modes = variables::selection_modes_by_id(self, &ids);
        let paste = |i: usize, l: &mut Layer| {
            apply(&source, l);
            for v in &vars {
                if l.bindings.get(v.property()) == Some(&v.id) {
                    v.write(l, modes.get(&i).map(String::as_str));
                }
            }
        };
        self.layers.with(|ls| {
            ids.retain(|&i| {
                let mut next = ls[i].clone();
                paste(i, &mut next);
                next != ls[i]
            })
        });
        if !ids.is_empty() {
            self.motion.stop();
            self.checkpoint();
            self.modify_indexed(ids, paste);
        }
    }
}

#[test]
fn appearance_preserves_layout_and_text_content() {
    let mut from = Layer::new("Source", 0);
    from.kind = 4;
    from.font_size = 36;
    from.fill = 0x224466;
    from.style.tracking = 3;
    from.style.corners = Some([1, 2, 3, 4]);
    from.style.spread = -4;
    from.style.gradient = 1;
    from.style.stops = vec![(0, 0), (100, 0xffffff)];
    let mut to = Layer::new("Target", 0);
    to.kind = 4;
    to.content = "Keep me".into();
    to.parent = Some(3);
    to.w = 123;
    to.style.sizing[0] = layout::Size::Fill;
    to.style.link = "Keep link".into();
    apply(&from, &mut to);
    assert_eq!(
        (to.font_size, to.fill, to.style.tracking),
        (36, 0x224466, 3)
    );
    assert_eq!(
        (to.content.as_str(), to.style.link.as_str()),
        ("Keep me", "Keep link")
    );
    assert_eq!(
        (to.parent, to.w, to.style.sizing[0]),
        (Some(3), 123, layout::Size::Fill)
    );
    assert_eq!(to.style.spread, -4);
    assert_eq!(to.style.stops, from.style.stops);
    to.kind = 1;
    to.font_size = 14;
    apply(&from, &mut to);
    assert_eq!(to.font_size, 14);
}
