//! Bounded token expressions. References are resolved once at edit time.
use super::Variable;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Operand {
    Ref(u64),
    Scalar(i32),
    Color(u32),
    Millis(i32),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Formula {
    Add(Operand, Operand),
    Sub(Operand, Operand),
    Mul(Operand, Operand),
    Div(Operand, Operand),
    Mix(Operand, Operand, u8),
}
#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Number,
    Color,
    Time,
    Easing,
}
fn kind(v: &Variable) -> Kind {
    match v.property() {
        "Fill" => Kind::Color,
        "Duration" => Kind::Time,
        "Easing" => Kind::Easing,
        _ => Kind::Number,
    }
}
pub const EASINGS: [&str; 5] = ["linear", "ease", "ease-in", "ease-out", "ease-in-out"];
fn lookup(vars: &[Variable], s: &str) -> Option<u64> {
    let s = s.trim().trim_matches(['{', '}']);
    let mut matches = vars.iter().filter(|v| {
        s == format!("{}/{}", v.group, v.name)
            || s == format!("{}.{}", v.group, v.name)
            || s == v.name
            || s == format!("{}/{}/{}", v.collection, v.group, v.name)
    });
    let id = matches.next()?.id;
    matches.next().is_none().then_some(id)
}
fn operand(vars: &[Variable], s: &str) -> Option<Operand> {
    let s = s.trim();
    if s == "black" {
        return Some(Operand::Color(0));
    }
    if s == "white" {
        return Some(Operand::Color(0xffffff));
    }
    if let Some(hex) = s.strip_prefix('#').filter(|v| v.len() == 6) {
        return Some(Operand::Color(u32::from_str_radix(hex, 16).ok()?));
    }
    if let Some(n) = s.strip_suffix("ms").and_then(|v| v.parse().ok()) {
        return Some(Operand::Millis(n));
    }
    if let Ok(n) = s.parse() {
        return Some(Operand::Scalar(n));
    }
    lookup(vars, s).map(Operand::Ref)
}
impl Formula {
    pub fn parse(vars: &[Variable], s: &str) -> Option<Self> {
        let s = s.trim();
        if let Some(body) = s.strip_prefix("mix(").and_then(|s| s.strip_suffix(')')) {
            let mut args = body.split(',');
            let a = operand(vars, args.next()?)?;
            let b = operand(vars, args.next()?)?;
            let p = args.next()?.trim().strip_suffix('%')?.parse().ok()?;
            return (args.next().is_none() && p <= 100).then_some(Self::Mix(a, b, p));
        }
        for op in [" * ", " + ", " - ", " / ", "*", "+", "-", "/"] {
            for (at, _) in s.match_indices(op) {
                if let (Some(a), Some(b)) =
                    (operand(vars, &s[..at]), operand(vars, &s[at + op.len()..]))
                {
                    return Some(match op.trim() {
                        "*" => Self::Mul(a, b),
                        "+" => Self::Add(a, b),
                        "-" => Self::Sub(a, b),
                        _ => Self::Div(a, b),
                    });
                }
            }
        }
        None
    }
    fn parts(&self) -> (&Operand, &Operand, &str) {
        match self {
            Self::Add(a, b) => (a, b, "+"),
            Self::Sub(a, b) => (a, b, "-"),
            Self::Mul(a, b) => (a, b, "*"),
            Self::Div(a, b) => (a, b, "/"),
            Self::Mix(a, b, _) => (a, b, "mix"),
        }
    }
    pub fn remap(&mut self, map: impl Fn(u64) -> u64) {
        let (a, b) = match self {
            Self::Add(a, b)
            | Self::Sub(a, b)
            | Self::Mul(a, b)
            | Self::Div(a, b)
            | Self::Mix(a, b, _) => (a, b),
        };
        for x in [a, b] {
            if let Operand::Ref(id) = x {
                *id = map(*id)
            }
        }
    }
    pub fn references(&self) -> impl Iterator<Item = u64> + use<> {
        let (a, b, _) = self.parts();
        [a, b]
            .map(|x| match x {
                Operand::Ref(id) => Some(*id),
                _ => None,
            })
            .into_iter()
            .flatten()
    }
    pub fn display(&self, vars: &[Variable]) -> String {
        let fmt = |v: &Operand| match v {
            Operand::Ref(id) => vars
                .iter()
                .find(|x| x.id == *id)
                .map(|x| format!("{}/{}", x.group, x.name))
                .unwrap_or_default(),
            Operand::Color(n) => format!("#{n:06X}"),
            Operand::Scalar(n) => n.to_string(),
            Operand::Millis(n) => format!("{n}ms"),
        };
        let (a, b, op) = self.parts();
        let (a, b) = (fmt(a), fmt(b));
        if let Self::Mix(_, _, p) = self {
            format!("=mix({a}, {b}, {p}%)")
        } else {
            format!("={a} {op} {b}")
        }
    }
    fn eval(
        &self,
        vars: &[Variable],
        index: &HashMap<u64, usize>,
        mode: Option<&str>,
        target: Kind,
    ) -> Option<String> {
        let get = |x: &Operand| {
            Some(match x {
                Operand::Ref(id) => {
                    let v = &vars[*index.get(id)?];
                    let s = v.value_in_mode(mode);
                    let k = kind(v);
                    (
                        k,
                        if k == Kind::Color {
                            i32::from_str_radix(s, 16).ok()?
                        } else {
                            s.parse().ok()?
                        },
                    )
                }
                Operand::Color(c) if *c <= 0xffffff => (Kind::Color, *c as i32),
                Operand::Millis(n) => (Kind::Time, *n),
                Operand::Scalar(n) => (Kind::Number, *n),
                _ => return None,
            })
        };
        let (a, b, op) = self.parts();
        let (ka, a) = get(a)?;
        let (kb, b) = get(b)?;
        if let Self::Mix(_, _, p) = self {
            if *p > 100 || target != Kind::Color || ka != target || kb != target {
                return None;
            }
            let p = *p as i32;
            let mut c = 0;
            for i in [0, 8, 16] {
                c |= ((((a >> i) & 255) * (100 - p) + ((b >> i) & 255) * p + 50) / 100) << i
            }
            return Some(format!("{c:06X}"));
        }
        if matches!(target, Kind::Color | Kind::Easing) || ka != target {
            return None;
        }
        let n = match op {
            "+" if kb == target => a.checked_add(b)?,
            "-" if kb == target => a.checked_sub(b)?,
            "*" if kb == Kind::Number => a.checked_mul(b)?,
            "/" if kb == Kind::Number && a.checked_rem(b)? == 0 => a.checked_div(b)?,
            _ => return None,
        };
        (0..=10000).contains(&n).then(|| n.to_string())
    }
}
impl Variable {
    pub fn same_value_type(&self, other: &Self) -> bool {
        kind(self) == kind(other)
    }

    pub fn dependencies(&self) -> impl Iterator<Item = u64> + '_ {
        self.alias
            .into_iter()
            .chain(
                self.modes
                    .iter()
                    .flat_map(|m| m.other.values().filter_map(|e| e.1)),
            )
            .chain(self.formula.iter().flat_map(Formula::references))
    }
}
fn calculate(
    vs: &mut [Variable],
    mode: Option<&str>,
    root: Option<u64>,
    index: &HashMap<u64, usize>,
) -> Option<()> {
    let mut next = vec![Vec::new(); vs.len()];
    let mut degree = vec![0usize; vs.len()];
    let mut aliases = vec![None; vs.len()];
    let mut ready = VecDeque::new();
    for (n, v) in vs.iter().enumerate() {
        let alias = match mode {
            None => v.alias,
            Some(m) => v.modes.as_ref()?.other.get(m)?.1,
        };
        if alias.is_some() && v.formula.is_some() {
            return None;
        }
        aliases[n] = alias;
        for id in alias
            .into_iter()
            .chain(v.formula.iter().flat_map(Formula::references))
        {
            let parent = *index.get(&id)?;
            if alias.is_some() && kind(&vs[parent]) != kind(v) {
                return None;
            }
            next[parent].push(n);
            degree[n] += 1;
        }
        if degree[n] == 0 {
            ready.push_back(n)
        }
    }
    let mut dirty = vec![root.is_none(); vs.len()];
    let mut visited = 0;
    while let Some(i) = ready.pop_front() {
        visited += 1;
        if dirty[i] || Some(vs[i].id) == root {
            let v = &vs[i];
            let value = if let Some(id) = aliases[i] {
                Some(vs[index[&id]].value_in_mode(mode).to_owned())
            } else if let Some(f) = &v.formula {
                Some(f.eval(vs, index, mode, kind(v))?)
            } else {
                let s = v.value_in_mode(mode);
                if (kind(v) == Kind::Time && !s.parse::<u32>().is_ok_and(|n| n <= 10000))
                    || (kind(v) == Kind::Easing && !EASINGS.contains(&s))
                {
                    return None;
                }
                None
            };
            if let Some(value) = value {
                match mode {
                    None => vs[i].value = value,
                    Some(m) => vs[i].modes.as_mut()?.other.get_mut(m)?.0 = value,
                }
            }
            for &child in &next[i] {
                dirty[child] = true
            }
        }
        for &child in &next[i] {
            degree[child] -= 1;
            if degree[child] == 0 {
                ready.push_back(child)
            }
        }
    }
    (visited == vs.len()).then_some(())
}
pub fn update_dependents(vs: &mut [Variable], id: u64) -> bool {
    solve(vs, Some(id)).is_some()
}
pub(super) fn solve(vs: &mut [Variable], root: Option<u64>) -> Option<()> {
    let index: HashMap<_, _> = vs.iter().enumerate().map(|(i, v)| (v.id, i)).collect();
    if index.len() != vs.len() {
        return None;
    }
    calculate(vs, None, root, &index)?;
    if let Some(m) = vs.first().and_then(|v| v.modes.as_ref()) {
        if m.other.len() > 15 {
            return None;
        }
        for name in m.other.keys().cloned().collect::<Vec<_>>() {
            calculate(vs, Some(&name), root, &index)?
        }
    }
    Some(())
}
/// Edit a private draft only. A failed edit cannot affect the live document.
pub fn draft(vars: &[Variable], i: usize, raw: &str) -> Option<Vec<Variable>> {
    let v = vars.get(i)?;
    let id = v.id;
    let mut next = vars.to_vec();
    let dst = &mut next[i];
    let s = raw.trim();
    if s.len() > 512 {
        return None;
    }
    dst.alias = None;
    dst.formula = None;
    if let Some(expr) = s.strip_prefix('=') {
        if let Some(id) = lookup(vars, expr) {
            dst.alias = Some(id)
        } else {
            dst.formula = Some(Formula::parse(vars, expr)?);
            if let Some(m) = &mut dst.modes {
                for (_, alias) in m.other.values_mut() {
                    *alias = None
                }
            }
        }
    } else {
        dst.value = match kind(v) {
            Kind::Color => {
                let hex = s.trim_start_matches('#');
                if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                hex.to_uppercase()
            }
            Kind::Easing => s.to_owned(),
            kind => {
                let s = if kind == Kind::Time {
                    s.strip_suffix("ms").unwrap_or(s)
                } else {
                    s
                };
                let n = s.parse::<u32>().ok()?;
                if n > 10000 {
                    return None;
                }
                n.to_string()
            }
        }
    }
    solve(&mut next, Some(id))?;
    Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn var(id: u64, group: &str, name: &str, value: &str) -> Variable {
        Variable {
            id,
            collection: "Tokens".into(),
            name: name.into(),
            group: group.into(),
            value: value.into(),
            modes: None,
            alias: None,
            formula: None,
        }
    }
    #[test]
    fn computed_tokens_across_modes_and_stable_ids() {
        let mut v = vec![
            var(1, "Space", "base", "4"),
            var(2, "Space", "md", "0"),
            var(3, "Space", "lg", "0"),
        ];
        for x in &mut v {
            x.modes = Some(super::super::Modes {
                active: "Day".into(),
                other: [("Night".into(), ("6".into(), None))].into(),
            })
        }
        let mut v = draft(&v, 1, "=Space/base * 4").unwrap();
        v[0].name = "unit".into();
        let v = draft(&v, 2, "=md + md").unwrap();
        assert_eq!(v[2].value, "32");
        assert_eq!(v[2].value_in_mode(Some("Night")), "48");
        assert!(super::super::valid_variables(&v));
        assert!(draft(&v, 0, "=lg").is_none());
        let v = draft(&v, 0, "7").unwrap();
        assert_eq!(v[2].value, "56");
        assert_eq!(v[2].value_in_mode(Some("Night")), "48");
        assert!(draft(&v, 1, "=base / 0").is_none());
        assert!(draft(&v, 1, "=unit / 0").is_none());
    }
    #[test]
    fn token_color_time_and_type_checks() {
        let v = vec![
            var(1, "Light", "color.primary", "FF0000"),
            var(2, "Dark", "hover", "000000"),
            var(3, "Duration", "motion.fast", "150"),
            var(4, "Duration", "normal", "0"),
            var(5, "Radius", "button", "0"),
        ];
        let v = draft(&v, 1, "=mix(color.primary, black, 10%)").unwrap();
        assert_eq!(v[1].value, "E60000");
        let v = draft(&v, 3, "=motion.fast * 2").unwrap();
        assert_eq!(v[3].value, "300");
        assert_eq!(draft(&v, 2, "200ms").unwrap()[3].value, "400");
        assert!(draft(&v, 4, "=motion.fast * 2").is_none());
        assert!(draft(&v, 1, "=mix(hover, black, 55%)").is_none());
        assert!(draft(&v, 3, "=motion.fast * 2147483647").is_none());
    }
}
