//! Route document and pointer changes to mounted consumers by layer ID.
//! A clip can outlive its parent's visible object, so each observer owns
//! its own signal and unregisters it with the native view.
use super::*;
use std::collections::{HashMap, HashSet};
use ui::element::{Stored, cleanup, effect, stored};

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Input {
    pub hover: bool,
    pub primary: bool,
    pub editing: bool,
    pub vector: bool,
}
type Targets<T> = Stored<HashMap<usize, Vec<Signal<T>>>>;

fn listen<T: Copy + PartialEq + 'static>(targets: Targets<T>, id: usize, value: T) -> Signal<T> {
    let slot = signal(value);
    targets.with(|map| map.entry(id).or_default().push(slot));
    cleanup(move || {
        targets.try_with(|map| {
            if let Some(v) = map.get_mut(&id) {
                v.retain(|s| *s != slot);
                if v.is_empty() {
                    map.remove(&id);
                }
            }
        });
    });
    slot
}

fn inputs(ed: Editor) -> [Option<usize>; 4] {
    [
        ed.ui.hover.get(),
        ed.selected.get(),
        ed.editing.get(),
        ed.vector.get(),
    ]
}
fn state(ids: [Option<usize>; 4], id: usize) -> Input {
    let [hover, primary, editing, vector] = ids.map(|v| v == Some(id));
    Input {
        hover,
        primary,
        editing,
        vector,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Signals {
    document: Targets<u64>,
    input: Targets<Input>,
    selection: Targets<bool>,
}
impl Signals {
    pub fn new(ed: Editor) -> Self {
        let document: Targets<u64> = stored(HashMap::new());
        let input: Targets<Input> = stored(HashMap::new());
        let previous = std::cell::Cell::new(ed.changes.with_untracked(|m| m.serial));
        effect(move || {
            ed.changes.with(|m| {
                let last = previous.replace(m.serial);
                if last == m.serial {
                    return;
                }
                document.with(|map| {
                    let update = |slots: &Vec<Signal<u64>>| {
                        for slot in slots {
                            slot.try_set(m.serial);
                        }
                    };
                    if last.wrapping_add(1) == m.serial {
                        for node in &m.nodes {
                            if let Some(slots) = map.get(&node.id) {
                                update(slots);
                            }
                        }
                    } else {
                        // The owner was suspended across multiple transactions.
                        map.values().for_each(update);
                    }
                });
            });
        });
        let old = std::cell::Cell::new([None; 4]);
        effect(move || {
            let next = inputs(ed);
            let prev = old.replace(next);
            input.with(|map| {
                for (before, after) in prev.into_iter().zip(next) {
                    if before == after {
                        continue;
                    }
                    for id in [before, after].into_iter().flatten() {
                        if let Some(slots) = map.get(&id) {
                            let value = state(next, id);
                            for slot in slots {
                                slot.try_set(value);
                            }
                        }
                    }
                }
            });
        });
        // One set difference per marquee sample, even when thousands of
        // mounted objects stay outside the rectangle.
        let selection: Targets<bool> = stored(HashMap::new());
        let prior = std::cell::RefCell::new(HashSet::new());
        effect(move || {
            let next = ed.marquee.get().unwrap_or_else(|| {
                let mut ids = ed.selection_index.get();
                ids.extend(ed.selected.get());
                ids
            });
            let mut prev = prior.borrow_mut();
            selection.with(|map| {
                for id in prev.symmetric_difference(&next) {
                    if let Some(slots) = map.get(id) {
                        for slot in slots {
                            slot.try_set(next.contains(id));
                        }
                    }
                }
            });
            *prev = next;
        });
        Self {
            document,
            input,
            selection,
        }
    }

    pub fn selected(self, ed: Editor, id: usize) -> Signal<bool> {
        listen(
            self.selection,
            id,
            ui::element::untracked(|| ed.selection_preview(id)),
        )
    }

    pub fn input(self, ed: Editor, id: usize) -> Signal<Input> {
        listen(
            self.input,
            id,
            state(ui::element::untracked(|| inputs(ed)), id),
        )
    }
    pub fn layer(self, id: usize) -> Signal<u64> {
        listen(self.document, id, 0)
    }
}

#[test]
fn routes_edits_and_hover_to_only_the_affected_objects() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, (ed, router, layers, inputs, picks, clip_owner, clip)) =
        ui::element::create_root(move || {
            let ed = Editor::new(None);
            ed.layers.set(vec![Layer::new("item", 0); 2048]);
            ed.order.set((0..2048).collect());
            ed.select(vec![]);
            let router = Signals::new(ed);
            let layers: Vec<_> = (0..2048).map(|i| router.layer(i)).collect();
            let inputs: Vec<_> = (0..2048).map(|i| router.input(ed, i)).collect();
            let picks: Vec<_> = (0..2048).map(|i| router.selected(ed, i)).collect();
            let (clip_owner, clip) = ui::element::create_root(move || router.layer(17));
            (ed, router, layers, inputs, picks, clip_owner, clip)
        });
    {
        let old = ed.layers.with_untracked(|ls| ls[17].clone());
        ed.layers.update(|ls| ls[17].x += 1);
        assert_eq!(layers.iter().filter(|s| s.get_untracked() != 0).count(), 1);
        let stamp = layers[17].get_untracked();
        assert_eq!(clip.get_untracked(), stamp);
        clip_owner.dispose();
        assert_eq!(router.document.with(|m| m[&17].len()), 1);
        ed.layers.update(|ls| ls[17] = old);
        assert_ne!(layers[17].get_untracked(), stamp);
        ed.ui.hover.set(Some(7));
        assert!(inputs[7].get_untracked().hover);
        ed.ui.hover.set(Some(8));
        ed.selected.set(Some(7));
        assert!(inputs[7].get_untracked().primary && !inputs[7].get_untracked().hover);
        assert!(inputs[8].get_untracked().hover);
        assert!(picks[7].get_untracked());
        ed.marquee.set(Some(HashSet::from([8, 9])));
        assert!(!picks[7].get_untracked() && picks[8].get_untracked());
        ed.marquee.set(Some(HashSet::from([9, 10])));
        assert!(!picks[8].get_untracked() && picks[9].get_untracked() && picks[10].get_untracked());
        ed.marquee.set(None);
        assert!(picks[7].get_untracked());
        assert_eq!(picks.iter().filter(|s| s.get_untracked()).count(), 1);
        assert_eq!(
            inputs
                .iter()
                .filter(|s| s.get_untracked() != Input::default())
                .count(),
            2
        );
    }
    owner.dispose();
}
