//! Compose layer geometry, paint, clips, text and animation in drawing order.
use super::*;
use micron_export::{
    effects::{close_effect, effects, open_effect},
    shape::{
        aligned_outline, outline, rectangular_stroke, side_clip, smooth_path, transform,
        trim_attributes, xml,
    },
};
use micron_html as html;
pub(crate) fn gradient_def(l: &Layer, id: usize, w: f32, h: f32) -> String {
    let [a, b, c, d, x, y] = l.style.gradient_to_layer(w, h);
    let (tag, attrs) = if l.style.gradient == 1 {
        ("linearGradient", r#"x1="0" y1="0.5" x2="1" y2="0.5""#)
    } else {
        ("radialGradient", r#"cx="0.5" cy="0.5" r="0.5""#)
    };
    let stops = l
        .style
        .gradient_stops(l.fill)
        .into_iter()
        .map(|(p, c, a)| {
            let opacity = if a == 100 {
                String::new()
            } else {
                format!(r#" stop-opacity="{}""#, f32::from(a) / 100.)
            };
            format!(r##"<stop offset="{p}%" stop-color="#{c:06X}"{opacity}/>"##)
        })
        .collect::<String>();
    format!(
        r##"<defs><{tag} id="g{id}" gradientUnits="userSpaceOnUse" {attrs} gradientTransform="matrix({a} {b} {c} {d} {x} {y})">{stops}</{tag}></defs>"##
    )
}

fn mark_geometry(out: &mut String, start: usize, role: &str, id: usize, trim: bool) {
    if let Some(pos) = out[start..].find(' ') {
        let length = if trim { r#" pathLength="100""# } else { "" };
        out.insert_str(start + pos, &format!(r#" class="m-{role}-{id}"{length}"#));
    }
}
pub(super) fn render(
    layers: &[Layer],
    scale: usize,
    background: Option<editor::Background>,
    viewport: Option<(i32, i32, i32, i32)>,
    output: Output<'_>,
) -> Result<(String, u32, u32, (i32, i32)), String> {
    if layers.is_empty() {
        return Err("No visible layers".into());
    }
    let (mut x, mut y, mut right, mut bottom) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    // Parent indices refer to the compact export slice.
    let animated = matches!(output, Output::File { animated: true, .. })
        && layers.iter().any(|l| !l.style.keys.is_empty());
    let envelopes = (animated && viewport.is_none()).then(|| {
        layers
            .iter()
            .map(html::motion::Envelope::new)
            .collect::<Vec<_>>()
    });
    // The canvas supplies a resolved list (including Reveal hidden). File
    // and thumbnail callers may pass an unfiltered hierarchy.
    let respect_visibility = !matches!(output, Output::Canvas);
    let mut hidden = Vec::with_capacity(layers.len());
    let mut used_clip = vec![false; layers.len()];
    let mut clips = Vec::with_capacity(layers.len());
    for l in layers {
        let mut skip = !l.visible;
        let mut parents = Vec::new();
        let mut next = l.parent;
        let mut depth = 0;
        while let Some(j) = next {
            depth += 1;
            if depth > layers.len() {
                return Err("Cyclic export hierarchy".into());
            }
            let p = layers.get(j).ok_or("Missing export parent")?;
            skip |= !p.visible;
            if p.clip {
                used_clip[j] = true;
                parents.push(j)
            }
            next = p.parent;
        }
        clips.push(parents);
        hidden.push(respect_visibility && skip);
    }
    for (id, l) in layers.iter().enumerate() {
        if hidden[id] || !clips[id].is_empty() {
            continue;
        }
        let mut bounds = paint_bounds(l);
        if let Some(ref all) = envelopes {
            let mut next = Some(id);
            while let Some(index) = next {
                bounds = all[index].apply(bounds, index == id);
                next = layers[index].parent;
            }
        }
        let (left, top, r, b) = bounds;
        x = x.min(left);
        y = y.min(top);
        right = right.max(r);
        bottom = bottom.max(b);
    }
    // Canvas previews need an integer world origin. File dimensions depend on
    // the extent at output scale, independent of the object's canvas position.
    let (x, y, right, bottom) = if let Some((x, y, r, b)) = viewport {
        (x as f64, y as f64, r as f64, b as f64)
    } else if !matches!(output, Output::Canvas) {
        (x, y, right, bottom)
    } else {
        (x.floor(), y.floor(), right.ceil(), bottom.ceil())
    };
    let dimension = |extent: f64| {
        let pixels = (extent * scale as f64).ceil();
        if !(1.0..=u32::MAX as f64).contains(&pixels) {
            return Err("Invalid export dimensions");
        }
        Ok((pixels as u32, pixels / scale as f64))
    };
    let ((width, w), (height, h)) = (dimension(right - x)?, dimension(bottom - y)?);
    let (x, y) = ((x * 1e8).round() / 1e8, (y * 1e8).round() / 1e8);
    let (svg_width, svg_height) = if matches!(output, Output::Thumbnail | Output::Archive) {
        let ratio = (368. / width as f64).min(220. / height as f64).min(1.);
        (width as f64 * ratio, height as f64 * ratio)
    } else {
        (width as f64, height as f64)
    };
    let mut out = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{svg_width}" height="{svg_height}" viewBox="{x} {y} {w} {h}">"#
    );
    if animated && layers.iter().any(html::motion::has_trim) {
        out += html::motion::TRIM_PROPERTIES;
    }
    let backdrop = |l: &Layer| {
        effects(l)
            .filter_map(|e| match e.effect {
                3 => Some(e.blur),
                6 => Some(e.effect_options.frost),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    };
    let capture = layers.iter().skip(1).any(|l| backdrop(l) > 0);
    let mut group = 0usize;
    if capture {
        out += r#"<g id="scene0">"#;
    }
    if let Some(b) = background {
        out += &format!(
            r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#{:06X}" opacity="{}"/>"##,
            b.color,
            b.opacity as f32 / 100.
        );
    }
    // A viewBox alone would still embed off-crop bitmaps and text in the file.
    let outside = |l: &Layer| {
        let (left, top, r, b) = paint_bounds(l);
        let blur = effects(l)
            .filter(|e| e.effect == 2)
            .map(|e| e.blur)
            .max()
            .unwrap_or_default() as f64
            * 2.;
        left - blur >= right || top - blur >= bottom || r + blur <= x || b + blur <= y
    };
    let crop = viewport.is_some() && !matches!(output, Output::Canvas);
    for (id, l) in layers.iter().enumerate() {
        if !hidden[id] && used_clip[id] && (!crop || !outside(l)) {
            out += &format!(
                r#"<defs><clipPath id="clip{id}" clipPathUnits="userSpaceOnUse" transform="{}">{}</clipPath></defs>"#,
                transform(l),
                outline(l)
            );
        }
    }
    for (id, l) in layers.iter().enumerate() {
        if hidden[id] {
            continue;
        }
        if crop && (outside(l) || clips[id].iter().any(|&parent| outside(&layers[parent]))) {
            continue;
        }
        let resolved = micron_export::shape::resolve_stroke(l);
        let l = resolved.as_ref();
        // Keep filtered copies outside the source groups to avoid recursive
        // references when several translucent layers overlap.
        let radius = backdrop(l);
        if id > 0 && radius > 0 && group < 32 {
            out += "</g>";
            for parent in &clips[id] {
                out += &format!(r#"<g clip-path="url(#clip{parent})">"#);
            }
            out += &format!(
                r#"<defs><clipPath id="cut{id}" transform="{}">{}</clipPath><filter id="back{id}" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="{}"/></filter></defs><g clip-path="url(#cut{id})" opacity="{}"><g filter="url(#back{id})">"#,
                transform(l),
                outline(l),
                radius as f32 / 2.,
                l.opacity as f32 / 100.
            );
            for n in 0..=group {
                out += &format!(
                    r##"<use xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="#scene{n}"/>"##
                );
            }
            out += "</g></g>";
            for _ in &clips[id] {
                out += "</g>";
            }
            group += 1;
            out += &format!(r#"<g id="scene{group}">"#);
        }
        if matches!(output, Output::File { html: true, .. }) {
            html::begin(&mut out, id, l)?;
        } else if matches!(
            output,
            Output::File {
                include_ids: true,
                ..
            }
        ) {
            // The prefix separates public IDs from internal clip/paint references.
            let slug: String = l
                .name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == '_' {
                        c
                    } else {
                        '-'
                    }
                })
                .collect();
            out += &format!(r#"<g id="layer-{id}-{slug}">"#);
        }
        // Preserve flat paint order and compose each ancestor's animation
        // outside its clip. A moving child must not move the parent's clip.
        let dynamic = animated && !l.style.keys.is_empty();
        let mut wrappers = 0;
        if animated {
            let mut chain = vec![];
            let mut next = l.parent;
            while let Some(j) = next {
                chain.push(j);
                next = layers[j].parent;
            }
            for j in chain.into_iter().rev() {
                if html::motion::has_transform(&layers[j]) {
                    out += &format!(r#"<g class="m-pose-{j}">"#);
                    wrappers += 1;
                }
                if layers[j].clip {
                    out += &format!(r#"<g clip-path="url(#clip{j})">"#);
                    wrappers += 1;
                }
            }
            if dynamic {
                out += &html::motion::svg(l, id, rectangular_stroke(l) || aligned_outline(l));
                if html::motion::has_transform(l) {
                    out += &format!(r#"<g class="m-pose-{id}">"#);
                    wrappers += 1;
                }
            }
        } else {
            for parent in &clips[id] {
                out += &format!(r#"<g clip-path="url(#clip{parent})">"#);
                wrappers += 1;
            }
        }
        let (cx, cy) = (l.w as f32 / 2., l.h as f32 / 2.);
        let fill = if l.filled && l.style.gradient != 0 && l.style.bitmap.is_none() {
            out += &gradient_def(l, id, l.w as f32, l.h as f32);
            format!("url(#g{id})")
        } else if l.filled {
            format!("#{:06X}", l.fill)
        } else {
            "none".into()
        };
        let profile = micron_vector::profiled_strokes(l);
        let inline_stroke =
            profile.is_none() && l.stroke && !rectangular_stroke(l) && !aligned_outline(l);
        out += &format!(
            r#"<g{} opacity="{}" transform="{}" fill="{fill}" stroke="{}" stroke-width="{}" stroke-opacity="{}" fill-opacity="{}" stroke-linejoin="{}" stroke-linecap="{}"{}>"#,
            l.style
                .blend
                .as_deref()
                .filter(|name| document::BLENDS.contains(name))
                .map_or_else(String::new, |name| format!(
                    r#" style="mix-blend-mode:{name}""#
                )),
            // The animated wrapper owns opacity, otherwise it would be multiplied twice.
            if dynamic && html::motion::owns_opacity(l) {
                1.
            } else {
                l.opacity as f32 / 100.
            },
            transform(l),
            if inline_stroke {
                format!("#{:06X}", l.style.stroke_color)
            } else {
                "none".into()
            },
            l.style.stroke_width(),
            if l.supports_trim()
                && l.style.trim_start >= l.style.trim_end
                && !(dynamic && html::motion::has_trim(l))
            {
                0.
            } else {
                l.style.stroke_alpha as f32 / 100.
            },
            l.style.alpha as f32 / 100.,
            ["round", "miter", "bevel"][l.style.stroke_join],
            ["butt", "round", "square"][l.style.cap],
            {
                let mut attributes = trim_attributes(l);
                // Path trim owns the dash array while a partial path is visible.
                if attributes.is_empty()
                    && profile.is_none()
                    && let Some(pattern) = l.dash_pattern()
                {
                    attributes.push_str(&format!(r#" stroke-dasharray="{pattern}""#));
                }
                if l.style.stroke_join == 1 && l.style.miter_angle.is_some() {
                    attributes.push_str(&format!(r#" stroke-miterlimit="{}""#, l.miter_limit()));
                }
                attributes
            }
        );
        let stack: Vec<_> = effects(l).enumerate().collect();
        for (n, fx) in &stack {
            out += &open_effect(l, fx, id * 32 + n);
        }
        let start = out.len();
        if l.kind == 4 {
            // Text fill belongs to glyphs, not a solid box behind them.
        } else if let Some(bitmap) = &l.style.bitmap
            && l.filled
            && l.style.image_mode == 4
        {
            out += &format!(
                r#"<defs><pattern id="tile{id}" patternUnits="userSpaceOnUse" width="{}" height="{}"><image width="{}" height="{}" href="{}"/></pattern></defs><g fill="url(#tile{id})">{}</g>"#,
                bitmap.w,
                bitmap.h,
                bitmap.w,
                bitmap.h,
                bitmap.uri,
                outline(l)
            );
        } else if let Some(bitmap) = &l.style.bitmap
            && l.filled
        {
            let [x, y, w, h] = bitmap.placement(l);
            if matches!(output, Output::File { html: true, .. })
                && let Some(movie) = &bitmap.video
            {
                use base64::{Engine, engine::general_purpose::STANDARD};
                let settings = l.style.playback;
                let play = if settings.autoplay { " autoplay" } else { "" };
                let controls = if !settings.autoplay || !settings.looping || settings.sound {
                    " controls"
                } else {
                    ""
                };
                let muted = if settings.sound { "" } else { " muted" };
                let looping = if settings.looping { " loop" } else { "" };
                let (mime, _) = document::Bitmap::movie_type(movie).ok_or("Invalid video")?;
                out += &format!(
                    r#"<defs><clipPath id="photo{id}">{}</clipPath></defs><g clip-path="url(#photo{id})"><foreignObject x="{x}" y="{y}" width="{w}" height="{h}" opacity="{}"><video xmlns="http://www.w3.org/1999/xhtml" style="width:100%;height:100%;object-fit:fill"{play}{muted}{looping}{controls} playsinline="" poster="{}" src="data:{mime};base64,"#,
                    outline(l),
                    l.style.alpha as f32 / 100.,
                    bitmap.uri
                );
                STANDARD.encode_string(movie, &mut out);
                out += r#""></video></foreignObject></g>"#;
            } else {
                out += &format!(
                    r#"<defs><clipPath id="photo{id}">{}</clipPath></defs><g clip-path="url(#photo{id})"><image x="{x}" y="{y}" width="{w}" height="{h}" opacity="{}" preserveAspectRatio="none" href="{}"/></g>"#,
                    outline(l),
                    l.style.alpha as f32 / 100.,
                    bitmap.uri
                );
            }
            // An SVG image is clipped to the path but never paints its stroke.
            if inline_stroke {
                out += &format!(r#"<g fill="none">{}</g>"#, outline(l));
            }
        } else {
            out += &outline(l);
        }
        let border = aligned_outline(l).then(|| {
            if l.style.bitmap.is_some() {
                outline(l)
            } else {
                out[start..].to_string()
            }
        });
        if !l.style.paints.is_empty() {
            let shape = if l.style.bitmap.is_some() {
                outline(l)
            } else {
                out[start..].to_string()
            };
            out.insert_str(start, &advanced::stack(l, id, true, &shape));
            out += &advanced::stack(l, id, false, &shape);
        }
        for marker in l.endpoint_shapes() {
            let points = marker
                .into_iter()
                .map(|(x, y)| format!("{x},{y}"))
                .collect::<Vec<_>>()
                .join(" ");
            out += &format!(
                r##"<polygon points="{points}" stroke="none" fill="#{:06x}" fill-opacity="{}"/>"##,
                l.style.stroke_color,
                l.style.stroke_alpha as f32 / 100.
            );
        }
        if dynamic && l.kind != 4 && l.style.bitmap.is_none() && l.style.paints.is_empty() {
            mark_geometry(
                &mut out,
                start,
                "shape",
                id,
                html::motion::has_trim(l) && !rectangular_stroke(l) && !aligned_outline(l),
            );
        }
        if let Some(shape) = border {
            let s = &l.style;
            if s.stroke_side != 0 {
                out += &side_clip(l, id);
            }
            if s.stroke_position == 0 {
                out += &format!(
                    r#"<defs><clipPath id="inner{id}">{shape}</clipPath></defs><g clip-path="url(#inner{id})">"#
                );
            } else if s.stroke_position == 2 {
                let pad = s.stroke_width().ceil() as i32;
                let (w, h) = (l.w + pad * 2, l.h + pad * 2);
                out += &format!(
                    r#"<defs><mask id="outer{id}" maskUnits="userSpaceOnUse" fill-opacity="1" stroke="none" x="-{pad}" y="-{pad}" width="{w}" height="{h}"><rect x="-{pad}" y="-{pad}" width="{w}" height="{h}" fill="white"/><g fill="black">{shape}</g></mask></defs><g mask="url(#outer{id})">"#
                );
            }
            out += &format!(
                r##"<g fill="none" stroke="#{:06X}" stroke-width="{}">"##,
                s.stroke_color,
                if s.stroke_position == 1 {
                    s.stroke_width()
                } else {
                    2. * s.stroke_width()
                }
            );
            let border_start = out.len();
            out += &shape;
            if dynamic {
                mark_geometry(
                    &mut out,
                    border_start,
                    "border",
                    id,
                    html::motion::has_trim(l),
                );
            }
            out += "</g>";
            if s.stroke_position != 1 {
                out += "</g>";
            }
            if s.stroke_side != 0 {
                out += "</g>";
            }
        }
        faces::markup(l, &mut out);
        for &(a, b, color) in &l.style.regions {
            let Some(points) = l.points.get(a..=b) else {
                continue;
            };
            let (w, h) = (l.w as f32, l.h as f32);
            let Some(color) = color else {
                if let (Some(&(x, y)), Some(&(u, v))) = (points.first(), points.last()) {
                    out += &format!(
                        r##"<path d="M{} {} L{} {}" fill="none" stroke="#{:06X}" stroke-width="{}"/>"##,
                        x * w,
                        y * h,
                        u * w,
                        v * h,
                        l.style.stroke_color,
                        l.style.weight.max(1)
                    );
                }
                continue;
            };
            let d = micron_export::shape::path_data(l, a..b + 1, true);
            out += &format!(r##"<path d="{d}" fill="#{color:06X}"/>"##);
        }
        if let Some(paths) = profile {
            if l.style.stroke_side != 0 {
                out += &side_clip(l, id);
            }
            use std::fmt::Write;
            for path in paths {
                let _ = write!(
                    out,
                    r##"<polygon stroke="none" fill="#{:06X}" fill-opacity="{}" points=""##,
                    l.style.stroke_color,
                    l.style.stroke_alpha as f32 / 100.
                );
                for [x, y] in path {
                    let _ = write!(out, "{x},{y} ");
                }
                out.push_str("\"/>");
            }
            if l.style.stroke_side != 0 {
                out += "</g>";
            }
        } else if rectangular_stroke(l) {
            let s = &l.style;
            if s.stroke_side != 0 {
                out += &side_clip(l, id);
            }
            let d = (s.stroke_position as f32 - 1.) * s.stroke_width() / 2.;
            let (w, h) = (l.w as f32 + 2. * d, l.h as f32 + 2. * d);
            let radius = if l.radius > 0 {
                (l.paint_radii()[0] + d).max(0.)
            } else {
                0.
            };
            let border_start = out.len();
            if w <= 0. || h <= 0. {
                out += &format!(
                    r##"<rect width="{}" height="{}" rx="{}" fill="#{:06X}" fill-opacity="{}"/>"##,
                    l.w,
                    l.h,
                    l.paint_radii()[0],
                    s.stroke_color,
                    s.stroke_alpha as f32 / 100.
                );
            } else if s.corner_smoothing > 0 && l.radius > 0 {
                out += &format!(
                    r##"<path d="{}" fill="none" stroke="#{:06X}"/>"##,
                    smooth_path(l, d as f64),
                    s.stroke_color
                );
            } else {
                out += &format!(
                    r##"<rect x="{}" y="{}" width="{w}" height="{h}" rx="{radius}" fill="none" stroke="#{:06X}"/>"##,
                    -d, -d, s.stroke_color
                );
            }
            if dynamic {
                mark_geometry(
                    &mut out,
                    border_start,
                    "border",
                    id,
                    html::motion::has_trim(l),
                );
            }
            if s.stroke_side != 0 {
                out += "</g>";
            }
        }
        if l.kind == 4 && l.filled {
            let text_start = out.len();
            out += &format!(
                r#"<g fill="{fill}" fill-opacity="{}">"#,
                l.style.alpha as f32 / 100.
            );
            if dynamic {
                mark_geometry(&mut out, text_start, "shape", id, false);
            }
        } else {
            out += r##"<g fill="#202020" fill-opacity="1" stroke="none">"##;
        }
        if l.style.sheet.is_some() && !matches!(output, Output::Canvas) {
            micron_export::sheets::render(&mut out, l, id);
        }
        if !l.content.is_empty() {
            // The outer shape maps whole-pixel bounds onto the fractional box.
            // Text already has exact metrics: cancel that scale around its origin.
            let (cx, cy) = if l.kind == 4 {
                let (width, height) = (l.exact(2), l.exact(3));
                if width != l.w as f64 || height != l.h as f64 {
                    out += &format!(
                        r#"<g transform="scale({} {})">"#,
                        l.w as f64 / width,
                        l.h as f64 / height
                    );
                }
                (width as f32 / 2., height as f32 / 2.)
            } else {
                (cx, cy)
            };
            // Background saves have no engine text metrics. Preserve explicit lines.
            let paragraphs = if let Output::File {
                lines: Some(lines), ..
            } = output
            {
                lines[id]
                    .iter()
                    .map(|row| row.iter().map(|range| &l.content[range.clone()]).collect())
                    .collect()
            } else if matches!(output, Output::Archive) || try_os().is_none() {
                let limit = match l.style.max_lines {
                    0 => usize::MAX,
                    n => n,
                };
                l.content
                    .split('\n')
                    .take(limit)
                    .map(|line| vec![line])
                    .collect()
            } else {
                l.paragraphs(&l.content)
            };
            let count = paragraphs.iter().map(Vec::len).sum::<usize>() as f32;
            let extra = paragraphs.len().saturating_sub(1) as f32
                * l.text_px(document::TextMetric::Paragraph);
            let shift =
                (cy - (count * l.leading_px() + extra) / 2.) * (l.style.text_align[1] as f32 - 1.);
            let mut y = cy - extra / 2. + shift;
            let (tx, anchor) =
                [(0., "start"), (cx, "middle"), (2. * cx, "end")][l.style.text_align[0]];
            let decoration = ["none", "underline", "line-through"][l.style.decoration];
            let mut row = 0;
            let mut attrs = String::new();
            let variations = fonts::variations_css(l);
            if !variations.is_empty() {
                attrs += &format!(r#" font-variation-settings="{variations}""#)
            }
            if l.style.typography.small_caps {
                attrs += r#" font-variant="small-caps""#
            }
            if l.style.typography.no_kerning {
                attrs += r#" font-kerning="none""#
            }
            for paragraph in paragraphs {
                for (index, line) in paragraph.into_iter().enumerate() {
                    let indent = if index == 0 {
                        l.text_px(document::TextMetric::Indent)
                    } else {
                        0.
                    };
                    let tx = tx + indent * (1. - l.style.text_align[0] as f32 / 2.);
                    // At less than one device pixel per em the archive card cannot
                    // resolve glyphs. Approximate ink coverage without font shaping.
                    // Never simplify user exports or alter the saved document.
                    if matches!(output, Output::Archive)
                        && f64::from(l.font_px()) * svg_width / w < 1.
                    {
                        let em = l.font_px();
                        let width = (line
                            .trim_end()
                            .chars()
                            .map(|c| if c.is_ascii() { 0.55 } else { 1. })
                            .sum::<f32>()
                            * em)
                            .min(l.w as f32);
                        let x = tx - width * l.style.text_align[0] as f32 / 2.;
                        let top = y + (row as f32 - (count - 1.) / 2.) * l.leading_px() - em * 0.3;
                        if width > 0. {
                            out += &format!(
                                r#"<rect x="{x}" y="{top}" width="{width}" height="{}" opacity="0.5" stroke="none"/>"#,
                                em * 0.6
                            );
                        }
                        row += 1;
                        continue;
                    }
                    out += &format!(
                        r#"<text{attrs} text-decoration="{decoration}" x="{tx}" y="{}" font-family="{}" letter-spacing="{}" xml:space="preserve" font-size="{}" font-weight="{}" text-anchor="{anchor}">{}</text>"#,
                        y + (row as f32 - (count - 1.) / 2.) * l.leading_px()
                            + l.baseline_offset() as f32,
                        xml(l.font_name()).replace('"',"&quot;"),
                        l.text_px(document::TextMetric::Tracking),
                        l.font_px(),
                        l.weight(),
                        advanced::segments(l,line).into_iter().map(|(s,run)|match run{
                          None=>xml(s),Some(r)=>format!(r##"<tspan fill="#{:06X}" font-family="{}" font-weight="{}">{}</tspan>"##,r.color,xml(r.font_name()).replace('"',"&quot;"),r.weight,xml(s))
                        }).collect::<String>()
                    );
                    row += 1;
                }
                y += l.text_px(document::TextMetric::Paragraph);
            }
            if l.kind == 4 && (l.exact(2) != l.w as f64 || l.exact(3) != l.h as f64) {
                out += "</g>";
            }
        }
        out += "</g>";
        for (n, fx) in stack.iter().rev() {
            close_effect(&mut out, l, fx, id * 32 + n);
        }
        out += "</g>";
        if matches!(
            output,
            Output::File { html: true, .. }
                | Output::File {
                    include_ids: true,
                    ..
                }
        ) {
            out += "</g>";
        }
        for _ in 0..wrappers {
            out += "</g>"
        }
    }
    if capture {
        out += "</g>";
    }
    out += "</svg>";
    Ok((out, width, height, (x.floor() as i32, y.floor() as i32)))
}
// The native SVG view has no access to the editor's registered fonts.
// Outline text only for display, preserving editable text in SVG exports.
