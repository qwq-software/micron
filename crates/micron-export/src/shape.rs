use micron_document::document::Layer;
pub fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
// Use the same tangent-continuous cubic corners for the canvas, clips and file export.
// Offset is the signed distance of the stroke centre from the fill boundary.
pub fn smooth_path(l: &Layer, offset: f64) -> String {
    let left = -offset;
    let top = left;
    let right = l.w as f64 + offset;
    let bottom = l.h as f64 + offset;
    let max = ((right - left).min(bottom - top) / 2.).max(0.);
    let [a, b, c, d] = l.paint_radii().map(|r| {
        if r == 0. {
            0.
        } else {
            (r as f64 + offset).clamp(0., max)
        }
    });
    // Increase the tangent handle length from a circular arc towards a squircle.
    let handle = 0.5522847498 + 0.32 * f64::from(l.style.corner_smoothing) / 100.;
    let [u, v, s, t] = [a, b, c, d].map(|r| r * (1. - handle));
    format!(
        "M{} {top} H{} C{} {top} {right} {} {right} {} V{} C{right} {} {} {bottom} {} {bottom} H{} C{} {bottom} {left} {} {left} {} V{} C{left} {} {} {top} {} {top} Z",
        left + a,
        right - b,
        right - v,
        top + v,
        top + b,
        bottom - d,
        bottom - t,
        right - t,
        right - d,
        left + c,
        left + s,
        bottom - s,
        bottom - c,
        top + a,
        top + u,
        left + u,
        left + a
    )
}
/// Write the same subpaths used for native drawing and hit testing.
pub fn path_data(l: &Layer, range: std::ops::Range<usize>, close: bool) -> String {
    use std::fmt::Write;
    let (w, h) = (l.w as f32, l.h as f32);
    let mut d = String::new();
    for part in micron_vector::path::subpaths(l, range) {
        if !d.is_empty() {
            d.push(' ');
        }
        let (x, y) = part.first();
        let _ = write!(d, "M{} {}", x * w, y * h);
        for (_, (x, y), curve) in part.segments() {
            if let Some(&[a, b, c, f]) = curve {
                let _ = write!(
                    d,
                    " C{} {} {} {} {} {}",
                    a * w,
                    b * h,
                    c * w,
                    f * h,
                    x * w,
                    y * h
                );
            } else {
                let _ = write!(d, " L{} {}", x * w, y * h);
            }
        }
        if close {
            d.push_str(" Z");
        }
    }
    d
}
pub fn outline(l: &Layer) -> String {
    if let Some(paths) = &l.style.contours {
        use std::fmt::Write;
        let mut d = String::new();
        for path in paths {
            for (n, [x, y]) in path.iter().enumerate() {
                let _ = write!(
                    d,
                    "{}{} {} ",
                    if n == 0 { "M" } else { "L" },
                    x * l.w as f64,
                    y * l.h as f64
                );
            }
            if l.contour_closed(path) {
                d.push('Z');
            }
        }
        return format!(r#"<path fill-rule="evenodd" clip-rule="evenodd" d="{d}"/>"#);
    }
    if l.style.curves.as_ref().is_some_and(|c| !c.is_empty()) {
        let d = path_data(l, 0..l.points.len(), l.closed_outline());
        return format!(r#"<path d="{d}"/>"#);
    } else if !l.points.is_empty() {
        let tag = if l.closed_outline() {
            "polygon"
        } else {
            "polyline"
        };
        use std::fmt::Write;
        let mut points = String::new();
        for &(x, y) in &l.points {
            if !points.is_empty() {
                points.push(' ');
            }
            let _ = write!(points, "{},{}", x * l.w as f32, y * l.h as f32);
        }
        return format!(r#"<{tag} points="{points}"/>"#);
    }
    if l.kind == 7 {
        let (x, y) = (l.w as f64 / 2., l.h as f64 / 2.);
        return format!(r#"<ellipse cx="{x}" cy="{y}" rx="{x}" ry="{y}"/>"#);
    }
    if l.style.corner_smoothing > 0 && l.radii().iter().any(|&r| r > 0) {
        return format!(r#"<path d="{}"/>"#, smooth_path(l, 0.));
    }
    if l.style.corners.is_some() {
        let [a, b, c, d] = l.paint_radii();
        let (w, h) = (l.w as f32, l.h as f32);
        format!(
            r#"<path d="M{a} 0 H{} A{b} {b} 0 0 1 {w} {b} V{} A{d} {d} 0 0 1 {} {h} H{c} A{c} {c} 0 0 1 0 {} V{a} A{a} {a} 0 0 1 {a} 0Z"/>"#,
            w - b,
            h - d,
            w - d,
            h - c
        )
    } else {
        format!(
            r#"<rect width="{}" height="{}" rx="{}"/>"#,
            l.w,
            l.h,
            l.paint_radii()[0]
        )
    }
}

pub fn transform(l: &Layer) -> String {
    let (cx, cy) = (l.w as f64 / 2., l.h as f64 / 2.);
    let sx = l.exact(2) / l.w as f64 * if l.flip_x { -1. } else { 1. };
    let sy = l.exact(3) / l.h as f64 * if l.flip_y { -1. } else { 1. };
    format!(
        "translate({} {}) rotate({}) scale({sx} {sy}) translate(-{cx} -{cy})",
        l.exact(0) + l.exact(2) / 2.,
        l.exact(1) + l.exact(3) / 2.,
        l.angle
    )
}

// Split a rectangular border along the corner bisectors, including outside strokes.
pub fn side_clip(l: &Layer, id: usize) -> String {
    let (w, h, p) = (l.w as f32, l.h as f32, l.style.stroke_width());
    let r = w.min(h) * 0.5;
    let (x, y) = (w + p, h + p);
    let (u, v) = (w - r, h - r);
    let points = match l.style.stroke_side {
        1 => format!("{a},{a} {x},{a} {u},{r} {r},{r}", a = -p),
        2 => format!("{x},{} {x},{y} {u},{v} {u},{r}", -p),
        3 => format!("{x},{y} {},{y} {r},{v} {u},{v}", -p),
        4 => format!("{a},{y} {a},{a} {r},{r} {r},{v}", a = -p),
        _ => return String::new(),
    };
    format!(
        r#"<defs><clipPath id="edge{id}"><polygon points="{points}"/></clipPath></defs><g clip-path="url(#edge{id})">"#
    )
}

// SVG dash distances are in local units, not percentages of the path.
pub fn trim_attributes(l: &Layer) -> String {
    let s = &l.style;
    if !l.stroke || (s.trim_start == 0 && s.trim_end == 100) || !l.supports_trim() {
        return String::new();
    }
    let (w, h) = (l.w as f64, l.h as f64);
    let length = if !l.points.is_empty() {
        let mut total = 0.;
        for (i, p) in l.points.windows(2).enumerate() {
            let (x, y) = p[0];
            let (u, v) = p[1];
            if let Some(&[a, b, c, d]) = s.curves.as_ref().and_then(|m| m.get(&i)) {
                let mut prev = (x, y);
                for j in 1..=32 {
                    let t = j as f32 / 32.;
                    let r = 1. - t;
                    let bez = |x: f32, a: f32, b: f32, u: f32| {
                        r * r * r * x + 3. * r * r * t * a + 3. * r * t * t * b + t * t * t * u
                    };
                    let next = (bez(x, a, c, u), bez(y, b, d, v));
                    total += (((next.0 - prev.0) as f64) * w).hypot(((next.1 - prev.1) as f64) * h);
                    prev = next;
                }
            } else {
                total += (((u - x) as f64) * w).hypot(((v - y) as f64) * h)
            }
        }
        if l.closed_outline() {
            let (x, y) = l.points[0];
            let (u, v) = l.points[l.points.len() - 1];
            total += (((u - x) as f64) * w).hypot(((v - y) as f64) * h);
        }
        total
    } else if l.kind == 7 {
        let q = ((w - h) / (w + h)).powi(2);
        std::f64::consts::FRAC_PI_2 * (w + h) * (1. + 3. * q / (10. + (4. - 3. * q).sqrt()))
    } else {
        let inset = if rectangular_stroke(l) {
            (s.stroke_position as f64 - 1.) * f64::from(s.stroke_width()) / 2.
        } else {
            0.
        };
        let radii = if s.corners.is_some() {
            l.radii().into_iter().map(f64::from).sum()
        } else if l.radius > 0 {
            4. * (l.radius as f64 + inset).clamp(0., (w.min(h) / 2. + inset).max(0.))
        } else {
            0.
        };
        2. * (w + h + 4. * inset) - (2. - std::f64::consts::FRAC_PI_2) * radii
    };
    if length <= 0. || s.trim_start >= s.trim_end {
        return String::new();
    }
    let span = length * f64::from(s.trim_end - s.trim_start) / 100.;
    let offset = -length * f64::from(s.trim_start) / 100.;
    format!(r#" stroke-dasharray="{span} {length}" stroke-dashoffset="{offset}""#)
}

/// Separate stroke geometry when selecting sides or layering fills.
/// SVG strokes are centered. Clip a double-width stroke to one side of
/// a closed non-rectangular outline without painting over translucent fills.
pub fn aligned_outline(l: &Layer) -> bool {
    l.stroke
        && l.closed_outline()
        && (l.style.stroke_position != 1
            || l.style.stroke_side != 0
            || l.style.paints.iter().any(|p| p.kind == 0 && !p.hidden))
        && l.style.width_profile == 0
        && !rectangular_stroke(l)
}

pub fn rectangular_stroke(l: &Layer) -> bool {
    l.stroke
        && l.kind != 4
        && l.style.contours.is_none()
        && l.kind != 7
        && l.points.is_empty()
        && l.style.corners.is_none()
}

use crate::effects::effects;
/// Stroke paints share one outline. Composite their colors before rasterization
/// so a partial edge pixel is covered only once, including on arrowheads.
pub fn resolve_stroke(layer: &Layer) -> std::borrow::Cow<'_, Layer> {
    let paints = layer
        .style
        .paints
        .iter()
        .filter(|p| p.kind == 1 && !p.hidden && p.alpha > 0);
    if paints.clone().next().is_none() {
        return std::borrow::Cow::Borrowed(layer);
    }
    let composite = |color: u32, opacity: i32| {
        let mut a = if layer.stroke {
            opacity as f64 / 100.
        } else {
            0.
        };
        let channels = |rgb: u32| [16, 8, 0].map(|shift| ((rgb >> shift) & 255u32) as f64);
        let mut rgb = channels(color).map(|v| v * a);
        for paint in paints.clone() {
            let top = paint.alpha as f64 / 100.;
            for (base, v) in rgb.iter_mut().zip(channels(paint.color)) {
                *base = *base * (1. - top) + v * top;
            }
            a = a * (1. - top) + top;
        }
        let color = rgb
            .into_iter()
            .fold(0u32, |c, v| (c << 8) | (v / a).round() as u32);
        (color, (100. * a).round() as i32)
    };
    let mut result = layer.clone();
    result.stroke = true;
    let s = &mut result.style;
    (s.stroke_color, s.stroke_alpha) = composite(s.stroke_color, s.stroke_alpha);
    for key in s.keys.iter_mut().filter(|k| k.track == 6) {
        (key.stroke_color, key.stroke_alpha) = composite(key.stroke_color, key.stroke_alpha);
    }
    s.paints.retain(|p| p.kind != 1);
    std::borrow::Cow::Owned(result)
}

pub fn paint_bounds(l: &Layer) -> (f64, f64, f64, f64) {
    let (mut x, mut y, mut right, mut bottom) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    let (sin, cos) = (l.angle as f64).to_radians().sin_cos();
    let visible_stroke = l.stroke
        || l.style
            .paints
            .iter()
            .any(|p| p.kind == 1 && !p.hidden && p.alpha > 0);
    let pad = if visible_stroke {
        2. * l.stroke_outset()
    } else {
        0.
    };
    let (dw, dh) = (l.exact(2) + pad, l.exact(3) + pad);
    let rx = (dw * cos.abs() + dh * sin.abs()) * 0.5 - 1e-8;
    let ry = (dh * cos.abs() + dw * sin.abs()) * 0.5 - 1e-8;
    let cx = l.exact(0) + l.exact(2) / 2.;
    let cy = l.exact(1) + l.exact(3) / 2.;
    for s in effects(l).filter(|e| e.effect == 1 && e.strength > 0) {
        let dx = f64::from(s.offset_x) * if l.flip_x { -1. } else { 1. };
        let dy = f64::from(s.offset_y) * if l.flip_y { -1. } else { 1. };
        let (sx, sy) = (cx + dx * cos - dy * sin, cy + dy * cos + dx * sin);
        let margin = (cos.abs() + sin.abs()) * f64::from(s.blur * 2 + s.spread.max(0));
        x = x.min(sx - rx - margin);
        y = y.min(sy - ry - margin);
        right = right.max(sx + rx + margin);
        bottom = bottom.max(sy + ry + margin);
    }
    let extra = l
        .style
        .paints
        .iter()
        .filter(|p| !p.hidden && p.kind == 2)
        .map(|p| p.x.abs().max(p.y.abs()) + 2 * p.blur)
        .max()
        .unwrap_or_default() as f64;
    let (rx, ry) = (rx + extra, ry + extra);
    x = x.min(cx - rx);
    y = y.min(cy - ry);
    right = right.max(cx + rx);
    bottom = bottom.max(cy + ry);

    let resolved;
    let l = if visible_stroke && !l.stroke && !l.closed_outline() {
        resolved = resolve_stroke(l);
        resolved.as_ref()
    } else {
        l
    };
    for (u, v) in l.endpoint_shapes().into_iter().flatten() {
        let dx = (u as f64 - l.exact(2) * 0.5) * if l.flip_x { -1. } else { 1. };
        let dy = (v as f64 - l.exact(3) * 0.5) * if l.flip_y { -1. } else { 1. };
        let (a, b) = (cx + dx * cos - dy * sin, cy + dy * cos + dx * sin);
        x = x.min(a);
        right = right.max(a);
        y = y.min(b);
        bottom = bottom.max(b);
    }
    (x, y, right, bottom)
}

#[test]
fn ring_exports_as_two_closed_subpaths_without_connector() {
    let mut l = Layer::new("Ring", 0);
    l.kind = 7;
    micron_vector::shapes::arc(&mut l, 0, 100, 50);
    let d = path_data(&l, 0..l.points.len(), true);
    assert_eq!(d.matches('M').count(), 2);
    assert_eq!(d.matches('Z').count(), 2);
    assert!(!d.contains(" L"));
}

#[test]
fn svg_only_closes_explicit_loops_in_mixed_networks() {
    let mut layer = Layer::new("Icon", 0);
    layer.style.contours = Some(vec![
        vec![[0., 0.], [1., 0.], [1., 1.]],
        vec![[0., 0.], [0., 1.], [1., 1.], [0., 0.]],
    ]);
    assert_eq!(outline(&layer).matches('Z').count(), 2);
    layer.style.explicit_contours = true;
    let svg = outline(&layer);
    assert_eq!(svg.matches('M').count(), 2);
    assert_eq!(svg.matches('Z').count(), 1);
    assert!(svg.ends_with(r#"Z"/>"#));
}
