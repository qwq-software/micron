//! Read-only developer projections. Only the view preferences survive selection changes.
use super::*;
mod details;
pub(crate) use details::preview as handoff_preview;
mod syntax;
pub(crate) use syntax::code_preview;
pub(super) mod tokens;
pub(super) use details::{header, interactions, recommended};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Format {
    Css,
    Rem,
    Json,
}
impl Format {
    pub(super) const ALL: [Self; 3] = [Self::Css, Self::Rem, Self::Json];
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Css => "CSS",
            Self::Rem => "CSS (rem)",
            Self::Json => "JSON",
        }
    }
}

// Only generated CSS length tokens are converted. Leave quoted family names,
// colors, unitless weights and percentages intact.
fn rem_css(css: &str) -> String {
    let mut output = String::new();
    for line in css.lines() {
        if line.starts_with("font-family:") {
            output.push_str(line);
        } else {
            for token in line.split_inclusive([' ', ';', ',', '(', ')']) {
                let value = token.trim_end_matches([' ', ';', ',', ')']);
                if let Some(n) = value.strip_suffix("px").and_then(|n| n.parse::<f64>().ok()) {
                    output.push_str(&format!("{}rem{}", n / 16., &token[value.len()..]));
                } else {
                    output.push_str(token)
                }
            }
        }
        output.push('\n');
    }
    output
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectTab {
    Properties,
    Plugins,
    Checks,
}
#[derive(Clone, Copy)]
pub(crate) struct InspectState {
    pub(crate) tab: Signal<InspectTab>,
    pub(crate) check_count: Signal<usize>,
    pub(crate) markers: Signal<Vec<u8>>,
    pub(crate) focus: Signal<Option<usize>>,
    pub(crate) running: Signal<Option<u64>>,
    pub(crate) preview_revision: Signal<u64>,
    pub(crate) spec_tool: Signal<bool>,
    code: Signal<bool>,
    pub(super) format: Signal<Format>,
    expanded: Signal<bool>,
    images: Signal<bool>,
    recommended: Signal<bool>,
    code_target: Signal<usize>,
    info: Signal<bool>,
    compare: Signal<bool>,
    events: Signal<bool>,
    pub(super) color: Signal<usize>,
}
impl InspectState {
    pub(crate) fn new() -> Self {
        Self {
            tab: signal(InspectTab::Properties),
            check_count: signal(0),
            markers: signal(Vec::new()),
            focus: signal(None),
            spec_tool: signal(false),
            running: signal(None),
            preview_revision: signal(0),
            code: signal(true),
            format: signal(Format::Css),
            expanded: signal(true),
            images: signal(false),
            recommended: signal(false),
            code_target: signal(0),
            info: signal(true),
            compare: signal(false),
            events: signal(true),
            color: signal(0),
        }
    }
}
fn disclosure(title: &'static str, open: Signal<bool>) -> View {
    let (header, caret) = trailing_fold(open.get());
    header
        .mr(px(-8.))
        .test_id(&format!("inspect-{title}"))
        .on_press(move || open.update(|value| *value = !*value))
        .child(bold(title).number_of_lines(1).flex_1())
        .child(caret.test_id(&format!("inspect-caret-{title}")))
}
fn section(key: &str) -> &'static str {
    match key {
        "color"
        | "background"
        | "fill"
        | "stroke"
        | "stroke-width"
        | "stroke-linecap"
        | "stroke-linejoin"
        | "background-clip"
        | "opacity"
        | "border"
        | "border-top"
        | "border-right"
        | "border-bottom"
        | "border-left"
        | "filter"
        | "backdrop-filter"
        | "mix-blend-mode"
        | "border-radius"
        | "box-shadow"
        | "animation"
        | "transform-origin"
        | "transform"
        | "object-fit"
        | "background-position"
        | "background-size"
        | "background-repeat" => "Style",
        "line-height" | "letter-spacing" | "text-align" | "text-decoration" | "font-size"
        | "font-family" | "font-weight" => "Typography",
        _ => "Layout",
    }
}
// Both views consume the same generated declarations as Copy CSS and handoff JSON.
fn css_snippet(i: usize, css: &str, keyframes: &str) -> String {
    if keyframes.is_empty() {
        css.to_owned()
    } else {
        format!(".micron-{i} {{\n{css}}}\n{keyframes}")
    }
}

fn declarations(
    ed: Editor,
    i: usize,
    css: &str,
    code: bool,
    spec: &Handoff,
    keyframes: &str,
) -> View {
    let mut body = view().gap(px(6.));
    for group in ["Layout", "Style", "Typography"] {
        let mut block = if code {
            view()
        } else {
            view()
                .rounded(px(5.))
                .border_1()
                .border_color(rgb(tone(LINE)))
                .py(px(4.))
        };
        let mut count = 0;
        let mut snippet = String::new();
        for line in css.lines() {
            let Some((key, value)) = line.trim_end_matches(';').split_once(": ") else {
                continue;
            };
            if section(key) != group {
                continue;
            }
            count += 1;
            snippet.push_str(line);
            snippet.push('\n');
            let copy = if code { line } else { value }.to_owned();
            let mut item = row()
                .test_id(&format!("inspect-{key}"))
                .px(px(8.))
                .py(px(if code { 0. } else { 3. }))
                .gap(px(6.))
                .items_start()
                .hover(|s| s.bg(rgb(tone(GRAY))))
                .on_press(move || copy_text(ed, copy.clone(), "Copied"));
            if code {
                item = item.h(px(18.)).child(syntax::css_line(
                    line,
                    spec,
                    ed.ui.inspect.format.get() == Format::Rem,
                ));
            } else {
                if let Some(hint) = syntax::list_hint(line, spec) {
                    item = item.tooltip(hint)
                }
                item = item
                    .child(
                        text(key.to_owned())
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(rgb(tone(MUTED))),
                    )
                    .child(
                        text(value.to_owned())
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    );
            }
            block = block.child(item);
        }
        if count > 0 {
            if group == "Style" && !keyframes.is_empty() {
                snippet = css_snippet(i, &snippet, keyframes);
            }
            body = body
                .child(
                    row()
                        .mt(px(8.))
                        .h(px(24.))
                        .child(label(group))
                        .child(spacer())
                        .child(
                            button()
                                .w(px(24.))
                                .h(px(24.))
                                .test_id(&format!("inspect-copy-{group}"))
                                .tooltip(tip("Copy CSS"))
                                .on_press(move || {
                                    copy_text(ed, snippet.trim_end().to_owned(), "CSS copied")
                                })
                                .child(icon(glyph!("copy"), 14., INK)),
                        ),
                )
                .child(if code {
                    syntax::block(block, count)
                } else {
                    block
                });
        }
    }
    body
}
fn formatted_color(color: u32, alpha: i32, format: usize) -> String {
    if format == 0 {
        return css_color(color, alpha);
    }
    let [r, g, b] = [16, 8, 0].map(|shift| (color >> shift) & 255u32);
    let a = if alpha == 100 {
        String::new()
    } else {
        format!(" / {alpha}%")
    };
    if format == 1 {
        return format!("rgb({r} {g} {b}{a})");
    }
    let [r, g, b] = [r, g, b].map(|v| v as f64 / 255.);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let delta = max - min;
    let light = (max + min) / 2.;
    let (hue, sat) = if delta == 0. {
        (0., 0.)
    } else {
        let h = if max == r {
            (g - b) / delta
        } else if max == g {
            2. + (b - r) / delta
        } else {
            4. + (r - g) / delta
        };
        (
            h.rem_euclid(6.) * 60.,
            delta / (1. - (2. * light - 1.).abs()),
        )
    };
    format!("hsl({hue:.0} {:.0}% {:.0}%{a})", sat * 100., light * 100.)
}
fn swatches(l: &Layer) -> Vec<(u32, i32, String)> {
    let s = &l.style;
    let mut swatches = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |rgb, alpha| {
        if seen.insert((rgb, alpha)) {
            swatches.push((rgb, alpha, css_color(rgb, alpha)))
        }
    };
    if l.filled && s.bitmap.is_none() {
        add(l.fill, s.alpha);
        if s.gradient != 0 {
            for &(_, color) in &s.stops {
                add(color, s.alpha)
            }
            add(s.end_color, s.alpha)
        }
    }
    if l.stroke {
        add(s.stroke_color, s.stroke_alpha)
    }
    for fx in l
        .effect_stack()
        .into_iter()
        .filter(|fx| !fx.muted && fx.effect < 2)
    {
        add(fx.tint, fx.strength)
    }
    for p in s.paints.iter().filter(|p| !p.hidden) {
        add(p.color, p.alpha)
    }
    if l.kind == 4 {
        for run in &s.runs {
            add(run.color, s.alpha)
        }
    }
    swatches
}

pub(crate) fn copy_colors(ed: Editor, i: usize) {
    let values = ed.layers.with(|ls| swatches(&ls[i]));
    if !values.is_empty() {
        copy_text(
            ed,
            values
                .into_iter()
                .map(|(_, _, v)| v)
                .collect::<Vec<_>>()
                .join("\n"),
            "Copied",
        );
    }
}

fn contrast_grade(ratio: f64, large: bool) -> &'static str {
    let (aa, aaa) = if large { (3., 4.5) } else { (4.5, 7.) };
    if ratio >= aaa {
        "AAA"
    } else if ratio >= aa {
        "AA"
    } else {
        "Below AA"
    }
}

// Compare the two source fills only. Never infer a background from stacking order.
pub(super) fn contrast(ed: Editor) -> Option<View> {
    let first = ed.selected.get()?;
    let second = ed.others.with(|ids| match ids.as_slice() {
        [id] => Some(*id),
        _ => None,
    })?;
    use micron_document::checks::solid;
    let pair = ed
        .layers
        .with(|ls| Some((solid(ls.get(first)?)?, solid(ls.get(second)?)?)));
    let panel = view()
        .px(px(16.))
        .gap(px(8.))
        .test_id("Fill contrast")
        .child(divider());
    let Some((a, b)) = pair else {
        return Some(
            panel
                .child(bold("Fill contrast"))
                .child(label("Choose two opaque solid fills").text_color(rgb(tone(MUTED)))),
        );
    };
    let ratio = micron_document::checks::contrast_ratio(a, b);
    Some(
        panel
            .child(
                row().child(bold("Fill contrast")).child(spacer()).child(
                    text(format!("{ratio:.2}:1"))
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK))),
                ),
            )
            .child(row().gap(px(12.)).children([a, b].into_iter().map(|color| {
                row()
                    .gap(px(5.))
                    .child(
                        view()
                            .w(px(12.))
                            .h(px(12.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(tone(LINE)))
                            .bg(rgb(color)),
                    )
                    .child(
                        text(format!("#{color:06X}"))
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    )
            })))
            .children(
                [("Normal text", false), ("Large text", true)]
                    .into_iter()
                    .map(move |(title, large)| {
                        let grade = contrast_grade(ratio, large);
                        row()
                            .child(label(title).text_color(rgb(tone(MUTED))))
                            .child(spacer())
                            .child(label(grade))
                    }),
            ),
    )
}

#[test]
fn contrast_grades_use_unrounded_ratios() {
    assert_eq!(micron_document::checks::contrast_ratio(0, 0xffffff), 21.);
    assert_eq!(
        micron_document::checks::contrast_ratio(0x333333, 0x333333),
        1.
    );
    assert_eq!(
        contrast_grade(
            micron_document::checks::contrast_ratio(0x777777, 0xffffff),
            false
        ),
        "Below AA"
    );
    assert_eq!(contrast_grade(4.5, true), "AAA");
    assert_eq!(contrast_grade(4.5, false), "AA");
}

fn colors(ed: Editor, l: &Layer) -> View {
    let swatches = swatches(l);
    if swatches.is_empty() {
        return view();
    }
    view()
        .gap(px(5.))
        .child(
            row().child(label("Colors")).child(spacer()).child(
                outline()
                    .px(px(7.))
                    .gap(px(6.))
                    .h(px(24.))
                    .test_id("Inspect colors")
                    .on_press(move |e: &PressEvent| paint::open(ed, e, "Inspect colors"))
                    .child(label(["Hex", "RGB", "HSL"][ed.ui.inspect.color.get()]))
                    .child(down()),
            ),
        )
        .children(swatches.into_iter().map(move |(color, alpha, hex)| {
            let value = formatted_color(color, alpha, ed.ui.inspect.color.get());
            outline()
                .h(px(26.))
                .gap(px(6.))
                .px(px(6.))
                .test_id(&format!("inspect-{hex}"))
                .hover(|s| s.bg(rgb(tone(GRAY))))
                .child(
                    view()
                        .rounded(px(3.))
                        .w(px(14.))
                        .h(px(14.))
                        .bg(rgb(color))
                        .opacity(alpha as f32 / 100.),
                )
                .child(
                    text(value.clone())
                        .flex_1()
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK))),
                )
                .child(spacer())
                .child(icon(glyph!("copy"), 13., MUTED))
                .on_press(move || copy_text(ed, value.clone(), "Copied"))
        }))
}
pub(super) fn properties(ed: Editor, i: usize, spec: &Handoff) -> View {
    let css = spec.css.as_str();
    let state = ed.ui.inspect;
    let mut panel = view()
        .gap(px(12.))
        .px(px(16.))
        .child(disclosure("Layer properties", state.expanded));
    if !state.expanded.get() {
        return panel;
    }
    let layer = ed.get(i);
    let mut status = None;
    if layer.status_id.is_none() {
        ed.ancestors_match(i, |_, p| {
            if p.status_id.is_some() && delivery::eligible(p) {
                status = delivery::status(ed, p);
            }
            status.is_some()
        });
    }
    if let Some(status) = status {
        panel = panel.child(delivery::badge(&status));
    }
    panel = panel.child(if layer.kind == 4 {
        center()
            .test_id("inspect-type-preview")
            .h(px(88.))
            .bg(rgb(tone(GRAY)))
            .rounded(px(5.))
            .child(details::preview(ed, i, 180., 72.))
    } else {
        diagram(ed, spec)
    });
    let code = state.code.get();
    if !code {
        let mut position = row().gap(px(8.));
        for (axis, value) in [("X", spec.left), ("Y", spec.top)] {
            position = position.child(
                outline()
                    .h(px(24.))
                    .flex_1()
                    .gap(px(6.))
                    .px(px(6.))
                    .child(label(axis).text_color(rgb(tone(MUTED))))
                    .child(
                        text(format!("{value}px"))
                            .text_size(px(11.))
                            .text_color(rgb(tone(INK))),
                    )
                    .on_press(move || copy_text(ed, format!("{value}px"), "Copied")),
            );
        }
        panel = panel.child(position);
    }
    let format = if code {
        state.format.get()
    } else {
        Format::Css
    };
    let json = format == Format::Json;
    let converted;
    let css = if format == Format::Rem {
        converted = rem_css(css);
        converted.as_str()
    } else {
        css
    };
    let converted_keys;
    let keyframes = if format == Format::Rem {
        converted_keys = rem_css(&spec.keyframes);
        converted_keys.as_str()
    } else {
        spec.keyframes.as_str()
    };
    let copy = css_snippet(i, css, keyframes);
    panel = panel
        .child(
            row()
                .child(inspector_switch(
                    state.code,
                    [("List", "List"), ("Code", "Code")],
                    "inspect-",
                    false,
                ))
                .child(spacer())
                .when(code, |v| {
                    v.child(
                        outline()
                            .test_id("Inspect format")
                            .min_w(px(56.))
                            .tooltip(tip("Code format"))
                            .gap(px(4.))
                            .px(px(6.))
                            .h(px(24.))
                            .on_press(move |e: &PressEvent| {
                                ed.cursor.set((e.page_position.x.0, e.page_position.y.0));
                                ed.popup.set("Inspect format")
                            })
                            .child(label(format.label()))
                            .child(down()),
                    )
                })
                .child(
                    button()
                        .px(px(4.))
                        .h(px(24.))
                        .rounded(px(5.))
                        .hover(|s| s.bg(rgb(tone(GRAY))))
                        .test_id(if json { "Copy JSON" } else { "Copy CSS" })
                        .tooltip(tip(if json { "Copy JSON" } else { "Copy CSS" }))
                        .on_press(move || {
                            if json {
                                if let Ok(data) = serde_json::to_string_pretty(&handoff(ed, i)) {
                                    copy_text(ed, data, "Copied")
                                }
                            } else {
                                copy_text(ed, copy.clone(), "CSS copied")
                            }
                        })
                        .child(icon(glyph!("copy"), 14., INK)),
                ),
        )
        .child(if json {
            let data = serde_json::to_string_pretty(&handoff(ed, i)).unwrap_or_default();
            syntax::json(&data)
        } else {
            declarations(ed, i, css, code, spec, keyframes)
        });
    panel = panel.child(colors(ed, &layer));
    if layer.kind == 4 && !layer.content.is_empty() {
        panel = panel.child(dev_action("Copy text", glyph!("copy"), move || {
            copy_text(ed, layer.content.clone(), "Copied")
        }))
    }
    panel
}
pub(super) fn assets(ed: Editor, i: usize) -> View {
    let open = ed.ui.inspect.images;
    let mut panel = view()
        .px(px(16.))
        .gap(px(6.))
        .child(disclosure("Assets", open));
    if !open.get() {
        return panel;
    }
    let mut seen = std::collections::HashSet::new();
    let ids = ed.branch_of(vec![i]);
    let (nested, found) = details::nested_assets(ed, &ids, i);
    panel = panel.child(nested);
    let images = ed.layers.with(|ls| {
        ids.into_iter()
            .filter_map(|id| {
                let l = &ls[id];
                let bitmap = l.style.bitmap.as_ref()?;
                (l.filled && seen.insert(bitmap.pixels.as_ptr()))
                    .then(|| (id, l.name.clone(), bitmap.clone()))
            })
            .collect::<Vec<_>>()
    });
    if !images.is_empty() {
        panel = panel.child(label("Save original image").text_color(rgb(tone(MUTED))))
    }
    for (id, name, bitmap) in images {
        let src = ed.bitmap_source(&bitmap);
        let ext = if bitmap.uri.starts_with("data:image/jpeg;") {
            "jpg"
        } else {
            "png"
        };
        panel = panel.child(
            row()
                .gap(px(8.))
                .child(
                    ui::element::image(src)
                        .object_fit(ui::ResizeMode::Contain)
                        .w(px(36.))
                        .h(px(36.)),
                )
                .child(
                    view()
                        .flex_1()
                        .gap(px(3.))
                        .child(
                            text(name.clone())
                                .number_of_lines(1)
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK))),
                        )
                        .child(
                            text(format!(
                                "{} × {} · {}",
                                bitmap.w,
                                bitmap.h,
                                ext.to_uppercase()
                            ))
                            .text_size(px(10.))
                            .text_color(rgb(tone(MUTED))),
                        ),
                )
                .child(
                    button()
                        .test_id(&format!("inspect-save-{id}"))
                        .w(px(26.))
                        .h(px(26.))
                        .on_press(move || save_image(ed, &name, ext, bitmap.clone()))
                        .child(icon(glyph!("arrow-down"), 16., INK)),
                ),
        );
    }
    if seen.is_empty() && !found {
        panel = panel.child(label("No assets").text_color(rgb(tone(MUTED))))
    }
    panel
}
fn save_image(ed: Editor, name: &str, ext: &'static str, bitmap: media::Bitmap) {
    use base64::Engine;

    {
        use ui::file_dialog::{FileFilter, SaveDialog};
        let dialog = SaveDialog::new()
            .file_name(project::suggested_name(name, ext))
            .filter(FileFilter::new(ext.to_uppercase(), [ext]));
        ed.spawn(async move {
            match pick_save_path(dialog).await {
                Ok(Some(path)) => {
                    let job = std::thread::spawn(move || {
                        let (_, data) = bitmap.uri.split_once(',')?;
                        let bytes = base64::engine::general_purpose::STANDARD
                            .decode(data)
                            .ok()?;
                        project::write_atomic(&path, &bytes).ok()
                    });
                    while !job.is_finished() {
                        timer(std::time::Duration::from_millis(32)).await;
                    }
                    ed.popup.set(if matches!(job.join(), Ok(Some(()))) {
                        "Export complete"
                    } else {
                        "Export failed. Check size or file permissions."
                    });
                }
                Ok(None) => (),
                Err(_) => ed.popup.set("Save dialog unavailable"),
            }
        });
    }
}
#[derive(serde::Serialize)]
pub(super) struct BoxModel {
    border: i32,
    borders: [i32; 4],
    padding: [i32; 4],
    content: [f64; 2],
    corners: [i32; 4],
}
pub(super) fn box_model(l: &Layer) -> BoxModel {
    let border = if l.stroke { l.style.weight } else { 0 };
    let borders = std::array::from_fn(|i| {
        if l.style.stroke_side == 0 || l.style.stroke_side == i + 1 {
            border
        } else {
            0
        }
    });
    let padding = if l.style.container {
        l.style.padding_edges()
    } else {
        [0; 4]
    };
    let content = std::array::from_fn(|a| {
        let size = l.exact(a + 2)
            - f64::from(borders[1 - a] + borders[3 - a] + padding[1 - a] + padding[3 - a]);
        (size.max(0.) * 1000.).round() / 1000.
    });
    BoxModel {
        border,
        borders,
        padding,
        content,
        corners: l.radii(),
    }
}
fn diagram(ed: Editor, spec: &Handoff) -> View {
    let BoxModel {
        borders: [bt, br, bb, bl],
        padding: [t, r, b, left],
        content: [w, h],
        corners: [tl, tr, blc, brc],
        ..
    } = spec.box_model;
    let badge = move |n: f64, side: &'static str, accent: bool| {
        center()
            .h(px(16.))
            .px(px(3.))
            .rounded(px(3.))
            .test_id(side)
            .tooltip(tip(side))
            .bg(rgb(if accent { BLUE } else { tone(PAPER) }))
            .on_press(move || copy_text(ed, format!("{n}px"), "Copied"))
            .child(
                text(n.to_string())
                    .text_size(px(10.))
                    .number_of_lines(1)
                    .text_color(rgb(if accent { PAPER } else { tone(INK) })),
            )
    };
    let field = move |n: i32, side: &'static str| badge(f64::from(n), side, false);
    let side = move |n: Option<f64>, label: &'static str| {
        center().w(px(27.)).when(n.is_some(), |v| {
            v.child(badge(n.unwrap_or_default(), label, true))
        })
    };
    let frame = row()
        .items_center()
        .child(side(spec.parent.as_ref().map(|_| spec.left), "Left"))
        .child(
            view()
                .flex_1()
                .border_1()
                .border_color(rgb(tone(LINE)))
                .rounded(px(9.))
                .bg(rgb(tone(PAPER)))
                .p(px(3.))
                .child(
                    row()
                        .child(field(tl, "Top left"))
                        .child(spacer())
                        .child(
                            label("Border")
                                .text_size(px(10.))
                                .text_color(rgb(tone(MUTED))),
                        )
                        .child(field(bt, "Border top"))
                        .child(spacer())
                        .child(field(tr, "Top right")),
                )
                .child(
                    row()
                        .child(field(bl, "Border left"))
                        .child(
                            view()
                                .flex_1()
                                .bg(rgb(tone(SELECT)))
                                .rounded(px(3.))
                                .border_1()
                                .border_color(rgb(tone(MUTED)))
                                .child(
                                    row()
                                        .justify_center()
                                        .child(
                                            label("Padding")
                                                .text_size(px(9.))
                                                .text_color(rgb(tone(MUTED))),
                                        )
                                        .child(field(t, "Padding top")),
                                )
                                .child(
                                    row()
                                        .child(field(left, "Padding left"))
                                        .child(
                                            center()
                                                .flex_1()
                                                .h(px(24.))
                                                .test_id("inspect-content")
                                                .border_1()
                                                .border_dashed()
                                                .border_color(rgb(tone(MUTED)))
                                                .bg(rgb(tone(PAPER)))
                                                .tooltip(tip("Content size"))
                                                .on_press(move || {
                                                    copy_text(ed, format!("{w} × {h}"), "Copied")
                                                })
                                                .child(
                                                    text(format!("{w} × {h}"))
                                                        .text_size(px(10.))
                                                        .number_of_lines(1)
                                                        .text_color(rgb(tone(INK))),
                                                ),
                                        )
                                        .child(field(r, "Padding right")),
                                )
                                .child(center().child(field(b, "Padding bottom"))),
                        )
                        .child(field(br, "Border right")),
                )
                .child(
                    row()
                        .child(field(blc, "Bottom left"))
                        .child(spacer())
                        .child(field(bb, "Border bottom"))
                        .child(spacer())
                        .child(field(brc, "Bottom right")),
                ),
        )
        .child(side(spec.right, "Right"));
    view()
        .test_id("inspect-box")
        .gap(px(5.))
        .py(px(7.))
        .rounded(px(6.))
        .bg(rgb(tone(GRAY)))
        .child(center().when(spec.parent.is_some(), |v| {
            v.child(badge(spec.top, "Top", true))
        }))
        .child(frame)
        .child(center().when(spec.bottom.is_some(), |v| {
            v.child(badge(spec.bottom.unwrap_or_default(), "Bottom", true))
        }))
        .child(
            row().pr(px(8.)).child(spacer()).child(
                text(if spec.css.contains("box-sizing: border-box;") {
                    "border-box"
                } else {
                    "content-box"
                })
                .text_color(rgb(tone(MUTED)))
                .text_size(px(10.)),
            ),
        )
}

#[test]
fn dev_formats_keep_alpha_and_grayscale() {
    assert_eq!(formatted_color(0x3388ff, 50, 0), "#3388FF80");
    assert_eq!(formatted_color(0x3388ff, 50, 1), "rgb(51 136 255 / 50%)");
    assert_eq!(formatted_color(0x00ff00, 25, 2), "hsl(120 100% 50% / 25%)");
    assert_eq!(formatted_color(0xffffff, 100, 2), "hsl(0 0% 100%)");
}

#[test]
fn single_border_padding_and_multiple_shadows_match_handoff() {
    let mut l = Layer::new("Example", 0);
    l.w = 100;
    l.h = 80;
    l.stroke = true;
    l.style.stroke_side = 2;
    l.style.weight = 3;
    l.style.container = true;
    l.style.insets = Some([1, 2, 3, 4]);
    l.add_effect(0);
    l.add_effect(1);
    let spec = describe(&l, None);
    assert_eq!(spec.box_model.borders, [0, 3, 0, 0]);
    assert_eq!(spec.box_model.content, [91., 76.]);
    assert!(spec.css.contains("border-right: 3px solid"));
    assert!(!spec.css.contains("border: "));
    let shadows = spec
        .css
        .lines()
        .find(|s| s.starts_with("box-shadow:"))
        .unwrap();
    assert!(shadows.contains("inset ") && shadows.contains(", "));
}

#[test]
fn relative_units_cover_compound_css_without_touching_other_values() {
    assert_eq!(
        rem_css("  50% { translate: 16px -8px; }"),
        "  50% { translate: 1rem -0.5rem; }\n"
    );
    assert_eq!(
        rem_css(
            "width: 120px;\nbox-shadow: -2px 0px 4px 1.5px #112233;\nfont-family: '16px Test';\ngrid-template-columns: 80px 1fr;\nopacity: 0.5;\n"
        ),
        "width: 7.5rem;\nbox-shadow: -0.125rem 0rem 0.25rem 0.09375rem #112233;\nfont-family: '16px Test';\ngrid-template-columns: 5rem 1fr;\nopacity: 0.5;\n"
    );
}
