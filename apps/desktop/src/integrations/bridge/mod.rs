const STROKE_JOINS: [&str; 3] = ["round", "miter", "bevel"];
mod design;
mod files;
mod pins;
mod tokens;
mod transaction;
mod vector;
use crate::*;
use serde_json::{Value as V, json};
use transaction::{bounds, edit};
type ResultV = Result<V, String>;
const MODES: [&str; 4] = ["draw", "design", "motion", "dev"];
// Hash the typed document directly. Inspecting a summary or one layer should
// not build a second, untyped JSON tree of every layer in the project.
pub(crate) fn revision(doc: &commands::Document) -> Result<String, String> {
    use std::{
        hash::{DefaultHasher, Hasher},
        io::{self, Write},
    };
    #[derive(Default)]
    struct Digest(DefaultHasher);
    impl Write for Digest {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.write(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut sink = io::BufWriter::new(Digest::default());
    serde_json::to_writer(&mut sink, doc).map_err(|err| err.to_string())?;
    sink.flush().map_err(|err| err.to_string())?;
    Ok(format!("{:016x}", sink.get_ref().0.finish()))
}
const EXTRA: &[&str] = &[
    "Frame selection",
    "Convert to section",
    "Combine as variants",
    "Create instance",
    "Horizontal",
    "Vertical",
    "Grid",
    "Remove auto layout",
    "Inspect CSS",
    "Copy as CSS",
    "Paste here",
    "Rename",
    "Component configuration",
];
fn commands(ed: Editor) -> impl Iterator<Item = &'static str> {
    chrome::GROUPS
        .iter()
        .flat_map(|(title, list)| {
            if list.is_empty() {
                std::slice::from_ref(title)
            } else {
                list
            }
        })
        .chain(EXTRA)
        .copied()
        .filter(move |s| *s != "Settings" && chrome::available(ed, s))
}
pub(crate) fn execute(ed: Editor, q: &V) -> ResultV {
    let op = q["op"].as_str().unwrap_or("");
    if ed.settings.open.get() {
        return Err("Close private settings before using MCP".into());
    }
    if op == "editor_ui" {
        #[cfg(target_os = "macos")]
        return crate::native_input::perform(q);
        #[cfg(not(target_os = "macos"))]
        return Err("Native input requires macOS".into());
    }
    let snapshot = ed.snapshot();
    let rev = revision(&snapshot)?;
    if let Some(token) = q.get("revision")
        && token != &rev
    {
        return Err("Document changed, inspect again".into());
    }
    if let Some(result) = design::handle(ed, q, &snapshot, &rev) {
        return result;
    }
    let name = q["name"].as_str().unwrap_or("");
    match op {
        "get_comments" | "editor_comment" => return pins::run(ed, q, &snapshot, &rev),
        "editor_project" => return files::run(ed, q, &snapshot, &rev),
        "editor_inspect" => {
            let data = match q["view"].as_str().unwrap_or("summary") {
                "summary" => {
                    json!({"title":snapshot.title,"pages":snapshot.pages,"page":snapshot.page,"selection":ed.ids(),"camera":ed.camera.get(),"zoom":(ed.zoom_factor()*10000.).round()/100.,"tool":ed.tool.get(),"mode":MODES[ed.motion.mode.get()],"snap":ed.options.snap.get(),"tab":ed.tab.get(),"popup":ed.popup.get(),"catalog":ed.catalog.status.get(),"count":ed.page_ids().len(),"preview":ed.preview.get(),"overlay":ed.motion.overlay.get(),"motion":{"time":ed.motion.time.get(),"duration":motion::duration(ed),"playing":ed.motion.playing.get()},"native_input":cfg!(target_os="macos")})
                }
                "layers" => {
                    let open=ed.open_layers.get().into_iter().collect::<std::collections::HashSet<_>>();
                    let query = name.to_lowercase();
                    let offset=q["offset"].as_u64().unwrap_or(0) as usize;
                    V::Array(snapshot.order.iter().copied()
                        .filter(|&id| {
                            let l=&snapshot.layers[id];
                            l.page == snapshot.page && (query.is_empty() || l.name.to_lowercase().contains(&query))
                        })
                        .skip(offset).take(100)
                        .map(|id| {
                            let l=&snapshot.layers[id];
                            json!({"id":id,"name":l.name,"parent":l.parent,"visible":l.visible,"locked":l.locked,"expanded":open.contains(&id),"kind":editor::TOOLS.get(l.kind),"bounds":bounds(l)})
                        }).collect())

                }
                "selection" => json!(
                    ed.ids()
                        .iter()
                        .map(|&id| json!({"id":id,"bounds":bounds(&snapshot.layers[id]),"layer":snapshot.layers[id]}))
                        .collect::<Vec<_>>()
                ),
                "handoff" => {
                    let ids=if q.get("ids").is_some(){page_ids(ed,q)?}else{ed.ids()};
                    if !(1..=100).contains(&ids.len()){return Err("Inspect 1–100 layers".into())}
                    V::Array(ids.into_iter().map(|id|json!({"id":id,"spec":menu::handoff(ed,id)})).collect())
                }
                "catalog" => ed.catalog.inspect(),
                "commands" => {
                    let flags=ed.canvas_flags().into_iter().map(|(name,flag,_)|(name.to_owned(),V::Bool(flag.get()))).collect::<serde_json::Map<_,_>>();
                    json!({"canvas_options":flags,"commands":commands(ed).collect::<std::collections::BTreeSet<_>>(),"actions":micron_mcp::EDITOR_ACTIONS,"edit_steps":micron_mcp::EDIT_STEPS,"stroke_joins":STROKE_JOINS,"effects":paint::EFFECTS,"effect_styles":ed.background().effect_styles.keys().collect::<Vec<_>>(),"tools":editor::TOOLS,"tabs":vec!["File","Agents","Assets","Tools","Variables"]})
                }
                "document" => json!(&snapshot)
                    .pointer(q["path"].as_str().unwrap_or(""))
                    .ok_or("Unknown document path")?
                    .clone(),
                _ => return Err("Invalid view".into()),
            };
            return Ok(json!({"revision":rev,"data":data}));
        }
        "editor_edit" => {
            if q["revision"] != rev {
                return Err("Inspect first and supply revision".into());
            }
            let mut doc = json!(&snapshot);
            let refs = edit(&mut doc, q["steps"].as_array().ok_or("Missing steps")?)?;
            let mut next: commands::Document = document::decode_at(&doc)?;
            // MCP edits append slots or tombstone them; local IDs never come from the client.
            next.archive_id = snapshot.archive_id;
            for (l, before) in next.layers.iter_mut().zip(&snapshot.layers) {
                l.archive_id = before.archive_id;
            }
            for (page, before) in next.backgrounds.iter_mut().zip(&snapshot.backgrounds) {
                page.archive_id = before.archive_id;
            }
            transaction::resolve_bindings(&mut next, &snapshot)?;
            document::validate(&next)?;
            let dry = match q.get("dry_run") {
                None => false,
                Some(v) => v.as_bool().ok_or("Expected dry_run boolean")?,
            };
            if next.layers != snapshot.layers || next.order != snapshot.order {
                transaction::layout_changes(&mut next, &snapshot)?;
            }
            let geometry = refs
                .as_object()
                .unwrap()
                .iter()
                .filter_map(|(alias, id)| {
                    Some((
                        alias.clone(),
                        json!(bounds(next.layers.get(id.as_u64()? as usize)?)),
                    ))
                })
                .collect::<serde_json::Map<_, _>>();
            let summary = json!({"layer_count":next.order.len(),"selection":next.selection,"title":next.title,"page":next.page,"bounds":geometry,"revision":revision(&next)?});
            if !dry && next != snapshot {
                batch(|| {
                    ed.checkpoint();
                    ed.motion.strip.clear();
                    ed.restore(next)
                });
            }
            return Ok(
                json!({"revision":revision(&ed.snapshot())?,"refs":refs,"dry_run":dry,"selection":ed.ids(),"proposed":summary}),
            );
        }
        "editor_action" => {
            match q["action"].as_str().unwrap_or("") {
                "command" => {
                    let cmd = commands(ed).find(|&v| v == name).ok_or("Unknown command")?;
                    if cmd == "Select matching layers" && !ed.can_select_matching() {
                        return Err("No additional matching layers".into());
                    }
                    if cmd == "Tidy up" && !ed.can_tidy() {
                        return Err("Select at least three movable sibling layers".into());
                    }
                    if cmd == "Create instance"
                        && !ed.selected.get().is_some_and(|i| ed.get(i).component)
                    {
                        return Err("Select a component".into());
                    }
                    if EXTRA.contains(&cmd) {
                        context::run(ed, cmd)
                    } else {
                        chrome::run(ed, cmd)
                    }
                }
                "set_layers" | "outline" => layer_action(ed, q, &snapshot, &rev)?,
                "canvas_option" => {
                    let (_, flag, _) = ed
                        .canvas_flags()
                        .into_iter()
                        .find(|(key, _, _)| *key == name)
                        .ok_or("Unknown canvas option")?;
                    flag.set(q["enabled"].as_bool().ok_or("Expected enabled")?);
                }
                "set_radii" => {
                    if q["revision"] != rev {
                        return Err("Inspect first and supply revision".into());
                    }
                    let ids = page_ids(ed, q)?;
                    let corners: [i32; 4] = serde_json::from_value(q["radii"].clone())
                        .map_err(|_| "Expected four radii")?;
                    if ids.is_empty()
                        || corners.iter().any(|v| !(0..=100000).contains(v))
                        || ids.iter().any(|&i| {
                            let l = &snapshot.layers[i];
                            l.locked
                                || l.is_group
                                || l.style.contours.is_some()
                                || !matches!(l.kind, 1 | 2 | 5)
                                || ed.ancestors_match(i, |_, p| p.locked)
                        })
                    {
                        return Err("Expected editable rectangles, frames or sections and radii in 0..100000".into());
                    }
                    ed.checkpoint();
                    ed.modify_indexed(ids, |_, l| {
                        l.radius = corners[0];
                        l.style.corners = (corners != [corners[0]; 4]).then_some(corners)
                    });
                }
                "select" => ed.select(page_ids(ed, q)?),
                "navigate" => {
                    if !matches!(name, "enter" | "shift+enter" | "tab" | "shift+tab") {
                        return Err("Expected navigation key".into());
                    }
                    ed.navigate(name)
                }
                "mode" => {
                    let mode = MODES
                        .iter()
                        .position(|&m| m == name)
                        .ok_or("Unknown mode")?;
                    if ed.preview.get() {
                        return Err("Exit preview before switching mode".into());
                    }
                    toolbar::mode(ed, mode);
                }
                "snap" => ed
                    .options
                    .snap
                    .set(q["enabled"].as_bool().ok_or("Expected enabled")?),
                "align" | "align_parent" | "distribute_edges" => {
                    let side = ["left", "center", "right", "top", "middle", "bottom", "both"]
                        .iter()
                        .position(|&k| k == name)
                        .ok_or("Unknown alignment")?;
                    if q["action"] == "distribute_edges" {
                        if side == 6 {
                            return Err("Unknown distribution axis".into());
                        }
                        ed.distribute_edges(side)
                    } else if !ed.align_selection(side, q["action"] == "align_parent") {
                        return Err("Select movable layers inside frames".into());
                    }
                }
                "select_region" => {
                    if q["revision"] != rev {
                        return Err("Stale document revision".into());
                    }
                    let rect = commands::Bounds {
                        x: coord(q, "x")?.round() as i32,
                        y: coord(q, "y")?.round() as i32,
                        w: coord(q, "width")?.round() as i32,
                        h: coord(q, "height")?.round() as i32,
                    };
                    if rect.w <= 0 || rect.h <= 0 {
                        return Err("Expected positive region size".into());
                    }
                    let (deep, toggle, scope) = match name {
                        "replace" => (false, false, vec![]),
                        "deep" => (true, false, vec![]),
                        "toggle" => (false, true, ed.matching_scope()),
                        "deep_toggle" => (true, true, vec![]),
                        _ => return Err("Unknown region selection mode".into()),
                    };
                    ed.select(ed.region_selection(rect, deep, toggle, &scope));
                }
                "smart_resize" => {
                    if q["revision"] != rev {
                        return Err("Stale document revision".into());
                    }
                    let anchor = match name {
                        "start" => 0.,
                        "center" => 0.5,
                        "end" => 1.,
                        _ => return Err("Expected start, center or end anchor".into()),
                    };
                    ed.resize_smart(
                        &page_ids(ed, q)?,
                        [coord(q, "x")?, coord(q, "y")?],
                        [anchor; 2],
                    )?;
                }
                "smart_duplicate" | "smart_delete" => {
                    if q["revision"] != rev {
                        return Err("Stale document revision".into());
                    }
                    ed.edit_smart_layers(&page_ids(ed, q)?, q["action"] == "smart_duplicate")?;
                }
                "smart_reorder" => {
                    if q["revision"] != rev {
                        return Err("Stale document revision".into());
                    }
                    let ids = page_ids(ed, q)?;
                    let [from @ .., to] = ids.as_slice() else {
                        return Err("Expected source and target IDs".into());
                    };
                    let swap = match name {
                        "insert" => false,
                        "swap" => true,
                        _ => return Err("Expected insert or swap".into()),
                    };
                    ed.reorder_smart(from, *to, swap)?;
                }
                "set_spacing" => {
                    let axis = match name {
                        "horizontal" => 0,
                        "vertical" => 1,
                        _ => return Err("Unknown axis".into()),
                    };
                    ed.set_smart_spacing(axis, coord(q, "gap")?, false)?;
                }
                "distribute" | "pack" => {
                    let axis = match name {
                        "horizontal" => 0,
                        "vertical" => 1,
                        _ => return Err("Unknown axis".into()),
                    };
                    if q["action"] == "pack" {
                        ed.pack(axis)
                    } else {
                        ed.distribute(axis == 0)
                    }
                }
                "preview_trigger" if ed.preview.get() => {
                    let ids = page_ids(ed, q)?;
                    let [id] = ids.as_slice() else {
                        return Err("Expected one layer in ids".into());
                    };
                    if !ed.visible(*id) {
                        return Err("Hidden trigger".into());
                    }
                    let event = serde_json::from_value(q["name"].clone())
                        .map_err(|_| "Expected click, hover, press or drag")?;
                    prototype::trigger(ed, *id, event)
                }
                "swap_variant" => {
                    let [id] = ed.ids()[..] else {
                        return Err("Select one instance".into());
                    };
                    let source = ed.get(id).source.ok_or("Expected an instance")?;
                    let next = q["to"]
                        .as_u64()
                        .map(|v| v as usize)
                        .filter(|v| snapshot.order.contains(v))
                        .ok_or("Expected target variant ID")?;
                    let set = ed.get(source).parent.ok_or("No variant set")?;
                    if ed.get(id).locked
                        || ed.get(next).parent != Some(set)
                        || variants::default_member(ed, set).is_none()
                    {
                        return Err(
                            "Expected an unlocked instance and a member of its variant set".into(),
                        );
                    }
                    variants::swap(ed, id, source, next)
                }
                "preview_next" if ed.preview.get() => motion::advance(ed, 1),
                "preview_previous" if ed.preview.get() => motion::advance(ed, -1),
                "preview_back" if ed.preview.get() => motion::back(ed),
                "fit_page" => ed.fit(true),
                "fit_selection" => ed.fit(false),
                "present" => ed.present(),
                "exit_preview" if ed.preview.get() => motion::exit(ed),
                "add_page" | "rename_page" => {
                    let mut doc = snapshot.clone();
                    let title = name.trim();
                    if title.is_empty() {
                        return Err("Expected page name".into());
                    }
                    if q["action"] == "add_page" {
                        doc.page = doc.pages.len();
                        doc.pages.push(title.into());
                        doc.backgrounds
                            .push(snapshot.backgrounds[snapshot.page].for_new_page());
                        doc.selection.clear();
                    } else {
                        let page = q["page"].as_u64().ok_or("Missing page")? as usize;
                        *doc.pages.get_mut(page).ok_or("Unknown page")? = title.into();
                    }
                    document::validate(&doc)?;
                    if doc != snapshot {
                        ed.checkpoint();
                        ed.restore(doc)
                    }
                }
                "delete_page" if snapshot.pages.len() == 1 => {
                    return Err("Cannot delete the last page".into());
                }
                "duplicate_page" if snapshot.pages.len() >= 500 => {
                    return Err("Page limit reached".into());
                }
                "page" | "move_page" | "duplicate_page" | "delete_page" => {
                    let page = q["page"].as_u64().ok_or("Missing page")? as usize;
                    if page >= snapshot.pages.len() {
                        return Err("Unknown page".into());
                    }
                    match q["action"].as_str() {
                        Some("page") => ed.switch(page),
                        Some("move_page") => ed.move_page(
                            page,
                            q["to"]
                                .as_u64()
                                .map(|i| i as usize)
                                .filter(|&i| i < snapshot.pages.len())
                                .ok_or("Unknown destination")?,
                        ),
                        Some("duplicate_page") => {
                            if snapshot.layers.len()
                                + snapshot
                                    .order
                                    .iter()
                                    .filter(|&&i| snapshot.layers[i].page == page)
                                    .count()
                                > 10000
                            {
                                return Err("Layer limit reached".into());
                            }
                            ed.duplicate_page(page)
                        }
                        _ => ed.delete_page(page),
                    }
                }
                "tool" => ed.choose(
                    editor::TOOLS
                        .iter()
                        .position(|&v| v == name)
                        .ok_or("Unknown tool")?,
                ),
                "tab" => {
                    ed.minimized.set(false);
                    ed.tab.set(
                        ["File", "Agents", "Assets", "Tools", "Variables"]
                            .iter()
                            .position(|&v| v == name)
                            .ok_or("Unknown tab")?,
                    )
                }
                "insert" => ed
                    .catalog
                    .data
                    .get()
                    .kits
                    .iter()
                    .filter(|k| ed.catalog.enabled(&k.name))
                    .filter(|k| q.get("kit").is_none_or(|v| v == &k.name))
                    .flat_map(|k| &k.items)
                    .find(|a| a.name == name)
                    .ok_or("Unknown asset")?
                    .insert(ed),
                "enable_kit" | "disable_kit" => {
                    ed.catalog.set_kit(name, q["action"] == "enable_kit")?
                }
                "install_plugin" | "uninstall_plugin" => {
                    let data = ed.catalog.data.get();
                    let t = data
                        .tools
                        .iter()
                        .find(|t| t.plugin.as_ref().is_some_and(|p| p.id == name))
                        .ok_or("Unknown plugin id")?;
                    ed.catalog.set_plugin(t, q["action"] == "install_plugin")?
                }
                "run" => {
                    let data = ed.catalog.data.get();
                    let t = data
                        .tools
                        .iter()
                        .find(|t| t.name == name)
                        .ok_or("Unknown tool")?;
                    if t.plugin.is_some() {
                        ed.catalog.run_plugin(ed, t)?
                    } else {
                        panels::tool(ed, t.action)
                    }
                }
                "refresh" if ed.catalog.configured => ed.catalog.refresh(),
                "refresh" => return Err("Catalog not configured".into()),
                "move" => {
                    let (dx, dy) = (coord(q, "x")?, coord(q, "y")?);
                    if ed.branch().into_iter().any(|i| {
                        let l = &snapshot.layers[i];
                        (l.exact(0) + dx).round().abs() >= 1e7
                            || (l.exact(1) + dy).round().abs() >= 1e7
                    }) {
                        return Err("Move exceeds document bounds".into());
                    }
                    ed.translate_precise(dx, dy, true)?
                }
                "camera" => {
                    let pos = (coord(q, "x")? as f32, coord(q, "y")? as f32);
                    if q.get("zoom").is_some() {
                        ed.set_zoom(number(q, "zoom")?.clamp(1, 6400))
                    }
                    ed.camera.set(pos)
                }
                "mute_track" => {
                    let ids = page_ids(ed, q)?;
                    let [i] = ids.as_slice() else {
                        return Err("Expected one layer".into());
                    };
                    let t = q["track"]
                        .as_u64()
                        .filter(|&t| t < 20)
                        .ok_or("Invalid track")? as usize;
                    let mute = q["muted"].as_bool().ok_or("Expected muted boolean")?;
                    if q["revision"] != rev || !ed.get(*i).style.keys.iter().any(|k| k.track == t) {
                        return Err("Supply current revision and existing track".into());
                    }
                    ed.motion.mute_track(*i, t, mute);
                }
                "play_pause" => ed.motion.toggle(motion::duration(ed)),
                "timeline" => {
                    if q["revision"] != rev {
                        return Err("Supply current revision".into());
                    }
                    ed.motion.configure_timeline(ed, &q["timeline"])?;
                    return Ok(
                        json!({"revision":rev,"timeline":ed.motion.timeline_info(motion::duration(ed))}),
                    );
                }
                "seek" => motion::seek_to(ed, number(q, "ms")?.clamp(0, motion::duration(ed))),
                "escape" => ed.escape(),
                _ => return Err("Unknown action".into()),
            }
        }
        "editor_export" | "get_screenshot" => {
            let name = if op == "get_screenshot" { "PNG" } else { name };
            use base64::Engine;
            let format = export::FORMATS
                .into_iter()
                .find(|&f| f == name)
                .ok_or("Invalid export format")?;
            let scale = match q.get("scale") {
                None => 1,
                Some(v) => v
                    .as_u64()
                    .filter(|s| (1..=4).contains(s))
                    .ok_or("Expected integer scale 1–4")? as usize,
            };
            let sample = sample_time(q, motion::duration(ed))?;
            let svg_flag = |key: &str| -> Result<bool, String> {
                match q.get(key) {
                    None => Ok(false),
                    Some(v) if format == "SVG" => {
                        v.as_bool().ok_or_else(|| format!("Expected {key} boolean"))
                    }
                    _ => Err(format!("{key} requires SVG")),
                }
            };
            let include_ids = svg_flag("include_ids")?;
            let outline_text = svg_flag("outline_text")?;
            let overlap = match q.get("include_overlaps") {
                None => false,
                Some(v) => v.as_bool().ok_or("Expected include_overlaps boolean")?,
            };
            let pixelated = match q.get("resampling") {
                None => false,
                Some(v) if v == "detailed" => false,
                Some(v) if v == "pixelated" => true,
                _ => return Err("Invalid resampling".into()),
            };
            let (layers, bg, bounds) = if q.get("ids").is_some() || sample.is_some() {
                let roots = if q.get("ids").is_some() {
                    page_ids(ed, q)?
                } else {
                    ed.ids()
                };
                let all = roots.is_empty();
                // An explicit slice ID clips the page just like a selected slice.
                let slice = match roots.as_slice() {
                    [i] if snapshot.layers[*i].kind == document::SLICE_KIND => {
                        let l = &snapshot.layers[*i];
                        Some((l.x, l.y, l.x + l.w, l.y + l.h))
                    }
                    _ => None,
                };
                let mask = tree::subtree_mask(&snapshot.layers, roots);
                let live = ed
                    .page_ids()
                    .into_iter()
                    .filter(|&i| {
                        snapshot.layers[i].kind != document::SLICE_KIND
                            && (slice.is_some() || overlap || all || mask[i] == Some(true))
                            && ed.visible(i)
                    })
                    .collect::<Vec<_>>();
                let bg = ed.background();
                let mut layers = export::compact_selection(ed, &live);
                if let Some(ms) = sample {
                    for (l, &id) in layers.iter_mut().zip(&live) {
                        let pose = motion::pose_at(&snapshot.layers, &snapshot.layers[id], ms);
                        (l.x, l.y, l.w, l.h, l.angle, l.opacity) =
                            (pose.x, pose.y, pose.w, pose.h, pose.angle, pose.opacity);
                        motion::apply_paint(l, pose);
                        l.style.keys.clear();
                    }
                }
                let bounds = if slice.is_some() {
                    slice
                } else if overlap && !all {
                    Some(
                        export::selected_bounds(&layers, |index| mask[live[index]] == Some(true))
                            .ok_or("No visible layers")?,
                    )
                } else {
                    None
                };
                (
                    layers,
                    (all && bg.visible && bg.export).then_some(bg),
                    bounds,
                )
            } else {
                let (layers, bounds) = export::region(ed, overlap);
                (layers, ed.export_background(), bounds)
            };
            let profile = match q.get("color_profile") {
                None => export::Profile::File,
                Some(v) if v == "file" => export::Profile::File,
                Some(v) if v == "srgb" => export::Profile::Srgb,
                Some(v) if v == "display-p3" && matches!(format, "PNG" | "JPEG" | "PDF") => {
                    export::Profile::DisplayP3
                }
                _ => return Err("Invalid color profile for export format".into()),
            };
            let bytes = export::encode_region(
                &layers,
                scale,
                format,
                bg,
                bounds,
                export::ExportOptions {
                    profile,
                    pixelated,
                    include_ids,
                    outline_text,
                },
            )?;
            if let Some(filename) = q.get("filename") {
                let path = files::export_file(
                    ed,
                    filename.as_str().ok_or("Expected filename")?,
                    format,
                    &bytes,
                )?;
                return Ok(json!({"file":path,"bytes":bytes.len(),"revision":rev,"kind":format}));
            }
            return Ok(
                json!({"revision":rev,"format":format,"base64":base64::engine::general_purpose::STANDARD.encode(bytes)}),
            );
        }
        _ => return Err("Unknown editor tool".into()),
    }
    Ok(json!({"revision":revision(&ed.snapshot())?,"selection":ed.ids(),"page":ed.page.get()}))
}
fn number(q: &V, key: &str) -> Result<i32, String> {
    q[key]
        .as_i64()
        .filter(|x| x.abs_diff(0) <= 1_000_000)
        .map(|x| x as i32)
        .ok_or_else(|| format!("Invalid {key}"))
}

fn layer_action(ed: Editor, q: &V, snapshot: &commands::Document, rev: &str) -> Result<(), String> {
    let ids = page_ids(ed, q)?;
    if ids.is_empty() {
        return Err("Expected layer IDs".into());
    }
    if q["action"] == "set_layers" {
        if q["revision"] != rev {
            return Err("Inspect first and supply revision".into());
        }
        let flag = |key: &str| {
            q.get(key)
                .map(|v| v.as_bool().ok_or_else(|| format!("Expected boolean {key}")))
                .transpose()
        };
        let visible = flag("visible")?;
        let locked = flag("locked")?;
        if visible.is_none() && locked.is_none() {
            return Err("Specify visible or locked".into());
        }
        ed.set_layer_flags(&ids, visible, locked);
    } else {
        let expand = q["enabled"].as_bool().ok_or("Expected enabled")?;
        let parents = ed
            .page_ids()
            .into_iter()
            .filter_map(|i| snapshot.layers[i].parent)
            .collect::<std::collections::HashSet<_>>();
        if ids.iter().any(|id| !parents.contains(id)) {
            return Err("Expected layers with children".into());
        }
        ed.set_expanded(&ids, expand)
    }
    Ok(())
}
fn page_ids(ed: Editor, q: &V) -> Result<Vec<usize>, String> {
    let ids: Vec<usize> = serde_json::from_value(q["ids"].clone()).map_err(|_| "Expected ids")?;
    let mut page = ed
        .page_ids()
        .into_iter()
        .collect::<std::collections::HashSet<_>>();
    if ids.iter().any(|i| !page.remove(i)) {
        return Err("Expected unique current page IDs".into());
    }
    Ok(ids)
}
fn coord(q: &V, key: &str) -> Result<f64, String> {
    q[key]
        .as_f64()
        .filter(|n| n.abs() <= 1_000_000.)
        .map(numeric::thousandths)
        .ok_or_else(|| format!("Invalid {key}"))
}

fn sample_time(q: &V, end: i32) -> Result<Option<i32>, String> {
    if q.get("ms").is_none() {
        return Ok(None);
    }
    let ms = number(q, "ms")?;
    if !(0..=end).contains(&ms) {
        return Err("Sample outside page duration".into());
    }
    Ok(Some(ms))
}

#[cfg(test)]
mod coverage {
    use super::*;
    #[test]
    fn mcp_composite_playhead_and_conflict_rollback() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            ed.project_open.set(true);
            let run = |mut q: V| {
                q["revision"] = json!(revision(&ed.snapshot()).unwrap());
                execute(ed, &q)
            };
            run(json!({"op":"editor_edit","steps":[
                {"op":"create","as":"box","props":{"w":100,"h":80}},
                {"op":"animation","id":"box","props":{"style":"Pulse","delay_ms":200,"duration_ms":600}},
                {"op":"select","ids":["box"]}
            ]})).unwrap();
            let sample = run(json!({"op":"get_motion","ms":500})).unwrap();
            assert_eq!(
                sample["animation_styles"]["cycle"]
                    .as_array()
                    .unwrap()
                    .len(),
                12
            );
            assert_eq!(sample["layers"][0]["pose"]["bounds"][2], 115);
            assert_eq!(sample["layers"][0]["pose"]["opacity"], 60);
            let before = ed.snapshot();
            assert!(
                run(json!({"op":"editor_edit","steps":[
                    {"op":"animation","id":0,"props":{"style":"Spin"}},
                    {"op":"animation","id":0,"props":{"style":"Rise"}}
                ]}))
                .is_err()
            );
            assert!(before == ed.snapshot());
        });
        owner.dispose();
    }

    #[test]
    fn mcp_animations_and_instance_commands() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            ed.project_open.set(true);
            let run = |mut q: V| {
                q["revision"] = json!(revision(&ed.snapshot()).unwrap());
                execute(ed, &q)
            };
            let mut q = json!({"op":"editor_edit","dry_run":true,"steps":[
                {"op":"create","as":"box","props":{"x":300,"w":200,"h":100}},
                {"op":"animation","id":"box","props":{"kind":"slide","delay_ms":100,"amount":150}},
                {"op":"animation","id":"box","props":{"kind":"scale","amount":120}},
                {"op":"select","ids":["box"]}
            ]});
            run(q.clone()).unwrap();
            assert!(ed.layers.get().is_empty());
            q["dry_run"] = json!(false);
            run(q).unwrap();
            let info = run(json!({"op":"get_motion","ms":0,"key_offset":4})).unwrap();
            let layer = &info["layers"][0];
            assert_eq!(layer["tracks"][0]["end_ms"], 600);
            assert_eq!(layer["tracks"][1]["count"], 2);
            // The slide shifts the center by 150. Scaling preserves that center.
            assert_eq!(layer["pose"]["bounds"][0], 300 + 200 / 2 - 150 - 240 / 2);
            assert_eq!(layer["pose"]["bounds"][2], 240);
            let muted=run(json!({"op":"editor_action","action":"mute_track","ids":[0],"track":1,"muted":true})).unwrap();
            assert_eq!(muted["revision"], info["revision"]);
            assert_eq!(motion::world_pose(ed, 0).x, 300 + 200 / 2 - 240 / 2);
            assert_eq!(motion::world_pose(ed, 0).w, 240);
            let sampled = run(json!({"op":"get_motion","ms":0})).unwrap();
            assert_eq!(sampled["layers"][0]["tracks"][0]["preview_muted"], true);
            assert_eq!(
                sampled["layers"][0]["pose"]["bounds"],
                layer["pose"]["bounds"]
            );
            ed.motion.stop();
            assert_eq!(ed.motion.muted_tracks(0), 0);
            for props in [
                json!({"kind":"slide"}),
                json!({"kind":"fade","duration_ms":0}),
                json!({"kind":"rotate","delay_ms":20000}),
                json!({"kind":"size","width":10,"height":0,"replace":true}),
                json!({"kind":"fade","distance":4}),
            ] {
                assert!(run(json!({"op":"editor_edit","steps":[{"op":"animation","id":0,"props":props}]})).is_err());
                assert_eq!(ed.get(0).style.keys.len(), 4);
            }
            run(json!({"op":"editor_edit","steps":[{"op":"clear_track","track":1,"id":0},{"op":"animation","id":0,"props":{"kind":"size","width":120,"height":100,"replace":true}}]})).unwrap();
            assert_eq!(ed.get(0).style.keys.len(), 2);
            let component =
                |action: &str| run(json!({"op":"manage_component","action":action})).unwrap();
            component("create");
            component("instantiate");
            let id = ed.ids()[0];
            assert_eq!(ed.get(id).source, Some(0));
            ed.edit(id, |v| v.fill = 0x123456);
            component("push");
            assert_eq!(ed.get(0).fill, 0x123456);
            assert!(ed.get(id).overrides.is_empty());
            assert_eq!(ed.get(0).x, 300);
            ed.edit(id, |v| v.fill = 0x654321);
            component("reset");
            assert_eq!(ed.get(id).fill, 0x123456);
            component("detach");
            assert_eq!(ed.get(id).source, None);
            ed.history(false);
            assert_eq!(ed.get(id).source, Some(0));
        });
        owner.dispose();
    }
    #[test]
    fn layer_actions_validate_before_writing_and_preserve_redo() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            ed.project_open.set(true);
            let run = |q: V| execute(ed, &q);
            let rev = revision(&ed.snapshot()).unwrap();
            let doc = run(json!({"op":"editor_edit","revision":rev,"steps":[
                {"op":"create","kind":"Frame","as":"outer"},
                {"op":"create","kind":"Frame","as":"nested","props":{"parent":"outer"}},
                {"op":"create","kind":"Rectangle","as":"leaf","props":{"parent":"nested"}}
            ]}))
            .unwrap();
            let refs = &doc["refs"];
            let ids = json!([refs["nested"], refs["leaf"]]);
            ed.open_layers.set(vec![]);
            assert!(
                run(json!({"op":"editor_action","action":"outline","ids":ids,"enabled":true}))
                    .is_err()
            );
            assert!(ed.open_layers.get().is_empty());
            run(json!({"op":"editor_action","action":"outline","ids":[refs["nested"]],"enabled":true})).unwrap();
            assert_eq!(ed.open_layers.get().len(), 2);
            let flags = json!({"op":"editor_action","action":"set_layers","ids":ids,"visible":false,"locked":true,"revision":doc["revision"]});
            run(flags.clone()).unwrap();
            assert!(run(flags.clone()).is_err());
            let leaf = refs["leaf"].as_u64().unwrap() as usize;
            assert!(ed.get(leaf).locked && !ed.get(leaf).visible);
            ed.history(false);
            assert!(!ed.get(leaf).locked && ed.get(leaf).visible);
            ed.set_layer_flags(&[leaf], Some(true), None);
            ed.history(true);
            assert!(ed.get(leaf).locked && !ed.get(leaf).visible);
            let inspect = json!({"op":"editor_inspect","view":"commands"});
            let caps = run(inspect.clone()).unwrap();
            let options = caps["data"]["canvas_options"].as_object().unwrap();
            assert_eq!(options.len(), ed.canvas_flags().len());
            assert!(options.contains_key("Show outlines"));
            for (name, value) in options {
                run(json!({"op":"editor_action","action":"canvas_option","name":name,"enabled":!value.as_bool().unwrap()})).unwrap();
                assert_ne!(
                    run(inspect.clone()).unwrap()["data"]["canvas_options"][name],
                    *value
                );
            }
        });
        owner.dispose();
    }
    #[test]
    fn mcp_radii_match_dev_handoff() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            ed.project_open.set(true);
            for mode in ["dev", "design"] {
                execute(
                    ed,
                    &json!({"op":"editor_action","action":"mode","name":mode}),
                )
                .unwrap();
                let summary = execute(ed, &json!({"op":"editor_inspect"})).unwrap();
                assert_eq!(summary["data"]["mode"], mode);
            }
            for enabled in [false, true] {
                execute(
                    ed,
                    &json!({"op":"editor_action","action":"snap","enabled":enabled}),
                )
                .unwrap();
                assert_eq!(ed.options.snap.get(), enabled);
            }
            let rev = revision(&ed.snapshot()).unwrap();
            let result=execute(ed,&json!({"op":"editor_edit","revision":rev,"steps":[{"op":"create","as":"rect","kind":"Rectangle","props":{"w":120,"h":68}}]})).unwrap();
            let id = &result["refs"]["rect"];
            let update = json!({"op":"editor_action","action":"set_radii","ids":[id],"radii":[1,2,3,4],"revision":result["revision"]});
            execute(ed, &update).unwrap();
            assert!(execute(ed, &update).is_err());
            let inspect = json!({"op":"editor_inspect","view":"handoff","ids":[id]});
            let reply = execute(ed, &inspect).unwrap();
            let spec = &reply["data"][0]["spec"];
            assert_eq!(spec["box_model"]["corners"], json!([1, 2, 3, 4]));
            assert!(
                spec["css"]
                    .as_str()
                    .unwrap()
                    .contains("border-radius: 1px 2px 4px 3px")
            );
            ed.history(false);
            assert_eq!(
                execute(ed, &inspect).unwrap()["data"][0]["spec"]["box_model"]["corners"],
                json!([0, 0, 0, 0])
            );
        });
        owner.dispose();
    }
    #[test]
    fn mcp_design_workflow() {
        let runtime = ui::element::Runtime::default();
        let _guard = runtime.enter();
        let (owner, ()) = ui::element::create_root(|| {
            let ed = Editor::new(None);
            ed.project_open.set(true);
            let run = |q: V| execute(ed, &q).unwrap();
            let initial = run(json!({"op":"get_motion"}));
            let rev = &initial["revision"];
            let mut q = json!({"op":"editor_edit","revision":rev,"dry_run":true,"steps":[
                           {"op":"duration","ms":4000},
                           {"op":"create","kind":"Frame","as":"card","props":{"w":300,"h":140,"style":{"first_on_top":true,"include_strokes":true,"text_baseline":true}}},
                           {"op":"create","as":"label","props":{"parent":"card","target":"card","x":10,"y":10}},
                           {"op":"create_variable","id":27,"props":{"group":"Light","name":"Accent","value":"#112233"}},
                           {"op":"create_mode","value":"Night"},
                           {"op":"update_variable","id":27,"props":{"value":"#1122FF"}},
                           {"op":"create_variable","id":42,"props":{"group":"Dark","name":"Primary","alias":27}},
                           {"op":"bind_variable","id":"label","value":42},
                           {"op":"keyframe","id":"card","track":1,"ms":0,"props":{"x":0,"curve":[0,0,1000,1000]}},
                           {"op":"keyframe","id":"card","track":1,"ms":1000,"props":{"x":100}},
                           {"op":"move_keyframes","id":"card","track":1,"times":[0,1000],"delta_ms":500},
                           {"op":"keyframe","id":"card","track":5,"ms":500,"props":{"fill":0}},
                           {"op":"keyframe","id":"card","track":5,"ms":1500,"props":{"fill":16777215}},
                           {"op":"keyframe","id":"card","track":8,"ms":500,"props":{"radius":8}},
                           {"op":"keyframe","id":"card","track":11,"ms":500,"props":{"strength":37}},
            {"op":"keyframe","id":"card","track":12,"ms":500,"props":{"end_color":16711680}},
            {"op":"keyframe","id":"card","track":17,"ms":500,"props":{"bottom_right":25}},
            {"op":"keyframe","id":"card","track":18,"ms":500,"props":{"trim_start":20}},
            {"op":"keyframe","id":"card","track":19,"ms":500,"props":{"trim_end":85}},
            {"op":"keyframe","id":"card","track":6,"ms":500,"props":{"stroke_alpha":0}},
                           {"op":"select","ids":["card"]}
                       ]});
            let preview = run(q.clone());
            assert_eq!(preview["revision"], *rev);
            assert!(ed.layers.get().is_empty());
            q["dry_run"] = json!(false);
            let result = run(q.clone());
            assert_eq!(preview["proposed"]["revision"], result["revision"]);
            assert!(execute(ed, &q).is_err());
            let rev = &result["revision"];
            assert_eq!(ed.get(1).fill, 0x1122ff);
            let context = run(json!({"op":"get_design_context","ids":[0]}));
            let layout = &context["layers"][0]["layout"];
            for key in ["first_on_top", "include_strokes", "text_baseline"] {
                assert_eq!(layout[key], true, "{key}");
            }
            assert_eq!(layout["rank"], ed.get(0).style.rank);
            let timeline = run(
                json!({"op":"editor_action","action":"timeline","revision":rev,"timeline":{"active":true,"zoom":4,"snap_ms":25,"track":1,"selected_ms":[500,1500],"auto_key":true,"playback":"loop"}}),
            );
            assert_eq!(timeline["timeline"]["duration_ms"], 4000);
            assert_eq!(timeline["timeline"]["auto_key"], true);
            assert_eq!(timeline["timeline"]["selected_ms"], json!([500, 1500]));
            assert_eq!(
                run(json!({"op":"get_variable_bindings","variable_id":42}))["layers"][0]["bindings"]
                    ["Fill"],
                42
            );
            assert!(execute(ed,&json!({"op":"editor_action","revision":rev,"action":"timeline","timeline":{"zoom":16,"selected_ms":[999]}})).is_err());
            assert_eq!(run(json!({"op":"get_motion"}))["timeline"]["zoom"], 4);
            let sampled = run(json!({"op":"get_motion","ms":1000,"ids":[1]}));
            assert_eq!(sampled["layers"][0]["pose"]["bounds"][0], 60);
            assert_eq!(run(json!({"op":"get_prototype"}))["layers"][0]["target"], 0);
            let paint = run(json!({"op":"get_motion","ms":1000,"ids":[0]}));
            assert_eq!(paint["layers"][0]["pose"]["fill"], 0x808080);
            assert_eq!(paint["layers"][0]["pose"]["radius"], 8);
            assert_eq!(paint["layers"][0]["pose"]["trim_start"], 20);
            assert_eq!(paint["layers"][0]["pose"]["trim_end"], 85);
            assert_eq!(paint["layers"][0]["pose"]["stroke_alpha"], 0);
            assert_eq!(paint["layers"][0]["pose"]["strength"], 37);
            assert_eq!(paint["layers"][0]["pose"]["end_color"], 0xff0000);
            assert_eq!(paint["layers"][0]["pose"]["corners"], json!([8, 8, 8, 25]));
            let shot = run(json!({"op":"get_screenshot","ms":1000}));
            assert!(shot["base64"].as_str().unwrap().starts_with("iVBOR"));
            assert_eq!(ed.motion.time.get(), 0);
            run(
                json!({"op":"editor_edit","revision":rev,"steps":[{"op":"update","id":0,"props":{"variable_mode":"Default"}}]}),
            );
            let bound = run(json!({"op":"get_variable_bindings","variable_id":42}));
            assert_eq!(bound["layers"][0]["resolved_variable_mode"], "Default");
            assert!(bound["layers"][0]["variable_mode"].is_null());
            assert_eq!(ed.get(1).fill, 0x112233);
            ed.history(false);
            assert_eq!(ed.get(1).fill, 0x1122ff);
            for invalid in [
                json!({"op":"keyframe","id":0,"track":18,"ms":100,"props":{"trim_start":101}}),
                json!({"op":"keyframe","id":0,"track":14,"ms":100,"props":{"bottom_right":8}}),
                json!({"op":"update","id":0,"props":{"variable_mode":"Unknown"}}),
                json!({"op":"move_keyframes","id":0,"track":1,"times":[500],"delta_ms":1000}),
                json!({"op":"update_variable","id":27,"props":{"alias":42}}),
                json!({"op":"keyframe","id":0,"track":1,"ms":500,"props":{"curve":[0,0,1001,0]}}),
                json!({"op":"duration","ms":1000}),
            ] {
                assert!(
                    execute(
                        ed,
                        &json!({"op":"editor_edit","revision":rev,"steps":[invalid]})
                    )
                    .is_err()
                );
                assert_eq!(revision(&ed.snapshot()).unwrap(), *rev);
            }
            run(
                json!({"op":"editor_edit","revision":rev,"steps":[{"op":"switch_mode","value":"Default"},{"op":"keyframe","id":0,"track":1,"ms":500,"props":{"ease":2}}]}),
            );
            assert_eq!(ed.get(1).fill, 0x112233);
            assert!(ed.get(0).style.keys[0].curve.is_none());
            ed.history(false);
            assert_eq!(ed.get(1).fill, 0x1122ff);
            run(
                json!({"op":"editor_edit","revision":rev,"steps":[{"op":"unbind_variable","id":1,"value":42},{"op":"update_variable","id":27,"props":{"value":"#FFFFFF"}}]}),
            );
            assert!(ed.get(1).bindings.is_empty());
            assert_eq!(ed.get(1).fill, 0x1122ff);
        });
        owner.dispose();
    }
}
