//! Only referenced, type-compatible custom properties become editable variables.
//! Distinct scoped values get distinct identities, even if their CSS names match.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(in crate::import) struct Tokens {
    values: Vec<document::Variable>,
    ids: HashMap<(String, String, String, Option<u64>), u64>,
    names: HashSet<String>,
}

fn reference(s: &str) -> Option<&str> {
    let args = s.strip_prefix("var(")?.strip_suffix(')')?;
    let key = args.split(',').next()?.trim().strip_prefix("--")?;
    (!key.is_empty()
        && key.len() <= 128
        && key
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')))
    .then_some(key)
}

impl Tokens {
    pub(super) fn record(
        &mut self,
        raw: &str,
        vars: &Variables,
        field: &str,
        value: String,
    ) -> Option<u64> {
        let mut key = reference(raw)?;
        let mut path = Vec::new();
        loop {
            let source = vars.get(key)?;
            if path.len() >= 16 || path.contains(&key) {
                return None;
            }
            path.push(key);
            let Some(next) = reference(source) else { break };
            key = next;
        }
        let mut alias = None;
        for key in path.into_iter().rev() {
            let identity = (key.to_owned(), field.to_owned(), value.clone(), alias);
            if let Some(&id) = self.ids.get(&identity) {
                alias = Some(id);
                continue;
            }
            if self.values.len() >= 512 {
                return None;
            }
            let id = self.values.len() as u64 + 1;
            let mut name = key.to_owned();
            if !self.names.insert(name.clone()) {
                name = format!("{key}-{id}");
                while !self.names.insert(name.clone()) {
                    name.push('_')
                }
            }
            self.values.push(document::Variable {
                formula: None,
                id,
                name,
                collection: "CSS".into(),
                group: if field == "Fill" { "Light" } else { field }.into(),
                value: value.clone(),
                alias,
                modes: None,
            });
            self.ids.insert(identity, id);
            alias = Some(id);
        }
        alias
    }

    pub(in crate::import) fn finish(mut self, doc: &mut Document) {
        let mut used = HashSet::new();
        for l in &doc.layers {
            for id in l.bindings.values() {
                let mut next = Some(*id);
                while let Some(id) = next {
                    if !used.insert(id) {
                        break;
                    }
                    next = self.values[id as usize - 1].alias;
                }
            }
        }
        self.values.retain(|v| used.contains(&v.id));
        if !self.values.is_empty() {
            doc.collections.push("CSS".into());
            doc.variables = self.values;
        }
    }
}
