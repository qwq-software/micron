use super::*;
use std::collections::HashSet;

pub const READY: u64 = 4;
pub const DONE: u64 = 6;
pub const LIMIT: usize = 64;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DevelopmentStatus {
    pub id: u64,
    pub name: String,
    pub color: u32,
    pub updated_at: u64,
    pub updated_by: Option<String>,
}
pub fn defaults() -> Vec<DevelopmentStatus> {
    [
        ("Draft", 0x858585),
        ("Designing", 0x1683ea),
        ("In review", 0x9854e8),
        ("Ready for dev", 0x10ad64),
        ("In development", 0xea851c),
        ("Completed", 0x007344),
        ("Deprecated", 0xe5484d),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, color))| DevelopmentStatus {
        id: i as u64 + 1,
        name: name.into(),
        color,
        updated_at: 0,
        updated_by: None,
    })
    .collect()
}
pub fn valid(items: &[DevelopmentStatus]) -> bool {
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    items.len() <= LIMIT
        && items.iter().all(|s| {
            s.id != 0
                && ids.insert(s.id)
                && s.color <= 0xffffff
                && !s.name.is_empty()
                && s.name.trim() == s.name
                && !s.name.chars().any(char::is_control)
                && s.name.len() <= 128
                && names.insert(s.name.to_lowercase())
        })
        && ids.contains(&READY)
        && ids.contains(&DONE)
}
impl Layer {
    pub fn handoff(&self) -> bool {
        matches!(self.status_id, Some(READY | DONE))
    }
    pub fn clear_status(&mut self) {
        self.status_id = None;
        self.dev_updates.clear()
    }
}

#[test]
fn handoff_accepts_only_numeric_status_ids() {
    for id in [READY, DONE] {
        let mut raw = serde_json::to_value(Layer::new("Frame", 0)).unwrap();
        raw["status_id"] = id.into();
        raw["dev_updates"] =
            serde_json::json!([{"status_id":id,"note":"ok","time":23,"revision":vec![0;32]}]);
        let layer: Layer = serde_json::from_value(raw.clone()).unwrap();
        assert!(layer.handoff());
        assert_eq!(layer.dev_updates[0].note, "ok");
        let out = serde_json::to_value(&layer).unwrap();
        assert_eq!(out["status_id"], id);
        assert_eq!(out["dev_updates"][0]["status_id"], id);
        raw["dev_updates"][0]["status_id"] = true.into();
        assert!(serde_json::from_value::<Layer>(raw).is_err());
    }
    let mut old = serde_json::to_value(Layer::new("Frame", 0)).unwrap();
    old["ready_for_dev"] = true.into();
    assert!(serde_json::from_value::<Layer>(old).is_err());
}
