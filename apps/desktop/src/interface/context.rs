use crate::*;
use std::collections::HashSet;
// Visit parents first for clipping, then list frontmost branches first.
fn stack_hits(
    ls: &[Layer],
    order: &[usize],
    x: f64,
    y: f64,
    zoom: f32,
    visibility: layout::CanvasVisibility,
) -> Vec<usize> {
    let mut blocked = vec![false; ls.len()];
    let mut hits = Vec::new();
    for &i in order {
        let l = &ls[i];
        if (!visibility.include_hidden && !l.visible) || l.parent.is_some_and(|p| blocked[p]) {
            blocked[i] = true;
            continue;
        }
        blocked[i] = l.clip && !visibility.ignore_clips && !gestures::drop_hit(l, x, y);
        if gestures::body_hit(l, x, y, zoom) {
            hits.push(i);
        }
    }
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    for i in hits.into_iter().rev() {
        let start = ids.len();
        let mut next = Some(i);
        while let Some(j) = next.filter(|j| seen.insert(*j)) {
            ids.push(j);
            next = ls[j].parent;
        }
        ids[start..].reverse();
    }
    ids
}
#[test]
fn context_stack_tracks_frontmost_branches_and_visible_geometry() {
    let mut ls = vec![Layer::new("item", 0); 4];
    for l in &mut ls {
        l.w = 100;
        l.h = 100;
    }
    ls[1].kind = 7;
    ls[1].clip = true;
    ls[2].parent = Some(1);
    ls[3].visible = false;
    let hits = |ls: &[Layer], x, y| stack_hits(ls, &[0, 1, 2, 3], x, y, 1., Default::default());
    assert_eq!(hits(&ls, 50., 50.), [1, 2, 0]);
    assert_eq!(hits(&ls, 1., 1.), [0]);
    ls[1].filled = false;
    ls[1].stroke = true;
    assert_eq!(hits(&ls, 50., 50.), [1, 2, 0]);
    ls[2].visible = false;
    assert_eq!(hits(&ls, 50., 50.), [0]);
    assert_eq!(hits(&ls, 50., 1.), [1, 0]);
    ls[2].visible = true;
    ls[1].clip = false;
    assert_eq!(hits(&ls, 1., 1.), [1, 2, 0]);
    ls[1].visible = false;
    ls[0].h = 20;
    ls[0].angle = 90;
    assert_eq!(hits(&ls, 50., 45.), [0]);
    assert!(hits(&ls, 1., 1.).is_empty());
}
impl Editor {
    fn transfer(self, to: usize) {
        let ids: HashSet<_> = self.branch().into_iter().collect();
        if ids.is_empty() || to == self.page.get() {
            return;
        }
        self.checkpoint();
        let roots = self.roots();
        self.layers.update(|ls| {
            for (i, l) in ls.iter_mut().enumerate() {
                if ids.contains(&i) {
                    l.page = to;
                    if l.parent.is_some_and(|p| !ids.contains(&p)) {
                        l.parent = None;
                    }
                }
                if l.target
                    .is_some_and(|j| ids.contains(&j) != ids.contains(&i))
                {
                    l.target = None
                }
            }
        });
        self.select(vec![]);
        self.relayout(None);
        self.switch(to);
        self.select(roots);
        self.relayout(None);
        self.fit_selection();
    }
    fn stack_at(self) -> Vec<usize> {
        let (x, y) = self.cursor.get();
        let (x, y) = self.world_precise(x, y);
        let order = self.page_ids();
        self.layers.with(|ls| {
            stack_hits(
                ls,
                &order,
                x as f64,
                y as f64,
                self.zoom_factor(),
                self.canvas_visibility(),
            )
        })
    }
}
fn sub(ed: Editor, name: &str) -> View {
    let close = move || ed.popup.set("");
    if name == "Select layer" || name == "Move to page" {
        let pick = name == "Select layer";
        let entries = if pick {
            ed.stack_at()
        } else {
            (0..ed.pages.with(Vec::len)).collect()
        };
        let height = (entries.len() as f32 * 24.).min(window().height.0 - 40.);
        return chrome::dark(282.).child(scroll().h(px(height)).child(view().children(
            entries.into_iter().map(move |i| {
                let (title, selected, symbol, locked) = if pick {
                    let layer = ed.get(i);
                    let symbol = sidebar::stack_icon(&layer);
                    let locked = layer.locked || ed.ancestors_match(i, |_, l| l.locked);
                    (layer.name.clone(), ed.contains(i), symbol, locked)
                } else {
                    (
                        ed.pages.with(|p| p[i].clone()),
                        ed.page.get() == i,
                        center()
                            .w(px(16.))
                            .child(icon(glyph!("file"), 14., 0xbcbcbc)),
                        false,
                    )
                };
                row()
                    .on_mouse_enter(move |_: &MouseEvent| {
                        if pick {
                            ed.ui.hover.set(Some(i))
                        }
                    })
                    .on_mouse_leave(move |_: &MouseEvent| ed.ui.hover.set(None))
                    .test_id(&format!(
                        "{}-{i}",
                        if pick { "select-stack" } else { "transfer" }
                    ))
                    .h(px(24.))
                    .rounded(px(5.))
                    .gap(px(7.))
                    .px(px(6.))
                    .hover(|s| s.bg(rgb(MENU_ACTIVE)))
                    .on_press(move || {
                        close();
                        if pick {
                            ed.ui.hover.set(None);
                            ed.reveal_layer(i);
                            ed.select(vec![i]);
                        } else {
                            ed.transfer(i)
                        }
                    })
                    .child(icon(glyph!("check"), 14., PAPER).opacity(if selected {
                        1.
                    } else {
                        0.
                    }))
                    .child(symbol)
                    .child(
                        text(title)
                            .number_of_lines(1)
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(rgb(PAPER)),
                    )
                    .when(locked, |v| v.child(icon(glyph!("lock"), 14., 0xbcbcbc)))
            }),
        )));
    }
    let items: &[&'static str] = match name {
        "Copy/Paste as" => &[
            "Copy as SVG",
            "Copy as CSS",
            "Copy properties",
            "Paste properties",
            "Paste",
        ],
        "More layout options" => &[
            "Suggest auto layout",
            "Remove all auto layout",
            "Horizontal",
            "Vertical",
            "Grid",
        ],
        "Main component" => &["Create instance", "Component configuration"],
        _ => &[],
    };
    chrome::dark(if name == "More layout options" {
        272.
    } else {
        190.
    })
    .children(items.iter().map(move |&s| {
        chrome::entry(s).on_press(move || {
            close();
            run(ed, s)
        })
    }))
}
pub(crate) fn run(ed: Editor, s: &'static str) {
    match s {
        "Combine as variants" => variants::combine(ed),
        "Copy" => ed.copy_selection(),
        "Paste here" => ed.paste_at(false),
        "Paste to replace" => ed.paste_at(true),
        "Paste" => ed.paste(false),
        "Copy as SVG" => export::copy(ed),
        "Copy as CSS" => menu::copy_css(ed),
        "Duplicate" => ed.paste(true),
        "Rename" => menu::rename::start(ed),
        "Group selection" => ed.group(true),
        "Ungroup" => ed.group(false),
        "Frame selection" => ed.wrap_frame(false),
        "Wrap in new section" => ed.wrap_frame(true),
        "Wrap with transform" => ed.wrap_transform(false),
        "Apply transforms to selection" => {
            if let Some(i) = ed.selected.get()
                && let Err(msg) = ed.apply_repeat(i)
            {
                ed.notify(msg)
            }
        }
        "Flatten" | "Use as mask" => boolean::apply(ed, s),
        "Outline stroke" => boolean::outline_stroke(ed),
        "Convert to section" => {
            if can_convert(ed) {
                ed.mutate(|l| {
                    l.kind = 5;
                    l.clip = false;
                    l.radius = 0;
                    l.style.corners = None;
                    l.flow = 0;
                    l.style.container = false;
                })
            }
        }
        "Convert to frame" => ed.mutate(|l| {
            if l.kind == 5 {
                l.kind = 1;
                l.clear_status();
                l.clip = true;
            }
        }),
        "Suggest auto layout" => ed.auto_layout(),
        "Remove all auto layout" => {
            let ids = ed.branch();
            if let Err(msg) = ed.layer_transaction(ed.snapshot(), || {
                for i in ids.into_iter().rev() {
                    let l = ed.get(i);
                    if l.style.container
                        && !l.locked
                        && !l.instance
                        && !ed.ancestors_match(i, |_, p| p.locked || p.instance)
                    {
                        ed.apply_layout(i, 0, l.gap, None)
                    }
                }
            }) {
                ed.notify(msg)
            }
        }
        "Lock/Unlock" => ed.lock(),
        "Show/Hide" => ed.toggle_visibility(),
        "Delete" => ed.remove(),
        "Add auto layout" => ed.auto_layout(),
        "Horizontal" => ed.layout(2, 8),
        "Vertical" => ed.layout(1, 8),
        "Grid" => ed.layout(3, 8),
        "Remove auto layout" => ed.layout(0, 0),
        "Zoom to selection" => ed.fit_selection(),
        "Create instance" => {
            if let Some(i) = ed.selected.get() {
                let mut l = ed.get(i);
                l.source = Some(i);
                library::insert(ed, l)
            }
        }
        "Component configuration" => ed.popup.set(s),
        "Inspect CSS" => toolbar::mode(ed, 3),
        "Undo" => ed.history(false),
        "Redo" => ed.history(true),
        _ => chrome::run(ed, s),
    }
}
pub(crate) fn shortcut(key: &str, mac: bool) -> String {
    if mac {
        return key.into();
    }
    if key == "⌫" {
        return "Del".into();
    }
    let mut out = String::new();
    for (symbol, prefix) in [
        ('⌃', "Ctrl+"),
        ('⌘', "Ctrl+"),
        ('⌥', "Alt+"),
        ('⇧', "Shift+"),
    ] {
        if key.contains(symbol) {
            out.push_str(prefix);
        }
    }
    out.push_str(key.trim_start_matches(['⌃', '⌘', '⌥', '⇧']));
    out
}
#[test]
fn menu_shortcuts_follow_platform() {
    assert_eq!(shortcut("⇧⌘R", false), "Ctrl+Shift+R");
    assert_eq!(shortcut("⌥⌘G", false), "Ctrl+Alt+G");
    assert_eq!(shortcut("⇧⌘R", true), "⇧⌘R");
    assert_eq!(shortcut("⌫", false), "Del");
}
fn can_convert(ed: Editor) -> bool {
    ed.others.with(Vec::is_empty)
        && ed.selected.get().is_some_and(|i| {
            let l = ed.get(i);
            l.kind == 1
                && !l.is_group
                && !l.component
                && !l.instance
                && !l.locked
                && l.style.contours.is_none()
                && l.parent.is_none_or(|p| ed.get(p).kind == 5)
        })
}
pub fn menu(ed: Editor) -> View {
    let open = signal(("", 0_f32));
    let (x, y) = ed.cursor.get();
    let w = 264.;
    let x = x.clamp(6., (window().width.0 - w - 6.).max(6.));
    let mut rows = vec![
        ("Copy", "⌘C"),
        ("Paste here", ""),
        ("Paste to replace", "⇧⌘R"),
        ("Copy/Paste as", ">"),
        ("", ""),
        ("Select layer", ">"),
        ("Move to page", ">"),
        ("Bring forward", "⌘]"),
        ("Bring to front", "]"),
        ("Send backward", "⌘["),
        ("Send to back", "["),
        ("", ""),
        ("Convert to section", ""),
        ("Convert to frame", ""),
        ("Group selection", "⌘G"),
        ("Frame selection", "⌥⌘G"),
        ("Wrap in new section", ""),
        ("Ungroup", "⌘⌫"),
        ("Flatten", "⌥⇧F"),
        ("Wrap with transform", ""),
        ("Apply transforms to selection", ""),
        ("Outline stroke", "⌥⌘O"),
        (
            "Use as mask",
            if ui::element::os() == ui::platform::Os::MacOs {
                "⌃⌘M"
            } else {
                "⌥⌘M"
            },
        ),
        ("", ""),
        if ed.ids().into_iter().any(|i| {
            let l = ed.get(i);
            l.style.container && !l.locked
        }) {
            ("Remove auto layout", "⌥⇧A")
        } else {
            ("Add auto layout", "⇧A")
        },
        ("More layout options", ">"),
    ];
    let roots = ed.roots();
    let single = match roots.as_slice() {
        [i] => Some(ed.get(*i)),
        _ => None,
    };
    let sections = roots.iter().any(|&i| ed.get(i).kind == 5);
    let region = sections
        || roots
            .iter()
            .any(|&i| ed.get(i).kind == document::SLICE_KIND);
    rows.retain(|(name, _)| match *name {
        "Convert to section" => can_convert(ed),
        "Convert to frame" => {
            single.as_ref().is_some_and(|l| l.kind == 5 && !l.locked)
                && !ed
                    .selected
                    .get()
                    .is_some_and(|i| ed.children_of(i).into_iter().any(|j| ed.get(j).kind == 5))
        }
        "Wrap in new section" => roots
            .iter()
            .all(|&i| ed.get(i).parent.is_none_or(|p| ed.get(p).kind == 5)),
        "Apply transforms to selection" => single.as_ref().is_some_and(|l| l.repeat.is_some()),
        "Wrap with transform" => {
            !region && !ed.branch().iter().any(|&i| ed.get(i).repeat.is_some())
        }
        "Group selection" | "Frame selection" => !sections,
        "Flatten"
        | "Outline stroke"
        | "Use as mask"
        | "Add auto layout"
        | "More layout options" => !region,
        _ => true,
    });
    rows.push(("", ""));
    if !ed.can_ungroup() {
        rows.retain(|(label, _)| *label != "Ungroup");
    }
    if variants::eligible(ed) {
        rows.push(("Combine as variants", ""))
    }
    if ed.selected.get().is_some_and(|i| {
        let l = ed.get(i);
        l.component && !l.instance
    }) {
        rows.push(("Main component", ">"))
    } else {
        if !region {
            rows.push(("Create component", "⌥⌘K"))
        }
    }
    rows.extend([
        ("Inspect CSS", ""),
        ("", ""),
        ("Show/Hide", "⇧⌘H"),
        ("Lock/Unlock", "⇧⌘L"),
        ("", ""),
        ("Flip horizontal", "⇧H"),
        ("Flip vertical", "⇧V"),
        ("", ""),
        ("Duplicate", "⌘D"),
        ("Rename", "⌘R"),
        ("Zoom to selection", "⇧2"),
        ("Delete", "⌫"),
        ("Undo", "⌘Z"),
        ("Redo", "⇧⌘Z"),
    ]);
    if ed.selected.get().is_none() {
        rows = vec![
            ("Paste here", ""),
            ("Select all", "⌘A"),
            ("Zoom to fit", "⇧1"),
            ("", ""),
            ("Undo", "⌘Z"),
            ("Redo", "⇧⌘Z"),
        ];
        if !ed.stack_at().is_empty() {
            rows.insert(1, ("Select layer", ">"));
        }
    }
    rows.retain(|(s, _)| chrome::available(ed, s));
    rows.dedup_by(|a, b| a.0.is_empty() && b.0.is_empty());
    let height = rows
        .iter()
        .map(|(s, _)| if s.is_empty() { 17. } else { 24. })
        .sum::<f32>()
        .min((window().height.0 - 28.).max(0.));
    let y = y.clamp(6., (window().height.0 - height - 22.).max(6.));
    let body = view().children(rows.into_iter().map(move |(s, key)| {
        if s.is_empty() {
            return view()
                .h(px(17.))
                .justify_center()
                .child(divider().bg(rgb(0x404040)));
        }
        let show = move |py: f32| open.set((if key == ">" { s } else { "" }, py - 20.));
        let title = if s == "Rename" && !ed.others.with(Vec::is_empty) {
            "Rename layers"
        } else {
            s
        };
        chrome::entry(title)
            .test_id(&format!("context-{s}"))
            .bg(move || {
                rgb(if open.get().0 == s {
                    MENU_ACTIVE
                } else {
                    MENU_BG
                })
            })
            .on_mouse_enter(move |e: &MouseEvent| show(e.page_position.y.0 - e.position.y.0 + 12.))
            .on_press(move |e: &PressEvent| {
                if key == ">" {
                    show(e.page_position.y.0)
                } else {
                    ed.popup.set("");
                    run(ed, s)
                }
            })
            .when(key == ">", |v| {
                v.child(icon(glyph!("chevron-right"), 12., PAPER))
            })
            .when(key != ">", |v| {
                v.child(
                    text(shortcut(key, ui::element::os() == ui::platform::Os::MacOs))
                        .text_size(px(10.))
                        .text_color(rgb(0xbcbcbc)),
                )
            })
    }));
    view()
        .absolute()
        .w_full()
        .h_full()
        .pointer_events(PointerEvents::BoxNone)
        .child(
            chrome::dark(w)
                .absolute()
                .left(px(x))
                .top(px(y))
                .child(scroll().h(px(height)).child(body)),
        )
        .child(dynamic(move || {
            let (name, top) = open.get();
            if name.is_empty() {
                return view().absolute();
            }
            let width = if name == "More layout options" {
                272.
            } else if matches!(name, "Select layer" | "Move to page") {
                282.
            } else {
                190.
            };
            let n = match name {
                "Select layer" => ed.stack_at().len(),
                "Move to page" => ed.pages.with(Vec::len),
                "More layout options" | "Copy/Paste as" => 5,
                _ => 4,
            };
            sub(ed, name)
                .absolute()
                .left(px(if x + w + width + 10. > window().width.0 {
                    (x - width - 4.).max(6.)
                } else {
                    x + w + 4.
                }))
                .top(px(top.clamp(
                    6.,
                    (window().height.0 - 22. - 24. * n as f32).max(6.),
                )))
        }))
}
