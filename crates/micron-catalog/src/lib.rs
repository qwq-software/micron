use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

pub const EXTERNAL: usize = 12;
fn external() -> usize {
    EXTERNAL
}
fn dynamic_action(n: &usize) -> bool {
    *n >= EXTERNAL
}

#[derive(Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Plugin {
    pub id: String,
    pub version: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wasm: Option<String>,
}
impl Plugin {
    pub fn bytes(&self) -> Option<Vec<u8>> {
        match (&self.plan, &self.wasm) {
            (Some(plan), None) => serde_json::to_vec(plan).ok(),
            (None, Some(encoded)) => STANDARD.decode(encoded).ok(),
            _ => None,
        }
    }
    fn valid(&self) -> bool {
        if self.id.is_empty()
            || self.id.len() > 100
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || self.version.trim().is_empty()
            || self.version.len() > 40
            || self.description.len() > 500
        {
            return false;
        }
        let Some(bytes) = self.bytes() else {
            return false;
        };
        if let Some(plan) = &self.plan {
            bytes.len() <= 65536
                && plan["api"] == 1
                && micron_document::document::steps(plan).is_ok()
        } else {
            micron_plugins::validate(&bytes).is_ok()
        }
    }
}
impl Tool {
    pub fn fingerprint(&self) -> String {
        STANDARD.encode(Sha256::digest(
            serde_json::to_vec(self).expect("serializable tool"),
        ))
    }
}
pub const MAX_BYTES: u64 = 2_000_000;
#[derive(Clone, PartialEq, Deserialize, Serialize)]
pub struct Tool {
    pub name: String,
    pub category: String,
    pub kind: String,
    pub price: String,
    pub author: String,
    #[serde(default = "external", skip_serializing_if = "dynamic_action")]
    pub action: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<Plugin>,
    pub color: u32,
    pub path: String,
}
#[derive(Clone, PartialEq, Deserialize, Serialize)]
pub struct Kit {
    pub name: String,
    pub color: u32,
    pub items: Vec<Asset>,
}
#[derive(Clone, PartialEq, Deserialize, Serialize)]
pub struct Asset {
    #[serde(default)]
    pub category: String,
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub radius: i32,
    pub fill: u32,
    pub label: String,
    pub ink: u32,
}
#[derive(Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct Data {
    pub kits: Vec<Kit>,
    pub tools: Vec<Tool>,
}
pub fn decode_catalog(bytes: &[u8]) -> Option<Data> {
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    let mut data: Data = serde_json::from_slice(bytes).ok()?;
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    let mut kits = HashSet::new();
    if data.kits.len() > 64
        || data.tools.len() > 500
        || data.tools.iter().any(|t| {
            !names.insert(t.name.trim().to_lowercase())
                || t.name.trim().is_empty()
                || t.author.len() > 100
                || t.category.len() > 100
                || t.kind.len() > 48
                || t.price.len() > 48
                || match &t.plugin {
                    Some(p) => {
                        t.action != EXTERNAL
                            || t.kind != "Plugin"
                            || !ids.insert(&p.id)
                            || !p.valid()
                    }
                    None => t.action >= EXTERNAL,
                }
                || t.color > 0xffffff
                || t.name.len() > 100
                || t.path.len() > 1024
                || !t
                    .path
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b" ,.-".contains(&c))
        })
        || data.kits.iter().any(|k| {
            k.name.trim().is_empty()
                || !kits.insert(k.name.trim().to_lowercase())
                || k.color > 0xffffff
                || k.name.len() > 100
                || k.items.len() > 256
                || k.items.iter().any(|a| {
                    !(1..=4096).contains(&a.width)
                        || !(1..=4096).contains(&a.height)
                        || !(0..=2048).contains(&a.radius)
                        || a.fill > 0xffffff
                        || a.ink > 0xffffff
                        || a.category.len() > 100
                        || a.label.len() > 128
                        || a.name.len() > 100
                })
        })
    {
        return None;
    }
    for (i, t) in data.tools.iter_mut().enumerate() {
        if t.plugin.is_some() {
            t.action = EXTERNAL + i
        }
    }
    Some(data)
}
impl Asset {
    pub fn folder(&self) -> &str {
        match self.category.trim() {
            "" => "Components",
            name => name,
        }
    }
}

/// A catalog import replaces matching identities and preserves unrelated libraries.
pub fn merge(mut current: Data, incoming: Data) -> Option<Data> {
    for kit in incoming.kits {
        current
            .kits
            .retain(|k| !k.name.eq_ignore_ascii_case(&kit.name));
        current.kits.push(kit);
    }
    for tool in incoming.tools {
        current.tools.retain(|t| match (&t.plugin, &tool.plugin) {
            (Some(a), Some(b)) => a.id != b.id,
            (None, None) => !t.name.eq_ignore_ascii_case(&tool.name),
            _ => true,
        });
        current.tools.push(tool);
    }
    decode_catalog(&serde_json::to_vec(&current).ok()?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_updates_preserve_other_content_and_change_identity() {
        let package = |value| {
            serde_json::json!({"kits":[],"tools":[{
                "name":"Resize","kind":"Plugin","author":"Test","category":"Layout","price":"Free","color":0,"path":"",
                "plugin":{"id":"test.size","version":"1","description":"Resize","plan":{"api":1,"steps":[{"field":"w","value":value}]}}
            }]})
        };
        let decode = |v: serde_json::Value| decode_catalog(v.to_string().as_bytes());
        let mut first = decode(package(12)).unwrap();
        let key = first.tools[0].fingerprint();
        first.kits.push(Kit {
            name: "Other".into(),
            color: 0,
            items: vec![],
        });
        let updated = merge(first, decode(package(24)).unwrap()).unwrap();
        assert_eq!(updated.kits.len(), 1);
        assert_eq!(updated.tools.len(), 1);
        assert_ne!(key, updated.tools[0].fingerprint());
        assert!(decode(package(-1)).is_none());
        let mut bad = package(24);
        bad["tools"][0]["plugin"]["wasm"] = "AAAA".into();
        assert!(decode(bad).is_none());
        let mut duplicate = package(24);
        let mut second = duplicate["tools"][0].clone();
        second["name"] = "Other".into();
        duplicate["tools"].as_array_mut().unwrap().push(second);
        assert!(decode(duplicate).is_none());
    }
    #[test]
    fn empty_catalog_has_no_installed_content() {
        let data = decode_catalog(br#"{"kits":[],"tools":[]}"#).unwrap();
        assert!(data.kits.is_empty() && data.tools.is_empty());
        assert!(decode_catalog(b"{}").is_none());
    }

    #[test]
    fn enforce_transfer_limit_even_for_valid_json() {
        let mut bytes = br#"{"kits":[],"tools":[]}"#.to_vec();
        bytes.resize(MAX_BYTES as usize, b' ');
        assert!(decode_catalog(&bytes).is_some());
        bytes.push(b' ');
        assert!(decode_catalog(&bytes).is_none());
    }

    #[test]
    fn reject_unsupported_actions_and_unsafe_icon_markup() {
        let mut tool = serde_json::json!({"name":"Tool","category":"","kind":"","price":"","author":"","action":11,"color":0,"path":"M1 2"});
        let valid = |t: &serde_json::Value| {
            decode_catalog(
                serde_json::json!({"kits":[],"tools":[t]})
                    .to_string()
                    .as_bytes(),
            )
            .is_some()
        };
        assert!(valid(&tool));
        tool["action"] = 12.into();
        assert!(!valid(&tool));
        tool["action"] = 0.into();
        tool["path"] = "<svg/>".into();
        assert!(!valid(&tool));
    }
}
