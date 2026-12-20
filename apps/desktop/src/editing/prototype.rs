use crate::*;
pub(crate) mod controls;
use document::{Interaction, Trigger, Variable};

fn compare(actual: &str, op: &str, rhs: &str) -> bool {
    match op {
        "=" => actual.eq_ignore_ascii_case(rhs),
        "!=" => !actual.eq_ignore_ascii_case(rhs),
        _ => {
            let (Ok(a), Ok(b)) = (actual.parse::<i32>(), rhs.parse::<i32>()) else {
                return false;
            };
            match op {
                "<" => a < b,
                "<=" => a <= b,
                ">" => a > b,
                ">=" => a >= b,
                _ => false,
            }
        }
    }
}
fn split_op(s: &str) -> (&str, &str) {
    for op in [">=", "<=", "!=", ">", "<"] {
        if let Some(rhs) = s.strip_prefix(op) {
            return (op, rhs);
        }
    }
    ("=", s)
}
pub(crate) fn reference(expr: &str) -> Option<u64> {
    split_op(expr).1.strip_prefix('@')?.parse().ok()
}
fn operand<'a>(expr: &'a str, target: &Variable, vars: &'a [Variable]) -> Option<&'a str> {
    if !expr.starts_with('@') {
        return Some(expr);
    }
    let id = reference(expr)?;
    let source = vars.iter().find(|v| v.id == id)?;
    source
        .same_value_type(target)
        .then_some(source.value.as_str())
}
pub(crate) fn display_expr(expr: &str, vars: &[Variable]) -> String {
    let Some(id) = reference(expr) else {
        return expr.to_owned();
    };
    vars.iter().find(|v| v.id == id).map_or_else(
        || format!("@?/{id}"),
        |v| format!("@{}/{}", v.group, v.name),
    )
}
fn guard(rule: &Interaction, vars: &[Variable]) -> Option<bool> {
    let Some((id, test)) = &rule.condition else {
        return Some(true);
    };
    let check = |id: u64, test: &str| {
        let v = vars.iter().find(|v| v.id == id)?;
        let (op, rhs) = split_op(test);
        let value = operand(rhs, v, vars)?;
        Some(compare(&v.value, op, value))
    };
    let mut group = check(*id, test)?;
    let mut result = false;
    for (or, id, test) in &rule.clauses {
        let next = check(*id, test)?;
        if *or {
            result |= group;
            group = next
        } else {
            group &= next
        }
    }
    Some(result || group)
}
#[cfg(test)]
fn matches_condition(rule: &Interaction, vars: &[Variable]) -> bool {
    guard(rule, vars) == Some(true)
}
fn set_guard(rule: &mut Interaction, s: &str, vars: &[Variable]) -> Result<(), ()> {
    if s.trim().is_empty() {
        rule.condition = None;
        rule.clauses.clear();
        rule.else_actions.clear();
        return Ok(());
    }
    if s.len() > 4096 {
        return Err(());
    }
    let input = s.replace(" AND ", "&&").replace(" OR ", "||");
    let mut terms = vec![];
    for group in input.split("||") {
        for (j, term) in group.split("&&").enumerate() {
            if terms.len() == 16 {
                return Err(());
            }
            let (id, test) = parse(term, vars)?.ok_or(())?;
            terms.push((j == 0, id, test));
        }
    }
    let (_, id, test) = terms.remove(0);
    rule.condition = Some((id, test));
    rule.clauses = terms;
    Ok(())
}
fn execute(vars: &mut [Variable], actions: &[(u64, String)]) -> Result<(), ()> {
    for (id, expr) in actions {
        let index = vars.iter().position(|v| v.id == *id).ok_or(())?;
        let v = &vars[index];
        let expr = operand(expr, v, vars).ok_or(())?;
        let next_value = if v.property() == "Easing" {
            if !document::formula::EASINGS.contains(&expr) {
                return Err(());
            }
            expr.to_string()
        } else if v.property() == "Fill" {
            if expr.len() != 6 || !expr.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(());
            }
            expr.to_uppercase()
        } else {
            let num = expr.parse::<i32>().map_err(|_| ())?;
            let next = if expr.starts_with(['+', '-']) {
                v.value
                    .parse::<i32>()
                    .map_err(|_| ())?
                    .checked_add(num)
                    .ok_or(())?
            } else {
                num
            };
            if !(0..=10000).contains(&next) {
                return Err(());
            }
            next.to_string()
        };
        vars[index].value = next_value;
        vars[index].alias = None;
        vars[index].formula = None;
        if vars.iter().any(|v| v.dependencies().any(|dep| dep == *id))
            && !document::formula::update_dependents(vars, *id)
        {
            return Err(());
        }
    }
    document::resolve(vars).then_some(()).ok_or(())
}
fn assignments(input: &str, vars: &[Variable]) -> Result<Vec<(u64, String)>, ()> {
    if input.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for item in input.split(';') {
        if out.len() == 16 {
            return Err(());
        }
        let (id, value) = parse(item, vars)?.ok_or(())?;
        if split_op(&value).0 != "=" {
            return Err(());
        }
        out.push((id, value))
    }
    execute(&mut vars.to_vec(), &out)?;
    Ok(out)
}
pub fn trigger(ed: Editor, i: usize, event: Trigger) {
    if !ed.preview.get() || ed.motion.overlay.get().is_some() {
        return;
    }
    // Descendants receive pointer events before their containing button.
    let mut candidate = Some(i);
    let (i, layer, rule, target) = loop {
        let Some(id) = candidate else { return };
        let mut l = ed.motion.preview_layer(id).unwrap_or_else(|| ed.get(id));
        candidate = l.parent;
        if l.target.is_none()
            && l.interaction.as_ref().is_none_or(|r| {
                r.cue_ms.is_none() && r.actions.is_empty() && r.else_actions.is_empty()
            })
            && let Some(source) = l.master_part.or(l.source)
        {
            let master = ed.get(source);
            l.target = master.target;
            l.interaction = master.interaction.clone();
        }
        let rule = l.interaction.clone().unwrap_or_default();
        let target = l
            .target
            .filter(|&t| t != id && ed.page_ids().contains(&t) && ed.visible(t));
        if target.is_none()
            && rule.cue_ms.is_none()
            && (l.target.is_some() || (rule.actions.is_empty() && rule.else_actions.is_empty()))
        {
            continue;
        }
        if !rule.events.contains(&event) {
            continue;
        }
        if rule.condition.is_some() || !rule.actions.is_empty() {
            let mut vars = ed.vars.get();
            ed.motion.runtime.with(|vs| {
                for v in &mut vars {
                    if let Some(old) = vs.get(&v.id) {
                        *v = old.clone()
                    }
                }
            });
            let Some(pass) = guard(&rule, &vars) else {
                return;
            };
            let actions = if pass {
                &rule.actions
            } else {
                &rule.else_actions
            };
            if !pass && actions.is_empty() {
                continue;
            }
            if !actions.is_empty() {
                if execute(&mut vars, actions).is_err() {
                    return;
                }
                let changes = ed.vars.with(|base| {
                    vars.into_iter()
                        .zip(base)
                        .filter(|(a, b)| a != *b)
                        .map(|(v, _)| (v.id, v))
                        .collect::<HashMap<_, _>>()
                });
                ed.motion.runtime.set(std::sync::Arc::new(changes));
            }
            if !pass {
                return;
            }
        }
        if target.is_none()
            && let Some(at) = rule.cue_ms
        {
            ed.motion.seek(i32::from(at).min(motion::duration(ed)));
        }
        let Some(target) = target else { return };
        break (id, l, rule, target);
    };
    let mut rule = rule;
    if rule.smart_ms.is_some() {
        let mode = variables::selection_modes_by_id(ed, &[i]);
        let token = |key: &str| {
            let id = layer.bindings.get(key)?;
            let v = ed
                .motion
                .runtime
                .with(|vs| vs.get(id).cloned())
                .or_else(|| ed.vars.with(|vs| vs.iter().find(|v| v.id == *id).cloned()))?;
            Some(v.value_in_mode(mode.get(&i).map(String::as_str)).to_owned())
        };
        if let Some(ms) = token("Duration").and_then(|s| s.parse().ok()) {
            rule.smart_ms = (ms > 0).then_some(ms)
        }
        ed.motion.tween_ease.set(match token("Easing").as_deref() {
            Some("linear") => 0,
            Some("ease-in") => 1,
            Some("ease-out") => 2,
            _ => 3,
        });
    }
    if rule.overlay {
        ed.motion.overlay.set(Some(target))
    } else if layer.instance
        && let Some(source) = layer.source
        && let Some(set) = ed.get(source).parent
        && ed.get(target).parent == Some(set)
        && variants::default_member(ed, set).is_some()
    {
        change_variant(ed, i, target, rule.smart_ms)
    } else {
        let tween = rule.smart_ms.and_then(|ms| {
            ed.selected
                .get()
                .map(|root| (ms, transition(ed, root, target)))
        });
        motion::jump(ed, target);
        if let Some(at) = rule.cue_ms {
            ed.motion.seek(i32::from(at).min(motion::duration(ed)))
        }
        if let Some((ms, from)) = tween {
            ed.motion.animate(from, ms)
        }
    }
}

fn parse(input: &str, vars: &[Variable]) -> Result<Option<(u64, String)>, ()> {
    if input.trim().is_empty() {
        return Ok(None);
    }
    let at = input.find(['=', '!', '<', '>']).ok_or(())?;
    let key = &input[..at];
    let tail = &input[at..];
    let (op, value) = if let Some(rhs) = tail.strip_prefix('=') {
        ("", rhs)
    } else {
        let pair = split_op(tail);
        if pair.0 == "=" {
            return Err(());
        }
        pair
    };
    let mut found = vars
        .iter()
        .filter(|v| format!("{}/{}", v.group, v.name) == key.trim());
    let target = found.next().ok_or(())?;
    let id = target.id;
    let value = value.trim().trim_start_matches('#');
    if value.is_empty() || value.len() > 128 || found.next().is_some() {
        return Err(());
    }
    if let Some(name) = value.strip_prefix('@') {
        let mut sources = vars
            .iter()
            .filter(|v| format!("{}/{}", v.group, v.name) == name);
        let source = sources.next().ok_or(())?;
        if sources.next().is_some()
            || !source.same_value_type(target)
            || (matches!(source.property(), "Fill" | "Easing") && !matches!(op, "" | "!="))
        {
            return Err(());
        }
        return Ok(Some((id, format!("{op}@{}", source.id))));
    }
    let value = if target.property() == "Duration" {
        value.strip_suffix("ms").unwrap_or(value)
    } else {
        value
    };
    if if target.property() == "Easing" {
        !matches!(op, "" | "!=") || !document::formula::EASINGS.contains(&value)
    } else if target.property() == "Fill" {
        !matches!(op, "" | "!=")
            || value.len() != 6
            || !value.bytes().all(|c| c.is_ascii_hexdigit())
    } else {
        value.parse::<i32>().is_err()
    } {
        return Err(());
    }
    let value = format!("{op}{value}");
    if value.len() > 128 {
        return Err(());
    }
    Ok(Some((id, value)))
}

pub(crate) fn options_menu(ed: Editor) -> View {
    let Some(i) = ed.selected.get() else {
        return view();
    };
    let layer = ed.get(i);
    let rule = layer.interaction.clone().unwrap_or_default();
    match ed.popup.get() {
        "Prototype position" => menu::choices(
            ed,
            &[
                "Scroll with parent",
                "Fixed (stay in place)",
                "Sticky (stop at top edge)",
            ],
            Some(if layer.style.prototype_sticky {
                2
            } else {
                usize::from(layer.style.prototype_fixed)
            }),
            move |n| {
                ed.edit(i, |l| {
                    l.style.prototype_fixed = n == 1;
                    l.style.prototype_sticky = n == 2;
                })
            },
        ),
        "Prototype action" => menu::choices(
            ed,
            &["Navigate to", "Open overlay"],
            Some(usize::from(rule.overlay)),
            move |n| {
                ed.edit(i, |l| {
                    l.interaction.get_or_insert_with(Default::default).overlay = n == 1
                })
            },
        ),
        "Prototype transition" => menu::choices(
            ed,
            &["Instant", "Smart Animate"],
            Some(usize::from(rule.smart_ms.is_some())),
            move |n| {
                ed.edit(i, |l| {
                    let rule = l.interaction.get_or_insert_with(Default::default);
                    rule.smart_ms = (n == 1).then_some(rule.smart_ms.unwrap_or(300));
                })
            },
        ),
        _ => view(),
    }
}
fn selector(ed: Editor, menu: &'static str, title: &'static str) -> View {
    outline()
        .h(px(24.))
        .px(px(8.))
        .test_id(menu)
        .on_press(move |e: &PressEvent| paint::open(ed, e, menu))
        .child(label(title).flex_1().number_of_lines(1))
        .child(down())
}
fn duration_field(ed: Editor, i: usize, ms: u16) -> View {
    let invalid = signal(false);
    let draft = signal(None::<String>);
    let commit = move || {
        let Some(s) = draft.get() else { return };
        let Ok(value) = s.trim().trim_end_matches("ms").trim().parse::<u16>() else {
            invalid.set(true);
            return;
        };
        if !(1..=10000).contains(&value) {
            invalid.set(true);
            return;
        }
        draft.set(None);
        invalid.set(false);
        if value != ms {
            ed.edit(i, |l| {
                l.interaction.get_or_insert_with(Default::default).smart_ms = Some(value)
            });
        }
    };
    view()
        .gap(px(4.))
        .child(
            row()
                .gap(px(8.))
                .child(label("Duration").text_color(rgb(tone(MUTED))))
                .child(spacer())
                .child(
                    outline()
                        .h(px(24.))
                        .w(px(96.))
                        .px(px(8.))
                        .border_color(move || {
                            rgb(if invalid.get() { 0xe04842 } else { tone(LINE) })
                        })
                        .child(
                            input()
                                .test_id("Transition duration")
                                .flex_1()
                                .select_text_on_focus(true)
                                .text_size(px(11.))
                                .text_color(rgb(tone(INK)))
                                .value(move || draft.get().unwrap_or_else(|| ms.to_string()))
                                .on_change(move |s: &str| {
                                    draft.set(Some(s.into()));
                                    invalid.set(false)
                                })
                                .on_submit(move |_: &str| commit())
                                .on_blur(commit),
                        )
                        .child(label("ms").text_color(rgb(tone(MUTED)))),
                ),
        )
        .child(when(
            move || invalid.get(),
            || view().child(label("Enter 1–10000 ms").text_color(rgb(0xe04842))),
        ))
}

pub fn settings(ed: Editor, i: usize, l: &Layer) -> View {
    let rule = l.interaction.clone().unwrap_or_default();
    let mut events = row().gap(px(4.));
    for (event, name) in [
        (Trigger::Click, "Click"),
        (Trigger::Hover, "Hover"),
        (Trigger::Press, "Press"),
        (Trigger::Drag, "Drag"),
    ] {
        let active = rule.events.contains(&event);
        events = events.child(
            button()
                .flex_1()
                .h(px(24.))
                .rounded(px(5.))
                .test_id(&format!("trigger-{name}"))
                .bg(rgb(tone(if active { SELECT } else { GRAY })))
                .on_press(move || {
                    ed.edit(i, |l| {
                        let r = l.interaction.get_or_insert_with(Default::default);
                        if !r.events.insert(event) && r.events.len() > 1 {
                            r.events.remove(&event);
                        }
                    })
                })
                .child(label(name).text_color(rgb(if active { BLUE } else { tone(INK) }))),
        )
    }
    let current = ed.vars.with(|vs| {
        let mut out = String::new();
        for (or, id, test) in rule
            .condition
            .iter()
            .map(|(id, t)| (false, id, t))
            .chain(rule.clauses.iter().map(|(o, id, t)| (*o, id, t)))
        {
            if !out.is_empty() {
                out.push_str(if or { " OR " } else { " AND " })
            }
            let (op, rhs) = split_op(test);
            out.push_str(&format!(
                "{}{}{}",
                var_name(vs, *id),
                op,
                display_expr(rhs, vs)
            ));
        }
        out
    });
    let invalid = signal(false);
    let apply = move |s: &str| {
        let mut next = ed.get(i).interaction.clone().unwrap_or_default();
        let old = next.clone();
        let bad = ed.vars.with(|vs| set_guard(&mut next, s, vs)).is_err();
        invalid.set(bad);
        if !bad && next != old {
            ed.edit(i, |l| l.interaction = Some(next.clone()))
        }
    };
    view()
        .gap(px(7.))
        .child(events)
        .child(
            row()
                .child(label("Seek on trigger (ms)"))
                .child(spacer())
                .child(
                    input()
                        .test_id("Motion cue")
                        .w(px(68.))
                        .h(px(24.))
                        .px(px(5.))
                        .rounded(px(4.))
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK)))
                        .bg(rgb(tone(GRAY)))
                        .placeholder("—")
                        .value(move || {
                            ed.get(i)
                                .interaction
                                .as_ref()
                                .and_then(|r| r.cue_ms)
                                .map(|t| t.to_string())
                                .unwrap_or_default()
                        })
                        .on_submit(move |s: &str| {
                            let cue = if s.trim().is_empty() {
                                None
                            } else if let Ok(n) = s.trim().parse::<u16>()
                                && i32::from(n) <= motion::duration(ed)
                            {
                                Some(n)
                            } else {
                                return ed.notify("Invalid value");
                            };
                            ed.edit(i, |l| {
                                l.interaction.get_or_insert_with(Default::default).cue_ms = cue
                            })
                        }),
                ),
        )
        .child(selector(
            ed,
            "Prototype action",
            if rule.overlay {
                "Open overlay"
            } else {
                "Navigate to"
            },
        ))
        .when(!rule.overlay, |v| {
            let v = v.child(selector(
                ed,
                "Prototype transition",
                if rule.smart_ms.is_some() {
                    "Smart Animate"
                } else {
                    "Instant"
                },
            ));
            if let Some(ms) = rule.smart_ms {
                let mut panel = v.child(duration_field(ed, i, ms));
                for key in ["Duration", "Easing"] {
                    if let Some(id) = l.bindings.get(key).copied() {
                        let msg = ed.vars.with(|vs| {
                            vs.iter()
                                .find(|v| v.id == id)
                                .map(|v| format!("{} · {}  ×", v.name, v.value))
                                .unwrap_or_default()
                        });
                        panel = panel.child(
                            button()
                                .h(px(24.))
                                .on_press(move || {
                                    ed.edit(i, |l| {
                                        l.bindings.remove(key);
                                    })
                                })
                                .child(text(msg).text_size(px(11.)).text_color(rgb(PURPLE))),
                        );
                    }
                }
                panel
            } else {
                v
            }
        })
        .child(label("Condition (optional)").text_color(rgb(tone(MUTED))))
        .child(
            outline()
                .h(px(27.))
                .px(px(7.))
                .border_color(move || rgb(if invalid.get() { 0xe04842 } else { tone(LINE) }))
                .child(
                    input()
                        .flex_1()
                        .text_size(px(11.))
                        .text_color(rgb(tone(INK)))
                        .test_id("prototype-condition")
                        .placeholder(tr("Variable > value"))
                        .default_value(current)
                        .on_submit(apply),
                ),
        )
        .child(when(
            move || invalid.get(),
            || label("Check variable names and values").text_color(rgb(0xe04842)),
        ))
        .child(action_list(ed, i, false, &rule.actions))
        .when(rule.condition.is_some(), |v| {
            v.child(action_list(ed, i, true, &rule.else_actions))
        })
}
fn var_name(vs: &[Variable], id: u64) -> String {
    vs.iter()
        .find(|v| v.id == id)
        .map_or_else(|| format!("?/{id}"), |v| format!("{}/{}", v.group, v.name))
}
fn action_list(ed: Editor, i: usize, otherwise: bool, items: &[(u64, String)]) -> View {
    let rows = ed.vars.with(|vs| {
        items
            .iter()
            .map(|(id, value)| format!("{}={}", var_name(vs, *id), display_expr(value, vs)))
            .collect::<Vec<_>>()
    });
    let bad = signal(false);
    let name = if otherwise {
        "prototype-else"
    } else {
        "prototype-actions"
    };
    let mut list = view().gap(px(3.)).child(
        label(if otherwise {
            "Else"
        } else {
            "Set variables in order"
        })
        .text_color(rgb(tone(MUTED))),
    );
    if rows.len() < 16 {
        let adding = signal(false);
        list = list
            .child(
                button()
                    .h(px(24.))
                    .test_id(&format!("{name}-add"))
                    .child(label("Add action"))
                    .on_press(move || adding.update(|b| *b = !*b)),
            )
            .child(when(
                move || adding.get(),
                move || {
                    let vars = ed.vars.get();
                    let mut menu = view();
                    for v in vars {
                        let title = format!("{}/{} = {}", v.group, v.name, v.value);
                        let id = v.id;
                        menu = menu.child(
                            button()
                                .h(px(24.))
                                .child(text(title).text_size(px(11.)).text_color(rgb(tone(INK))))
                                .on_press(move || {
                                    let Some(value) = ed.vars.with(|vs| {
                                        vs.iter().find(|v| v.id == id).map(|v| v.value.clone())
                                    }) else {
                                        return;
                                    };
                                    adding.set(false);
                                    ed.edit(i, |l| {
                                        let r = l.interaction.get_or_insert_with(Default::default);
                                        if otherwise && r.condition.is_none() {
                                            return;
                                        }
                                        let steps = if otherwise {
                                            &mut r.else_actions
                                        } else {
                                            &mut r.actions
                                        };
                                        if steps.len() < 16 {
                                            steps.push((id, value.clone()))
                                        }
                                    })
                                }),
                        );
                    }
                    scroll().h(px(100.)).child(menu)
                },
            ));
    }
    for (index, desc) in rows.iter().enumerate() {
        let mut line = row().items_center().child(
            text(desc.clone())
                .flex_1()
                .text_size(px(11.))
                .text_color(rgb(tone(INK))),
        );
        for (symbol, delta) in [("↑", -1isize), ("↓", 1), ("×", 0)] {
            if delta != 0
                && index
                    .checked_add_signed(delta)
                    .is_none_or(|j| j >= rows.len())
            {
                continue;
            }
            line = line.child(
                button()
                    .test_id(&format!("{name}-{index}-{symbol}"))
                    .w(px(24.))
                    .h(px(24.))
                    .child(label(symbol))
                    .on_press(move || {
                        ed.edit(i, |l| {
                            let Some(r) = l.interaction.as_mut() else {
                                return;
                            };
                            let steps = if otherwise {
                                &mut r.else_actions
                            } else {
                                &mut r.actions
                            };
                            if index >= steps.len() {
                                return;
                            }
                            if delta == 0 {
                                steps.remove(index);
                            } else if let Some(j) =
                                index.checked_add_signed(delta).filter(|j| *j < steps.len())
                            {
                                steps.swap(index, j)
                            }
                        })
                    }),
            );
        }
        list = list.child(line);
    }
    list.child(
        outline().h(px(27.)).px(px(7.)).child(
            input()
                .flex_1()
                .text_size(px(11.))
                .text_color(rgb(tone(INK)))
                .test_id(name)
                .placeholder(tr("Variable = @source"))
                .default_value(rows.join("; "))
                .on_submit(move |s: &str| match ed.vars.with(|vs| assignments(s, vs)) {
                    Ok(actions) => {
                        bad.set(false);
                        let mut rule = ed.get(i).interaction.clone().unwrap_or_default();
                        if otherwise && rule.condition.is_none() {
                            return;
                        }
                        let steps = if otherwise {
                            &mut rule.else_actions
                        } else {
                            &mut rule.actions
                        };
                        if *steps != actions {
                            *steps = actions;
                            ed.edit(i, |l| l.interaction = Some(rule.clone()))
                        }
                    }
                    Err(()) => bad.set(true),
                }),
        ),
    )
    .child(when(
        move || bad.get(),
        || label("Check variable names and values").text_color(rgb(0xe04842)),
    ))
}

pub fn overlay(ed: Editor, id: usize) -> View {
    let close = move || ed.motion.overlay.set(None);
    let live = ed
        .page_ids()
        .into_iter()
        .filter(|&j| ed.visible(j) && (j == id || ed.ancestors_match(j, |p, _| p == id)))
        .collect::<Vec<_>>();
    let layers = export::compact_selection(ed, &live);
    let mut content = center().shadow_xs().test_id("Overlay content");
    if let Ok((xml, w, h)) = export::document(&layers, 1, None) {
        let scale = ((window().width.0 - 64.) / w as f32)
            .min((window().height.0 - 160.) / h as f32)
            .min(1.);
        content = content.child(
            svg(ImageSrc::svg_markup(&xml))
                .w(px(w as f32 * scale))
                .h(px(h as f32 * scale)),
        )
    }
    center()
        .absolute()
        .w_full()
        .h_full()
        .child(
            view()
                .absolute()
                .w_full()
                .h_full()
                .bg(rgba(0x00000066))
                .on_press(close),
        )
        .child(content)
        .child(
            button()
                .test_id("Close overlay")
                .mt(px(12.))
                .bg(rgb(tone(PAPER)))
                .px(px(12.))
                .h(px(28.))
                .on_press(close)
                .child(label("Close overlay")),
        )
}

#[test]
fn guard_tracks_ids_not_display_names() {
    let mut vars = variables::defaults();
    let rule = Interaction {
        condition: parse("Radius/Control=4", &vars).unwrap(),
        ..Default::default()
    };
    vars[0].name = "Renamed".into();
    assert!(matches_condition(&rule, &vars));
    vars.remove(0);
    assert!(!matches_condition(&rule, &vars));
    assert!(parse("missing", &vars).is_err());
}

use std::collections::{HashMap, VecDeque};
// Match by parent, layer type and name. Equal names pair in stacking order.
pub(crate) fn pairs(ls: &[Layer], order: &[usize], a: usize, b: usize) -> Vec<(usize, usize)> {
    let mut children = HashMap::<usize, Vec<usize>>::new();
    for &i in order {
        if let Some(p) = ls[i].parent {
            children.entry(p).or_default().push(i)
        }
    }
    let mut result = vec![(a, b)];
    let mut n = 0;
    while n < result.len() {
        let (a, b) = result[n];
        n += 1;
        let mut slots = HashMap::<_, VecDeque<usize>>::new();
        let key = |i: usize| (ls[i].kind, ls[i].name.as_str());
        for &i in children.get(&a).into_iter().flatten() {
            slots.entry(key(i)).or_default().push_back(i)
        }
        for &j in children.get(&b).into_iter().flatten() {
            if let Some(i) = slots.get_mut(&key(j)).and_then(VecDeque::pop_front) {
                result.push((i, j))
            }
        }
    }
    result
}
fn transition(ed: Editor, root: usize, target: usize) -> HashMap<usize, (motion::Key, u32)> {
    let src = ed.get(root);
    let dst = ed.get(target);
    let matched = ed
        .layers
        .with(|ls| pairs(ls, &ed.order.get(), root, target));
    matched
        .into_iter()
        .map(|(i, j)| {
            let mut pose = motion::world_pose(ed, i);
            pose.x += dst.x - src.x;
            pose.y += dst.y - src.y;
            (
                j,
                (
                    pose,
                    ed.motion.color(
                        i,
                        ed.motion.preview_layer(i).unwrap_or_else(|| ed.get(i)).fill,
                    ),
                ),
            )
        })
        .collect()
}
fn change_variant(ed: Editor, i: usize, target: usize, ms: Option<u16>) {
    let matched = ed.layers.with(|ls| pairs(ls, &ed.order.get(), i, target));
    let mut state = ed.motion.variants.get();
    let mut from = HashMap::new();
    let root = ed.get(i);
    let dst = ed.get(target);
    for (id, other) in matched {
        let mut l = ed.motion.preview_layer(id).unwrap_or_else(|| ed.get(id));
        let Some(old) = (if id == i { l.source } else { l.master_part }) else {
            continue;
        };
        let next = ed.get(other);
        from.insert(
            id,
            (motion::world_pose(ed, id), ed.motion.color(id, l.fill)),
        );
        l.inherit_changes(&ed.get(old), &next);
        if id == i {
            l.source = Some(target)
        } else {
            l.master_part = Some(other);
            l.x = root.x + next.x - dst.x;
            l.y = root.y + next.y - dst.y
        }
        l.target = next.target;
        l.interaction = next.interaction.clone();
        std::sync::Arc::make_mut(&mut state).insert(id, l);
    }
    ed.motion.variants.set(state);
    ed.motion.animate(from, ms.unwrap_or(0));
}

#[test]
fn transition_matches_duplicate_names_under_corresponding_parents() {
    let mut ls = vec![Layer::new("Text", 0); 8];
    for (i, p) in [(2, 0), (3, 0), (4, 1), (5, 1), (6, 3), (7, 5)] {
        ls[i].parent = Some(p)
    }
    assert_eq!(
        pairs(&ls, &[0, 1, 2, 3, 4, 5, 6, 7], 0, 1),
        vec![(0, 1), (2, 4), (3, 5), (6, 7)]
    );
}

#[test]
fn compound_guards_are_bounded_and_and_precedes_or() {
    let vars = variables::defaults();
    let mut r = Interaction::default();
    set_guard(
        &mut r,
        "Radius/Control=4 OR Radius/Control=2 AND Radius/Control=3",
        &vars,
    )
    .unwrap();
    assert!(matches_condition(&r, &vars));
    let old = r.clone();
    for expr in [
        "Radius/Control=3 &&",
        "|| Radius/Control=4",
        &["Radius/Control=4"; 17].join(" OR "),
    ] {
        assert!(set_guard(&mut r, expr, &vars).is_err());
        assert_eq!(r, old)
    }
    set_guard(
        &mut r,
        "Radius/Control<1 || Radius/Control=4 && Radius/Control>6",
        &vars,
    )
    .unwrap();
    assert!(!matches_condition(&r, &vars));
}
#[test]
fn prototype_timing_values_respect_types() {
    let mut vs = variables::defaults();
    vs[0].group = "Duration".into();
    vs[1].group = "Easing".into();
    vs[1].value = "linear".into();
    vs[2].group = "Duration".into();
    let mut vs = document::formula::draft(&vs, 2, "=Duration/Control * 2").unwrap();
    assert!(parse("Duration/Control=@Easing/Small", &vs).is_err());
    let a = parse("Duration/Control=150ms", &vs).unwrap().unwrap();
    let b = parse("Easing/Small=ease-in", &vs).unwrap().unwrap();
    execute(&mut vs, &[a, b]).unwrap();
    assert_eq!(vs[2].value, "300");
    assert_eq!(vs[1].value, "ease-in");
}
#[test]
fn references_follow_renames_and_prior_actions() {
    let mut vars = variables::defaults();
    let actions = assignments("Radius/Control=+3; Radius/Small=@Radius/Control", &vars).unwrap();
    let rule = Interaction {
        condition: parse("Radius/Small>=@Radius/Control", &vars).unwrap(),
        ..Default::default()
    };
    vars[0].name = "New".into();
    execute(&mut vars, &actions).unwrap();
    assert_eq!(vars[1].value, "7");
    assert!(matches_condition(&rule, &vars));
    assert_eq!(display_expr(&actions[1].1, &vars), "@Radius/New");
    vars.remove(0);
    assert!(!matches_condition(&rule, &vars));
    assert!(execute(&mut vars, &actions[1..]).is_err());
}
#[test]
fn preview_actions_are_ordered_and_do_not_edit_design_variables() {
    let base = variables::defaults();
    let mut state = base.clone();
    let actions = assignments(
        "Radius/Control=+2; Radius/Control=-1; Radius/Small=8",
        &base,
    )
    .unwrap();
    execute(&mut state, &actions).unwrap();
    assert_eq!((&state[0].value[..], &state[1].value[..]), ("5", "8"));
    assert_eq!(base[0].value, "4");
    for guard in [
        "Radius/Control>4",
        "Radius/Control>=5",
        "Radius/Control!=4",
        "Radius/Control<6",
    ] {
        let rule = Interaction {
            condition: parse(guard, &base).unwrap(),
            actions: actions.clone(),
            ..Default::default()
        };
        assert!(matches_condition(&rule, &state));
    }
    assert!(assignments("Radius/Control=3; Radius/Missing=8", &base).is_err());
    assert!(assignments(&["Radius/Small=1"; 17].join(";"), &base).is_err());
    assert!(parse("Radius/Control>NaN", &base).is_err());
}

#[test]
fn action_only_control_obeys_guard_and_resets_on_exit() {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        ed.project_open.set(true);
        let vars = variables::defaults();
        let mut control = Layer::new("Counter", 0);
        control.interaction = Some(Interaction {
            cue_ms: Some(310),
            condition: parse("Radius/Control<6", &vars).unwrap(),
            actions: assignments("Radius/Control=+1; Radius/Small=7", &vars).unwrap(),
            else_actions: assignments("Radius/Small=9", &vars).unwrap(),
            ..Default::default()
        });
        ed.layers.set(vec![control]);
        ed.order.set(vec![0]);
        ed.vars.set(vars.clone());
        ed.preview.set(true);
        for _ in 0..3 {
            trigger(ed, 0, Trigger::Click);
        }
        assert_eq!(ed.motion.time.get(), 310);
        assert_eq!(ed.motion.runtime.get()[&0].value, "6");
        assert_eq!(ed.motion.runtime.get()[&1].value, "9");
        assert!(ed.vars.get() == vars);
        assert!(ed.ui.trail.get().is_empty());
        motion::exit(ed);
        assert!(ed.motion.runtime.get().is_empty());
    });
    owner.dispose();
}

// Build membership once per slide, not once per wheel tick. The root and pinned
// subtrees stay in place; ordinary children move inside the existing frame clip.
#[derive(Default, Clone, PartialEq)]
pub(crate) struct SlideScroll {
    // The Y travel limit is inherited by every child of a sticky layer.
    moving: HashMap<usize, f32>,
    limit: [f32; 2],
    pos: [f32; 2],
}
impl SlideScroll {
    pub(crate) fn new(ls: &[Layer], root: usize, order: &[usize]) -> Self {
        let mut scroll = Self::default();
        let frame = &ls[root];
        if !frame.clip {
            return scroll;
        }
        let bounds = layout::world_edges(frame);
        // Parent-first order lets us inherit clipping and sticky travel in one pass.
        let mut clipped = std::collections::HashSet::new();
        for &i in order {
            let l = &ls[i];
            let Some(p) = l.parent else { continue };
            if i == root || !l.visible || l.style.prototype_fixed {
                continue;
            }
            let mut travel = if p == root {
                f32::INFINITY
            } else {
                let Some(&travel) = scroll.moving.get(&p) else {
                    continue;
                };
                travel
            };
            let b = layout::world_edges(l);
            if p != root && (ls[p].clip || clipped.contains(&p)) {
                clipped.insert(i);
            } else {
                for a in 0..2 {
                    scroll.limit[a] = scroll.limit[a].max((b[a + 2] - bounds[a + 2]) as f32);
                }
            }
            if l.style.prototype_sticky {
                travel = travel.min((b[1] - bounds[1]).max(0.) as f32);
            }
            scroll.moving.insert(i, travel);
        }
        scroll
    }
    pub(crate) fn enabled(&self) -> bool {
        self.limit != [0.; 2]
    }
    pub(crate) fn pan(&mut self, delta: [f32; 2]) {
        for (a, d) in delta.into_iter().enumerate() {
            self.pos[a] = (self.pos[a] + d).clamp(0., self.limit[a]);
        }
    }
    pub(crate) fn offset(&self, i: usize) -> (i32, i32) {
        if let Some(&limit) = self.moving.get(&i) {
            (
                -self.pos[0].round() as i32,
                -self.pos[1].min(limit).round() as i32,
            )
        } else {
            (0, 0)
        }
    }
}
#[test]
fn sticky_scroll_inherits_travel_and_releases_on_reverse() {
    let mut ls = vec![Layer::new("layer", 0); 4];
    for l in &mut ls {
        l.h = 100;
        l.w = 100;
        l.y = 200;
        l.parent = Some(0);
    }
    ls[0].parent = None;
    ls[0].clip = true;
    ls[1].y = 240;
    ls[1].style.prototype_sticky = true;
    ls[2].parent = Some(1);
    ls[2].y = 260;
    ls[3].x = 150;
    ls[3].y = 500;
    let loaded: Vec<Layer> = serde_json::from_value(serde_json::to_value(&ls).unwrap()).unwrap();
    let mut scroll = SlideScroll::new(&loaded, 0, &[0, 1, 2, 3]);
    scroll.pan([12., 25.]);
    assert_eq!(scroll.offset(1), (-12, -25));
    scroll.pan([0., 100.]);
    assert_eq!(scroll.offset(1), (-12, -40));
    assert_eq!(scroll.offset(2), (-12, -40));
    assert_eq!(scroll.offset(3), (-12, -125));
    scroll.pan([0., -105.]);
    assert_eq!(scroll.offset(2), (-12, -20));
}
#[test]
fn scroll_keeps_pinned_subtrees_and_clips_in_place() {
    let mut ls = vec![Layer::new("slide", 0); 5];
    for l in &mut ls {
        l.w = 100;
        l.h = 100;
        l.clip = false;
    }
    ls[0].clip = true;
    ls[1].parent = Some(0);
    ls[1].y = 60;
    ls[1].clip = true;
    ls[2].parent = Some(1);
    ls[2].y = 500;
    ls[3].parent = Some(0);
    ls[3].style.prototype_fixed = true;
    ls[4].parent = Some(3);
    ls[4].y = 500;
    let mut scroll = SlideScroll::new(&ls, 0, &[0, 1, 2, 3, 4]);
    scroll.pan([20., 200.]);
    assert_eq!(scroll.offset(1), (0, -60));
    assert_eq!(scroll.offset(2), (0, -60));
    for i in [0, 3, 4] {
        assert_eq!(scroll.offset(i), (0, 0))
    }
    scroll.pan([0., -100.]);
    assert_eq!(scroll.offset(1), (0, 0));
    let saved = serde_json::to_value(&ls).unwrap();
    assert!(saved[0]["style"].get("prototype_fixed").is_none());
    let loaded: Vec<Layer> = serde_json::from_value(saved).unwrap();
    assert!(loaded[3].style.prototype_fixed);
}
