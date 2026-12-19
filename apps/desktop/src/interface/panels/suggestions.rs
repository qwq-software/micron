use super::*;
use document::CanvasSheet;

type Card = (&'static str, &'static str, &'static [&'static str]);
const DESIGN: Card = (
    "Generate designs",
    glyph!("nav-agents"),
    &[
        "Create frame",
        "Create an icon",
        "Adapt for mobile or desktop",
    ],
);
const LAYOUT: Card = (
    "Balance the layout",
    glyph!("chat-wand"),
    &[
        "Check spacing and alignment",
        "Add auto layout",
        "Adapt for mobile or desktop",
    ],
);
const REVIEW: Card = (
    "Review design",
    glyph!("nav-tools"),
    &["Improve contrast", "Check spacing and alignment"],
);
const ORGANIZE: Card = (
    "Layers",
    glyph!("chat-shapes"),
    &["Name layers by purpose", "Group selection"],
);
const COPY: Card = (
    "Edit content",
    glyph!("tool-spec"),
    &["Shorten text", "Translate to English"],
);
const PATH: Card = (
    "Refine the stroke",
    glyph!("chat-wand"),
    &["Suggest a stroke weight", "Improve contrast"],
);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Guide {
    pub(super) title: &'static str,
    pub(super) cards: &'static [Card],
}
fn guide(title: &'static str, cards: &'static [Card]) -> Guide {
    Guide { title, cards }
}
const HTML: Guide = Guide {
    title: "HTML + CSS",
    cards: &[(
        "Responsive layout",
        glyph!("code"),
        &[
            "Sketch an HTML + CSS card",
            "Write a fluid CSS grid",
            "Style keyboard focus",
        ],
    )],
};
const SHADER: Guide = Guide {
    title: "Shader",
    cards: &[(
        "Light and motion",
        glyph!("braces"),
        &[
            "Write a WGSL gradient",
            "Animate a glow in WGSL",
            "Smooth edges in WGSL",
        ],
    )],
};
pub(super) const START: Guide = Guide {
    title: "What’s next?",
    cards: &[
        DESIGN,
        (
            "Choose a starting point",
            glyph!("code"),
            &["Sketch an HTML + CSS card", "Write a WGSL gradient"],
        ),
        REVIEW,
    ],
};
fn spec() -> Guide {
    guide(
        "Spec",
        &[
            (
                "Plan the spec",
                glyph!("tool-spec"),
                &["Outline goals and constraints", "Draft a user journey"],
            ),
            (
                "Define success",
                glyph!("nav-tools"),
                &["List edge cases", "Write acceptance tests"],
            ),
            COPY,
        ],
    )
}
fn for_layer(l: &Layer) -> Guide {
    match &l.style.sheet {
        Some(CanvasSheet::Spec(_)) => spec(),
        Some(CanvasSheet::Code(s)) if s.is_empty() => guide(
            "Code",
            &[(
                "Choose a starting point",
                glyph!("code"),
                &["Sketch an HTML + CSS card", "Write a WGSL gradient"],
            )],
        ),
        Some(CanvasSheet::Code(_)) => HTML,
        Some(CanvasSheet::Wgsl(_)) => SHADER,
        None if l.component || l.instance => guide(
            "Component",
            &[
                (
                    "Review design",
                    glyph!("components"),
                    &[
                        "Fill in missing states",
                        "Check spacing and alignment",
                        "Improve contrast",
                    ],
                ),
                LAYOUT,
            ],
        ),
        None if l.style.bitmap.is_some() => guide(
            if l.style.bitmap.as_ref().is_some_and(|b| b.video.is_some()) {
                "Video"
            } else {
                "Image"
            },
            &[
                (
                    "Plan the crop",
                    glyph!("chat-shapes"),
                    &["Suggest aspect ratios", "Adapt for mobile or desktop"],
                ),
                REVIEW,
            ],
        ),
        None if l.is_group => guide("Group", &[LAYOUT, ORGANIZE, REVIEW]),
        None => match l.kind {
            1 => guide("Frame", &[LAYOUT, DESIGN, REVIEW]),
            4 => guide("Text", &[COPY, REVIEW]),
            5 => guide(
                "Section",
                &[
                    (
                        "Layers",
                        glyph!("chat-shapes"),
                        &["Name layers by purpose", "Check spacing and alignment"],
                    ),
                    REVIEW,
                ],
            ),
            3 | 9 | 10 | 14 | 15 => guide(document::TOOLS[l.kind], &[PATH, DESIGN]),
            16 => guide(
                "Slice",
                &[(
                    "Export",
                    glyph!("nav-tools"),
                    &["Suggest aspect ratios", "Check spacing and alignment"],
                )],
            ),
            _ => guide(
                "Shape",
                &[
                    (
                        "Refine the shape",
                        glyph!("chat-shapes"),
                        &["Suggest a fill palette", "Improve contrast"],
                    ),
                    PATH,
                    DESIGN,
                ],
            ),
        },
    }
}

pub(super) fn current(ed: Editor, workspace: Option<editor::sheets::Format>) -> Guide {
    if ed.settings.chat.detached.get() {
        return START;
    }
    if let Some(format) = workspace {
        use editor::sheets::Format;
        return match format {
            Format::Wgsl => SHADER,
            Format::Html => HTML,
            Format::Markdown => spec(),
        };
    }
    if ed.ui.prototype.get() {
        return guide("Prototype", &[]);
    }
    if !ed.others.with(Vec::is_empty) {
        return guide(
            "Selection",
            &[
                (
                    "Balance the layout",
                    glyph!("chat-wand"),
                    &[
                        "Align left",
                        "Distribute horizontally",
                        "Distribute vertically",
                        "Add auto layout",
                    ],
                ),
                ORGANIZE,
                REVIEW,
            ],
        );
    }
    ed.selected
        .get()
        .and_then(|i| ed.layers.with(|ls| ls.get(i).map(for_layer)))
        .unwrap_or(START)
}

#[test]
fn selection_drives_the_suggestion_groups() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut frame = Layer::new("A", 0);
        frame.kind = 1;
        let mut text = Layer::new("B", 0);
        text.kind = 4;
        ed.layers.set(vec![frame, text]);
        ed.order.set(vec![0, 1]);
        ed.select(vec![0]);
        assert_eq!(current(ed, None).title, "Frame");
        ed.select(vec![1]);
        assert_eq!(current(ed, None).cards[0].0, "Edit content");
        ed.select(vec![0, 1]);
        assert_eq!(current(ed, None).title, "Selection");
        ed.select(vec![]);
        assert_eq!(current(ed, None).title, START.title);
    });
    owner.dispose();
}
