use super::*;

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn centered_constrained_drag_uses_pointer_as_center() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.hold_keys("alt", true)?;
    app.hold_keys("shift", true)?;
    app.drag("id:canvas", point(px(-80.), px(45.)), Default::default())?;
    app.hold_keys("shift", false)?;
    app.hold_keys("alt", false)?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("160"));
    assert_eq!(app.screen().input_text("id:Height")?, Some("160"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn draw_brush_retains_width_and_supports_multiple_strokes() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:tool-false-0")?;
    app.press("id:Brush")?;
    app.wait_for("id:layer-icon-0")?;
    app.press("id:Brush presets")?;
    app.press("id:Tapered ink")?;
    app.press("id:Brush presets")?;
    app.press("id:Taper end")?;
    assert_eq!(app.screen().input_text("id:Brush width")?, Some("12"));
    app.press("id:Brush presets")?;
    app.press("id:Save brush")?;
    app.press("id:Custom brush 0")?;
    app.drag("id:canvas", point(px(80.), px(40.)), Default::default())?;
    app.press("id:Brush presets")?;
    app.press("id:Remove brush 0")?;
    app.press("id:Highlighter")?;
    assert_eq!(app.screen().input_text("id:Brush width")?, Some("24"));
    app.press_key("]")?;
    assert_eq!(app.screen().input_text("id:Brush width")?, Some("25"));
    app.press_key("[")?;
    assert_eq!(app.screen().input_text("id:Brush width")?, Some("24"));
    app.clear("id:Brush width")?;
    app.type_text("id:Brush width", "17")?;
    app.submit("id:Brush width")?;
    app.press("id:Brush color")?;
    app.wait_for("id:Hue")?;
    app.press_key("escape")?;
    for x in [120., -110.] {
        app.drag("id:canvas", point(px(x), px(48.)), Default::default())?;
    }
    assert_eq!(app.screen().input_text("id:Brush width")?, Some("17"));
    app.press("id:Pencil")?;
    assert_eq!(app.screen().input_text("id:Brush width")?, Some("3"));
    app.press("id:Brush")?;
    assert_eq!(app.screen().input_text("id:Brush width")?, Some("17"));
    app.press("id:Close brush")?;
    assert_eq!(app.screen().count("id:Brush settings")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn code_spec_and_dev_mode_are_independent() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.color_scheme = nsh_core::platform::ColorScheme::Dark;
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press("id:tool-menu-5")?;
    app.press("id:tool-choice-17")?;
    app.wait_for("id:Code layer panel")?;
    assert!(!app.shows("Select a layer to inspect"));
    app.press_key("v")?;
    app.press("id:tool-true-5")?;
    app.wait_for("id:Code layer panel")?;
    app.drag("id:canvas", point(px(180.), px(125.)), Default::default())?;
    app.wait_for("id:Code canvas")?;
    let header = app.screen().layout("id:Sheet properties")?.unwrap().bounds;
    let title = app.screen().layout("id:Sheet title")?.unwrap().bounds;
    assert_eq!(title.origin.x.0 - header.origin.x.0, 16.);
    assert_eq!(header.size.height.0, 40.);
    let before = app.screen().layout("id:object-4")?.unwrap().bounds;
    let bar = app.screen().layout("id:sheet-header-4")?.unwrap().bounds;
    assert_eq!(bar.origin.x, before.origin.x);
    assert_eq!(bar.size.width, before.size.width);
    assert_eq!(bar.origin.y.0 + bar.size.height.0, before.origin.y.0);
    app.drag(
        "id:sheet-title-4",
        point(px(42.), px(36.)),
        Default::default(),
    )?;
    let after = app.screen().layout("id:object-4")?.unwrap().bounds;
    assert_ne!(before.origin, after.origin);
    assert_eq!(before.size, after.size);
    app.press("id:Code sheet action")?;
    app.wait_for("id:Files")?;
    assert_eq!(app.screen().count("id:HTML + CSS")?, 0);
    let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
    let open = bounds("id:Open source");
    let cancel = bounds("id:Cancel sheet");
    let save = bounds("id:Save sheet");
    assert_eq!(open.size.height.0, 28.);
    assert_eq!(cancel.size.height, save.size.height);
    assert!(open.origin.x.0 + open.size.width.0 + 7. <= cancel.origin.x.0);
    assert!(cancel.origin.x.0 + cancel.size.width.0 + 7. <= save.origin.x.0);
    app.type_text("id:Code editor", "<button>OK</button>")?;
    app.press("id:style.css")?;
    app.type_text("id:Code editor", "button{color:red}")?;
    app.press("id:script.js")?;
    app.type_text("id:Code editor", "document.title='OK'")?;
    app.press("id:index.html")?;
    let combined =
        "<style>button{color:red}</style><button>OK</button><script>document.title='OK'</script>";
    app.press("id:Browser")?;
    app.wait_for("id:Code preview")?;
    app.press("id:Reload")?;
    app.press("id:Files")?;
    assert_eq!(app.screen().input_text("id:Code editor")?, Some(combined));
    app.press("id:Save sheet")?;
    app.press("id:Code sheet action")?;
    app.wait_for("id:Code preview")?;
    app.press("id:Reload")?;
    app.wait_for("id:Code preview")?;
    app.press("id:Close preview")?;
    app.press("id:Open code editor")?;
    app.wait_for("index.html")?;
    assert_eq!(app.screen().input_text("id:Code editor")?, Some(combined));
    app.press("id:script.js")?;
    assert_eq!(
        app.screen().input_text("id:Code editor")?,
        Some("document.title='OK'")
    );
    app.press("id:style.css")?;
    assert_eq!(
        app.screen().input_text("id:Code editor")?,
        Some("button{color:red}")
    );
    assert_eq!(app.screen().count("id:Shader")?, 0);
    app.press("id:Cancel sheet")?;
    app.press_key("ctrl+z")?;
    app.press("id:Open code editor")?;
    assert_eq!(app.screen().input_text("id:Code editor")?, Some(""));
    app.press("id:Cancel sheet")?;
    app.press_key("d")?;
    app.drag("id:canvas", point(px(-225.), px(-180.)), Default::default())?;
    app.wait_for("id:Spec canvas")?;
    app.wait_for("id:Import Markdown file")?;
    let before = app.screen().layout("id:object-5")?.unwrap().bounds;
    app.drag(
        "id:sheet-title-5",
        point(px(-32.), px(24.)),
        Default::default(),
    )?;
    let after = app.screen().layout("id:object-5")?.unwrap().bounds;
    assert_ne!(before.origin, after.origin);
    assert_eq!(before.size, after.size);
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().layout("id:object-5")?.unwrap().bounds, before);
    // The unselected Code sheet can also be moved by its narrow outer gutter.
    let code = app.screen().layout("id:object-4")?.unwrap().bounds;
    app.drag(
        "id:sheet-left-4",
        point(px(24.), px(0.)),
        Default::default(),
    )?;
    let moved = app.screen().layout("id:object-4")?.unwrap().bounds;
    assert_ne!(code.origin, moved.origin);
    assert_eq!(code.size, moved.size);
    app.press("id:sheet-expand-5")?;
    app.type_text("id:Spec editor", "Discard this draft")?;
    app.press("id:Preview")?;
    app.wait_for("id:Spec preview")?;
    app.press("id:Edit")?;
    app.press("id:Cancel sheet")?;
    app.press("id:Start typing")?;
    app.type_text("id:Spec editor", "# Title")?;
    app.press_key("escape")?;
    app.wait_for("Title")?;
    app.press("id:sheet-expand-5")?;
    assert_eq!(app.screen().input_text("id:Spec editor")?, Some("# Title"));
    app.type_text("id:Spec editor", "# Title\n正文")?;
    app.press("id:Save sheet")?;
    app.wait_for("正文")?;
    app.press("id:Fit to content")?;
    let fit = app.screen().layout("id:object-5")?.unwrap().bounds;
    assert_eq!(fit.size.width, before.size.width);
    assert!(fit.size.height.0 > 0. && fit.size.height.0 < before.size.height.0);
    app.press_key("shift+d")?;
    app.wait_for("id:Inspect properties")?;
    assert_eq!(app.screen().count("id:Annotation panel")?, 0);
    assert_eq!(app.screen().count("id:canvas-spec-5")?, 0);
    app.press_key("shift+d")?;
    app.press_key("b")?;
    app.wait_for("id:Code layer panel")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn toolbar_switches_tool_families_without_duplicate_creation_tools() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let width = |app: &Headless| {
        app.screen()
            .layout("id:tool-palette")
            .unwrap()
            .unwrap()
            .bounds
            .size
            .width
            .0
    };
    app.press("id:tool-true-3")?;
    assert_eq!(app.screen().count("id:Brush settings")?, 0);
    app.press("id:tool-false-0")?;
    assert_eq!(width(&app), 698.);
    for (slot, choice, width) in [
        (1, "Slice", 152.),
        (2, "Polygon", 196.),
        (4, "Text on path", 144.),
    ] {
        app.press(&format!("id:tool-menu-{slot}"))?;
        let picker = app.screen().layout("id:Tool picker")?.unwrap().bounds;
        assert_eq!(picker.size.width.0, width);
        assert_eq!(app.screen().count(choice)?, 1);
        app.press_key("escape")?;
    }
    app.press("id:tool-menu-5")?;
    assert_eq!(app.screen().count("Spec")?, 1);
    app.press("Spec")?;
    assert_eq!(app.screen().count("id:draw-tools")?, 1);
    assert_eq!(app.screen().count("id:dev-palette")?, 0);
    app.press("id:tool-false-0")?;
    assert_eq!(app.screen().count("id:tool-menu-3")?, 0);
    assert_eq!(app.screen().count("id:tool-true-3")?, 0);
    for tool in ["Vector", "Brush", "Pencil"] {
        app.press(&format!("id:{tool}"))?;
        assert_eq!(app.screen().count("id:Brush settings")?, 1);
    }
    app.press("id:tool-false-2")?;
    app.wait_for("id:animation-palette")?;
    app.wait_for("id:Current time")?;
    assert_eq!(width(&app), 585.);
    let palette = app.screen().layout("id:tool-palette")?.unwrap().bounds;
    let timeline = app.screen().layout("id:Motion timeline")?.unwrap().bounds;
    assert_eq!(
        timeline.origin.y.0 - palette.origin.y.0 - palette.size.height.0,
        12.
    );
    app.press("id:tool-true-3")?;
    assert_eq!(app.screen().input_text("id:Brush width")?, Some("3"));
    app.press("id:Close brush")?;
    assert_eq!(app.screen().count("id:draw-tools")?, 0);
    assert_eq!(app.screen().count("id:Brush settings")?, 0);
    app.press("id:tool-false-3")?;
    assert_eq!(app.screen().count("id:Current time")?, 0);
    assert_eq!(app.screen().count("id:tool-true-2")?, 0);
    assert_eq!(width(&app), 294.);
    let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
    let palette = bounds("id:tool-palette");
    let pointer = bounds("id:tool-true-0");
    let colors = bounds("id:tool-true-23");
    assert_eq!(app.screen().count("id:tool-menu-5")?, 0);
    let comment = bounds("id:tool-true-6");
    let actions = bounds("id:tool-true-7");
    let modes = bounds("id:tool-modes");
    for (left, right, gap) in [
        (pointer, colors, 4.),
        (colors, comment, 4.),
        (comment, actions, 4.),
        (actions, modes, 16.),
    ] {
        assert_eq!(right.origin.x.0 - left.origin.x.0 - left.size.width.0, gap);
        assert_eq!(left.origin.y, right.origin.y);
    }
    assert_eq!(pointer.origin.x.0 - palette.origin.x.0, 8.);
    assert_eq!(
        palette.origin.x.0 + palette.size.width.0 - modes.origin.x.0 - modes.size.width.0,
        8.
    );
    app.press("id:tool-true-23")?;
    app.press_key("b")?;
    assert_eq!(app.screen().count("id:Brush settings")?, 0);
    app.press("id:tool-false-1")?;
    app.wait_for("id:design-palette")?;
    app.press("id:tool-menu-3")?;
    app.wait_for("Pen")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn vector_edit_layer_uses_canvas_and_point_inspector() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("l")?;
    app.drag("id:canvas", point(px(140.), px(80.)), Default::default())?;
    assert_eq!(app.screen().count("id:Vector path")?, 0);
    app.press("id:Edit layer")?;
    app.wait_for("id:Vector inspector")?;
    assert_eq!(app.screen().count("id:Vector path")?, 0);
    assert_eq!(app.screen().count("id:Vector X")?, 0);
    app.press("id:vertex-1")?;
    app.wait_for("id:Vector X")?;
    app.wait_for("id:Vector Y")?;
    app.wait_for("id:Mirror angle")?;
    app.press("id:vector-7")?;
    assert_eq!(app.screen().count("id:Vector inspector")?, 0);
    assert_eq!(app.screen().count("id:Vector path")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn instance_slot_paste_is_local_and_undoable() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::InstanceScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("ctrl+c")?;
    app.press("id:Child properties")?;
    app.press("id:paste-slot-9")?;
    app.wait_for("id:layer-11")?;
    app.press_key("ctrl+z")?;
    assert!(app.screen().layout("id:layer-11")?.is_none());
    Ok(())
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn shared_instance_properties_apply_reset_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::InstanceScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:Select matching instances")?;
    app.wait_for("id:Shared instance properties")?;
    assert_eq!(app.screen().input_text("id:part-text-3")?, Some(""));
    app.type_text("id:part-text-3", "Save")?;
    app.submit("id:part-text-3")?;
    assert_eq!(app.screen().input_text("id:part-text-3")?, Some("Save"));
    app.clear("id:part-fill-3")?;
    app.type_text("id:part-fill-3", "#112233")?;
    app.submit("id:part-fill-3")?;
    app.press("id:reset-3-content")?;
    assert_eq!(app.screen().input_text("id:part-text-3")?, Some("Default"));
    assert_eq!(app.screen().input_text("id:part-fill-3")?, Some("#112233"));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text("id:part-text-3")?, Some("Save"));
    app.press("id:part-visible-3")?;
    app.press("id:reset-3-visible")?;
    app.press("id:Swap instance")?;
    app.press("id:swap-instance-6")?;
    assert_eq!(app.screen().input_text("id:part-text-3")?, Some("Save"));
    app.press("id:reset-3-content")?;
    assert_eq!(
        app.screen().input_text("id:part-text-3")?,
        Some("Alternate title")
    );
    assert_eq!(app.screen().input_text("id:part-fill-3")?, Some("#112233"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn variant_axis_edits_and_boolean_swap_are_undoable() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::VariantScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:variant-Size")?;
    app.type_text("id:axis-name", "Scale")?;
    app.submit("id:axis-name")?;
    app.wait_for("id:variant-Scale")?;
    app.press("id:Add variant property")?;
    app.type_text("id:new-axis", "Theme")?;
    app.submit("id:new-axis")?;
    app.wait_for("id:variant-Theme")?;
    app.press("id:variant-Theme")?;
    app.press("id:Remove property")?;
    assert!(app.screen().layout("id:variant-Theme")?.is_none());
    app.press("id:variant-Scale")?;
    app.press("id:variant-option-0-1")?;
    app.press("id:Add variant")?;
    app.wait_for("id:variant-Scale")?;
    app.press_key("ctrl+z")?;
    app.press("id:layer-3")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("72"));
    app.press("id:variant-Enabled")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("96"));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("72"));
    Ok(())
}

#[nsh_core::prelude::component]
fn SoloComponent() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        let mut master = micron_document::document::Layer::new("Solo", 1);
        master.component = true;
        doc.layers = vec![master];
        (doc, catalog)
    }))
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn component_settings_empty_and_fold_alignment() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<SoloComponent>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:layer-0")?;
    app.press("id:Component configuration")?;
    app.press("id:Preferred instances")?;
    app.wait_for("id:Preferred empty")?;
    let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
    let title = bounds("id:Preferred instances");
    let caret = bounds("id:Preferred caret");
    let empty = bounds("id:Preferred empty");
    assert!(caret.origin.x.0 > title.origin.x.0 + title.size.width.0 - 24.);
    assert!(empty.origin.y.0 >= title.origin.y.0 + title.size.height.0 - 1.);
    assert!(empty.size.height.0 >= 40.);
    assert!(
        (bounds("id:Description B").origin.y.0 - bounds("id:Description S").origin.y.0).abs() < 1.
    );
    app.press("id:Preferred instances")?;
    assert_eq!(app.screen().count("id:Preferred empty")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn manual_swap_choices_survive_selection_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::InstanceScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:layer-0")?;
    app.press("id:Component configuration")?;
    app.press("id:Preferred instances")?;
    app.press("id:prefer-6")?;
    app.press("id:Preferred instances")?;
    assert_eq!(app.screen().count("id:prefer-6")?, 0);
    app.press("id:Preferred instances")?;
    app.wait_for("id:prefer-6")?;
    app.press("id:Close settings")?;
    app.press("id:layer-2")?;
    app.press("id:Swap instance")?;
    app.wait_for("id:Preferred instances")?;
    app.press("id:All components")?;
    app.type_text("id:Search instances", "absent")?;
    app.wait_for("No matching components")?;
    app.clear("id:Search instances")?;
    app.type_text("id:Search instances", "ALT")?;
    app.press("id:Preferred instances")?;
    app.press("id:swap-instance-6")?;
    app.press_key("ctrl+z")?;
    app.press("id:Swap instance")?;
    app.wait_for("id:Preferred instances")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_two_closed_faces_on_canvas_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::FaceScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+0")?;
    app.press_key("enter")?;
    app.press("id:vector-2")?;
    let size = app.screen().layout("id:object-0")?.unwrap().bounds.size;
    app.press_at(
        "id:object-0",
        point(px(size.width.0 * 0.5), px(size.height.0 * 0.15)),
    )?;
    app.wait_for("id:painted-faces-1")?;
    app.press_at(
        "id:object-0",
        point(px(size.width.0 * 0.85), px(size.height.0 * 0.5)),
    )?;
    app.wait_for("id:painted-faces-2")?;
    app.press_key("escape")?;
    app.press_key("ctrl+z")?;
    app.wait_for("id:painted-faces-1")?;
    assert!(app.screen().layout("id:painted-faces-2")?.is_none());
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn drag_linked_instance_into_slot_and_enforce_capacity() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::SlotScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+0")?;
    app.press_key("ctrl+c")?;
    app.drag_and_hold(
        "id:object-5",
        point(px(-170.), px(-60.)),
        Default::default(),
    )?;
    app.drop_held()?;
    app.press("id:layer-2")?;
    app.press("id:Child properties")?;
    app.wait_for("id:slot-item-5")?;
    app.press("id:paste-slot-3")?;
    assert!(app.screen().layout("id:layer-6")?.is_none());
    assert!(app.shows("Slot limit reached"));
    app.press_key("escape")?;
    assert!(!app.shows("Slot limit reached"));
    app.press("id:slot-item-5")?;
    app.wait_for("id:Swap instance")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn shortcut_panel_stays_open_while_editing() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1200.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("ctrl+shift+/")?;
    app.wait_for("id:Keyboard shortcuts panel")?;
    app.press("id:shortcuts-Arrange")?;
    app.wait_for("Ctrl+Alt+G")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(180.), px(120.)))?;
    app.wait_for("id:layer-4")?;
    app.wait_for("id:Keyboard shortcuts panel")?;
    app.press_key("escape")?;
    assert_eq!(app.screen().count("id:Keyboard shortcuts panel")?, 0);
    app.press("id:Main menu")?;
    app.press("id:main-13")?;
    app.press("id:command-Keyboard shortcuts")?;
    app.press("id:Close shortcuts")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn vector_inspector_selection_coordinates_and_corners() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.drag("id:canvas", point(px(140.), px(100.)), Default::default())?;
    app.press("id:object-4")?;
    app.press("id:object-4")?;
    app.wait_for("id:vertex-0")?;
    app.wait_for("id:vertex-3")?;
    let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
    assert_eq!(bounds("id:Vector inspector").size.height.0, 241.);
    assert_eq!(bounds("id:Mirror angle").size.height.0, 24.);
    assert_eq!(app.screen().count("id:Insert point")?, 0);
    assert_eq!(app.screen().count("id:Vector X")?, 0);
    app.press("id:vertex-0")?;
    app.wait_for("id:Vector radius")?;
    app.clear("id:Vector radius")?;
    app.type_text("id:Vector radius", "12")?;
    app.submit("id:Vector radius")?;
    assert_eq!(app.screen().input_text("id:Vector radius")?, Some("12"));
    app.press("id:vertex-2")?;
    let y = app
        .screen()
        .layout("id:vertex-2")?
        .unwrap()
        .bounds
        .origin
        .y
        .0;
    app.clear("id:Vector Y")?;
    app.type_text("id:Vector Y", "+20")?;
    app.submit("id:Vector Y")?;
    assert!(
        (app.screen()
            .layout("id:vertex-2")?
            .unwrap()
            .bounds
            .origin
            .y
            .0
            - y
            - 20.)
            .abs()
            < 1.
    );
    app.press("id:vertex-0")?;
    app.press_key("mod+a")?;
    assert_eq!(app.screen().input_text("id:Vector X")?, Some("Mixed"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn vector_rectangle_drag_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.drag("id:canvas", point(px(140.), px(100.)), Default::default())?;
    app.press("id:object-4")?;
    app.press("id:object-4")?;
    app.wait_for("id:vertex-0")?;
    app.wait_for("id:vertex-3")?;
    let origin = app.screen().layout("id:vertex-0")?.unwrap().bounds.origin;
    app.drag("id:vertex-0", point(px(16.), px(12.)), Default::default())?;
    let after = app.screen().layout("id:vertex-0")?.unwrap().bounds.origin;
    assert!(
        (after.x.0 - origin.x.0 - 16.).abs() < 1. && (after.y.0 - origin.y.0 - 12.).abs() < 1.,
        "{origin:?}->{after:?}"
    );
    app.press_key("ctrl+z")?;
    app.press_key("enter")?;
    app.wait_for("id:vertex-0")?;
    assert_eq!(
        app.screen().layout("id:vertex-0")?.unwrap().bounds.origin,
        origin
    );
    app.press("id:vector-3")?;
    app.press("id:vertex-0")?;
    app.wait_for("id:curve-4-0-0")?;
    assert_eq!(app.screen().count("id:Vector path")?, 0);
    app.press("id:vector-7")?;
    app.wait_for("id:canvas-toolbar")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn vector_insert_move_outside_and_erase() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.drag("id:canvas", point(px(140.), px(100.)), Default::default())?;
    app.press_key("enter")?;
    app.press_key("p")?;
    app.press_at("id:object-4", point(px(60.), px(2.)))?;
    app.wait_for("id:vertex-4")?;
    app.press_key("v")?;
    let initial = app.screen().layout("id:object-4")?.unwrap().bounds;
    let origin = app.screen().layout("id:vertex-1")?.unwrap().bounds.origin;
    app.drag("id:vertex-1", point(px(0.), px(-20.)), Default::default())?;
    let after = app.screen().layout("id:vertex-1")?.unwrap().bounds.origin;
    assert!((after.y.0 - origin.y.0 + 20.).abs() < 1.);
    app.press_key("shift+e")?;
    app.press("id:vertex-1")?;
    assert!(app.screen().layout("id:vertex-4")?.is_none());
    assert_eq!(app.screen().layout("id:object-4")?.unwrap().bounds, initial);
    app.press_key("ctrl+z")?;
    app.press_key("enter")?;
    app.wait_for("id:vertex-4")?;
    assert_eq!(
        app.screen().layout("id:vertex-1")?.unwrap().bounds.origin,
        after
    );
    app.press_key("escape")?;
    app.wait_for("id:canvas-toolbar")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn vector_path_toolbar_preview_cancel_confirm_and_bend() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.drag("id:canvas", point(px(230.), px(193.)), Default::default())?;
    app.press("id:tool-false-0")?;
    let original = app.screen().layout("id:object-4")?.unwrap().bounds;
    app.press("id:Draw Offset")?;
    app.hover("id:Path canvas")?;
    app.wait_for("id:Tool indicator")?;
    let thumb = "id:Path thumb";
    let before = app.screen().layout(thumb)?.unwrap().bounds;
    app.drag(
        "id:Path canvas",
        point(px(16.), px(16.)),
        Default::default(),
    )?;
    assert_ne!(app.screen().layout(thumb)?.unwrap().bounds, before);
    assert_eq!(
        app.screen().layout("id:object-4")?.unwrap().bounds,
        original
    );
    app.press("id:Apply path")?;
    assert_ne!(
        app.screen().layout("id:object-4")?.unwrap().bounds,
        original
    );
    app.press_key("ctrl+z")?;
    assert_eq!(
        app.screen().layout("id:object-4")?.unwrap().bounds,
        original
    );
    app.press("id:Draw Offset")?;
    app.clear("id:Offset amount")?;
    app.type_text("id:Offset amount", "-17")?;
    app.wait_for("id:path-preview")?;
    assert_eq!(
        app.screen().layout("id:object-4")?.unwrap().bounds,
        original
    );
    app.press("id:Cancel path")?;
    assert_eq!(
        app.screen().layout("id:object-4")?.unwrap().bounds,
        original
    );
    app.press("id:Draw Offset")?;
    app.clear("id:Offset amount")?;
    app.type_text("id:Offset amount", "-17")?;
    app.press("id:Apply path")?;
    let inset = app.screen().layout("id:object-4")?.unwrap().bounds;
    assert_eq!(inset.size.width.0, original.size.width.0 - 34.);
    app.press_key("ctrl+z")?;
    assert_eq!(
        app.screen().layout("id:object-4")?.unwrap().bounds,
        original
    );
    app.press("id:Draw Simplify")?;
    let before = app.screen().layout(thumb)?.unwrap().bounds;
    app.drag(
        "id:Path canvas",
        point(px(-32.), px(0.)),
        Default::default(),
    )?;
    assert!(app.screen().layout(thumb)?.unwrap().bounds.origin.x.0 < before.origin.x.0 - 30.);
    app.drag(
        "id:Path slider",
        point(px(-30.), px(0.)),
        Default::default(),
    )?;
    app.press_key("escape")?;
    app.press("id:Draw Edit object")?;
    app.press("id:vector-3")?;
    app.press_at("id:object-4", point(px(84.), px(2.)))?;
    app.wait_for("id:curve-4-0-0")?;
    app.drag("id:curve-4-0-0", point(px(8.), px(12.)), Default::default())?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn vector_pen_drag_and_bend() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("p")?;
    app.drag("id:canvas", point(px(30.), px(-50.)), Default::default())?;
    app.hover("id:canvas")?;
    assert_eq!(app.screen().count("id:Pen next segment")?, 0);
    app.press_at("id:canvas", point(px(170.), px(190.)))?;
    app.hover("id:canvas")?;
    app.wait_for("id:Pen next segment")?;
    app.hover("id:search")?;
    assert_eq!(app.screen().count("id:Pen next segment")?, 0);
    app.hover("id:canvas")?;
    app.wait_for("id:Pen next segment")?;
    app.press_key("enter")?;
    assert_eq!(app.screen().count("id:Pen next segment")?, 0);
    app.wait_for("id:object-4")?;
    app.press_key("enter")?;
    app.press("id:vector-3")?;
    app.wait_for("id:curve-4-0-0")?;
    app.press("id:vector-7")?;
    app.press_key("l")?;
    app.drag("id:canvas", point(px(180.), px(80.)), Default::default())?;
    app.press_key("enter")?;
    app.press("id:vector-3")?;
    let before = app.screen().layout("id:object-5")?.unwrap().bounds;
    app.drag("id:object-5", point(px(0.), px(-90.)), Default::default())?;
    app.wait_for("id:curve-5-0-0")?;
    assert!(
        app.screen()
            .layout("id:object-5")?
            .unwrap()
            .bounds
            .size
            .height
            .0
            > before.size.height.0
    );
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().layout("id:object-5")?.unwrap().bounds, before);
    app.press_key("p")?;
    for (x, y) in [(200., 320.), (300., 200.), (400., 320.), (200., 320.)] {
        app.press_at("id:canvas", point(px(x), px(y)))?;
    }
    app.wait_for("id:vertex-2")?;
    app.press("id:vector-3")?;
    app.drag("id:vertex-1", point(px(35.), px(15.)), Default::default())?;
    app.wait_for("id:curve-6-0-1")?;
    app.wait_for("id:curve-6-1-0")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn vector_line_and_ellipse_edit_together() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("l")?;
    app.drag("id:canvas", point(px(140.), px(80.)), Default::default())?;
    app.press_key("o")?;
    app.press_at("id:canvas", point(px(130.), px(130.)))?;
    app.press_key("ctrl+a")?;
    app.wait_for("id:Selection bounds")?;
    app.press_key("enter")?;
    app.wait_for("id:anchor-4-1")?;
    app.wait_for("id:anchor-5-3")?;
    assert_eq!(app.screen().count("id:Selection bounds")?, 0);
    assert_eq!(app.screen().count("id:curve-5-0-0")?, 0);
    let size = |id: &str| {
        app.screen()
            .layout(id)
            .unwrap()
            .unwrap()
            .bounds
            .size
            .width
            .0
    };
    assert_eq!(size("id:anchor-4-1"), 8.);
    assert_eq!(size("id:anchor-5-3"), 8.);
    app.press("id:anchor-4-1")?;
    assert_eq!(
        app.screen()
            .layout("id:anchor-4-1")?
            .unwrap()
            .bounds
            .size
            .width
            .0,
        10.
    );
    app.press_key("escape")?;
    assert_eq!(
        app.screen()
            .layout("id:anchor-4-1")?
            .unwrap()
            .bounds
            .size
            .width
            .0,
        8.
    );
    app.press_key("escape")?;
    app.wait_for("id:Selection bounds")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn vector_ellipse_handles_and_more_shortcuts() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("o")?;
    app.drag("id:canvas", point(px(150.), px(150.)), Default::default())?;
    app.press("id:tool-false-0")?;
    app.press("id:Draw Edit object")?;
    let main = app.screen().layout("id:tool-palette")?.unwrap().bounds;
    let edit = app.screen().layout("id:vector-toolbar")?.unwrap().bounds;
    assert_eq!(main.origin.y.0 - edit.origin.y.0 - edit.size.height.0, 8.);
    assert_eq!(app.screen().count("id:Draw selection actions")?, 0);
    assert_eq!(app.screen().count("id:curve-4-3-1")?, 0);
    app.press("id:vertex-0")?;
    app.wait_for("id:curve-4-3-1")?;
    assert_eq!(app.screen().count("id:curve-4-1-0")?, 0);
    app.press_key("escape")?;
    app.press("id:vector-3")?;
    app.wait_for("id:curve-4-3-1")?;
    app.press_key("m")?;
    app.wait_for("id:vector-surface-4")?;
    app.press_key("shift+w")?;
    app.wait_for("id:vector-surface-4")?;
    app.press("id:vector-7")?;
    assert_eq!(app.screen().count("id:vector-toolbar")?, 0);
    assert_eq!(
        app.screen().layout("id:tool-palette")?.unwrap().bounds,
        main
    );
    app.wait_for("id:Draw selection actions")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn localized_shape_picker_switches_language_without_restarting() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.viewport.height = px(960.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    for (language, arrow, star) in [
        ("Chinese", "箭头", "星形"),
        ("TraditionalChinese", "箭頭", "星形"),
        ("Japanese", "矢印", "星形"),
        ("German", "Pfeil", "Stern"),
        ("French", "Flèche", "Étoile"),
        ("Russian", "Стрелка", "Звезда"),
        ("English", "Arrow", "Star"),
    ] {
        app.press("id:Main menu")?;
        app.press("id:main-0")?;
        app.press("id:Settings")?;
        app.press(&format!("id:{language}"))?;
        app.press("id:Save settings")?;
        app.press_key("escape")?;
        app.press("id:tool-menu-2")?;
        for item in [arrow, star] {
            assert!(app.shows(item), "{language}: {item}");
        }
        if language == "TraditionalChinese" {
            for item in ["矩形", "直線", "橢圓形", "多邊形", "圖片/影片…"] {
                assert!(app.shows(item), "{item}");
            }
        }
        if language == "Chinese" {
            for item in ["矩形", "直线", "椭圆", "多边形", "图片/视频…"] {
                assert!(app.shows(item), "{item}");
            }
        }
        app.press_key("escape")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn shape_parameters_handles_and_independent_tips() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    for (k, name) in ["Polygon", "Star", "Ellipse", "Arrow"]
        .into_iter()
        .enumerate()
    {
        app.press("id:tool-menu-2")?;
        app.press(name)?;
        app.drag("id:canvas", point(px(160.), px(120.)), Default::default())?;
        app.wait_for(&format!("id:object-{}", 4 + k))?;
        app.wait_for(&format!("id:palette-2-{}", [13, 12, 7, 14][k]))?;
        match k {
            0 => {
                assert_eq!(app.screen().input_text("id:Count")?, Some("3"));
                app.drag("id:shape-4-1", point(px(0.), px(-16.)), Default::default())?;
                assert_eq!(app.screen().input_text("id:Count")?, Some("5"));
                app.press_key("ctrl+z")?;
                assert_eq!(app.screen().input_text("id:Count")?, Some("3"));
            }
            1 => {
                assert_eq!(app.screen().input_text("id:Ratio")?, Some("38.2"));
                app.drag("id:shape-5-0", point(px(0.), px(16.)), Default::default())?;
                assert_ne!(app.screen().input_text("id:Corner radius")?, Some("0"));
            }
            2 => {
                app.clear("id:Arc sweep")?;
                app.type_text("id:Arc sweep", "75")?;
                app.submit("id:Arc sweep")?;
                assert_eq!(app.screen().input_text("id:Arc sweep")?, Some("75"));
            }
            _ => {
                assert_eq!(app.screen().input_text("id:Width")?, Some("200"));
                app.drag("id:line-7-1", point(px(-160.), px(0.)), Default::default())?;
                assert_eq!(app.screen().input_text("id:Width")?, Some("120"));
                app.press_key("ctrl+z")?;
                assert_eq!(app.screen().input_text("id:Width")?, Some("200"));
                app.press("id:End point")?;
                app.press("id:End point-7")?;
                app.press("id:Swap start and end points")?;
                app.press("id:Start point")?;
                app.press("id:Start point-0")?;
                assert_eq!(app.screen().count("id:Swap start and end points")?, 0);
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn palette_retains_arrow_and_line_after_drawing() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.width = px(1440.);
    config.viewport.height = px(1000.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("shift+l")?;
    app.drag("id:canvas", point(px(160.), px(-120.)), Default::default())?;
    app.wait_for("id:palette-2-14")?;
    app.wait_for("id:line-4-1")?;
    app.wait_for("id:selection-Actions…")?;
    app.wait_for("id:Line height zero")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("200"));
    assert_eq!(app.screen().input_text("id:Stroke weight")?, Some("2"));
    app.press("id:tool-true-2")?;
    app.press_at("id:canvas", point(px(180.), px(200.)))?;
    app.wait_for("id:line-5-1")?;
    app.wait_for("id:Swap start and end points")?;
    app.press_key("l")?;
    app.press_key("v")?;
    app.wait_for("id:palette-2-9")?;
    app.press_key("f")?;
    app.press_key("v")?;
    app.press("id:tool-true-2")?;
    app.press_at("id:canvas", point(px(210.), px(300.)))?;
    app.wait_for("id:line-6-1")?;
    assert_eq!(app.screen().input_text("id:Stroke weight")?, Some("1"));
    assert_eq!(app.screen().count("id:Swap start and end points")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn agent_follows_selection_without_replacing_the_draft() -> Result<(), String> {
    agent_selection_at_width(840.)?;
    agent_selection_at_width(1440.)
}
fn agent_selection_at_width(width: f32) -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(width);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("d")?;
    app.drag("id:canvas", point(px(-225.), px(-180.)), Default::default())?;
    app.press("id:Agents")?;
    app.wait_for("id:Plan the spec")?;
    app.press("id:sheet-expand-4")?;
    app.press("id:Toggle sheet agent")?;
    app.wait_for("id:Define success")?;
    app.press("id:Cancel sheet")?;
    app.press("id:Draft a user journey")?;
    app.press("id:Remove prompt context")?;
    assert_eq!(app.screen().count("id:Plan the spec")?, 0);
    app.press("id:Attach selection")?;
    app.wait_for("id:Plan the spec")?;
    app.press("id:tool-menu-5")?;
    app.press("id:tool-choice-17")?;
    app.drag("id:canvas", point(px(180.), px(125.)), Default::default())?;
    app.wait_for("id:Choose a starting point")?;
    assert_eq!(
        app.screen().input_text("id:chat")?,
        Some("Draft a user journey")
    );
    app.press("id:Open code editor")?;
    if width < 960. {
        app.press("id:Toggle sheet agent")?;
    }
    app.wait_for("id:Responsive layout")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn inspector_device_tabs_without_size_limits() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    for x in [130., 300.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(200.)))?;
    }
    app.press_key("mod+a")?;
    app.press_key("shift+a")?;
    assert_eq!(app.screen().count("id:Size limits")?, 0);
    app.press("id:Responsive layout")?;
    for (device, previous) in [
        ("Tablet", "Phone"),
        ("Desktop", "Tablet"),
        ("Phone", "Desktop"),
    ] {
        app.press(&format!("id:responsive-{device}"))?;
        app.wait_for(&format!("id:preset-{device}"))?;
        assert_eq!(app.screen().count(&format!("id:preset-{previous}"))?, 0);
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn mesh_fill_workflow() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.drag("id:canvas", point(px(140.), px(100.)), Default::default())?;
    assert_eq!(app.screen().count("id:Mesh gradient")?, 0);
    app.press("id:swatch-Fill color")?;
    app.press("id:paint-type-3")?;
    app.press("id:mesh-2")?;
    app.press("id:Apply mesh")?;
    app.press("id:image-Crop")?;
    app.wait_for("id:Crop zoom")?;
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().count("id:Trace image")?, 0);
    app.press_key("ctrl+z")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:paint-type-1")?;
    use nsh_testing::{TouchAction, TouchPointer};
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "id:Gradient ramp".into(),
                position: Some(point(px(104.), px(8.))),
            },
            TouchAction::Move {
                position: point(px(130.), px(8.)),
            },
            TouchAction::Up,
        ],
    )])?;
    app.wait_for("id:Remove stop")?;
    app.press("id:Reverse gradient")?;
    app.press("id:Rotate gradient")?;
    app.press("id:stop-1")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn vector_pen_continue_and_remove_anchor() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("p")?;
    app.press_at("id:canvas", point(px(110.), px(190.)))?;
    app.press_at("id:canvas", point(px(180.), px(240.)))?;
    app.press_key("backspace")?;
    app.press_key("shift+enter")?;
    assert_eq!(app.screen().count("id:object-4")?, 0);
    app.press_at("id:canvas", point(px(230.), px(230.)))?;
    app.press_key("shift+enter")?;
    app.wait_for("id:object-4")?;
    app.press_at("id:canvas", point(px(110.), px(280.)))?;
    app.press_at("id:canvas", point(px(230.), px(320.)))?;
    app.press_key("enter")?;
    app.wait_for("id:object-5")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn shape_parameters_units_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    for (index, (name, field, valid, expected, invalid, original)) in [
        ("Ellipse", "id:Arc start", "-45°", "315", "20%", "0"),
        ("Ellipse", "id:Arc sweep", "-100/2%", "-50", "60°", "100"),
        ("Ellipse", "id:Inner radius", "20%", "20", "45%%", "0"),
        ("Star", "id:Ratio", "42.7%", "42.7", "33°", "38.2"),
        ("Polygon", "id:Count", "3+4", "7", "6%", "3"),
    ]
    .into_iter()
    .enumerate()
    {
        app.press("id:tool-menu-2")?;
        app.press(name)?;
        app.drag("id:canvas", point(px(160.), px(120.)), Default::default())?;
        for (input, result) in [(valid, expected), (invalid, "Invalid")] {
            app.clear(field)?;
            app.type_text(field, input)?;
            app.submit(field)?;
            assert_eq!(
                app.screen().input_text(field)?,
                Some(result),
                "{field} {input}"
            );
        }
        app.press_key("mod+z")?;
        app.press_key("escape")?;
        app.press(&format!("id:layer-{}", 4 + index))?;
        assert_eq!(app.screen().input_text(field)?, Some(original));
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn shape_parameters_multi_edit_preserves_other_axes() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    let edit = |app: &mut Headless, field: &str, input: &str| -> Result<(), String> {
        app.clear(field)?;
        app.type_text(field, input)?;
        app.submit(field)
    };
    for (x, start) in [(190., "10"), (390., "30")] {
        app.press_key("o")?;
        app.press_at("id:canvas", point(px(x), px(200.)))?;
        edit(&mut app, "id:Arc start", start)?;
    }
    app.press_key("mod+a")?;
    assert_eq!(app.screen().input_text("id:Arc start")?, Some("Mixed"));
    edit(&mut app, "id:Arc sweep", "65%")?;
    assert_eq!(app.screen().input_text("id:Arc sweep")?, Some("65"));
    edit(&mut app, "id:Arc start", "180°")?;
    app.press_key("mod+z")?;
    for (layer, start) in [("id:layer-4", "10"), ("id:layer-5", "30")] {
        app.press(layer)?;
        assert_eq!(app.screen().input_text("id:Arc start")?, Some(start));
        assert_eq!(app.screen().input_text("id:Arc sweep")?, Some("65"));
    }
    Ok(())
}

const SWAP_TIPS: &str = "id:Swap start and end points";

fn endpoint_scene() -> Result<Headless, String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+l")?;
    app.drag("id:canvas", point(px(160.), px(-120.)), Default::default())?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 1);
    app.press_key("l")?;
    app.drag("id:canvas", point(px(120.), px(80.)), Default::default())?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 0);
    Ok(app)
}

fn choose_tip(app: &mut Headless, side: &str, tip: usize) -> Result<(), String> {
    app.press(&format!("id:{side} point"))?;
    app.press(&format!("id:{side} point-{tip}"))
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn endpoint_swap_available_when_primary_is_symmetric() -> Result<(), String> {
    let mut app = endpoint_scene()?;
    app.press_key("mod+a")?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 1);
    app.press(SWAP_TIPS)?;
    app.press("id:layer-5")?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 0);
    app.press("id:layer-4")?;
    choose_tip(&mut app, "Start", 0)?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 0);
    app.press_key("mod+z")?;
    app.press_key("mod+z")?;
    app.press("id:layer-4")?;
    choose_tip(&mut app, "End", 0)?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn endpoint_repeat_preserves_redo() -> Result<(), String> {
    let mut app = endpoint_scene()?;
    choose_tip(&mut app, "End", 7)?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 1);
    app.press_key("mod+z")?;
    choose_tip(&mut app, "End", 0)?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 1);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn endpoint_mixed_one_side_keeps_other_tips() -> Result<(), String> {
    let mut app = endpoint_scene()?;
    app.press_key("mod+a")?;
    assert_eq!(app.screen().count("id:End point mixed")?, 1);
    assert_eq!(app.screen().count("id:Start point mixed")?, 0);
    choose_tip(&mut app, "Start", 3)?;
    assert_eq!(app.screen().count("id:End point mixed")?, 1);
    app.press("id:layer-4")?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 0);
    app.press("id:layer-5")?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 1);
    app.press_key("mod+a")?;
    choose_tip(&mut app, "End", 3)?;
    assert_eq!(app.screen().count("id:End point mixed")?, 0);
    assert_eq!(app.screen().count(SWAP_TIPS)?, 0);
    app.press_key("mod+z")?;
    assert_eq!(app.screen().count("id:End point mixed")?, 1);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn endpoint_edit_preserves_shared_cap_on_opposite_side() -> Result<(), String> {
    let mut app = endpoint_scene()?;
    app.press("id:tool-false-0")?;
    app.press("id:Round cap")?;
    choose_tip(&mut app, "Start", 7)?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 1);
    app.press(SWAP_TIPS)?;
    choose_tip(&mut app, "End", 1)?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 0);
    app.press_key("mod+z")?;
    assert_eq!(app.screen().count(SWAP_TIPS)?, 1);
    Ok(())
}
