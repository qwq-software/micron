use crate::shape::outline;
use micron_document::document::{self, Layer};
pub fn grain_seed(k: u32) -> u32 {
    // Mix both halves before using them as independent coordinates.
    let seed = (k + 1).wrapping_mul(0x9e3779b9);
    let seed = (seed ^ (seed >> 16)).wrapping_mul(0x85ebca6b);
    let seed = (seed ^ (seed >> 13)).wrapping_mul(0xc2b2ae35);
    seed ^ (seed >> 16)
}
pub fn effects(l: &Layer) -> impl Iterator<Item = document::Effect> + '_ {
    (0..=l.style.extra_effects.len())
        .filter_map(move |i| l.shadow.then(|| l.style.effect_at(i)).flatten())
        .filter(|e| !e.muted)
}

// Each effect opens one group around its input. Close in reverse order so
// overlays are included in filters above them, but not those below.
pub fn open_effect(l: &Layer, e: &document::Effect, id: usize) -> String {
    let o = &e.effect_options;
    match e.effect {
        0 | 1 => format!(
            r#"{}<g filter="url(#shadow{id})">"#,
            shadow_filter(l, e, id)
        ),
        2 | 7 => {
            let op = if e.effect == 2 {
                format!(r#"<feGaussianBlur stdDeviation="{}"/>"#, e.blur as f32 / 2.)
            } else {
                format!(
                    r#"<feColorMatrix type="saturate" values="{}"/><feColorMatrix type="hueRotate" values="{}"/>"#,
                    o.saturation as f32 / 100.,
                    o.hue
                )
            };
            format!(
                r#"<defs><filter id="fx{id}" x="-100%" y="-100%" width="300%" height="300%" color-interpolation-filters="sRGB">{op}</filter></defs><g filter="url(#fx{id})">"#
            )
        }

        // SVG has no projective group transform. Use the parallel projection
        // of the layer about its center for static vector output.
        8 | 9 => {
            let (x, y, z) = if e.effect == 8 {
                (o.tilt_x, o.tilt_y, o.tilt_z)
            } else {
                (0, o.yaw, 0)
            };
            let (cx, cy) = (l.w as f64 / 2., l.h as f64 / 2.);
            let (sx, sy) = ((y as f64).to_radians().cos(), (x as f64).to_radians().cos());
            format!(
                r#"<g transform="translate({cx} {cy}) rotate({z}) scale({sx} {sy}) translate({} {})">"#,
                -cx, -cy
            )
        }
        _ => "<g>".into(),
    }
}
pub fn close_effect(out: &mut String, l: &Layer, e: &document::Effect, id: usize) {
    use std::fmt::Write;
    if matches!(e.effect, 4 | 5) && e.strength > 0 {
        let size = e.effect_options.grain;
        let tile = if e.effect == 4 { size * 16 } else { size * 4 };
        let _ = write!(
            out,
            r##"<defs><pattern id="grain{id}" patternUnits="userSpaceOnUse" width="{tile}" height="{tile}"><path stroke="#{:06x}" stroke-width="{size}" d=""##,
            e.tint
        );
        if e.effect == 5 {
            let _ = write!(out, "M0 {size}h{tile}");
        } else {
            for k in 0..42 * e.effect_options.density / 100 {
                let seed = grain_seed(k as u32);
                let _ = write!(
                    out,
                    "M{:.2} {:.2}h{size}",
                    (seed % 65536) as f32 * tile as f32 / 65536.,
                    (seed >> 16) as f32 * tile as f32 / 65536.
                );
            }
        }
        let _ = write!(
            out,
            r#""/></pattern></defs><g fill="url(#grain{id})" stroke="none" fill-opacity="{}">{}</g>"#,
            e.strength as f32 / 100.,
            outline(l)
        );
    } else if e.effect == 6 {
        let _ = write!(
            out,
            r##"<g fill="none" stroke="#ffffff" stroke-width="1" stroke-opacity="{}">{}</g>"##,
            e.strength as f32 / 100.,
            outline(l)
        );
    }
    out.push_str("</g>");
}
fn shadow_filter(l: &Layer, s: &document::Effect, id: usize) -> String {
    let inner = s.effect == 0;
    let spread = if inner { -s.spread } else { s.spread };
    let margin = s.blur * 2 + spread.abs() + if l.stroke { l.style.weight } else { 0 };
    let (dx, dy) = (s.offset_x, s.offset_y);
    let (x, y) = (dx.min(0) - margin, dy.min(0) - margin);
    let (w, h) = (l.w + dx.abs() + 2 * margin, l.h + dy.abs() + 2 * margin);
    let mut filter = format!(
        r#"<defs><filter id="shadow{id}" filterUnits="userSpaceOnUse" x="{x}" y="{y}" width="{w}" height="{h}" color-interpolation-filters="sRGB">"#
    );
    let mut input = "SourceAlpha";
    if spread != 0 {
        let op = if spread > 0 { "dilate" } else { "erode" };
        filter += &format!(
            r#"<feMorphology in="{input}" operator="{op}" radius="{}" result="spread"/>"#,
            spread.abs()
        );
        input = "spread";
    }
    if s.blur > 0 {
        filter += &format!(
            r#"<feGaussianBlur in="{input}" stdDeviation="{}" result="blur"/>"#,
            s.blur as f32 / 2.
        );
        input = "blur";
    }
    filter += &format!(
        r##"<feOffset in="{input}" dx="{dx}" dy="{dy}" result="shift"/><feFlood flood-color="#{:06X}" flood-opacity="{}" result="color"/>"##,
        s.tint,
        s.strength as f32 / 100.
    );
    if inner {
        filter += r#"<feComposite in="SourceAlpha" in2="shift" operator="out" result="inside"/><feComposite in="color" in2="inside" operator="in" result="shade"/><feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="shade"/></feMerge>"#;
    } else {
        filter += r#"<feComposite in="color" in2="shift" operator="in" result="shade"/><feMerge><feMergeNode in="shade"/><feMergeNode in="SourceGraphic"/></feMerge>"#;
    }
    filter += "</filter></defs>";
    filter
}
