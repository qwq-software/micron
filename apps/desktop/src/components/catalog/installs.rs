use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub(super) struct Installs {
    kits: BTreeSet<String>,
    plugins: BTreeMap<String, String>,
    #[serde(default)]
    saved_plugins: BTreeSet<String>,
}
impl Installs {
    pub(super) fn load(configured: bool) -> Self {
        if !configured || cfg!(target_arch = "wasm32") {
            return Self::default();
        }
        settings::directory()
            .and_then(|dir| std::fs::read(dir.join("installed.json")).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
    fn save(&self) -> Option<()> {
        let dir = settings::directory()?;
        std::fs::create_dir_all(&dir).ok()?;
        project::write_atomic(&dir.join("installed.json"), &serde_json::to_vec(self).ok()?).ok()
    }
}

impl Catalog {
    // Return discoverable metadata without copying executable payloads into MCP replies.
    pub fn inspect(self) -> serde_json::Value {
        use serde_json::json;
        let data = self.data.get();
        let tools = data.tools.iter().map(|tool| {
            let Some(plugin) = &tool.plugin else { return json!(tool) };
            json!({
                "name": tool.name, "kind": tool.kind, "category": tool.category,
                "author": tool.author, "price": tool.price, "path": tool.path, "color": tool.color,
                "plugin": {
                    "id": plugin.id, "version": plugin.version,
                    "description": plugin.description, "installed": self.installed(tool)
                }
            })
        }).collect::<Vec<_>>();
        let kits = data
            .kits
            .iter()
            .map(|kit| {
                let mut value = json!(kit);
                value["enabled"] = json!(self.enabled(&kit.name));
                value
            })
            .collect::<Vec<_>>();
        json!({"status":self.status.get(),"items":{"tools":tools,"kits":kits}})
    }
    fn commit(self, state: Installs) -> Result<(), String> {
        if self.configured && !cfg!(target_arch = "wasm32") && state.save().is_none() {
            return Err("Cannot save installation".into());
        }
        self.installs.set(state);
        Ok(())
    }
    fn default_enabled(self) -> bool {
        true
    }
    pub fn enabled(self, name: &str) -> bool {
        self.default_enabled() != self.installs.with(|v| v.kits.contains(name))
    }
    pub fn set_kit(self, name: &str, on: bool) -> Result<(), String> {
        let index = self
            .data
            .with(|d| d.kits.iter().position(|k| k.name == name))
            .ok_or("Unknown library")?;
        let mut state = self.installs.get();
        if on != self.default_enabled() {
            state.kits.insert(name.to_owned());
        } else {
            state.kits.remove(name);
        }
        self.commit(state)?;
        if !on && self.section.get() == Some(index + 1) {
            self.section.set(None);
            self.page.set(None)
        }
        Ok(())
    }
    pub fn plugin_saved(self, t: &Tool) -> bool {
        t.plugin
            .as_ref()
            .is_some_and(|p| self.installs.with(|s| s.saved_plugins.contains(&p.id)))
    }
    pub fn toggle_saved(self, t: &Tool) -> Result<(), String> {
        let plugin = t.plugin.as_ref().ok_or("Missing plugin")?;
        let mut state = self.installs.get();
        if !state.saved_plugins.remove(&plugin.id) {
            state.saved_plugins.insert(plugin.id.clone());
        }
        self.commit(state)
    }
    pub fn installed(self, t: &Tool) -> bool {
        let Some(p) = &t.plugin else { return true };
        self.installs.with(|v| {
            v.plugins
                .get(&p.id)
                .is_some_and(|digest| *digest == t.fingerprint())
        })
    }
    pub fn set_plugin(self, t: &Tool, on: bool) -> Result<(), String> {
        let p = t.plugin.as_ref().ok_or("Not an external plugin")?;
        if !self.data.with(|d| d.tools.contains(t)) {
            return Err("Catalog changed".into());
        }
        let mut state = self.installs.get();
        if on {
            state.plugins.insert(p.id.clone(), t.fingerprint());
        } else {
            state.plugins.remove(&p.id);
        }
        self.commit(state)
    }
    pub fn run_plugin(self, ed: Editor, t: &Tool) -> Result<(), String> {
        if !self.installed(t) {
            return Err("Install plugin first".into());
        }
        let bytes = t
            .plugin
            .as_ref()
            .and_then(|p| p.bytes())
            .ok_or("Invalid plugin")?;
        extensions::prepare(ed, &bytes)
    }
}

#[test]
fn saving_a_plugin_is_independent_of_installation() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let data = decode_catalog(br#"{"kits":[],"tools":[{"name":"Resize","category":"Layout","kind":"Plugin","author":"Test","price":"Free","color":0,"path":"M4 4H20V20H4Z","plugin":{"id":"test.resize","version":"1","description":"Resize","plan":{"api":1,"steps":[{"field":"w","value":67.5}]}}}]}"#).unwrap();
        let catalog = Catalog::new(Some(data));
        let tool = catalog.tool(0).unwrap();
        catalog
            .installs
            .set(serde_json::from_str(r#"{"kits":[],"plugins":{}}"#).unwrap());
        assert!(!catalog.plugin_saved(&tool));
        catalog.toggle_saved(&tool).unwrap();
        assert!(!catalog.installed(&tool));
        let bytes = serde_json::to_vec(&catalog.installs.get()).unwrap();
        catalog
            .installs
            .set(serde_json::from_slice(&bytes).unwrap());
        assert!(catalog.plugin_saved(&tool));
        catalog.set_plugin(&tool, true).unwrap();
        catalog.toggle_saved(&tool).unwrap();
        assert!(!catalog.plugin_saved(&tool));
        assert!(catalog.installed(&tool));
    });
    owner.dispose();
}
