use crate::*;
use ui::{Cursor, TouchEvent, TouchPhase};

const LEFT: f32 = 298.;
const CHAT: f32 = 478.; // 420px chat, navigation rail and dividers
const RIGHT: f32 = 240.;

#[derive(Clone, Copy)]
pub struct Panels {
    left: Signal<f32>,
    chat: Signal<f32>,
    right: Signal<f32>,
    pages: Signal<Option<f32>>,
}
impl Panels {
    pub fn new() -> Self {
        Self {
            left: signal(LEFT),
            chat: signal(CHAT),
            right: signal(RIGHT),
            pages: signal(None),
        }
    }
}

impl Editor {
    fn left_pref(self) -> (Signal<f32>, f32) {
        if self.tab.get() == 1 {
            (self.panels.chat, 352.)
        } else {
            (self.panels.left, LEFT)
        }
    }
    // Preserve preferred sizes while the window is temporarily narrower.
    pub fn right_width(self) -> f32 {
        if self.preview.get() || self.tab.get() == 4 {
            return 0.;
        }
        let min_left = if self.minimized.get() {
            0.
        } else {
            self.left_pref().1
        };
        self.panels
            .right
            .get()
            .min((window().width.0 - min_left - 360.).max(RIGHT))
    }
    pub fn left_width(self) -> f32 {
        if self.minimized.get() || self.preview.get() {
            return 0.;
        }
        self.expanded_left_width()
    }
    // Keep child geometry stable while the outer sidebar clip closes.
    pub(crate) fn expanded_left_width(self) -> f32 {
        let (pref, min) = self.left_pref();
        pref.get()
            .min((window().width.0 - self.right_width() - 360.).max(min))
    }
    pub fn canvas_width(self) -> f32 {
        (window().width.0 - self.left_width() - self.right_width()).max(0.)
    }
    pub fn canvas_height(self) -> f32 {
        window().height.0
            - if self.motion.active() && !self.preview.get() {
                self.motion.strip.height()
            } else {
                0.
            }
    }
    pub fn column(self) -> f32 {
        // 1px divider, 16px inset, two 8px gaps, a 24px action and 8px end inset.
        (self.right_width().max(RIGHT) - 65.) / 2.
    }
    pub fn pages_height(self) -> f32 {
        self.panels
            .pages
            .get()
            .unwrap_or_else(|| (8. + 32. * self.pages.with(Vec::len) as f32).min(168.))
            .min((self.canvas_height() - 225.).max(40.))
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Edge {
    Left,
    Right,
    Pages,
}

pub fn handle(ed: Editor, edge: Edge) -> View {
    let vertical = edge == Edge::Pages;
    let start = signal(None::<(f32, f32)>);
    let over = signal(false);
    let mut v = center()
        .absolute()
        .on_mouse_enter(move |_: &MouseEvent| over.set(true))
        .on_mouse_leave(move |_: &MouseEvent| over.set(false))
        .cursor(if vertical {
            Cursor::NsResize
        } else {
            Cursor::EwResize
        });
    v = match edge {
        Edge::Left => v
            .test_id("resize-left")
            .left(move || px(ed.left_width() - 4.))
            .w(px(8.))
            .h_full(),
        Edge::Right => v
            .test_id("resize-right")
            .right(move || px(ed.right_width() - 4.))
            .w(px(8.))
            .h_full(),
        Edge::Pages => v
            .test_id("resize-pages")
            .top(move || px(36. + ed.pages_height()))
            .w_full()
            .h(px(8.)),
    };
    v.child(
        view()
            .when(vertical, |v| v.h(px(2.)).w_full())
            .when(!vertical, |v| v.w(px(2.)).h_full())
            .bg(rgb(BLUE))
            .opacity(move || {
                if over.get() || start.get().is_some() {
                    1.
                } else {
                    0_f32
                }
            })
            .pointer_events(PointerEvents::None),
    )
    .on_press(move |e: &PressEvent| {
        if e.clicks == 2 {
            match edge {
                Edge::Left => {
                    let (pref, min) = ed.left_pref();
                    pref.set(min)
                }
                Edge::Right => ed.panels.right.set(RIGHT),
                Edge::Pages => ed.panels.pages.set(None),
            }
        }
    })
    .on_touch(move |e: &TouchEvent| {
        if e.phase == TouchPhase::Cancel {
            start.set(None);
            return;
        }
        let Some(p) = e.points.first() else { return };
        let x = if vertical { p.page.y.0 } else { p.page.x.0 };
        if e.phase == TouchPhase::Start {
            start.set(Some((
                x,
                match edge {
                    Edge::Left => ed.left_width(),
                    Edge::Right => ed.right_width(),
                    Edge::Pages => ed.pages_height(),
                },
            )));
        } else if let Some((origin, initial)) = start.get() {
            let delta = (x - origin).round();
            if delta != 0. || e.phase == TouchPhase::Move {
                let max = initial + ed.canvas_width() - 360.;
                match edge {
                    Edge::Left => {
                        let (pref, min) = ed.left_pref();
                        pref.set((initial + delta).clamp(min, max.clamp(min, 640.)))
                    }
                    Edge::Right => ed
                        .panels
                        .right
                        .set((initial - delta).clamp(RIGHT, max.clamp(RIGHT, 480.))),
                    Edge::Pages => ed.panels.pages.set(Some(
                        (initial + delta).clamp(40., (ed.canvas_height() - 225.).max(40.)),
                    )),
                }
            }
            if e.phase == TouchPhase::End {
                start.set(None)
            }
        }
    })
}
