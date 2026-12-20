//! Resolve links by archive GUID after all pages have been decoded.
use super::*;
use kiwi::Value::{Array, Bool, Enum, Float, Int};
use micron_document::document::{Interaction, Trigger};
use write::{id, obj};

const EVENTS: [(Trigger, &str); 4] = [
    (Trigger::Click, "ON_CLICK"),
    (Trigger::Hover, "ON_HOVER"),
    (Trigger::Press, "ON_PRESS"),
    (Trigger::Drag, "DRAG"),
];

pub(super) fn write(n: &mut kiwi::Fields, l: &Layer, base: usize, next: &mut usize) {
    let Some(target) = l.target else { return };
    let r = l.interaction.clone().unwrap_or_default();
    // Never turn a conditional action into unconditional navigation.
    if r.condition.is_some() || !r.actions.is_empty() {
        return;
    }
    let mut links = vec![];
    for (trigger, event) in EVENTS {
        if !r.events.contains(&trigger) {
            continue;
        }
        let mut action = kiwi::Fields::new();
        action.insert("transitionNodeID", id(base + target));
        action.insert("connectionType", Enum("INTERNAL_NODE"));
        action.insert(
            "navigationType",
            Enum(if r.overlay { "OVERLAY" } else { "NAVIGATE" }),
        );
        if let Some(ms) = r.smart_ms {
            action.insert("transitionType", Enum("SMART_ANIMATE"));
            action.insert("transitionDuration", Float(ms as f32 / 1000.));
            action.insert("easingType", Enum("INOUT_CUBIC"));
        }
        links.push(obj([
            ("id", id(*next)),
            ("event", obj([("interactionType", Enum(event))])),
            ("actions", Array(vec![V::Object(action)])),
            ("isDeleted", Bool(false)),
            ("stateManagementVersion", Int(1)),
        ]));
        *next += 1;
    }
    n.insert("prototypeInteractions", Array(links));
}

pub(super) fn read(n: &V, l: &mut Layer, ids: &HashMap<Id, usize>) {
    for link in field(n, "prototypeInteractions")
        .as_array()
        .into_iter()
        .flatten()
    {
        if flag(link, "isDeleted", false) {
            continue;
        }
        let event = str_at(field(link, "event"), "interactionType");
        let Some((trigger, _)) = EVENTS.into_iter().find(|(_, s)| *s == event) else {
            continue;
        };
        let Some([action]) = field(link, "actions").as_array().map(|v| v.as_slice()) else {
            continue;
        };
        let nav = str_at(action, "navigationType");
        if !matches!(nav, "NAVIGATE" | "OVERLAY" | "") {
            continue;
        }
        let Some(&target) = identifier(field(action, "transitionNodeID"))
            .ok()
            .and_then(|id| ids.get(&id))
        else {
            continue;
        };
        let smart_ms = (str_at(action, "transitionType") == "SMART_ANIMATE").then(|| {
            (num(action, "transitionDuration", 0.3) * 1000.)
                .round()
                .clamp(1., 10000.) as u16
        });
        let overlay = nav == "OVERLAY";
        let current = l.target;
        if let Some(r) = &mut l.interaction {
            if current == Some(target) && r.smart_ms == smart_ms && r.overlay == overlay {
                r.events.insert(trigger);
            }
        } else {
            l.target = Some(target);
            l.interaction = Some(Interaction {
                events: [trigger].into(),
                smart_ms,
                overlay,
                ..Default::default()
            });
        }
    }
}
