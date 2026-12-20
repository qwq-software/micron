//! Only design defaults belong here. Preview values never enter the document.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BehaviorKind {
    Button,
    Input,
    Checkbox,
    Switch,
    Radio,
    Slider,
    Tabs,
    Select,
    Dialog,
    Tooltip,
    Accordion,
    ScrollArea,
}
impl BehaviorKind {
    pub const ALL: [Self; 12] = [
        Self::Button,
        Self::Input,
        Self::Checkbox,
        Self::Switch,
        Self::Radio,
        Self::Slider,
        Self::Tabs,
        Self::Select,
        Self::Dialog,
        Self::Tooltip,
        Self::Accordion,
        Self::ScrollArea,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Button => "Button",
            Self::Input => "Input",
            Self::Checkbox => "Checkbox",
            Self::Switch => "Switch",
            Self::Radio => "Radio",
            Self::Slider => "Slider",
            Self::Tabs => "Tabs",
            Self::Select => "Select",
            Self::Dialog => "Dialog",
            Self::Tooltip => "Tooltip",
            Self::Accordion => "Accordion",
            Self::ScrollArea => "Scroll area",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentBehavior {
    pub kind: BehaviorKind,
    pub disabled: bool,
    pub required: bool,
    pub initial: String,
    pub group: String,
    pub step: u8,
    /// Ordered child names. An empty list uses visible children in document order.
    pub slots: Vec<String>,
}
impl ComponentBehavior {
    pub fn new(kind: BehaviorKind) -> Self {
        Self {
            kind,
            disabled: false,
            required: false,
            initial: String::new(),
            group: String::new(),
            step: 1,
            slots: Vec::new(),
        }
    }
    pub fn valid(&self) -> bool {
        (self.initial.is_empty()
            || match self.kind {
                BehaviorKind::Slider => self.initial.parse::<u8>().is_ok_and(|n| n <= 100),
                BehaviorKind::Checkbox if self.initial == "mixed" => true,
                BehaviorKind::Checkbox | BehaviorKind::Radio | BehaviorKind::Switch => matches!(
                    self.initial.as_str(),
                    "true" | "false" | "on" | "off" | "1" | "0"
                ),
                _ => true,
            })
            && self.initial.len() <= 4096
            && self.group.len() <= 256
            && (1..=100).contains(&self.step)
            && self.slots.len() <= 128
            && self.slots.iter().all(|s| !s.is_empty() && s.len() <= 256)
    }
}
