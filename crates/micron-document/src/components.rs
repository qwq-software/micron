use crate::document::Layer;
// Keep the fields recorded by edits and the fields inherited from a
// component in one list. Keys are persisted even if values later coincide.
macro_rules! component_fields {
    ($visit:ident) => {
        $visit!(
            fill, filled, stroke, accent, radius, font_size, content, bold, w, h, opacity, shadow,
            visible, angle, flip_x, flip_y, clip, flow, gap, kind, points
        );
        $visit!(
            style.span,
            style.tracks,
            style.contours,
            style.explicit_contours,
            style.bitmap,
            style.sheet,
            style.behavior,
            style.child_clock,
            style.playback,
            style.curves,
            style.arc,
            style.radial,
            style.regions,
            style.face_fills,
            style.runs,
            style.text_align,
            style.max_lines,
            style.decoration,
            style.paints,
            style.stops,
            style.stop_alpha,
            style.gradient_angle,
            style.gradient_space,
            style.image_mode,
            style.crop_zoom,
            style.crop_position,
            style.sizing,
            style.constraints,
            style.container,
            style.padding,
            style.insets,
            style.minimum,
            style.maximum,
            style.distribute,
            style.text_baseline,
            style.include_strokes,
            style.lock_ratio,
            style.first_on_top,
            style.absolute,
            style.prototype_fixed,
            style.prototype_sticky,
            style.blend,
            style.motion_origin,
            style.columns,
            style.alignment,
            style.wrap,
            style.gap_y,
            style.gradient,
            style.end_color,
            style.line_height,
            style.family,
            style.typography,
            style.font_weight,
            style.tracking,
            style.paragraph,
            style.cap,
            style.endpoints,
            style.corners,
            style.corner_smoothing,
            style.offset_x,
            style.offset_y,
            style.blur,
            style.spread,
            style.strength,
            style.tint,
            style.muted,
            style.alpha,
            style.stroke_color,
            style.stroke_alpha,
            style.weight,
            style.stroke_milli,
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
            style.effect
        );
    };
}
// Token identity follows each property independently, even if two tokens
// happen to resolve to the same value in the current mode.
const BOUND_FIELDS: [(&str, &str); 8] = [
    ("Fill", "fill"),
    ("Stroke", "style.weight"),
    ("Radius", "radius"),
    ("Space", "gap"),
    ("Weight", "style.font_weight"),
    ("Font Size", "font_size"),
    ("Line Height", "style.line_height"),
    ("Height", "h"),
];
impl Layer {
    fn inherit_binding(&mut self, source: &Layer, property: &str) {
        if let Some(&id) = source.bindings.get(property) {
            self.bindings.insert(property.into(), id);
        } else {
            self.bindings.remove(property);
        }
    }

    // Push only explicitly overridden fields. Placement, identity and links belong to the master.
    pub fn apply_overrides_from(&mut self, instance: &Layer) {
        macro_rules! apply {
            ($($field:ident $(.$sub:ident)?),*) => {
                $(if instance.overrides.contains(stringify!($field$(.$sub)?)) {
                    self.$field$(.$sub)?=instance.$field$(.$sub)?.clone();
                })*
            }
        }
        component_fields!(apply);
        for (property, key) in BOUND_FIELDS {
            if instance.overrides.contains(key) {
                self.inherit_binding(instance, property);
            }
        }
        for (axis, key) in [(2, "w"), (3, "h")] {
            if instance.overrides.contains(key) {
                self.style.subpixels[axis] = instance.style.subpixels[axis];
            }
        }
    }
    pub fn record_changes(&mut self, before: &Layer) {
        macro_rules! record {
            ($($field:ident $(.$sub:ident)?),*) => {
                $(if self.$field$(.$sub)? != before.$field$(.$sub)? {
                    self.overrides.insert(stringify!($field$(.$sub)?).to_owned());
                })*
            }
        }
        component_fields!(record);
        for (property, key) in BOUND_FIELDS {
            if self.bindings.get(property) != before.bindings.get(property) {
                self.overrides.insert(key.into());
            }
        }
        for (axis, key) in [(2, "w"), (3, "h")] {
            if self.exact(axis) != before.exact(axis) {
                self.overrides.insert(key.to_owned());
            }
        }
    }
    pub fn inherit_changes(&mut self, before: &Layer, after: &Layer) {
        macro_rules! inherit {
            ($($field:ident $(.$sub:ident)?),*) => {
                $(if !self.overrides.contains(stringify!($field$(.$sub)?))
                    && self.$field$(.$sub)? == before.$field$(.$sub)? {
                    self.$field$(.$sub)? = after.$field$(.$sub)?.clone();
                })*
            }
        }
        // Keep position local. Width and height each own their fractional component.
        for (axis, key) in [(2, "w"), (3, "h")] {
            if self.overrides.contains(key) || self.exact(axis) != before.exact(axis) {
                continue;
            }
            self.style.subpixels[axis] = after.style.subpixels[axis];
        }
        component_fields!(inherit);
        for (property, key) in BOUND_FIELDS {
            if !self.overrides.contains(key)
                && self.bindings.get(property) == before.bindings.get(property)
                && before.bindings.get(property) != after.bindings.get(property)
            {
                self.inherit_binding(after, property);
            }
        }
    }
}

impl Layer {
    /// Reconnect one inherited value without resetting sibling overrides.
    pub fn reset_field(&mut self, source: &Layer, name: &str) -> bool {
        if !self.overrides.contains(name) {
            return false;
        }
        if let Some((property, _)) = BOUND_FIELDS.iter().find(|(_, key)| *key == name) {
            self.inherit_binding(source, property);
        }
        macro_rules! reset {
            ($($field:ident $(.$sub:ident)?),*) => {
                $(if name==stringify!($field$(.$sub)?) {
                    self.$field$(.$sub)?=source.$field$(.$sub)?.clone();
                    if name=="w" || name=="h"{
                        let axis=if name=="w"{2}else{3};
                        self.style.subpixels[axis]=source.style.subpixels[axis];
                    }
                    self.overrides.remove(name);
                    return true
                })*
            }
        }
        component_fields!(reset);
        false
    }
}
#[test]
fn reset_only_one_component_property() {
    let mut source = Layer::new("Source", 0);
    let mut part = source.clone();
    part.content = "Overridden".into();
    part.style.alpha = 32;
    part.record_changes(&source);
    let key = part
        .overrides
        .iter()
        .find(|n| n.contains("alpha"))
        .unwrap()
        .clone();
    assert!(part.reset_field(&source, &key));
    let old = source.clone();
    source.style.alpha = 50;
    source.content = "Updated".into();
    part.inherit_changes(&old, &source);
    assert_eq!(part.style.alpha, 50);
    assert_eq!(part.content, "Overridden");
    assert!(part.overrides.contains("content"));
}
