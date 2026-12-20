use crate::document::steps;
use crate::*;
use serde_json::{Value, json};
use ui::file_dialog::{FileFilter, OpenDialog};
pub fn preview(ed: Editor, plan: Value) -> Result<(), String> {
    steps(&plan)?;
    if ed.ids().is_empty() {
        return Err("Select layers first".into());
    }
    ed.plan.set(json!({"steps":plan["steps"]}));
    ed.popup.set("Review changes");
    Ok(())
}
pub fn dialog(ed: Editor) -> View {
    let plan = ed.plan.get();
    if plan["op"] == "editor_edit" {
        let ai = plan["ai"] == true;
        return view()
            .gap(px(8.))
            .child(bold(if ai {
                "AI · Current project"
            } else {
                "Plugin transaction"
            }))
            .child(scroll().h(px(180.)).child(view().children(
                plan["steps"].as_array().into_iter().flatten().map(|step| {
                    text(if ai {
                        ai_design::describe(ed, step)
                    } else {
                        step.to_string()
                    })
                    .text_size(px(11.))
                    .p(px(4.))
                }),
            )))
            .when(ai, |v| {
                v.child(
                    button()
                        .h(px(26.))
                        .on_press(move || {
                            ed.settings.chat.interrupt();
                            ed.plan.set(Value::Null);
                            ed.popup.set("")
                        })
                        .child(label("Cancel")),
                )
            })
            .child(
                primary_button()
                    .test_id("Apply transaction")
                    .h(px(28.))
                    .on_press(move || {
                        let before = ai.then(|| ed.snapshot());
                        if (!ai || ai_design::current(ed, &plan))
                            && bridge::execute(ed, &plan).is_ok()
                        {
                            if let Some(before) = before {
                                ed.settings.chat.applied(ed, before);
                            }
                            ed.plan.set(Value::Null);
                            ed.popup.set("")
                        } else if ai {
                            ed.plan.set(Value::Null);
                            ed.settings
                                .chat
                                .finish("Document changed. Ask again.", String::new());
                            ed.popup.set("")
                        } else {
                            ed.popup.set("Document changed · run plugin again")
                        }
                    })
                    .child(label("Apply changes").text_color(rgb(PAPER))),
            );
    }
    let list = steps(&plan).cloned().unwrap_or_default();
    view()
        .gap(px(6.))
        .child(text(format!("{} selected layers", ed.ids().len())).text_size(px(11.)))
        .child(
            scroll()
                .h(px(160.))
                .child(view().children(list.into_iter().map(|s| {
                    text(format!(
                        "{}   {}",
                        s["field"].as_str().unwrap_or(""),
                        s["value"]
                    ))
                    .text_size(px(12.))
                    .p(px(4.))
                }))),
        )
        .child(
            primary_button()
                .h(px(28.))
                .on_press(move || {
                    if let Ok(list) = steps(&plan) {
                        ed.mutate(|layer| {
                            if layer.locked {
                                return;
                            }
                            for step in list {
                                let v = step["value"].as_i64().unwrap_or_default() as i32;
                                match step["field"].as_str().unwrap_or_default() {
                                    "name" => {
                                        layer.name = step["value"].as_str().unwrap().to_owned()
                                    }
                                    "fill" => {
                                        layer.filled = true;
                                        layer.fill = v as u32;
                                        layer.style.gradient = 0;
                                        layer.style.bitmap = None
                                    }
                                    key @ ("x" | "y" | "w" | "h") => {
                                        let axis = ["x", "y", "w", "h"]
                                            .iter()
                                            .position(|&k| k == key)
                                            .unwrap();
                                        let n =
                                            numeric::thousandths(step["value"].as_f64().unwrap());
                                        let fields = &mut **layer;
                                        *[
                                            &mut fields.x,
                                            &mut fields.y,
                                            &mut fields.w,
                                            &mut fields.h,
                                        ][axis] = n.round() as i32;
                                        layer.set_fraction(axis, n);
                                    }
                                    "angle" => layer.angle = v,
                                    "opacity" => layer.opacity = v,
                                    "font_size" => layer.font_size = v,
                                    _ => {}
                                }
                            }
                        });
                        ed.popup.set("")
                    }
                })
                .child(label("Apply changes").text_color(rgb(PAPER))),
        )
}
pub(crate) fn prepare(ed: Editor, bytes: &[u8]) -> Result<(), String> {
    if bytes.starts_with(b"\0asm") {
        let info = bridge::execute(ed, &json!({"op":"editor_inspect","view":"summary"}))?;
        let input = serde_json::to_vec(&json!({"api":2,"document":ed.snapshot()}))
            .map_err(|_| "Invalid document")?;
        let plan = micron_plugins::run(bytes, &input)?;
        let mut q = json!({"op":"editor_edit","revision":info["revision"],"steps":plan["steps"],"dry_run":true});
        bridge::execute(ed, &q)?;
        q["dry_run"] = json!(false);
        ed.plan.set(q);
        ed.popup.set("Review changes");
        return Ok(());
    }
    let plan: Value = serde_json::from_slice(bytes).map_err(|_| "Invalid plugin")?;
    if plan["api"] != 1 || bytes.len() > 65536 {
        return Err("Unsupported plugin".into());
    }
    preview(ed, plan)
}

pub fn plugin(ed: Editor) {
    ed.spawn(async move {
        if let Ok(Some(paths)) = pick_paths(
            OpenDialog::files().filter(FileFilter::new("Micron plugin", ["json", "wasm"])),
        )
        .await
        {
            use std::io::Read;
            let mut bytes = Vec::new();
            if paths
                .first()
                .and_then(|p| std::fs::File::open(p).ok())
                .and_then(|f| {
                    f.take(micron_plugins::MAX_MODULE as u64 + 1)
                        .read_to_end(&mut bytes)
                        .ok()
                })
                .is_none()
            {
                ed.popup.set("Cannot read plugin");
                return;
            }
            if prepare(ed, &bytes).is_err() {
                ed.popup.set("Invalid plugin or empty selection")
            }
        }
    });
}
#[test]
fn reject_invalid_steps() {
    assert!(steps(&json!({"steps":[{"field":"w","value":83.5}]})).is_ok());
    assert!(steps(&json!({"steps":[{"field":"fill","value":83.5}]})).is_err());
    assert!(
        steps(&json!({"steps":[{"field":"opacity","value":50},{"field":"w","value":0}]})).is_err()
    );
    assert!(steps(&json!({"steps":[{"field":"exec","value":"noop"}]})).is_err());
    assert!(steps(&json!({"steps":[{"field":"fill","value":255}]})).is_ok());
}
