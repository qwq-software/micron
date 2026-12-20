//! Detached component trials. Only explicit design choices cross the insert boundary.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq)]
pub(crate) enum Source {
    Local(usize),
    Kit(catalog::Asset),
}

pub(super) fn open(ed: Editor, source: Source) {
    ed.catalog.trial.set(Some(source));
    ed.popup.set("Playground");
}

#[derive(Clone, Default, PartialEq)]
struct Options {
    width: Option<i32>,
    height: Option<i32>,
    mode: Option<String>,
    text: BTreeMap<usize, String>,
    fills: BTreeMap<usize, u32>,
    visible: BTreeMap<usize, bool>,
    state: usize,
    dark: bool,
}
// Never transfer overrides by node position. Variants can reorder parts or
// expose the same control under a different internal layer name.
fn unique_parts(ls: &[Layer]) -> BTreeMap<(usize, String), Option<usize>> {
    let mut keys = BTreeMap::new();
    for (i, l) in ls.iter().enumerate().skip(1) {
        let name = l
            .style
            .exposure
            .as_ref()
            .map(|s| s.name.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&l.name);
        if !name.is_empty() {
            keys.entry((l.kind as usize, name.to_owned()))
                .and_modify(|v| *v = None)
                .or_insert(Some(i));
        }
    }
    keys
}
impl Options {
    fn retarget(&mut self, from: &[Layer], to: &[Layer]) {
        let origin = unique_parts(from);
        let mut next = Self::default();
        let pairs = unique_parts(to)
            .into_iter()
            .filter_map(|(k, b)| Some((origin.get(&k).copied().flatten()?, b?)));
        for (a, b) in std::iter::once((0, 0)).chain(pairs) {
            let Some(l) = to.get(b) else { continue };
            let spec = l.style.exposure.clone().unwrap_or_default();
            if l.kind == 4
                && spec.text
                && let Some(v) = self.text.remove(&a)
            {
                next.text.insert(b, v);
            }
            if spec.fill
                && let Some(v) = self.fills.remove(&a)
            {
                next.fills.insert(b, v);
            }
            if spec.visible
                && let Some(v) = self.visible.remove(&a)
            {
                next.visible.insert(b, v);
            }
        }
        self.text = next.text;
        self.visible = next.visible;
        self.fills = next.fills;
    }

    fn apply(&self, l: &mut Layer, id: usize) {
        if id != 0
            && !self.text.contains_key(&id)
            && !self.visible.contains_key(&id)
            && !self.fills.contains_key(&id)
        {
            return;
        }
        l.override_fields(|l| {
            if let Some(&color) = self.fills.get(&id) {
                l.fill = color;
                l.filled = true;
            }
            if id == 0 {
                for (axis, size) in [self.width, self.height].into_iter().enumerate() {
                    if let Some(size) = size {
                        if axis == 0 {
                            l.w = size
                        } else {
                            l.h = size
                        }
                        l.style.sizing[axis] = layout::Size::Fixed;
                        l.style.subpixels[axis + 2] = (size, 0);
                    }
                }
                if let Some(mode) = &self.mode {
                    l.variable_mode = Some(mode.clone())
                }
            }
            if let Some(text) = self.text.get(&id) {
                l.content = text.clone()
            }
            if let Some(&visible) = self.visible.get(&id) {
                l.visible = visible
            }
        })
    }
}

impl Source {
    fn snapshot(&self, ed: Editor) -> (Vec<usize>, Vec<Layer>) {
        match self {
            Self::Kit(a) => (vec![], a.layers(0)),
            Self::Local(root) => {
                let ids = ed
                    .page_index
                    .with(|idx| idx.branch(ed.get(*root).page, *root).to_vec());
                let mut ls = export::compact_layers(&ids, |i| ed.get(i));
                for l in &mut ls {
                    l.page = 0;
                    l.target = None;
                    l.source = None;
                    l.master_part = None;
                    l.library_link = None;
                    l.instance = false;
                    l.component = false;
                }
                (ids, ls)
            }
        }
    }
    fn insert(&self, ed: Editor, opts: &Options) -> bool {
        let (ids, mut ls) = self.snapshot(ed);
        if ls.is_empty() {
            return false;
        }
        let old = (ls[0].w, ls[0].h);
        match self {
            Self::Kit(_) => {
                for (n, l) in ls.iter_mut().enumerate() {
                    opts.apply(l, n)
                }
                layout::solve(&mut ls, &[0, 1], [(0, old.0 as f64, old.1 as f64)]);
                insert_kit(ed, ls)
            }
            Self::Local(root) => {
                let mut master = ed.get(*root);
                if master.instance || !master.component {
                    return false;
                }
                master.source = Some(*root);
                opts.apply(&mut master, 0);
                insert_with(ed, master, |i| {
                    // Reconcile first to obtain stable part links, including nested instances.
                    if opts.text.is_empty()
                        && opts.visible.is_empty()
                        && opts.fills.is_empty()
                        && opts.width.is_none()
                        && opts.height.is_none()
                    {
                        return;
                    }
                    ed.sync_tree(None);
                    let index: std::collections::HashMap<_, _> =
                        ids.iter().enumerate().map(|(n, &id)| (id, n)).collect();
                    let branch = ed.branch_of(vec![i]);
                    ed.layers.update(|layers| {
                        for &j in &branch {
                            let Some(src) = layers[j].master_part else {
                                continue;
                            };
                            if let Some(&n) = index.get(&src) {
                                opts.apply(&mut layers[j], n)
                            }
                        }
                        // Resolve constraints relative to the original master even inside a frame.
                        // The enclosing transaction then flows the destination parent once.
                        let parent = layers[i].parent.take();
                        ed.page_index.with_untracked(|idx| {
                            layout::solve_root(
                                layers,
                                idx,
                                ed.page.get(),
                                i,
                                Some((i, old.0 as f64, old.1 as f64)),
                            )
                        });
                        layers[i].parent = parent;
                    });
                })
            }
        }
    }
}

// Catalog assets are a frame and its label/thumb. Validate and undo both together.
pub(crate) fn insert_kit(ed: Editor, mut ls: Vec<Layer>) -> bool {
    let mut child = ls.pop().unwrap();
    let mut frame = ls.pop().unwrap();
    let (x, y) = ed.camera.get();
    frame.page = ed.page.get();
    child.page = frame.page;
    child.archive_id = project::archive::fresh();
    frame.x = x as i32 - frame.w / 2;
    frame.y = y as i32 - frame.h / 2;
    let ok = ed.add_with(frame, |i| {
        let root = ed.get(i);
        child.parent = Some(i);
        child.x += root.x;
        child.y += root.y;
        let j = ed.layers.with(Vec::len);
        ed.layers.update(|ls| ls.push(child));
        ed.order.update(|o| o.push(j));
        ed.open_layers.update(|v| v.push(i));
    });
    if ok {
        ed.tab.set(0)
    }
    ok
}

fn chip(title: &str, active: bool, f: impl Fn() + 'static) -> View {
    button()
        .test_id(&format!("trial-{title}"))
        .h(px(26.))
        .px(px(7.))
        .rounded(px(5.))
        .bg(rgb(tone(if active { SELECT } else { GRAY })))
        .hover(|v| v.bg(rgb(tone(SELECT))))
        .on_press(f)
        .child(
            text(locale::translate(title).to_owned())
                .number_of_lines(1)
                .text_size(px(11.))
                .text_color(rgb(tone(if active { BLUE } else { INK }))),
        )
}
fn note(s: String) -> View {
    view().child(text(s).text_size(px(11.)).text_color(rgb(tone(MUTED))))
}
const STATES: [&str; 5] = ["Live", "Hover", "Focus", "Pressed", "Disabled"];
fn sample_layers(sandbox: Editor, root: usize) -> Vec<Layer> {
    let mut sample = export::compact_selection(sandbox, &sandbox.branch_of(vec![root]));
    if let Some(first) = sample.first_mut() {
        first.visible = true;
    }
    sample
}

fn state_slots(sandbox: Editor) -> Vec<(&'static str, usize)> {
    let children = sandbox.children_of(0);
    std::iter::once("Default")
        .chain(STATES.iter().copied().skip(1))
        .filter_map(|state| {
            children
                .iter()
                .copied()
                .find(|&i| sandbox.get(i).name.trim().eq_ignore_ascii_case(state))
                .map(|id| (state, id))
        })
        .collect()
}

fn state_matrix(sandbox: Editor, slots: Vec<(&'static str, usize)>, dark: bool) -> View {
    if slots.is_empty() {
        return view();
    }
    let open = signal(false);
    view()
        .child(inspector_heading("Defined states", open))
        .child(dynamic(move || {
            if !open.get() {
                return view();
            }
            let width = ((window().width.0 - 386.) / 2.).clamp(56., 150.);
            view().gap(px(6.)).children(slots.chunks(2).map(|pair| {
                row().gap(px(6.)).children(pair.iter().map(|&(name, id)| {
                    center()
                        .flex_1()
                        .p(px(6.))
                        .gap(px(4.))
                        .rounded(px(6.))
                        .bg(rgb(if dark { 0x25272c } else { 0xf5f5f5 }))
                        .child(thumbnail(&sample_layers(sandbox, id), width, 64.))
                        .child(label(name).text_color(rgb(if dark { 0xffffff } else { 0x242426 })))
                }))
            }))
        }))
}

fn preview(host: Editor, sandbox: Editor, base: &[Layer], mut o: Options) -> View {
    let mut ls = base.to_vec();
    let prev = (0, ls[0].w as f64, ls[0].h as f64);
    for (n, l) in ls.iter_mut().enumerate() {
        o.apply(l, n)
    }
    let ids = (0..ls.len()).collect::<Vec<_>>();
    sandbox.vars.with(|vs| {
        sandbox
            .backgrounds
            .with(|pages| variables::scoped_values(&mut ls, vs, pages))
    });
    layout::solve(&mut ls, &ids, [prev]);
    let l = ls[0].clone();
    let scale = ((window().width.0 - 350.).max(96.) / l.w.max(1) as f32)
        .min(212. / l.h.max(1) as f32)
        .min(1.);
    let (w, h) = ((l.w as f32 * scale).max(1.), (l.h as f32 * scale).max(1.));
    sandbox.order.set(ids);
    sandbox.layers.set(ls);
    sandbox.set_magnification(scale);
    prototype::controls::initialize(sandbox);
    let state = STATES[o.state];
    let slots = state_slots(sandbox);
    let slot = slots
        .iter()
        .find(|&&(name, _)| name == state)
        .map(|&(_, id)| id);
    let mut surface = center().w(px(w)).h(px(h)).rounded(px(4.));
    if o.state == 0
        && let Some(b) = l.style.behavior.clone()
    {
        surface = surface.child(prototype::controls::control(sandbox, 0, &l, b));
    } else {
        let sample = sample_layers(sandbox, slot.unwrap_or(0));
        surface = surface.child(thumbnail(&sample, w, h));
        if slot.is_none() {
            surface = match o.state {
                1 => surface.child(view().absolute().size_full().bg(rgba(0xffffff22))),
                2 => surface.border_1().border_color(rgb(BLUE)),
                3 => surface.child(view().absolute().size_full().bg(rgba(0x00000024))),
                4 => surface.opacity(0.45),
                _ => surface,
            }
        }
    }
    let stage = center()
        .test_id("Trial stage")
        .h(px(244.))
        .overflow_hidden()
        .rounded(px(8.))
        .bg(rgb(if o.dark { 0x25272c } else { 0xf5f5f5 }))
        .child(surface);
    let css = menu::handoff(sandbox, 0).css;
    let mut tokens = std::collections::BTreeSet::new();
    sandbox.layers.with(|ls| {
        sandbox.vars.with(|vars| {
            sandbox.backgrounds.with(|pages| {
                let by_id = vars
                    .iter()
                    .map(|v| (v.id, v))
                    .collect::<std::collections::HashMap<_, _>>();
                for (i, l) in ls.iter().enumerate() {
                    for id in l.bindings.values() {
                        if let Some(v) = by_id.get(id) {
                            let mode = variables::inherited_mode(ls, pages, i);
                            tokens.insert(format!(
                                "{} / {} · {}",
                                v.collection,
                                v.name,
                                v.value_in_mode(mode)
                            ));
                        }
                    }
                }
            })
        })
    });
    let behavior = l
        .style
        .behavior
        .as_ref()
        .map(|b| b.kind.label())
        .unwrap_or("Static");
    let demo = sandbox.layers.with(|ls| {
        ls.iter()
            .find(|l| l.kind == 4 && l.visible)
            .map(|l| l.content.clone())
            .unwrap_or_default()
    });
    let code = css.clone();
    view()
        .gap(px(8.))
        .child(stage)
        .child(note(format!(
            "{} × {} · {} · {}",
            l.w,
            l.h,
            tr(behavior),
            if o.state > 0 && slot.is_none() {
                tr("Simulated")
            } else {
                tr(state)
            }
        )))
        .child(state_matrix(sandbox, slots, o.dark))
        .child(row().child(bold("Usage")).child(spacer()).child(chip(
            "Copy HTML",
            false,
            move || {
                let result = sandbox
                    .layers
                    .with(|ls| export::encode(ls, 1, "HTML", None));
                if let Ok(data) = result
                    && let Ok(html) = String::from_utf8(data)
                {
                    menu::copy_text(host, html, "Copied")
                } else {
                    host.notify("Export failed")
                }
            },
        )))
        .child(
            row()
                .gap(px(4.))
                .children(menu::codegen::FORMATS.into_iter().enumerate().map(
                    move |(format, name)| {
                        chip(name, false, move || {
                            let spec = menu::handoff(sandbox, 0);
                            menu::copy_text(
                                host,
                                menu::codegen::component(sandbox, 0, &spec.css, format),
                                "Copied",
                            )
                        })
                        .test_id(&format!("trial-{}", menu::codegen::COPY[format]))
                        .tooltip(tip(menu::codegen::COPY[format]))
                    },
                )),
        )
        .child(note(format!(
            "{}  ·  {}  ·  {}",
            l.name,
            o.mode
                .take()
                .or_else(|| l.variable_mode.clone())
                .unwrap_or_else(|| tr("Default").into()),
            demo
        )))
        .child(bold("Variables"))
        .child(note(if tokens.is_empty() {
            "—".into()
        } else {
            tokens.into_iter().collect::<Vec<_>>().join("\n")
        }))
        .child(
            row()
                .child(bold("CSS"))
                .child(spacer())
                .child(chip("Copy CSS", false, move || {
                    menu::copy_text(host, code.clone(), "CSS copied")
                })),
        )
        .child(note(css))
}

fn controls(ed: Editor, ls: &[Layer], opts: Signal<Options>) -> View {
    let mut body = view().gap(px(8.)).child(bold("Size"));
    let mut sizes = row().gap(px(4.));
    for (axis, initial) in [ls[0].w, ls[0].h].into_iter().enumerate() {
        sizes = sizes.child(label(["W", "H"][axis])).child(
            input()
                .test_id(["Trial width", "Trial height"][axis])
                .flex_1()
                .text_size(px(12.))
                .text_color(rgb(tone(INK)))
                .value(move || {
                    opts.with(|o| [o.width, o.height][axis].unwrap_or(initial).to_string())
                })
                .on_change(move |s: &str| {
                    let value = if s.is_empty() {
                        None
                    } else if let Ok(n @ 1..=8192) = s.parse::<i32>() {
                        Some(n)
                    } else {
                        return;
                    };
                    opts.update(|o| {
                        if axis == 0 {
                            o.width = value
                        } else {
                            o.height = value
                        }
                    })
                }),
        );
    }
    body = body
        .child(sizes)
        .child(
            row()
                .gap(px(4.))
                .children([160, 320, 768, 1280].map(move |n| {
                    chip(&n.to_string(), false, move || {
                        opts.update(|o| o.width = Some(n))
                    })
                })),
        )
        .child(bold("Preview background"))
        .child(
            row()
                .gap(px(5.))
                .child(chip("Light", false, move || {
                    opts.update(|o| o.dark = false)
                }))
                .child(chip("Dark", false, move || opts.update(|o| o.dark = true))),
        );
    if let Some(modes) = ed.vars.with(|v| v.first().and_then(|v| v.modes.clone())) {
        body = body.child(bold("Theme"));
        for name in std::iter::once(modes.active).chain(modes.other.into_keys()) {
            let title = name.clone();
            body = body.child(dynamic(move || {
                let name = name.clone();
                chip(
                    &title,
                    opts.with(|o| o.mode.as_ref() == Some(&name)),
                    move || opts.update(|o| o.mode = Some(name.clone())),
                )
            }))
        }
    }
    body = body
        .child(bold("State"))
        .child(dynamic(move || {
            let state = opts.with(|o| o.state);
            let mut v = view().gap(px(4.));
            for group in [0, 1, 2, 3, 4].chunks(3) {
                v = v.child(
                    row().gap(px(4.)).children(
                        group
                            .iter()
                            .map(|&i| {
                                chip(STATES[i], i == state, move || opts.update(|o| o.state = i))
                            })
                            .collect::<Vec<_>>(),
                    ),
                )
            }
            v
        }))
        .child(divider())
        .child(bold("Properties"));
    let mut icons = BTreeMap::<Option<usize>, Vec<_>>::new();
    for (i, l) in ls.iter().enumerate() {
        let spec = l.style.exposure.clone().unwrap_or_default();
        let name = if spec.name.is_empty() {
            &l.name
        } else {
            &spec.name
        };
        let editable = l.kind == 4 && spec.text;
        if !editable
            && l.style.exposure.is_none()
            && i != 0
            && !name.to_lowercase().contains("icon")
            && !name.contains("图标")
        {
            continue;
        }
        let mut title = row().gap(px(4.)).child(
            text(name.clone())
                .flex_1()
                .number_of_lines(1)
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
        );
        if i != 0 && spec.visible {
            let visible = l.visible;
            title = title.child(chip("Visibility", false, move || {
                opts.update(|o| {
                    let v = o.visible.entry(i).or_insert(visible);
                    *v = !*v;
                })
            }));
            if name.to_lowercase().contains("icon") || name.contains("图标") {
                icons.entry(l.parent).or_default().push((i, name.clone()))
            }
        }
        body = body.child(title);
        if spec.fill {
            let color = untracked(|| opts.with(|o| o.fills.get(&i).copied().unwrap_or(l.fill)));
            body = body.child(
                row().gap(px(8.)).child(label("Fill")).child(
                    input()
                        .test_id(&format!("trial-fill-{i}"))
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK)))
                        .default_value(format!("#{:06X}", color))
                        .on_change(move |s: &str| {
                            let hex = s.trim().trim_start_matches('#');
                            if hex.len() == 6
                                && let Ok(c) = u32::from_str_radix(hex, 16)
                            {
                                opts.update(|o| {
                                    o.fills.insert(i, c);
                                })
                            }
                        }),
                ),
            )
        }
        if spec.slot {
            body = body.child(note(tr("Slot").into()))
        }
        if editable {
            let initial = l.content.clone();
            body = body
                .child(
                    input()
                        .test_id(&format!("trial-text-{i}"))
                        .text_size(px(12.))
                        .text_color(rgb(tone(INK)))
                        .value(move || {
                            opts.with(|o| {
                                o.text.get(&i).cloned().unwrap_or_else(|| initial.clone())
                            })
                        })
                        .on_change(move |s: &str| {
                            opts.update(|o| {
                                o.text.insert(i, s.into());
                            })
                        }),
                )
                .child(
                    row().gap(px(4.)).children(
                        [
                            ("中", "保存更改"),
                            ("EN", "Save changes"),
                            ("日本", "変更を保存"),
                            ("DE", "Alle Änderungen speichern"),
                        ]
                        .map(move |(lang, s)| {
                            chip(lang, false, move || {
                                opts.update(|o| {
                                    o.text.insert(i, s.into());
                                })
                            })
                        }),
                    ),
                );
        }
    }
    for icons in icons.into_values().filter(|v| v.len() > 1) {
        body = body.child(bold("Icon"));
        for (id, name) in &icons {
            let id = *id;
            let ids = icons.iter().map(|(i, _)| *i).collect::<Vec<_>>();
            body = body.child(chip(name, false, move || {
                opts.update(|o| {
                    for &j in &ids {
                        o.visible.insert(j, id == j);
                    }
                })
            }))
        }
    }
    body
}

pub(crate) fn panel(ed: Editor) -> View {
    let Some(source) = ed.catalog.trial.get() else {
        return view();
    };
    let mut members = vec![];
    let mut first = source;
    if let Source::Local(id) = first {
        let root = variants::default_member(ed, id).unwrap_or(id);
        first = Source::Local(root);
        if let Some(p) = ed.get(root).parent
            && variants::default_member(ed, p).is_some()
        {
            members = ed.page_index.with(|idx| {
                idx.branch(ed.get(p).page, p)
                    .iter()
                    .copied()
                    .filter(|&i| {
                        let l = ed.get(i);
                        l.parent == Some(p)
                            && l.component
                            && !l.instance
                            && variants::is_variant_name(&l.name)
                    })
                    .collect()
            });
        }
    }
    let src = signal(first.clone());
    let opts = signal(Options::default());
    let reset = signal(0u32);
    let sandbox = untracked(|| Editor::new(None));
    sandbox.vars.set(ed.vars.get());
    let close = move || ed.dismiss_popup();
    let header = row()
        .h(px(48.))
        .gap(px(8.))
        .px(px(14.))
        .child(bold("Component playground"))
        .child(spacer())
        .child(chip("Reset", false, move || {
            src.set(first.clone());
            opts.set(Options::default());
            reset.update(|n| *n += 1)
        }))
        .child(chip("Insert", true, move || {
            if src.get().insert(ed, &opts.get()) {
                close()
            }
        }))
        .child(
            button()
                .test_id("Close playground")
                .w(px(26.))
                .h(px(26.))
                .on_press(close)
                .child(icon(glyph!("x"), 16., INK)),
        );
    let main = dynamic(move || {
        reset.get();
        let choice = src.get();
        let (_, ls) = choice.snapshot(ed);
        if ls.is_empty() {
            return view().child(label("No matching components"));
        }
        let mut side = view().gap(px(8.)).p(px(14.));
        if let Source::Local(i) = &choice
            && let Some(s) = menu::delivery::status(ed, &ed.get(*i))
        {
            side = side.child(menu::delivery::badge(&s)).child(divider());
        }
        if !members.is_empty() {
            side = side.child(bold("Variant"));
            for &j in &members {
                side = side.child(chip(
                    &ed.get(j).name,
                    matches!(choice,Source::Local(i) if i==j),
                    move || {
                        let target = Source::Local(j);
                        let current = src.get();
                        if current == target {
                            return;
                        }
                        let (_, before) = current.snapshot(ed);
                        let (_, after) = target.snapshot(ed);
                        batch(|| {
                            opts.update(|o| o.retarget(&before, &after));
                            src.set(target)
                        })
                    },
                ))
            }
        }
        side = side.child(controls(ed, &ls, opts));
        view()
            .flex_1()
            .flex_row()
            .child(scroll().w(px(246.)).child(side))
            .child(
                scroll()
                    .flex_1()
                    .child(view().p(px(16.)).child(dynamic(move || {
                        let o = opts.get();
                        untracked(|| preview(ed, sandbox, &ls, o))
                    }))),
            )
    });
    center()
        .absolute()
        .size_full()
        .child(
            view()
                .absolute()
                .size_full()
                .bg(rgba(0x00000022))
                .on_press(close),
        )
        .child(
            view()
                .test_id("Playground")
                .w(move || px((window().width.0 - 32.).clamp(1., 860.)))
                .h(move || px((window().height.0 - 32.).clamp(1., 630.)))
                .rounded(px(12.))
                .bg(rgb(tone(PAPER)))
                .shadow_xl()
                .child(header)
                .child(divider())
                .child(main),
        )
        .child(dynamic(move || prototype::controls::overlay(sandbox)))
}

#[test]
fn playground_isolated_trial_and_single_step_insert() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        let mut frame = Layer::new("Card", 0);
        frame.component = true;
        frame.status_id = Some(4);
        frame.kind = 1;
        frame.x = 1000;
        frame.w = 220;
        let mut title = Layer::new("Label", 0);
        title.kind = 4;
        title.content = "Original".into();
        title.parent = Some(0);
        title.x = 1010;
        title.style.constraints[0] = 1;
        let mut parent = Layer::new("Destination", 0);
        parent.kind = 1;
        parent.x = -400;
        parent.y = -400;
        parent.w = 800;
        parent.h = 800;
        let mut vars = variables::defaults();
        assert!(variables::activate(&mut vars, "Compact", true));
        vars[0].value = "9".into();
        assert!(variables::activate(&mut vars, "Default", false));
        frame.bindings.insert("Radius".into(), vars[0].id);
        ed.vars.set(vars);
        ed.layers.set(vec![frame, title, parent]);
        ed.order.set(vec![0, 1, 2]);
        assert!(state_slots(ed).is_empty());
        ed.layers.update(|ls| ls[1].name = " Hover ".into());
        assert_eq!(state_slots(ed), [("Hover", 1)]);
        ed.layers.update(|ls| ls[1].name = "Label".into());
        let src = Source::Local(0);
        let opts = Options {
            width: Some(320),
            mode: Some("Compact".into()),
            text: BTreeMap::from([(1, "変更を保存".into())]),
            state: 4,
            dark: true,
            ..Default::default()
        };
        let (_, mut scene) = src.snapshot(ed);
        for (i, l) in scene.iter_mut().enumerate() {
            opts.apply(l, i)
        }
        assert_eq!(ed.get(1).content, "Original");
        assert_eq!(scene[1].content, "変更を保存");
        assert!(export::encode(&scene, 1, "HTML", None).is_ok());
        assert!(src.insert(ed, &opts));
        let root = ed.selected.get().unwrap();
        assert_eq!(ed.get(root).source, Some(0));
        assert_eq!(ed.get(root).w, 320);
        assert_eq!(ed.get(root).radius, 9);
        assert!(ed.get(root).status_id.is_none());
        assert_eq!(ed.get(0).status_id, Some(4));
        assert_eq!(ed.get(root).parent, Some(2));
        assert_eq!(ed.get(root).opacity, ed.get(0).opacity);
        let child = ed.children_of(root)[0];
        assert_eq!(ed.get(child).master_part, Some(1));
        assert_eq!(ed.get(child).x - ed.get(root).x, 110);
        assert_eq!(ed.get(child).content, "変更を保存");
        assert_eq!(ed.get(1).content, "Original");
        ed.history(false);
        assert_eq!(ed.order.get(), [0, 1, 2]);
        ed.history(true);
        assert_eq!(ed.get(child).content, "変更を保存");
    });
    owner.dispose()
}

#[test]
fn trial_matches_only_unique_compatible_properties() {
    let root = Layer::new("Button", 0);
    let mut label = Layer::new("Title", 0);
    label.kind = 4;
    let mut opts = Options::default();
    opts.text.insert(1, "Save".into());
    let before = [root.clone(), label.clone()];
    let after = [root.clone(), Layer::new("Icon", 0), label.clone()];
    opts.retarget(&before, &after);
    assert_eq!(opts.text[&2], "Save");
    opts.retarget(&after, &[root, label.clone(), label]);
    assert!(opts.text.is_empty());
}
