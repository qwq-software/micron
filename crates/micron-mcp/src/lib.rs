//! Shared tool schemas and JSON-RPC replies. Transports own authentication and dispatch.
use serde_json::{Value as V, json};
pub fn schema(name: &str, desc: &str, props: V, required: &[&str]) -> V {
    json!({"name":name,"description":desc,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false},"annotations":{"readOnlyHint":matches!(name,"get_comments"|"list_comments"|"get_design_context"|"get_motion"|"get_variable_bindings"|"get_prototype"|"get_metadata"|"get_variable_defs"|"get_screenshot"|"check_design"|"get_components"|"list_windows"|"editor_inspect"|"get"|"list"|"history"|"libraries")}})
}
pub const EDITOR_ACTIONS: &[&str] = &[
    "canvas_option",
    "set_layers",
    "outline",
    "command",
    "select",
    "set_radii",
    "mode",
    "snap",
    "pack",
    "distribute_edges",
    "select_region",
    "smart_resize",
    "smart_duplicate",
    "smart_delete",
    "smart_reorder",
    "set_spacing",
    "navigate",
    "align",
    "align_parent",
    "distribute",
    "swap_variant",
    "preview_trigger",
    "preview_next",
    "preview_previous",
    "preview_back",
    "fit_page",
    "fit_selection",
    "present",
    "exit_preview",
    "page",
    "add_page",
    "rename_page",
    "move_page",
    "duplicate_page",
    "delete_page",
    "tool",
    "tab",
    "insert",
    "enable_kit",
    "disable_kit",
    "install_plugin",
    "uninstall_plugin",
    "run",
    "refresh",
    "move",
    "camera",
    "play_pause",
    "seek",
    "timeline",
    "mute_track",
    "escape",
];
pub const EDIT_STEPS: &[&str] = &[
    "create",
    "update",
    "effect",
    "boolean_path",
    "shape_builder",
    "offset_path",
    "simplify_path",
    "bend_path",
    "edit_width",
    "edit_nodes",
    "add_effect",
    "save_effect_style",
    "apply_effect_style",
    "remove_effect_style",
    "select",
    "set",
    "append",
    "create_mode",
    "switch_mode",
    "delete",
    "keyframe",
    "remove_keyframe",
    "animation",
    "clear_track",
    "move_keyframes",
    "duration",
    "create_variable",
    "update_variable",
    "bind_variable",
    "unbind_variable",
];
pub fn editor_tools() -> Vec<V> {
    let string = json!({"type":"string"});
    let int = json!({"type":"integer"});
    let scope = json!({"ids":{"type":"array","items":int},"offset":{"type":"integer","minimum":0},"revision":string});
    let mut tools = vec![
        schema(
            "get_comments",
            "Read draft pins, positions, authors, timestamps and replies. All pages by default. Filter by zero-based page/thread, status or text.",
            json!({"page":int,"thread":int,"search":string,"resolved":{"type":"boolean"},"limit":int,"offset":int,"revision":string}),
            &[],
        ),
        schema(
            "editor_comment",
            "Change draft pins. Current page by default. Create/move uses integer canvas x,y; create/reply needs body. Other than create, specify thread. Replies reopen threads.",
            json!({"action":{"enum":["create","reply","resolve","reopen","move"]},"page":int,"thread":int,"x":int,"y":int,"body":string,"revision":string}),
            &["action", "revision"],
        ),
        schema(
            "get_design_context",
            "Active selection and descendants, or page if empty. Includes auto layout, text, image crop, effects, bindings and links. Explicit ids override selection; [] means page. 50 layers per page, pixels.",
            scope.clone(),
            &[],
        ),
        schema(
            "get_metadata",
            "Active page tree, identifiers, kinds and world bounds. Filter by subtree ids.",
            scope.clone(),
            &[],
        ),
        schema(
            "get_components",
            "Component and instance metadata including source and code mapping on this page.",
            scope.clone(),
            &[],
        ),
        schema(
            "check_design",
            "Heuristic checks: parent overflow, spacing off the 4px grid and inconsistent text styles by layer name.",
            scope,
            &[],
        ),
        schema(
            "get_variable_bindings",
            "Find directly bound layers on the active page. Filter by variable_id or subtree ids. Returns property to variable IDs, 50 layers per offset.",
            json!({"ids":{"type":"array","items":int},"variable_id":{"type":"integer","minimum":0},"offset":{"type":"integer","minimum":0},"revision":string}),
            &[],
        ),
        schema(
            "get_motion",
            "Read timeline settings and animated layers on the current page. ids scopes subtrees. Supply ms to include static layers and sample world poses without seeking. Track summaries cover all keys. 50 layers per offset, 50 keys per layer per key_offset. Curve values are thousandths.",
            json!({"ids":{"type":"array","items":int},"offset":{"type":"integer","minimum":0},"key_offset":{"type":"integer","minimum":0},"ms":{"type":"integer","minimum":0,"maximum":20000},"revision":string}),
            &[],
        ),
        schema(
            "get_prototype",
            "Current-page links, triggers, overlays, conditions, transitions and preview state. Filter by subtree ids, 50 links per offset. Update target, interaction and style.prototype_fixed or style.prototype_sticky (mutually exclusive booleans for fixed or sticky top positioning) with editor_edit.",
            json!({"ids":{"type":"array","items":int},"offset":{"type":"integer","minimum":0},"revision":string}),
            &[],
        ),
        schema(
            "get_variable_defs",
            "Variable values, aliases, groups and modes. 100 per page.",
            json!({"offset":int,"revision":string}),
            &[],
        ),
        schema(
            "get_screenshot",
            "Optional ms samples animation without seeking. Render selection or page as PNG (canvas only, not OS chrome). ids=[] renders page.",
            json!({"ids":{"type":"array","items":int},"ms":{"type":"integer","minimum":0,"maximum":20000},"scale":{"type":"integer","minimum":1,"maximum":4},"revision":string}),
            &[],
        ),
        schema(
            "manage_component",
            "Create component from current selection, instantiate selected master, update master by id with props, or reset/detach the selected instance. push sends explicit overrides to the local main component and propagates to linked instances.",
            json!({"action":{"enum":["create","instantiate","update","reset","detach","push"]},"id":int,"props":{"type":"object"},"revision":string}),
            &["action", "revision"],
        ),
        schema(
            "code_mapping",
            "Read or set a passive component mapping (module#export) in the master description. Empty mapping clears it. Writes require revision.",
            json!({"id":int,"mapping":string,"revision":string}),
            &["id"],
        ),
        schema(
            "image_asset",
            "List, extract, replace with PNG/JPEG data URI or reuse from source layer. Writes require revision and destination id.",
            json!({"action":{"enum":["list","extract","replace","reuse"]},"id":int,"source":int,"uri":string,"offset":int,"revision":string}),
            &["action"],
        ),
        schema(
            "editor_inspect",
            "Start here. handoff returns Dev Mode CSS and box_model (padding top/right/bottom/left, content width/height, corners TL/TR/BL/BR) for ids or selection, max 100. Returns a revision and focused view. layers searches the active page by name (100 rows per page), selection gives full properties, document accepts JSON Pointer e.g. /layers/0/style, commands lists exact native names.",
            json!({"view":{"enum":["summary","layers","selection","document","commands","catalog","handoff"]},"ids":{"type":"array","items":int,"minItems":1,"maxItems":100,"uniqueItems":true},"name":string,"path":string,"offset":int}),
            &[],
        ),
        schema(
            "editor_edit",
            "One validated undoable transaction. boolean_path takes ids and props.action Union/Subtract/Intersect/Exclude/Flatten. shape_builder takes ids, props.action merge/extract/remove and props.points [[canvasX,canvasY],...]. edit_width takes id and props {positions: distinct arc positions 0..10000 in visible path order, action: set with width in px (0 to 4 times stroke weight), move with signed integer delta without crossing other points, or delete}. Compound move/erase nodes follow contour order without duplicate closing points. edit_nodes takes id and props.action move/erase/cut with zero-based nodes or lasso polygon in pixels relative to layer origin. move needs delta [dx,dy], cut opens one outgoing segment. paint toggles a closed region at normalized seed [x,y]. Vector steps take id and props: offset_path {amount: signed pixels, join: square or round} for closed paths including compound rings, simplify_path {detail: integer 0..100, 100 keeps all points}, bend_path {segment: zero-based index, handles: optional normalized [x1,y1,x2,y2]}. Use the last revision. create a named kind (Frame, Rectangle, Text, Ellipse…) with optional 'as' alias. update by id or alias. props.flow: 0 free, 1 vertical, 2 horizontal, 3 grid. w/h set that axis to Fixed unless props.style.sizing is explicit [widthMode,heightMode] (Fixed, Hug or Fill). props.style.lock_ratio preserves proportions on single-axis size updates. Supply both w and h to override. props.style.first_on_top selects auto layout canvas stacking (default false, last on top) without changing style.rank. props.style.stroke_join accepts round, miter or bevel. Rectangular props.style.stroke_side is 0 all, 1 top, 2 right, 3 bottom or 4 left. For shapes and paths props.style.width_profile is 0 uniform, 1 wedge, 2 taper, 3 quarter taper, 4 eye, 5 mirrored taper or 6 custom (width_samples: five percentages 0..100 along arc length). For custom strokes props.style.width_points maps arc-length positions 0..10000 (string keys) to width percentages 0..400. width_reversed flips direction. props merge recursively, parent, target, source and master_part may reference aliases. delete removes a subtree. save_effect_style/apply_effect_style take id and name, remove_effect_style takes name. Styles live on the current page. add_effect inserts above existing effects. effect updates the top effect (none clears the stack). Both use id, kind (Drop shadow, Inner shadow, Layer blur, Background blur, Noise, Texture, Glass, Shader, 3D transform, Perspective, none), optional props (blur, offset_x, offset_y, spread, tint, strength, muted, density, grain, frost, depth, tilt_x, tilt_y, tilt_z, hue, saturation, distance, yaw). keyframe and remove_keyframe use id, ms and track (0 pose, 1 position, 2 size, 3 rotation, 4 opacity, 5 fill (RGB integer), 6 stroke_color (RGB integer), 7 weight, 8 radius, 9 blur (0-256), 10 spread (-256..256), 11 strength (0-100), 12 end_color (RGB), 13 gradient_angle, 14 top_left, 15 top_right, 16 bottom_left, 17 bottom_right, 18 trim_start, 19 trim_end (percent), fill_alpha and stroke_alpha on tracks 5 and 6), optional props for values and ease (0–3, clears custom curve) or curve [x1,y1,x2,y2] in thousandths (0–1000; null resets). animation: id and props {style, delay_ms?, duration_ms?, replace?} for composite styles listed by get_motion.animation_styles. delay_ms is the absolute start in ms (default 0). Cycle writes one complete cycle. Existing affected tracks require replace:true. Alternatively props {kind: slide|scale|rotate|fade|size, amount (slide px, scale %, rotate degrees, fade opacity 0-100), direction (slide only: left/right/up/down), width and height (size only), out (bool), delay_ms, duration_ms (default 500), ease (default 2), replace (default false)}. Writes two keys within page duration; scale and size share track 2. clear_track: id and track removes all keys of that channel. move_keyframes: id, track, times array in ms and signed delta_ms, rejects collisions. duration: ms 1000–20000 in whole seconds for current page. x/y absolute px, w/h sizes (three decimals, see bounds in selection/layers), fill #RRGGBB or integer RGB, content text, flow 1 vertical 2 horizontal 3 grid. select ids. create_mode or switch_mode with value=mode name. create_variable: unique numeric id and props {name,group,value or alias,optional collection name}. Dark/Light/Fill use #RRGGBB; Radius, Stroke, Space, Height, Weight, Font Size, Line Height use integers. update_variable: id and props name, value (breaks alias) or alias (variable id/null), active mode. bind_variable or unbind_variable: layer id and value=variable id. set or append any document field via JSON Pointer. dry_run computes layout without applying. proposed.bounds maps created aliases to resulting [x,y,w,h].",
            json!({"revision":string,"dry_run":{"type":"boolean"},"steps":{"type":"array","minItems":1,"maxItems":256,"items":{"type":"object","required":["op"],"additionalProperties":false,"properties":{"op":{"enum":EDIT_STEPS},"id":{"type":["integer","string"]},"ids":{"type":"array","items":{"type":["integer","string"]}},"ms":int,"track":{"type":"integer","minimum":0,"maximum":19},"times":{"type":"array","minItems":1,"maxItems":256,"uniqueItems":true,"items":int},"delta_ms":int,"kind":string,"name":string,"as":string,"props":{"type":"object"},"path":string,"value":{}}}}}),
            &["revision", "steps"],
        ),
        schema(
            "editor_action",
            "canvas_option takes name from editor_inspect commands canvas_options and enabled boolean. set_layers requires revision, ids and visible and/or locked booleans. outline takes ids and enabled to expand or collapse branches, including ancestors on expand. mode takes name draw/design/motion/dev. snap takes enabled. select_region requires revision, world x,y,width,height in pixels and name replace, deep, toggle (Shift, matching layers when available), or deep_toggle. smart_resize requires revision, marked ids (one for grids), x and y size deltas in pixels and name start, center or end for the fixed anchor. smart_duplicate and smart_delete require revision and marked ids within the current evenly spaced selection and reflow neighbors. smart_reorder requires revision, ids [source,...,target] within the current evenly spaced selection and name insert or swap. Multiple sources are allowed only for insert in a row or column. It preserves stacking order. set_spacing takes name horizontal/vertical and gap in pixels for evenly spaced siblings. pack takes name horizontal/vertical; distribute_edges takes left/center/right/top/middle/bottom. Both operate on the selection. set_radii requires revision, ids and four integer radii in top-left, top-right, bottom-left, bottom-right order. Use exact name from commands for command, tab or tool. Catalog insert uses asset name and optional kit, run uses tool name. move by x,y or center camera at x,y with zoom percent. navigate name enter/shift+enter/tab/shift+tab. align name left/center/right/top/middle/bottom/both. align_parent uses the same names and moves siblings as a group within each respective parent. both centers on both axes. distribute name horizontal/vertical. preview_trigger takes one id in ids and name click/hover/press/drag. swap_variant uses selected instance and target layer ID in to. Pages zero based. add_page needs name, rename_page needs page and name, move_page needs page and to. Supply revision to guard against concurrent changes. mute_track requires revision, one layer in ids, track and muted boolean; temporary canvas preview only, cleared on stop, never changes export or get_motion sampled poses. timeline requires revision and timeline object; active=true opens Motion, auto_key records subsequent supported manual edits. View settings do not change document history. Use name for enable_kit/disable_kit (kit name), install_plugin/uninstall_plugin (plugin id), run (tool name, opens review).",
            json!({"revision":string,"enabled":{"type":"boolean"},"visible":{"type":"boolean"},"locked":{"type":"boolean"},"radii":{"type":"array","items":{"type":"integer","minimum":0,"maximum":100000},"minItems":4,"maxItems":4},"width":{"type":"integer","minimum":1,"maximum":1000000},"height":{"type":"integer","minimum":1,"maximum":1000000},"gap":{"type":"number","minimum":0,"maximum":100000},"action":{"enum":EDITOR_ACTIONS},"track":{"type":"integer","minimum":0,"maximum":19},"muted":{"type":"boolean"},"timeline":{"type":"object","additionalProperties":false,"properties":{"active":{"type":"boolean"},"auto_key":{"type":"boolean"},"track":{"enum":[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19]},"selected_ms":{"type":"array","maxItems":256,"uniqueItems":true,"items":int},"zoom":{"enum":[1,2,4,8,16,32,64]},"start_ms":{"type":"integer","minimum":0},"snap_ms":{"enum":[0,10,25,50,100,250]},"display_fps":{"enum":[0,24,30,60],"description":"Ruler and seek field units. 0 displays milliseconds. Key times remain in milliseconds."},"folded":{"type":"boolean"},"height":{"type":"integer","minimum":92,"maximum":320},"speed":{"enum":[0.5,1,2]},"playback":{"enum":["once","loop","ping_pong"]}}},"name":string,"kit":string,"ids":{"type":"array","items":int},"page":int,"to":int,"x":{"type":"number"},"y":{"type":"number"},"zoom":int,"ms":int}),
            &["action"],
        ),
        schema(
            "editor_project",
            "Local workspace. list names (100 at a time). Supply current revision for new, save and open. Use plain name without .micron. Open loads a detached copy. To overwrite, supply file_revision from prior save or open.",
            json!({"action":{"enum":["list","new","open","save"]},"name":string,"revision":string,"file_revision":string,"offset":{"type":"integer","minimum":0}}),
            &["action"],
        ),
        schema(
            "editor_export",
            "Render selection or page. include_overlaps clips the visible page to selection bounds. resampling: detailed or pixelated. PNG/JPEG/PDF color_profile: file, srgb or display-p3. Optional ms samples animation without seeking. PNG/JPEG are image content, SVG and standalone HTML are text, SVG supports include_ids and outline_text, PDF is base64. ids targets subtrees without changing selection, [] exports current page. Optional filename without extension saves to workspace exports/ and returns metadata.",
            json!({"include_overlaps":{"type":"boolean"},"include_ids":{"type":"boolean"},"outline_text":{"type":"boolean"},"resampling":{"enum":["detailed","pixelated"]},"color_profile":{"enum":["file","srgb","display-p3"]},"filename":string,"revision":string,"ids":{"type":"array","items":int},"name":{"enum":["PNG","SVG","JPEG","PDF","HTML"]},"ms":{"type":"integer","minimum":0,"maximum":20000},"scale":{"type":"integer","minimum":1,"maximum":4}}),
            &["name"],
        ),
        schema(
            "editor_ui",
            "Micron window only (macOS). Inspect screenshot first. Coordinates in points from content top left. Use down/drag/up for multi-segment gestures. key uses e.g. cmd+z, return, escape. type into a focused field. Settings are private.",
            json!({"action":{"enum":["screenshot","click","double_click","right_click","hover","down","drag","up","scroll","key","type"]},"x":int,"y":int,"dx":int,"dy":int,"text":string,"modifiers":{"type":"array","items":{"enum":["cmd","shift","ctrl","alt"]}}}),
            &["action"],
        ),
    ];
    for t in &mut tools {
        t["inputSchema"]["properties"]["window_id"] = json!({"type":"string","description":"Network window from list_windows; omit for local or a single window"});
    }
    tools
}
fn content(mut v: V) -> V {
    let mime = match v["format"].as_str() {
        Some("PNG") => "image/png",
        Some("JPEG") => "image/jpeg",
        Some("SVG" | "HTML") => {
            use base64::Engine;
            if let Ok(bytes) =
                base64::engine::general_purpose::STANDARD.decode(v["base64"].as_str().unwrap_or(""))
            {
                return json!([{"type":"text","text":String::from_utf8_lossy(&bytes)}]);
            }
            ""
        }
        _ => "",
    };
    if !mime.is_empty() {
        let data = v["base64"].take();
        return json!([{"type":"text","text":v.to_string()},{"type":"image","mimeType":mime,"data":data}]);
    }
    json!([{"type":"text","text":v.to_string()}])
}

pub async fn reply(
    q: V,
    tools: impl Fn() -> Vec<V>,
    dispatch: impl AsyncFnOnce(V) -> Result<V, String>,
) -> V {
    let id = &q["id"];
    let result = match q["method"].as_str() {
        Some("initialize") => {
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"micron","version":env!("CARGO_PKG_VERSION")}})
        }
        Some("ping") => json!({}),
        Some("tools/list") => json!({"tools":tools()}),
        Some("tools/call") => {
            let name = q["params"]["name"].as_str().unwrap_or("");
            let mut args = q["params"].get("arguments").cloned().unwrap_or(json!({}));
            let Some(tool) = tools().into_iter().find(|t| t["name"] == name) else {
                return json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":"Unknown tool"}});
            };
            let schema = &tool["inputSchema"];
            let res = if !args
                .as_object()
                .is_some_and(|o| o.keys().all(|k| schema["properties"].get(k).is_some()))
                || schema["required"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|k| args.get(k.as_str().unwrap()).is_none())
            {
                Err("Unexpected or missing arguments".into())
            } else {
                args["op"] = json!(name);
                dispatch(args).await
            };
            json!({"isError":res.is_err() || res.as_ref().is_ok_and(|v|v["conflict"]==true),"content":match res{Ok(v)=>content(v),Err(e)=>json!([{"type":"text","text":e}])}})
        }
        _ => {
            return json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method"}});
        }
    };
    json!({"jsonrpc":"2.0","id":id,"result":result})
}

#[test]
fn editor_edit_exposes_vector_transactions() {
    let edit = editor_tools()
        .into_iter()
        .find(|tool| tool["name"] == "editor_edit")
        .unwrap();
    let props = &edit["inputSchema"]["properties"]["steps"]["items"]["properties"];
    let ops = props["op"]["enum"].as_array().unwrap();
    for op in [
        "edit_width",
        "edit_nodes",
        "bend_path",
        "offset_path",
        "simplify_path",
        "shape_builder",
        "boolean_path",
        "update",
    ] {
        assert!(ops.contains(&json!(op)), "missing {op}");
    }
    assert_eq!(props["ids"]["type"], "array");
    assert_eq!(props["props"]["type"], "object");
    assert!(
        edit["description"]
            .as_str()
            .unwrap()
            .contains("width_points")
    );
}
