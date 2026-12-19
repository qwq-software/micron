//! Selection-aware projections. All writes reuse the revision-checked editor transaction or command path.
use super::*;
const PREFIX: &str = "@micron-code ";
fn mapping(s: &str) -> Option<&str> {
    s.lines().last()?.strip_prefix(PREFIX)
}
pub(super) fn handle(ed: Editor, q: &V, d: &commands::Document, rev: &str) -> Option<ResultV> {
    let op = q["op"].as_str()?;
    if !matches!(
        op,
        "get_design_context"
            | "get_variable_defs"
            | "get_variable_bindings"
            | "get_motion"
            | "get_prototype"
            | "get_metadata"
            | "check_design"
            | "get_components"
            | "manage_component"
            | "code_mapping"
            | "image_asset"
    ) {
        return None;
    }
    Some(run(ed, q, d, rev, op))
}
fn run(ed: Editor, q: &V, d: &commands::Document, rev: &str, op: &str) -> ResultV {
    let offset = match q.get("offset") {
        None => 0,
        Some(v) => v
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("Invalid offset")?,
    };
    let action = q["action"].as_str().unwrap_or_default();
    let layer_id = |field: &str| -> Result<usize, String> {
        let i = q[field]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("Expected layer id")?;
        if !ed.page_ids().contains(&i) {
            return Err("Expected active page layer".into());
        }
        Ok(i)
    };
    let update = |i: usize, props: V| {
        execute(
            ed,
            &json!({"op":"editor_edit","revision":q["revision"],"steps":[{"op":"update","id":i,"props":props}]}),
        )
    };
    if op == "get_variable_defs" {
        let end = offset.saturating_add(100).min(d.variables.len());
        return Ok(
            json!({"revision":rev,"variables":d.variables.get(offset..end).unwrap_or_default(),"next_offset":(end<d.variables.len()).then_some(end)}),
        );
    }
    if op == "manage_component" {
        if q["revision"] != rev {
            return Err("Supply current revision".into());
        }
        if action == "update" {
            let i = layer_id("id")?;
            if !d.layers[i].component {
                return Err("Expected master".into());
            }
            return update(i, q["props"].clone());
        }
        if ed.ids().len() != 1 || q.get("id").is_some() && layer_id("id")? != ed.ids()[0] {
            return Err("Select one target layer".into());
        }
        if matches!(action, "reset" | "detach" | "push") {
            library::instance_action(ed, ed.ids()[0], action)?;
            return Ok(json!({"revision":revision(&ed.snapshot())?,"selection":ed.ids()}));
        }
        let name = match action {
            "create" => "Create component",
            "instantiate" => "Create instance",
            _ => return Err("Invalid component action".into()),
        };
        return execute(
            ed,
            &json!({"op":"editor_action","action":"command","name":name,"revision":rev}),
        );
    }
    if op == "code_mapping" {
        let i = layer_id("id")?;
        let l = &d.layers[i];
        if !l.component {
            return Err("Expected master".into());
        }
        let desc = &l.style.description;
        let Some(value) = q.get("mapping") else {
            return Ok(json!({"revision":rev,"mapping":mapping(desc)}));
        };
        let value = value
            .as_str()
            .filter(|s| s.len() <= 512 && !s.chars().any(char::is_control))
            .ok_or("Invalid mapping")?;
        let mut text = desc.clone();
        if let Some(old) = mapping(desc) {
            text.truncate(desc.len() - old.len() - PREFIX.len());
            if text.ends_with('\n') {
                text.pop();
            }
        }
        if !value.is_empty() {
            if !text.is_empty() {
                text.push('\n')
            }
            text.push_str(PREFIX);
            text.push_str(value)
        }
        return update(i, json!({"style":{"description":text}}));
    }
    if op == "image_asset" && action != "list" {
        let i = layer_id("id")?;
        let image = |id: usize| {
            d.layers[id]
                .style
                .bitmap
                .as_ref()
                .ok_or("No image on layer")
        };
        let uri = match action {
            "extract" => {
                let b = image(i)?;
                return Ok(json!({"revision":rev,"uri":b.uri.as_ref(),"width":b.w,"height":b.h}));
            }
            "reuse" => image(layer_id("source")?)?.uri.as_ref(),
            "replace" => q["uri"]
                .as_str()
                .filter(|s| {
                    s.starts_with("data:image/png;base64,")
                        || s.starts_with("data:image/jpeg;base64,")
                })
                .ok_or("Expected PNG or JPEG data URI")?,
            _ => return Err("Invalid image action".into()),
        };
        return update(i, json!({"style":{"bitmap":uri}}));
    }
    let roots = if q.get("ids").is_some() {
        page_ids(ed, q)?
    } else if op == "get_design_context" {
        ed.ids()
    } else {
        vec![]
    };
    let variable = q
        .get("variable_id")
        .map(|v| {
            v.as_u64()
                .filter(|n| d.variables.iter().any(|v| v.id == *n))
                .ok_or("Unknown variable id")
        })
        .transpose()?;
    let sample = if op == "get_motion" {
        sample_time(q, motion::duration(ed))?
    } else {
        None
    };
    let key_offset = match q.get("key_offset") {
        Some(v) => v
            .as_u64()
            .and_then(|v| usize::try_from(v).ok())
            .ok_or("Invalid key offset")?,
        None => 0,
    };
    let all = roots.is_empty();
    let mask = tree::subtree_mask(&d.layers, roots);
    let mut rows = Vec::new();
    let mut seen = 0;
    let mut fonts = std::collections::HashMap::new();
    for i in ed.page_ids() {
        let l = &d.layers[i];
        if !all && mask[i] != Some(true) {
            continue;
        }
        if op == "get_variable_bindings"
            && !l
                .bindings
                .values()
                .any(|&id| variable.is_none_or(|v| v == id))
            || op == "get_prototype"
                && l.target.is_none()
                && l.interaction.is_none()
                && !l.style.prototype_fixed
                && !l.style.prototype_sticky
            || op == "get_motion" && sample.is_none() && l.style.keys.is_empty()
            || op == "get_components" && !(l.component || l.instance)
            || op == "image_asset" && l.style.bitmap.is_none()
        {
            continue;
        }
        let [x, y, w, h] = bounds(l);
        let kind = editor::TOOLS.get(l.kind).copied().unwrap_or("Unknown");
        let mut issues = vec![];
        if op == "check_design" {
            if let Some(p) = l.parent {
                let [a, b, c, e] = bounds(&d.layers[p]);
                if x < a || y < b || x + w > a + c + 0.001 || y + h > b + e + 0.001 {
                    issues.push("outside_parent_bounds")
                }
            }
            if l.flow != 0
                && (l.gap % 4 != 0
                    || l.style
                        .insets
                        .unwrap_or([l.style.padding; 4])
                        .iter()
                        .any(|v| v % 4 != 0))
            {
                issues.push("spacing_off_grid")
            }
            let font = (l.font_size, l.bold, l.style.family);
            if kind == "Text" && *fonts.entry(&l.name).or_insert(font) != font {
                issues.push("inconsistent_text_style")
            }
            if issues.is_empty() {
                continue;
            }
        }
        seen += 1;
        if seen <= offset {
            continue;
        }
        if rows.len() == 50 {
            break;
        }
        let mut row = json!({"id":i,"name":l.name,"kind":kind,"parent":l.parent,"bounds":[x,y,w,h],"visible":l.visible});
        if matches!(op, "get_variable_bindings" | "get_design_context") {
            row["variable_mode"] = json!(l.variable_mode);
            row["resolved_variable_mode"] = json!(
                variables::inherited_mode(&d.layers, &d.backgrounds, i)
                    .or_else(|| d
                        .variables
                        .first()?
                        .modes
                        .as_ref()
                        .map(|m| m.active.as_str()))
                    .unwrap_or("Default")
            );
        }
        if op == "get_variable_bindings" {
            row["bindings"] = json!(l.bindings);
        }
        if op == "get_motion" {
            let keys = &l.style.keys;
            let end = key_offset.saturating_add(50).min(keys.len());
            row["keys"] = json!(keys.get(key_offset..end).unwrap_or_default());
            row["key_count"] = json!(keys.len());
            let mut tracks = std::collections::BTreeMap::new();
            for key in keys {
                let stats = tracks.entry(key.track).or_insert((key.ms, key.ms, 0usize));
                stats.1 = key.ms;
                stats.2 += 1;
            }
            row["tracks"]=json!(tracks.into_iter().map(|(track,(start,end,count))|json!({"track":track,"name":motion::TRACKS[track],"preview_muted":ed.motion.muted_tracks(i)&(1<<track)!=0,"start_ms":start,"end_ms":end,"count":count})).collect::<Vec<_>>());
            row["next_key_offset"] = json!((end < keys.len()).then_some(end));
            if let Some(ms) = sample {
                let k = motion::pose_at(&d.layers, l, ms);
                row["pose"] = json!({"ms":ms,"bounds":[k.x,k.y,k.w,k.h],"angle":k.angle,"opacity":k.opacity,"fill":k.fill,"stroke_color":k.stroke_color,"weight":k.weight,"radius":k.radius,"blur":k.blur,"spread":k.spread,"strength":k.strength,"end_color":k.end_color,"gradient_angle":k.gradient_angle,"corners":k.corners,"fill_alpha":k.fill_alpha,"stroke_alpha":k.stroke_alpha,"trim_start":k.trim_start,"trim_end":k.trim_end});
            }
        }
        if op == "get_prototype" || op == "get_design_context" {
            row["target"] = json!(l.target);
            row["interaction"] = json!(l.interaction);
            row["prototype_fixed"] = json!(l.style.prototype_fixed);
            row["prototype_sticky"] = json!(l.style.prototype_sticky);
            row["locked"] = json!(l.locked);
            row["key_count"] = json!(l.style.keys.len());
        }
        if op == "check_design" {
            row["issues"] = json!(issues)
        }
        if matches!(op, "get_design_context" | "get_components") {
            row["component"] = json!(l.component);
            row["instance"] = json!(l.instance);
            row["source"] = json!(l.source);
            row["mapping"] = json!(mapping(&d.layers[l.source.unwrap_or(i)].style.description))
        }
        if let Some(b) = &l.style.bitmap {
            row["image"] = json!([b.w, b.h])
        }
        if op == "get_design_context" {
            row["style"] = json!({"fill":format!("#{:06X}",l.fill),"filled":l.filled,"blend":l.style.blend,"motion_origin":l.style.motion_origin,"opacity":l.opacity,"radius":l.radius,"angle":l.angle,"stroke":l.stroke,"shadow":l.shadow,"flow":l.flow,"gap":l.gap,"padding":l.style.insets.unwrap_or([l.style.padding;4]),"bindings":l.bindings});
            let style = &l.style;
            row["layout"] = json!({"sizing":style.sizing,"constraints":style.constraints,"min":style.minimum,"max":style.maximum,"absolute":style.absolute,"clip":l.clip,"alignment":style.alignment,"wrap":style.wrap,"columns":style.columns,"gap_y":style.gap_y,"span":style.span,"distribute":style.distribute,"lock_ratio":style.lock_ratio,"first_on_top":style.first_on_top.unwrap_or(false),"rank":style.rank,"include_strokes":style.include_strokes,"text_baseline":style.text_baseline});
            row["appearance"] = json!({"corners":style.corners,"corner_smoothing":style.corner_smoothing,"fill_alpha":style.alpha,"stroke_alpha":style.stroke_alpha,"stroke_color":format!("#{:06X}",style.stroke_color),"stroke_width":style.weight,"stroke_join":STROKE_JOINS.get(style.stroke_join),"stroke_dash":style.stroke_dash,"miter_angle":style.miter_angle,"trim_start":style.trim_start,"trim_end":style.trim_end,"stroke_side":style.stroke_side,"width_profile":style.width_profile,"width_points":style.width_points,"width_samples":style.width_samples,"width_reversed":style.width_reversed,"stroke_cap":style.cap,"stroke_position":style.stroke_position,"gradient":style.gradient,"paint_count":style.paints.len(),"effect":style.effect,"effect_enabled":l.shadow,"extra_effects":style.extra_effects,"effect_options":style.effect_options,"offset":[style.offset_x,style.offset_y],"blur":style.blur,"spread":style.spread,"tint":style.tint,"strength":style.strength});
            if let Some(rings) = &style.contours {
                row["contours"] = json!(rings);
            }
            if style.bitmap.is_some() {
                row["crop"] = json!({"mode":style.image_mode,"zoom":style.crop_zoom,"position":style.crop_position});
            }
            if kind == "Text" {
                row["text"] = json!({"content":l.content.chars().take(2048).collect::<String>(),"truncated":l.content.chars().nth(2048).is_some(),"font_size":l.font_size,"bold":l.bold,"family":l.style.family,"weight":style.font_weight,"align":style.text_align,"line_height":style.line_height,"tracking":style.tracking,"run_count":style.runs.len()})
            }
        }
        rows.push(row);
    }
    let mut result = json!({"revision":rev,"title":d.title,"page":d.page,"selection":ed.ids(),"layers":rows,"next_offset":(seen>offset.saturating_add(50)).then(||offset+50)});
    if op == "get_motion" {
        result["timeline"] = ed.motion.timeline_info(motion::duration(ed));
        result["animation_styles"] = motion::animation_styles();
    }
    if op == "get_prototype" {
        result["preview"] = json!(ed.preview.get());
        result["overlay"] = json!(ed.motion.overlay.get());
        result["runtime_variables"] = ed.motion.runtime.with(|vs| {
            let mut values = vs.values().collect::<Vec<_>>();
            values.sort_by_key(|v| v.id);
            json!(
                values
                    .into_iter()
                    .take(96)
                    .map(|v| json!({"id":v.id,"value":v.value}))
                    .collect::<Vec<_>>()
            )
        });
    }
    Ok(result)
}
