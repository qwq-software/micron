use super::*;
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn inspector_and_library_grid() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let rect = |app: &Headless, id: &str| {
        app.screen()
            .layout(&format!("id:{id}"))
            .unwrap()
            .unwrap_or_else(|| panic!("missing {id}"))
            .bounds
    };
    assert_eq!(rect(&app, "Pages heading").origin.x.0, 73.);
    assert_eq!(app.screen().count("id:Pages disclosure")?, 0);
    app.hover("id:Pages heading")?;
    app.wait_for("id:Pages disclosure")?;
    assert_eq!(rect(&app, "Pages heading").origin.x.0, 73.);
    app.press("id:Pages")?;
    assert_eq!(app.screen().count("id:page-0")?, 0);
    app.hover("id:add-page")?;
    assert_eq!(app.screen().count("id:Pages disclosure")?, 0);
    app.press("id:Pages")?;
    app.wait_for("id:page-0")?;
    app.press("id:rail-2")?;
    assert_eq!(app.screen().count("id:local-cover")?, 0);
    assert!(!app.shows("Created in this file"));
    let cover = rect(&app, "Manage libraries");
    assert_eq!(rect(&app, "asset-search-frame").origin.x, cover.origin.x);
    assert_eq!(
        rect(&app, "Libraries").origin.x,
        rect(&app, "Asset view").origin.x
    );
    app.drag(
        "id:resize-left",
        point(px(154.), px(0.)),
        Default::default(),
    )?;
    let wide = rect(&app, "Manage libraries");
    assert!(wide.size.width.0 > cover.size.width.0);
    app.press("id:Asset view")?;
    assert!(!app.shows("Created in this file"));
    app.press("List")?;
    assert_eq!(rect(&app, "Manage libraries").size.width, wide.size.width);
    app.drag(
        "id:resize-left",
        point(px(-154.), px(0.)),
        Default::default(),
    )?;
    app.press("id:Libraries")?;
    app.press("id:Close libraries")?;
    app.type_text("id:asset-search", "Compass")?;
    app.wait_for("id:asset-0")?;
    app.press("id:asset-back")?;
    app.press("id:rail-0")?;
    app.press("id:layer-1")?;
    let width_before = rect(&app, "Width");
    assert_eq!(app.screen().count("id:Inspector layer title")?, 1);
    assert!(app.press("id:Inspector layer title").is_err());
    assert_eq!(app.screen().count("id:Layer name")?, 0);
    assert_eq!(rect(&app, "Width"), width_before);
    app.press_key("f2")?;
    app.wait_for("id:rename")?;
    app.press_key("escape")?;
    app.press("id:More")?;
    for op in [
        "Use as mask",
        "Union",
        "Subtract",
        "Intersect",
        "Exclude",
        "Flatten",
    ] {
        assert_eq!(app.screen().count(&format!("id:{op}"))?, 1);
    }
    app.press_key("escape")?;
    for resize in [false, true] {
        if resize {
            app.drag(
                "id:resize-right",
                point(px(-48.), px(0.)),
                Default::default(),
            )?;
        }
        let expected = rect(&app, "Lock ratio").origin.x.0;
        for id in ["Individual corners", "Add fill", "Remove fill"] {
            let b = rect(&app, id);
            assert!((b.origin.x.0 - expected).abs() < 1., "{id}");
            assert_eq!(b.size.width.0, 24.);
        }
        let a = rect(&app, "Opacity");
        let b = rect(&app, "Corner radius");
        assert_eq!(a.origin.y, b.origin.y);
        assert!(a.origin.x.0 + a.size.width.0 < b.origin.x.0);
    }
    let old = app.screen().input_text("id:Opacity")?.unwrap().to_owned();
    app.drag(
        "id:scrub-Opacity",
        point(px(-32.), px(0.)),
        Default::default(),
    )?;
    assert_ne!(app.screen().input_text("id:Opacity")?, Some(old.as_str()));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some(old.as_str()));
    Ok(())
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn sticky_note_and_page_mode_controls() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press("id:tool-menu-6")?;
    app.wait_for("id:tool-choice-6")?;
    app.press("id:tool-choice-24")?;
    app.press_at("id:canvas", point(px(120.), px(100.)))?;
    app.wait_for("id:inline-text")?;
    app.press_key("escape")?;
    app.press_key("mod+z")?;
    assert!(!app.shows("Sticky note 1"));
    app.press("Variables")?;
    app.type_text("id:mode-name", "Compact")?;
    app.submit("id:mode-name")?;
    app.press("File")?;
    app.press("id:Page variable mode")?;
    app.press("id:page-mode-Compact")?;
    app.press("id:Page variable mode")?;
    app.press("id:page-mode-Inherit")?;
    Ok(())
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn editor_panel_metrics_and_hit_areas() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let rect = |id: &str| {
        app.screen()
            .layout(&format!("id:{id}"))
            .unwrap()
            .unwrap()
            .bounds
    };
    for (id, w, h) in [
        ("rail-0", 56., 56.),
        ("file-options", 24., 24.),
        ("Minimize UI", 32., 32.),
        ("search", 24., 24.),
        ("add-page", 24., 24.),
        ("Collapse layers", 24., 24.),
        ("Play", 32., 32.),
        ("Prototype view", 16., 32.),
        ("tool-modes", 122., 32.),
        ("tool-palette", 585., 48.),
    ] {
        let b = rect(id);
        assert_eq!((b.size.width.0, b.size.height.0), (w, h), "{id}");
    }
    let gap = |a: &str, b: &str| rect(b).origin.x.0 - rect(a).origin.x.0 - rect(a).size.width.0;
    assert_eq!(gap("search", "add-page"), 4.);
    assert_eq!(gap("Design", "Prototype"), 4.);
    assert_eq!(app.screen().count("id:Versions")?, 0);
    assert!(gap("Prototype", "View zoom") >= 0.);
    assert_eq!(rect("resize-left").origin.x.0, 294.);
    let right = rect("resize-right").origin.x.0;
    assert_eq!(rect("page-1").origin.y.0 - rect("page-0").origin.y.0, 32.);
    for (edge, dx, x) in [
        ("id:resize-left", -60., 294.),
        ("id:resize-right", 60., right),
    ] {
        app.drag(edge, point(px(dx), px(0.)), Default::default())?;
        assert_eq!(app.screen().layout(edge)?.unwrap().bounds.origin.x.0, x);
    }
    app.press("id:file-options")?;
    assert_eq!(app.screen().count("id:manage-file-libraries")?, 0);
    app.press("id:library-options")?;
    app.press("id:manage-file-libraries")?;
    app.wait_for("id:library-manager")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:library-manager", std::time::Duration::from_secs(3))?;
    app.press("id:search")?;
    app.type_text("id:query", "Compass")?;
    app.press("id:search")?;
    app.press("id:View zoom")?;
    assert_eq!(app.screen().count("id:Zoom value")?, 1);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn search_replace_and_component_description() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    app.press("id:Make component")?;
    app.press("id:Component configuration")?;
    app.type_text("id:Description", "Sample")?;
    app.press("id:Description B")?;
    assert!(
        app.screen()
            .input_text("id:Description")?
            .unwrap()
            .contains("**")
    );
    app.press("id:Close settings")?;
    app.press("id:search")?;
    app.type_text("id:query", "rectangle")?;
    app.wait_for("id:Search hit")?;
    app.press("id:Find in Text content")?;
    assert_eq!(app.screen().count("id:Search hit")?, 0);
    app.press("id:Find in Name")?;
    app.press("id:Next result")?;
    app.wait_for("id:Search hit")?;
    app.press("id:Search filters")?;
    app.press("id:Filter Text")?;
    assert_eq!(app.screen().count("id:Find result 0")?, 0);
    app.press("id:Search filters")?;
    app.press("id:Filter Shape")?;
    assert_eq!(app.screen().count("id:Find result 0")?, 0);
    app.press("id:Search filters")?;
    app.press("id:Filter Component")?;
    assert_eq!(app.screen().count("id:Find result 0")?, 1);
    app.press("id:Search filters")?;
    app.press("id:Filter Replace")?;
    app.type_text("id:Replacement", "Card")?;
    app.press("id:Replace match")?;
    app.press("id:search")?;
    assert!(app.screen().count("Card 1")? > 0);
    app.press_key("ctrl+z")?;
    assert!(app.screen().count("Rectangle 1")? > 0);

    // The two e's in Rectangle belong to one layer, but are separate targets.
    app.press("id:search")?;
    app.press("id:Find in Name")?;
    app.type_text("id:query", "e")?;
    app.wait_for("id:Find result 1")?;
    app.press("id:Find result 1")?;
    app.press("id:Search filters")?;
    app.press("id:Filter Replace")?;
    app.type_text("id:Replacement", "EX")?;
    app.press("id:Replace match")?;
    app.press("id:search")?;
    assert!(app.screen().count("RectanglEX 1")? > 0);
    app.press_key("ctrl+z")?;
    assert!(app.screen().count("Rectangle 1")? > 0);
    Ok(())
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn local_edits_preserve_motion_and_canvas_nodes() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:layer-1")?;
    app.press("id:tool-false-2")?;
    let edit = |app: &mut Headless, id: &str, value: &str| -> Result<(), String> {
        app.clear(id)?;
        app.type_text(id, value)?;
        app.submit(id)
    };
    app.press("id:Toggle keyframe")?;
    app.press("id:Timeline tracks")?;
    let stable = |app: &Headless| {
        [
            "id:canvas",
            "id:object-1",
            "id:object-2",
            "id:layer-1",
            "id:paint-1",
            "id:paint-2",
            "id:Fill color",
            "id:Current time",
            "id:Duration seconds",
            "id:track-1-0",
            "id:key-0",
            "id:tool-palette",
            "id:Cubic Bezier",
        ]
        .map(|id| app.screen().id(id).unwrap())
    };
    let before = stable(&app);
    for (id, v) in [
        ("id:Opacity", "70"),
        ("id:Rotation", "15"),
        ("id:X", "430"),
        ("id:Opacity", "80"),
    ] {
        edit(&mut app, id, v)?;
        assert_eq!(before, stable(&app), "{id}");
    }
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("80%"));
    app.press("id:Timeline controls")?;
    app.press("id:Easing")?;
    assert_eq!(before, stable(&app));
    Ok(())
}

#[nsh_core::prelude::component]
fn LargeScene() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        for i in 4..1004 {
            let mut layer = micron_document::document::Layer::new("Offscreen", 1);
            layer.x = 100000 + (i % 20) as i32;
            if i == 4 {
                layer.kind = 1;
                layer.w = 160;
            }
            layer.parent = (i > 4).then_some(4);
            doc.layers.push(layer);
            doc.order.push(i);
        }
        (doc, catalog)
    }))
}
#[nsh_core::prelude::component]
fn WideFrame() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        let mut frame = micron_document::document::Layer::new("Wide frame", 1);
        frame.kind = 1;
        frame.w = 20000;
        frame.h = 300;
        doc.layers.push(frame);
        doc.order.push(4);
        doc.selection = vec![4];
        for i in 5..205 {
            let mut child = micron_document::document::Layer::new("Tile", 1);
            child.parent = Some(4);
            child.x = (i as i32 - 5) * 100;
            doc.layers.push(child);
            doc.order.push(i);
        }
        (doc, catalog)
    }))
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn selected_frame_keeps_handles_without_mounting_distant_children() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<WideFrame>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.width = px(2560.);
    config.viewport.height = px(1440.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+0")?;
    app.wait_for("id:placement-4")?;
    for x in [40., 100., 360., -260., -240.] {
        app.wheel("id:canvas", point(px(x), px(0.)))?;
        assert_eq!(app.screen().count("id:placement-4")?, 1);
        assert_eq!(app.screen().count("id:placement-204")?, 0);
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn motion_seek_keeps_static_offscreen_subtrees_culled() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<LargeScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let paint = app.screen().id("id:paint-0")?;
    app.press("id:tool-false-2")?;
    let initial = app.screen().layout_nodes().len();
    for t in [0, 100, 500, 1000, 2000, 0] {
        app.press(&format!("id:time-{t}"))?;
        assert!(app.screen().layout_nodes().len() < initial + 100);
        assert_eq!(app.screen().count("id:object-1003")?, 0);
        assert_eq!(app.screen().id("id:paint-0")?, paint);
    }
    app.press("id:layer-4")?;
    app.wait_for("id:object-1003")?;
    assert_eq!(app.screen().count("id:object-1003")?, 1);
    Ok(())
}

#[nsh_core::prelude::component]
fn OutlineScene() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        let frame = &mut doc.layers[1];
        frame.kind = 1;
        frame.clip = true;
        frame.x = 150;
        frame.visible = false;
        doc.layers[0].parent = Some(1);
        doc.layers[0].kind = 7;
        doc.layers[0].shadow = true;
        doc.layers[0].opacity = 0;
        doc.layers[2].x = 60;
        doc.layers[2].style.gradient = 2;
        doc.selection.clear();
        (doc, catalog)
    }))
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn outline_menu_controls_hidden_descendants_and_bounds() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<OutlineScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let menu = |app: &mut Headless, item: &str| -> Result<(), String> {
        app.press("id:View zoom")?;
        assert!(!app.shows("Zoom to selection"));
        app.press("id:outline-options")?;
        app.press(item)?;
        assert!(!app.shows("Show outlines"));
        Ok(())
    };
    assert_eq!(app.screen().count("id:paint-0")?, 0);
    menu(&mut app, "Show outlines")?;
    assert_eq!(app.screen().count("id:outline-0")?, 1);
    assert_eq!(app.screen().count("id:outline-2")?, 1);
    assert_eq!(app.screen().count("id:outline-bounds-0")?, 0);
    menu(&mut app, "Include object bounds")?;
    assert_eq!(app.screen().count("id:outline-bounds-0")?, 1);
    menu(&mut app, "Include hidden layers")?;
    assert_eq!(app.screen().count("id:outline-0")?, 0);
    assert_eq!(app.screen().count("id:outline-1")?, 0);
    assert_eq!(app.screen().count("id:outline-2")?, 1);
    app.press_key("mod+shift+o")?;
    assert_eq!(app.screen().count("id:outline-2")?, 0);
    assert_eq!(app.screen().count("id:paint-2")?, 1);
    assert_eq!(app.screen().count("id:paint-0")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn rectangle_actions_and_single_master_variant_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    let mut start = None;
    for (id, dx, width) in [
        ("Make component", 0., 24.),
        ("Mask selection", 28., 24.),
        ("Union selection", 56., 24.),
        ("More", 81., 16.),
        ("Edit layer", 101., 24.),
    ] {
        let rect = app.screen().layout(&format!("id:{id}"))?.unwrap().bounds;
        let origin = start.get_or_insert(rect.origin);
        assert_eq!(rect.origin.x.0 - origin.x.0, dx, "{id}");
        assert_eq!(rect.origin.y, origin.y, "{id}");
        assert_eq!(
            (rect.size.width.0, rect.size.height.0),
            (width, 24.),
            "{id}"
        );
    }
    app.press("id:More")?;
    assert_eq!(app.screen().count("id:Use as mask")?, 0);
    assert_eq!(app.screen().count("id:Union")?, 1);
    assert_eq!(app.screen().count("id:Flatten")?, 1);
    app.press_key("escape")?;
    assert!(!app.shows("Clip content"));
    assert!(!app.shows("Flow"));
    assert_eq!(app.screen().count("id:Selection colors")?, 0);
    app.press("Stroke")?;
    app.press("id:Toggle stroke")?;
    app.press("id:Toggle stroke")?;
    app.press("id:Remove stroke")?;
    assert_eq!(app.screen().count("id:Stroke color")?, 0);
    app.press("id:Add effect")?;
    app.press("id:Effect type-1")?;
    app.wait_for("id:Effect settings")?;
    app.press("Effects")?;
    assert_eq!(app.screen().count("id:Effect settings")?, 0);
    app.press("Effects")?;
    app.press("id:Add effect")?;
    app.press("id:Effect type-1")?;
    assert_eq!(app.screen().count("id:Layer alpha")?, 0);
    app.press("id:Effect settings-1")?;
    app.wait_for("id:Shadow opacity")?;
    app.press("id:Close settings")?;
    app.press("id:Remove effect")?;
    app.press("Effects")?;
    assert_eq!(app.screen().count("id:Layer alpha")?, 0);
    app.press("Effects")?;
    app.press("id:Remove effect")?;
    app.press("id:Add fill")?;
    app.wait_for("id:Layer alpha")?;
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().count("id:Layer alpha")?, 0);
    app.press("id:Make component")?;
    assert_eq!(app.screen().count("id:radius-4-0")?, 0);
    app.press("id:selection-Actions…")?;
    app.wait_for("id:Command selection")?;
    app.type_text("id:actions-query", "unmatched__command")?;
    app.submit("id:actions-query")?;
    assert_eq!(app.screen().count("id:Quick prompt")?, 0);
    app.wait_for("id:actions-query")?;
    app.clear("id:actions-query")?;
    app.type_text("id:actions-query", "find and replace")?;
    app.submit("id:actions-query")?;
    app.wait_for("id:Replacement")?;
    app.press("id:search")?;
    assert_eq!(app.screen().count("id:selection-Build with code")?, 0);
    app.press("id:Add component variant")?;
    app.wait_for("id:variant-State")?;
    app.press_key("ctrl+z")?;
    app.wait_for("id:Add component variant")?;
    assert_eq!(app.screen().count("id:variant-State")?, 0);
    Ok(())
}

#[nsh_core::prelude::component]
fn MixedColors() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        for (i, l) in doc.layers.iter_mut().enumerate() {
            l.component = false;
            l.parent = (i != 0).then_some(0);
            l.kind = if i == 0 { 1 } else { 2 };
            l.filled = true;
            l.fill = 0x123456;
            l.visible = i != 3;
        }
        doc.layers[1].style.alpha = 55;
        doc.layers[2].stroke = true;
        doc.layers[2].style.stroke_color = 0xABCDEF;
        (doc, catalog)
    }))
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn selection_colors_disclosure_filters_alpha_and_hidden_paints() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<MixedColors>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    assert_eq!(app.screen().count("id:selection-123456")?, 0);
    app.press("id:Selection colors")?;
    assert_eq!(app.screen().count("id:selection-123456")?, 1);
    assert_eq!(
        app.screen().input_text("id:selection-alpha-123456-55")?,
        Some("55")
    );
    app.press("id:selection-swatch-ABCDEF-100")?;
    app.wait_for("id:Picker hex")?;
    app.press("id:Close color")?;
    app.clear("id:selection-123456")?;
    app.type_text("id:selection-123456", "778899")?;
    app.submit("id:selection-123456")?;
    app.wait_for("id:selection-778899")?;
    app.wait_for("id:selection-123456-55")?;
    assert_eq!(app.screen().count("id:selection-123456")?, 0);
    app.press_key("ctrl+z")?;
    app.wait_for("id:selection-123456")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn layer_hints_and_nonmodal_canvas_notices() -> Result<(), String> {
    use std::time::Duration;
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::MacOs;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.hover("id:layer-0")?;
    app.hover("id:layer-eye-0")?;
    app.wait(Duration::from_millis(650))?;
    assert!(app.shows("Toggle layer visibility"));
    app.hover("id:tool-true-2")?;
    assert!(!app.shows("Toggle layer visibility"));
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(180.)))?;
    app.press("id:Union selection")?;
    assert!(app.shows("Select two shapes"));
    assert!(!app.shows("OK"));
    let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
    let notice = bounds("id:Editor notice");
    let canvas = bounds("id:canvas");
    assert!(notice.origin.y + notice.size.height <= bounds("id:canvas-toolbar").origin.y);
    assert!(
        (notice.origin.x.0 + notice.size.width.0 / 2.
            - canvas.origin.x.0
            - canvas.size.width.0 / 2.)
            .abs()
            < 2.
    );
    app.press("Stroke")?;
    app.wait_for("id:Toggle stroke")?;
    app.press("id:Dismiss notice")?;
    assert_eq!(app.screen().count("id:Editor notice")?, 0);
    app.press("id:Mask selection")?;
    app.wait_for_gone("id:Editor notice", Duration::from_secs(6))?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn radius_handles_support_single_corner_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(220.), px(180.)))?;
    app.drag_and_hold("id:radius-4-0", point(px(20.), px(20.)), Default::default())?;
    assert!(app.shows("Radius 20"));
    app.drop_held()?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("20"));
    app.hold_keys("alt", true)?;
    app.drag(
        "id:radius-4-3",
        point(px(-42.), px(-42.)),
        Default::default(),
    )?;
    app.hold_keys("alt", false)?;
    app.press("id:Individual corners")?;
    assert_eq!(app.screen().input_text("id:Bottom right")?, Some("50"));
    assert_eq!(app.screen().input_text("id:Top left")?, Some("20"));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text("id:Bottom right")?, Some("20"));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("0"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn effect_popovers_retain_values_and_switch_type() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:layer-0")?;
    app.press("id:Add effect")?;
    for k in 0..10 {
        app.wait_for(&format!("id:Effect type-{k}"))?;
    }
    app.press("id:Effect type-1")?;
    for (kind, field, value) in [
        (0, "Shadow X", "-3"),
        (1, "Spread", "6"),
        (2, "Blur", "11"),
        (3, "Blur", "13"),
        (4, "Density", "35"),
        (5, "Noise size", "3"),
        (7, "Hue", "92"),
        (9, "Yaw", "24"),
        (6, "Frost", "18"),
        (8, "Tilt Y", "-35"),
    ] {
        app.press("id:Effect type")?;
        app.press(&format!("id:Effect type-{kind}"))?;
        app.press("id:Effect settings")?;
        let id = format!("id:{field}");
        app.clear(&id)?;
        app.type_text(&id, value)?;
        app.submit(&id)?;
        app.press("id:Close settings")?;
        app.press("id:Effect settings")?;
        assert_eq!(app.screen().input_text(&id)?, Some(value));
        app.press("id:Close settings")?;
    }
    app.press("id:Add effect")?;
    app.press("id:Effect type-3")?;
    app.press("id:Toggle effect-1")?;
    app.press("id:Toggle effect-1")?;
    app.press("id:Effect settings-1")?;
    assert_eq!(app.screen().input_text("id:Tilt Y")?, Some("-35"));
    app.press("id:Close settings")?;
    app.press("id:Remove effect")?;
    app.press("id:Effect settings")?;
    assert_eq!(app.screen().input_text("id:Tilt Y")?, Some("-35"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn named_styles_and_export_settings() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    for kind in [1, 4] {
        app.press("id:Add effect")?;
        assert!(!app.shows("Beta"));
        app.press(&format!("id:Effect type-{kind}"))?;
    }
    app.press("id:Effect styles")?;
    assert_eq!(app.screen().count("id:Style name")?, 0);
    app.press("id:New effect style")?;
    app.type_text("id:Style name", "Elevation")?;
    app.press("id:Save effect style")?;
    app.wait_for("id:Apply effect style-Elevation")?;
    app.press("id:Close settings")?;
    app.press("id:Remove effect")?;
    app.press("id:Remove effect")?;
    app.press("id:Effect styles")?;
    app.type_text("id:Style search", "missing")?;
    assert_eq!(app.screen().count("id:Apply effect style-Elevation")?, 0);
    app.clear("id:Style search")?;
    app.press("id:Apply effect style-Elevation")?;
    app.wait_for("id:Effect settings-1")?;
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().count("id:Effect settings")?, 0);
    app.press("Stroke")?;
    app.press("id:Stroke settings")?;
    app.press("id:Stroke variables")?;
    app.wait_for("id:Style search")?;
    app.press("id:Close settings")?;
    app.press("id:Add export")?;
    app.press("id:Export options")?;
    app.type_text("id:Export suffix", "@2x")?;
    assert_eq!(app.screen().count("id:Add export")?, 0);
    app.press("id:Color profile")?;
    app.press("id:Display P3")?;
    assert!(app.shows("Display P3"));
    app.press("id:Image resampling")?;
    app.press("id:Pixelated")?;
    app.press("id:Ignore overlapping layers")?;
    app.press("id:Close export settings")?;
    app.press("id:Export options")?;
    assert_eq!(app.screen().input_text("id:Export suffix")?, Some("@2x"));
    assert!(app.shows("Pixelated"));
    assert!(app.shows("Display P3"));
    app.press("id:Color profile")?;
    app.press("id:sRGB (same as file)")?;
    assert!(!app.shows("Display P3"));
    app.press("id:Close export settings")?;
    app.press("id:Export format")?;
    app.press("id:pick-SVG")?;
    app.press("id:Export options")?;
    assert_eq!(app.screen().count("id:Color profile")?, 0);
    app.press("id:Include id attribute")?;
    app.press("id:Outline text")?;
    app.press("id:Close export settings")?;
    app.press("id:Export format")?;
    app.press("id:pick-PDF")?;
    app.press("id:Export options")?;
    assert_eq!(app.screen().count("id:Outline text")?, 0);
    assert_eq!(app.screen().count("id:Ignore overlapping layers")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn layer_visibility_keyboard_and_eye_share_history() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<OutlineScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:layer-2")?;
    app.press_key("mod+shift+l")?;
    app.press_key("mod+shift+h")?;
    assert_eq!(app.screen().count("id:paint-2")?, 0);
    app.press("id:layer-eye-2")?;
    assert_eq!(app.screen().count("id:paint-2")?, 1);
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().count("id:paint-2")?, 0);
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().count("id:paint-2")?, 1);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn draw_export_disclosure_selects_format_on_commit() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.height = px(1300.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    let arrow = "id:Add export format";
    assert_eq!(app.screen().count(arrow)?, 0);
    app.press("id:tool-false-0")?;
    app.press(arrow)?;
    for format in ["PNG", "JPEG", "SVG", "PDF"] {
        app.wait_for(&format!("id:pick-{format}"))?;
    }
    assert_eq!(app.screen().count("id:pick-HTML")?, 0);
    app.press_key("escape")?;
    app.wait_for("id:Add export")?;
    app.press(arrow)?;
    app.press("id:pick-PNG")?;
    app.wait_for("id:Export format")?;
    app.press(arrow)?;
    app.press("id:pick-SVG")?;
    assert!(app.shows("SVG"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn draw_paint_sections_and_stroke_controls() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    app.press("id:tool-false-0")?;
    app.press("id:Add stroke")?;
    for name in ["Fill", "Stroke"] {
        let swatch = format!("id:swatch-{name} color");
        let bounds = app.screen().layout(&swatch)?.unwrap().bounds;
        assert_eq!((bounds.size.width.0, bounds.size.height.0), (32., 32.));
        let toggle = format!("id:Expand {name}");
        assert_eq!(
            app.screen().layout(&toggle)?.unwrap().bounds.size.height.0,
            32.
        );
        app.press(&toggle)?;
        assert_eq!(app.screen().count(&swatch)?, 0);
        app.press(&toggle)?;
        app.press(&swatch)?;
        app.wait_for("id:Picker hex")?;
        app.press("id:Close color")?;
    }
    app.press("id:Width profile")?;
    for n in 0..6 {
        app.wait_for(&format!("id:Width profile-{n}"))?;
    }
    app.press("id:Width profile-1")?;
    app.press("id:Reverse profile")?;
    app.press("id:Width profile")?;
    app.press("id:Edit width profile")?;
    app.wait_for("id:50%")?;
    app.clear("id:50%")?;
    app.type_text("id:50%", "75")?;
    app.submit("id:50%")?;
    app.press("id:Close settings")?;
    app.press("id:Width profile")?;
    app.wait_for("id:Width profile-6")?;
    app.press("id:Width profile-0")?;
    app.press("id:Draw Edit object")?;
    app.press("id:vector-6")?;
    app.wait_for("id:Shape builder")?;
    app.press("id:Variable width")?;
    app.wait_for("id:vector-surface-4")?;
    use nsh_testing::{TouchAction, TouchPointer};
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "id:vector-surface-4".into(),
                position: Some(point(px(66.), px(17.))),
            },
            TouchAction::Up,
        ],
    )])?;
    app.wait_for("id:Width value")?;
    for (end, expected) in [(TouchAction::Cancel, "1"), (TouchAction::Up, "4")] {
        app.touch(&[TouchPointer::new(
            1,
            vec![
                TouchAction::Down {
                    target: "id:vector-surface-4".into(),
                    position: Some(point(px(66.), px(6.))),
                },
                TouchAction::Move {
                    position: point(px(66.), px(5.)),
                },
                TouchAction::Move {
                    position: point(px(66.), px(4.)),
                },
                end,
            ],
        )])?;
        assert_eq!(app.screen().input_text("id:Width value")?, Some(expected));
    }
    app.clear("id:Width value")?;
    app.type_text("id:Width value", "2")?;
    app.submit("id:Width value")?;
    app.press_key("delete")?;
    assert_eq!(app.screen().count("id:Width value")?, 0);
    app.press("id:vector-3")?;
    app.press("id:vertex-0")?;
    app.wait_for("id:curve-4-0-0")?;
    app.drag("id:curve-4-0-0", point(px(8.), px(12.)), Default::default())?;
    app.press_key("ctrl+z")?;
    app.press_key("ctrl+z")?;
    app.press("id:Stroke sides")?;
    app.press("id:Stroke sides-1")?;
    app.press("id:Outside")?;
    app.press("id:Bevel")?;
    app.press("id:Miter")?;
    app.press("id:Stroke settings")?;
    app.press("id:Stroke variables")?;
    app.wait_for("id:Style search")?;
    app.press("id:Close settings")?;
    app.press("id:tool-false-1")?;
    app.wait_for("id:Stroke position")?;
    assert_eq!(app.screen().count("id:Width profile")?, 0);
    app.press_key("l")?;
    app.drag("id:canvas", point(px(140.), px(80.)), Default::default())?;
    app.press("id:tool-false-0")?;
    app.press("id:Round cap")?;
    app.press("id:Width profile")?;
    app.press("id:Width profile-2")?;
    app.press("id:Reverse profile")?;
    app.press("id:Width profile")?;
    app.press("id:Width profile-0")?;
    app.press("id:Square cap")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn motion_stroke_and_corner_controls() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.height = px(960.);
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    app.press("id:tool-false-2")?;
    assert!(!app.shows("Beta"));
    app.press("id:Add stroke")?;

    app.press("id:Individual corners")?;
    for (id, track) in [
        ("Top left key", 14),
        ("Top right key", 15),
        ("Bottom left key", 16),
        ("Bottom right key", 17),
        ("Fill key", 5),
        ("Stroke color key", 6),
        ("Stroke weight key", 7),
        ("Trim start key", 18),
        ("Trim end key", 19),
    ] {
        app.wheel("id:Inspector scroll", point(px(0.), px(1500.)))?;
        let name = format!("id:{id}");
        assert_eq!(app.screen().count(&name)?, 1, "{id}");
        let bounds = app.screen().layout(&name)?.unwrap().bounds;
        assert_eq!(bounds.size.width.0, 24., "{id}");
        app.press(&name)?;
        assert_eq!(
            app.screen().count(&format!("id:Animation {track}"))?,
            1,
            "{id}"
        );
    }
    let a = app.screen().layout("id:Stroke sides")?.unwrap().bounds;
    let b = app.screen().layout("id:Stroke weight key")?.unwrap().bounds;
    assert_eq!(a.origin.y, b.origin.y);
    assert!(a.origin.x.0 + a.size.width.0 <= 1440.);
    app.press("id:tool-false-1")?;
    assert_eq!(app.screen().count("id:Trim end key")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn design_stroke_corners_and_transform_section() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.viewport.height = px(1400.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    app.press("id:Add stroke")?;
    app.wait_for("id:Stroke styles")?;
    assert_eq!(app.screen().count("id:Stroke settings")?, 1);
    assert_eq!(app.screen().count("id:Selection colors")?, 0);
    app.press("id:Stroke settings")?;
    app.press("id:Line style")?;
    app.press("id:Dashed")?;
    app.clear("id:Dash length")?;
    app.type_text("id:Dash length", "12")?;
    app.submit("id:Dash length")?;
    app.press("id:Miter")?;
    assert_eq!(app.screen().input_text("id:Miter angle")?, Some("28.96°"));
    app.press("id:Close settings")?;
    app.press("id:Stroke settings")?;
    assert_eq!(app.screen().input_text("id:Dash length")?, Some("12"));
    app.press("id:Line style")?;
    app.press("id:Custom")?;
    app.clear("id:Dash pattern")?;
    app.type_text("id:Dash pattern", "10, 20, 30, 40")?;
    app.submit("id:Dash pattern")?;
    assert_eq!(
        app.screen().input_text("id:Dash pattern")?,
        Some("10 20 30 40")
    );
    app.press("id:Bevel")?;
    assert_eq!(app.screen().count("id:Miter angle")?, 0);
    app.press("id:Stroke variables")?;
    app.wait_for("id:Style search")?;
    app.press("id:Close settings")?;
    let bounds = |id: &str| {
        app.screen()
            .layout(&format!("id:{id}"))
            .unwrap()
            .unwrap()
            .bounds
    };
    let position = bounds("Stroke position");
    let sides = bounds("Stroke sides");
    assert_eq!(position.origin.y, sides.origin.y);
    assert_eq!(sides.origin.x, bounds("Individual corners").origin.x);
    assert_eq!(
        bounds("Stroke settings").origin.x,
        bounds("Toggle stroke").origin.x
    );
    assert_eq!(
        bounds("Stroke styles").origin.x,
        bounds("Effect styles").origin.x
    );
    app.press("id:Stroke position")?;
    app.press("id:Stroke position-2")?;
    app.press("id:Stroke sides")?;
    app.press("id:Stroke sides-1")?;
    app.press("id:Individual corners")?;
    app.press("id:Open corner smoothing")?;
    let bounds = |id: &str| {
        app.screen()
            .layout(&format!("id:{id}"))
            .unwrap()
            .unwrap()
            .bounds
    };
    assert!(bounds("slider-Corner smoothing").origin.x < bounds("Corner smoothing").origin.x);
    app.press("id:iOS smoothing")?;
    assert_eq!(app.screen().input_text("id:Corner smoothing")?, Some("60%"));
    app.clear("id:Corner smoothing")?;
    app.type_text("id:Corner smoothing", "64%")?;
    app.submit("id:Corner smoothing")?;
    app.press("id:Close settings")?;
    app.press("id:Open corner smoothing")?;
    assert_eq!(app.screen().input_text("id:Corner smoothing")?, Some("64%"));
    app.press("id:Close settings")?;
    app.press("id:Add effect")?;
    app.press("id:Effect type-1")?;
    app.press("id:Add effect")?;
    app.wait_for("id:Effect type-8")?;
    app.press("id:Effect type-8")?;
    let y = |id: &str| {
        app.screen()
            .layout(&format!("id:{id}"))
            .unwrap()
            .unwrap()
            .bounds
            .origin
            .y
            .0
    };
    assert!(
        y("Effect settings-1") < y("Transform effects")
            && y("Transform effects") < y("Effect settings")
    );
    app.press("id:Remove effect")?;
    assert_eq!(app.screen().count("id:Transform effects")?, 0);
    Ok(())
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn draw_color_library_tracks_named_swatches() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    app.press("id:tool-false-0")?;
    app.press("id:swatch-Fill color")?;
    app.press("Libraries")?;
    app.wait_for("id:Variable color 3")?;
    app.wait_for("id:Variable color 4")?;
    app.press("id:Color source")?;
    app.press("id:Color source This file")?;
    app.type_text("id:Color search", "purple")?;
    app.press("id:Color view")?;
    assert_eq!(app.screen().count("id:Variable color 3")?, 0);
    app.press("id:Variable color 5")?;
    assert_eq!(app.screen().input_text("id:Fill color")?, Some("8638E5"));
    app.press("id:swatch-Fill color")?;
    app.press("Libraries")?;
    app.press("id:Add library color")?;
    app.type_text("id:Library color name", "Purple")?;
    app.press("id:Save library color")?;
    app.wait_for("Enter a unique name")?;
    app.clear("id:Library color name")?;
    app.type_text("id:Library color name", "User purple")?;
    app.press("id:Save library color")?;
    app.wait_for("User purple")?;
    app.press("id:Close color")?;
    app.press("id:Add stroke")?;
    app.press("id:swatch-Stroke color")?;
    app.press("Libraries")?;
    app.press("id:Color source")?;
    app.press("id:Color source Simple Design System")?;
    app.type_text("id:Color search", "Gray 500")?;
    app.wait_for("id:Kit color Gray 500")?;
    app.clear("id:Color search")?;
    app.press("id:Color source")?;
    app.press("id:Color source Fixture Buttons")?;
    assert_eq!(app.screen().count("id:Variable color 5")?, 0);
    app.press("id:Kit color Primary Button")?;
    assert_eq!(app.screen().input_text("id:Stroke color")?, Some("097BFF"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn inverse_selection_menu_and_keyboard_use_the_same_scope() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    let mut positions = Vec::new();
    for x in [160., 360.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(180.)))?;
        positions.push(app.screen().input_text("id:X")?.unwrap().to_string());
    }
    assert_ne!(positions[0], positions[1]);
    app.press_key("ctrl+shift+a")?;
    assert_eq!(
        app.screen().input_text("id:X")?,
        Some(positions[0].as_str())
    );
    app.press("id:Main menu")?;
    app.press("id:main-3")?;
    app.press("id:command-Invert selection")?;
    assert_eq!(
        app.screen().input_text("id:X")?,
        Some(positions[1].as_str())
    );
    app.press_key("ctrl+a")?;
    app.press_key("ctrl+shift+a")?;
    assert_eq!(app.screen().count("id:X")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn tidy_inspector_arranges_three_layers_and_undoes_once() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    let read = |app: &Headless| {
        app.screen()
            .input_text("id:X")
            .unwrap()
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    let mut xs = Vec::new();
    for x in [110., 230., 410.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(180.)))?;
        xs.push(read(&app));
    }
    assert_eq!(app.screen().count("id:Tidy up")?, 0);
    app.press_key("ctrl+a")?;
    app.press("id:Tidy up")?;
    app.press("Rectangle 2")?;
    assert_eq!(read(&app), (xs[0] + xs[2]) / 2.);
    app.press_key("ctrl+z")?;
    // Avoid a second click on the same row entering inline rename.
    app.press("Rectangle 1")?;
    assert_eq!(read(&app), xs[0]);
    app.press("Rectangle 2")?;
    assert_eq!(read(&app), xs[1]);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn smart_mark_resize_and_center_reflow() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    for x in [110., 260., 410.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(180.)))?;
    }
    app.press_key("ctrl+a")?;
    let pos = |app: &Headless, id| {
        app.screen()
            .layout(&format!("id:smart-ring-{id}"))
            .unwrap()
            .unwrap()
            .bounds
            .origin
            .x
            .0
    };
    let start = [4, 5, 6].map(|id| pos(&app, id));
    let edge = "id:resize-5-1-0";
    app.drag("id:smart-ring-5", point(px(1.), px(0.)), Default::default())?;
    app.hold_keys("alt", true)?;
    app.drag_and_hold(edge, point(px(12.), px(0.)), Default::default())?;
    assert_eq!(
        [4, 5, 6].map(|id| pos(&app, id)),
        [start[0] - 12., start[1], start[2] + 12.]
    );
    app.press_key("escape")?;
    app.drop_held()?;
    app.hold_keys("alt", false)?;
    assert_eq!([4, 5, 6].map(|id| pos(&app, id)), start);
    app.drag(edge, point(px(16.), px(0.)), Default::default())?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("116"));
    assert_eq!(pos(&app, 6), start[2] + 16.);
    app.clear("id:Width")?;
    app.type_text("id:Width", "147.5")?;
    app.submit("id:Width")?;
    assert_eq!(
        app.screen().input_text("id:Horizontal spacing")?,
        Some("50")
    );
    assert_eq!(app.screen().input_text("id:Width")?, Some("147.5"));
    app.press_key("ctrl+z")?;
    assert_eq!(pos(&app, 6), start[2] + 16.);
    app.press_key("ctrl+z")?;
    assert_eq!([4, 5, 6].map(|id| pos(&app, id)), start);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn smart_spacing_drag_field_undo_and_cancel() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    for x in [110., 260., 410.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(180.)))?;
    }
    app.press_key("ctrl+a")?;
    let field = "id:Horizontal spacing";
    let handle = "id:smart-gap-0-0";
    assert_eq!(app.screen().input_text(field)?, Some("50"));
    assert_eq!(app.screen().count("id:Vertical spacing")?, 0);
    let ring = "id:smart-ring-4";
    let left = |app: &Headless| {
        app.screen()
            .layout(ring)
            .unwrap()
            .unwrap()
            .bounds
            .origin
            .x
            .0
    };
    let start = left(&app);
    app.drag_and_hold(ring, point(px(150.), px(0.)), Default::default())?;
    assert_eq!(app.screen().count("id:smart-drop")?, 1);
    app.press_key("escape")?;
    app.drop_held()?;
    assert_eq!(left(&app), start);
    app.drag(ring, point(px(150.), px(0.)), Default::default())?;
    assert_eq!(left(&app), start + 150.);
    assert_eq!(app.screen().input_text(field)?, Some("50"));
    app.press_key("ctrl+z")?;
    assert_eq!(left(&app), start);
    app.drag(ring, point(px(1.), px(0.)), Default::default())?;
    app.hold_keys("shift", true)?;
    app.drag("id:smart-ring-5", point(px(1.), px(0.)), Default::default())?;
    app.hold_keys("shift", false)?;
    app.press_key("ctrl+d")?;
    assert_eq!(app.screen().count("id:smart-gap-0-3")?, 1);
    app.press_key("backspace")?;
    assert_eq!(app.screen().count("id:smart-gap-0-2")?, 0);
    assert_eq!(app.screen().input_text(field)?, Some("50"));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().count("id:smart-gap-0-3")?, 1);
    app.press_key("ctrl+z")?;
    assert_eq!(left(&app), start);
    app.drag("id:smart-ring-5", point(px(1.), px(0.)), Default::default())?;
    app.hold_keys("shift", true)?;
    app.drag(ring, point(px(1.), px(0.)), Default::default())?;
    app.hold_keys("shift", false)?;
    app.drag(ring, point(px(300.), px(0.)), Default::default())?;
    assert_eq!(left(&app), start + 150.);
    assert_eq!(
        app.screen()
            .layout("id:smart-ring-6")?
            .unwrap()
            .bounds
            .origin
            .x
            .0,
        start
    );
    app.press_key("ctrl+z")?;
    assert_eq!(left(&app), start);
    app.drag(
        "id:scrub-Horizontal spacing",
        point(px(7.), px(0.)),
        Default::default(),
    )?;
    assert_eq!(app.screen().input_text(field)?, Some("57"));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("50"));
    app.drag(handle, point(px(12.), px(0.)), Default::default())?;
    assert_eq!(app.screen().input_text(field)?, Some("62"));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("50"));
    app.drag_and_hold(handle, point(px(-8.), px(0.)), Default::default())?;
    assert_eq!(app.screen().input_text(field)?, Some("42"));
    app.press_key("escape")?;
    app.drop_held()?;
    assert_eq!(app.screen().input_text(field)?, Some("50"));
    app.clear(field)?;
    app.type_text(field, "12.5")?;
    app.submit(field)?;
    assert_eq!(app.screen().input_text(field)?, Some("12.5"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn matching_toolbar_shortcut_and_shift_marquee() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(90.), px(145.)))?;
    app.press_key("ctrl+alt+g")?;
    app.press_key("ctrl+d")?;
    app.press_key("enter")?;
    let action = "id:select-matching-layers";
    app.press(action)?;
    assert_eq!(app.screen().count(action)?, 0);
    assert_eq!(app.screen().count("id:Selection bounds")?, 1);
    assert_eq!(app.screen().count("id:Selection size")?, 1);
    app.press("id:layer-4")?;
    app.press_key("ctrl+alt+a")?;
    assert_eq!(app.screen().count("id:resize-selection-1-1")?, 1);
    app.press("id:layer-7")?;
    let canvas = app.screen().layout("id:canvas")?.unwrap().bounds.size;
    app.hold_keys("shift", true)?;
    app.drag(
        "id:canvas",
        point(
            px(40. - canvas.width.0 / 2.),
            px(100. - canvas.height.0 / 2.),
        ),
        Default::default(),
    )?;
    app.hold_keys("shift", false)?;
    assert_eq!(app.screen().count("id:resize-4-1-1")?, 1);
    assert_eq!(app.screen().count("id:resize-5-1-1")?, 0);
    assert_eq!(app.screen().count("id:resize-7-1-1")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn draw_paint_library_and_stack() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    app.press("id:tool-false-0")?;
    app.press("id:Fill styles")?;
    app.type_text("id:Color search", "mint")?;
    app.press("id:Kit color Mint >> nth=0")?;
    assert_eq!(app.screen().input_text("id:Fill color")?, Some("00C7BE"));
    app.press("id:Add stroke")?;
    app.press("id:Stroke styles")?;
    app.press("id:Kit color Red")?;
    assert_eq!(app.screen().input_text("id:Stroke color")?, Some("FF383C"));
    app.press("id:Stroke type")?;
    app.press("id:Stroke type-1")?;
    app.press("id:Add stroke")?;
    app.hover("id:Stack paint 0")?;
    let top = app.screen().layout("id:Stack paint 0")?.unwrap().bounds;
    let base = app.screen().layout("id:Stroke preview")?.unwrap().bounds;
    assert_eq!(top.size.height.0, 40.);
    assert_eq!(base.origin.y.0 - top.origin.y.0, 40.);
    assert_eq!(base.origin.x.0, top.origin.x.0);
    app.press("id:Stack paint 0")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("20"));
    app.clear("id:Picker opacity")?;
    app.type_text("id:Picker opacity", "65")?;
    app.submit("id:Picker opacity")?;
    app.press("id:Close color")?;
    app.press("id:Stack paint 0")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("65"));
    app.press("id:Close color")?;
    app.press("id:Remove stroke")?;
    assert_eq!(app.screen().count("id:Stack paint 0")?, 0);
    app.press("id:swatch-Stroke color")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("65"));
    app.press("id:Close color")?;
    app.press_key("ctrl+z")?;
    app.wait_for("id:Stack paint 0")?;
    assert_eq!(app.screen().input_text("id:Stroke color")?, Some("FF383C"));
    app.press("id:Fill type")?;
    app.press("id:Fill type-1")?;
    app.wait_for("id:stop-1")?;
    app.press("id:Palette source")?;
    app.press("id:Palette This file")?;
    app.press("id:Palette source")?;
    app.press("id:Palette Material 3 Design Kit")?;
    app.press("id:palette-6750A4")?;
    assert_eq!(app.screen().input_text("id:Picker hex")?, Some("6750A4"));
    app.wait_for("id:Gradient angle")?;
    app.press("id:Add stop")?;
    app.wait_for("id:Stop position")?;
    assert_eq!(app.screen().input_text("id:Stop position")?, Some("50"));
    app.clear("id:Picker hex")?;
    app.type_text("id:Picker hex", "19ACFE")?;
    app.clear("id:Picker opacity")?;
    app.type_text("id:Picker opacity", "37")?;
    app.submit("id:Picker opacity")?;
    app.press("id:Add stop")?;
    assert_eq!(app.screen().input_text("id:Stop position")?, Some("25"));
    app.clear("id:Stop position")?;
    app.type_text("id:Stop position", "75")?;
    app.submit("id:Stop position")?;
    assert_eq!(app.screen().input_text("id:Stop position")?, Some("75"));
    app.press("id:Remove stop")?;
    app.press("id:stop-1")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("100"));
    use nsh_testing::{TouchAction, TouchPointer};
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "id:Gradient ramp".into(),
                position: Some(point(px(104.), px(12.))),
            },
            TouchAction::Up,
        ],
    )])?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("37"));
    app.press("id:Reverse gradient")?;
    assert_eq!(app.screen().input_text("id:Picker hex")?, Some("19ACFE"));
    app.press("id:Remove stop")?;
    assert_eq!(app.screen().count("id:Stop position")?, 0);
    app.press("id:Close color")?;
    assert_eq!(app.screen().count("id:Gradient angle")?, 0);
    app.press("id:Add effect")?;
    app.hover("id:Effect settings")?;
    app.press("id:Toggle effect")?;
    app.press("id:Effects menu")?;
    app.press("id:Effect type-0")?;
    app.wait_for("id:Effect settings-1")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn draw_repeat_menu_applies_pattern() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.viewport.height = px(1100.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.drag("id:canvas", point(px(80.), px(64.)), Default::default())?;
    app.press("id:tool-false-0")?;
    app.press("id:Wrap with transform")?;
    app.press("id:Radial repeat")?;
    app.wait_for("id:Repetitions")?;
    assert!(app.shows("Center"));
    app.press("id:Linear repeat")?;
    assert!(app.shows("Spacing"));
    app.press("id:Apply transforms to selection")?;
    app.wait_for("id:object-7")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn region_tools_show_distinct_inspectors() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.viewport.height = px(1100.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("f")?;
    app.wait_for("id:iPhone 16")?;
    let check_preset = |app: &Headless, name: &str| {
        let bounds = |key: &str| app.screen().layout(key).unwrap().unwrap().bounds;
        let row = bounds(&format!("id:{name}"));
        let title = bounds(&format!("id:preset-name-{name}"));
        let size = bounds(&format!("id:preset-size-{name}"));
        assert_eq!(row.size.height.0, 32.);
        assert!((title.origin.y.0 - size.origin.y.0).abs() < 2.);
        assert!(title.origin.x.0 + title.size.width.0 <= size.origin.x.0);
        assert_eq!(title.origin.x.0 - row.origin.x.0, 24.);
    };
    check_preset(&app, "iPhone 16");
    assert_eq!(app.screen().count("id:presets-Archive")?, 0);
    app.press("id:presets-Phone")?;
    app.press("id:presets-Social media")?;
    check_preset(&app, "Instagram post");
    app.press("id:presets-Social media")?;
    for key in ["r", "l", "o"] {
        app.press_key(key)?;
        app.hover("id:canvas")?;
        assert_eq!(app.screen().count("id:Tool indicator")?, 0);
    }
    app.press_key("f")?;
    app.press_at("id:canvas", point(px(180.), px(180.)))?;
    app.wait_for("id:object-4")?;
    let frame = app.screen().layout("id:object-4")?.unwrap().bounds;
    app.hover("id:object-4")?;
    for corner in 0..4 {
        assert_eq!(app.screen().count(&format!("id:radius-4-{corner}"))?, 0);
    }
    app.wait_for("id:selection-Build with code")?;
    app.wait_for("id:resize-4-1-1")?;
    let label = app.screen().layout("id:canvas-label-4")?.unwrap().bounds;
    assert_eq!(label.origin.x, frame.origin.x);
    assert_eq!(label.size.height, px(14.));
    assert_eq!(frame.origin.y.0 - label.origin.y.0, 18.);
    app.drag(
        "id:canvas-label-4",
        point(px(36.), px(22.)),
        Default::default(),
    )?;
    let moved = app.screen().layout("id:object-4")?.unwrap().bounds;
    assert_eq!(moved.origin.x.0 - frame.origin.x.0, 36.);
    assert_eq!(moved.origin.y.0 - frame.origin.y.0, 22.);
    assert!(app.shows("Corner radius"));
    app.press("id:Frame presets")?;
    app.wait_for("id:presets-Watch")?;
    app.press("id:iPhone 16")?;
    assert_eq!(
        app.screen()
            .layout("id:object-4")?
            .unwrap()
            .bounds
            .size
            .width
            .0,
        393.
    );
    app.press_key("shift+s")?;
    app.press_at("id:canvas", point(px(380.), px(180.)))?;
    app.wait_for("id:object-5")?;
    let section = app.screen().layout("id:object-5")?.unwrap().bounds;
    let label = app.screen().layout("id:canvas-label-5")?.unwrap().bounds;
    assert_eq!(label.size.height.0, 24.);
    assert_eq!(section.origin.y.0 - label.origin.y.0, 32.);
    assert_eq!(app.screen().count("id:radius-5-0")?, 0);
    app.press("id:Ready for dev")?;
    app.type_text("id:Dev note", "Check layout")?;
    app.press("id:Confirm ready")?;
    app.press_key("right")?;
    app.press_key("shift+d")?;
    app.wait_for("id:ready-layer-5")?;
    let thumb = app.screen().layout("id:ready-thumb-5")?.unwrap().bounds;
    assert_eq!((thumb.size.width.0, thumb.size.height.0), (64., 64.));
    app.press("id:ready-layer-5")?;
    assert_eq!(app.screen().count("id:Ready for dev")?, 1);
    let badge = app.screen().layout("id:Ready for dev")?.unwrap().bounds;
    assert_eq!((badge.size.width.0, badge.size.height.0), (24., 24.));
    app.press("id:Ready for dev")?;
    app.wait_for("Check layout")?;
    app.wait_for("id:Changed design")?;
    app.press("id:Complete design")?;
    let handoff = app.screen().layout("id:Handoff list")?.unwrap().bounds;
    let page = app.screen().layout("id:page-0")?.unwrap().bounds;
    assert_eq!(handoff.origin.x, page.origin.x);
    assert_eq!(handoff.size, page.size);
    app.press("id:Handoff list")?;
    app.press("id:status-filter-2")?;
    app.press("id:focus-layer-5")?;
    app.press("id:Exit focus")?;
    app.press("id:Close handoff")?;
    app.press("id:Ready for dev")?;
    app.press("id:Remove dev status")?;
    assert_eq!(app.screen().count("id:ready-layer-5")?, 0);
    app.press_key("shift+d")?;
    assert!(!app.shows("Corner radius"));
    assert!(app.shows("Stroke"));
    // Restore 100% after focusing the handoff before placing the slice.
    app.press_key("shift+0")?;
    app.press_key("ctrl+shift+s")?;
    app.press_at("id:canvas", point(px(560.), px(180.)))?;
    app.wait_for("id:object-6")?;
    assert!(!app.shows("Corner radius") && !app.shows("Stroke"));
    assert!(app.shows("Export"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn page_paint_and_export_toggle_are_independent() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    let toggle = "id:Page export background";
    let field = "id:Page color";
    let alpha = "id:Page opacity";
    app.wait_for(toggle)?;
    assert_eq!(app.screen().count("id:Page paint settings")?, 0);
    let check = app.screen().layout(toggle)?.unwrap().bounds;
    let swatch = app.screen().layout("id:Page swatch")?.unwrap().bounds;
    let export = app.screen().layout("id:Export section")?.unwrap().bounds;
    assert!(swatch.origin.y < check.origin.y && check.origin.y < export.origin.y);
    app.press("id:Page swatch")?;
    app.wait_for("id:Color format")?;
    app.press_key("escape")?;
    for (id, value) in [(field, "#abc"), (alpha, "65%")] {
        app.clear(id)?;
        app.type_text(id, value)?;
        app.submit(id)?;
    }
    app.press(toggle)?;
    app.press("id:Page visibility")?;
    app.press("id:Add export")?;
    assert_eq!(app.screen().count(toggle)?, 1);
    app.press("id:add-page")?;
    assert_eq!(app.screen().input_text(field)?, Some("AABBCC"));
    assert_eq!(app.screen().input_text(alpha)?, Some("65"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("AABBCC"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn picker_drag_preview_commit_and_canvas_input() -> Result<(), String> {
    use nsh_testing::{TouchAction, TouchPointer};
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    app.press("id:tool-false-0")?;
    app.press("id:swatch-Fill color")?;
    let tick = |app: &mut Headless, action| app.touch(&[TouchPointer::new(1, vec![action])]);
    tick(
        &mut app,
        TouchAction::Down {
            target: "id:SV".into(),
            position: Some(point(px(15.), px(20.))),
        },
    )?;
    let mut timings = vec![];
    for n in 1..=24 {
        let now = std::time::Instant::now();
        tick(
            &mut app,
            TouchAction::Move {
                position: point(px(15. + n as f32 * 6.), px(20. + n as f32 * 4.)),
            },
        )?;
        timings.push(now.elapsed());
    }
    timings.sort();
    eprintln!("picker median {:?}, p95 {:?}", timings[12], timings[22]);
    let preview = app
        .screen()
        .input_text("id:Picker hex")?
        .unwrap()
        .to_owned();
    assert_ne!(preview, "D9D9D9");
    assert_eq!(app.screen().input_text("id:Fill color")?, Some("D9D9D9"));
    tick(&mut app, TouchAction::Up)?;
    assert_eq!(
        app.screen().input_text("id:Fill color")?,
        Some(preview.as_str())
    );
    let x = |app: &Headless| {
        app.screen()
            .layout("id:object-4")
            .unwrap()
            .unwrap()
            .bounds
            .origin
            .x
            .0
    };
    let start = x(&app);
    app.drag("id:object-4", point(px(60.), px(20.)), Default::default())?;
    assert!((x(&app) - start - 60.).abs() < 3.);
    app.press("id:Close color")?;
    app.press_key("ctrl+z")?;
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text("id:Fill color")?, Some("D9D9D9"));
    app.press("id:swatch-Fill color")?;
    let scrub = |app: &mut Headless, id: &str, x: f32, y: f32| {
        tick(
            app,
            TouchAction::Down {
                target: id.into(),
                position: Some(point(px(20.), px(y))),
            },
        )?;
        tick(
            app,
            TouchAction::Move {
                position: point(px(x), px(y)),
            },
        )?;
        tick(app, TouchAction::Up)
    };
    scrub(&mut app, "id:SV", 180., 12.)?;
    let red = app
        .screen()
        .input_text("id:Picker hex")?
        .unwrap()
        .to_owned();
    scrub(&mut app, "id:Hue", 112., 8.)?;
    assert_ne!(
        app.screen().input_text("id:Picker hex")?,
        Some(red.as_str())
    );
    scrub(&mut app, "id:Alpha", 50., 8.)?;
    assert_ne!(app.screen().input_text("id:Picker opacity")?, Some("100"));
    app.press("id:Close color")?;
    app.press("id:Fill styles")?;
    app.wait_for("id:Color search")?;
    let start = x(&app);
    app.drag("id:object-4", point(px(-40.), px(20.)), Default::default())?;
    assert!((x(&app) - start + 40.).abs() < 3.);
    app.wait_for("id:Color search")?;
    Ok(())
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn pan_and_zoom_keep_visible_nodes_and_cull_distant_frames() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<LargeScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let paint = app.screen().id("id:paint-0")?;
    for _ in 0..2 {
        for (x, y) in [(130., 0.), (120., 0.), (0., 160.), (-250., 0.), (0., -160.)] {
            app.wheel("id:canvas", point(px(x), px(y)))?;
            assert_eq!(app.screen().id("id:paint-0")?, paint);
            assert_eq!(app.screen().count("id:object-1003")?, 0);
        }
        app.hold_keys("ctrl", true)?;
        for y in [-24., -25., -24., 24., 25., 24.] {
            app.wheel("id:canvas", point(px(0.), px(y)))?;
            assert_eq!(app.screen().id("id:paint-0")?, paint);
            assert_eq!(app.screen().count("id:object-1003")?, 0);
        }
        app.hold_keys("ctrl", false)?;
        assert!(app.shows("100%"));
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn component_playground_trial() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:rail-2")?;
    app.type_text("id:asset-search", "Compass")?;
    app.press("id:try-asset-0")?;
    app.wait_for("id:Trial stage")?;
    app.press("id:trial-320")?;
    app.press("id:trial-Dark")?;
    app.press("id:trial-Disabled")?;
    for format in ["CSS", "HTML", "React", "Vue", "Tailwind"] {
        app.press(&format!("id:trial-format-{format}"))?;
        app.press(&format!("id:trial-Copy {format}"))?;
    }
    app.press("id:trial-1280")?;
    app.wait_for("id:trial-Copy Tailwind")?;
    let stage = app.screen().layout("id:Trial stage")?.unwrap().bounds;
    let sample = app.screen().layout("id:Trial sample")?.unwrap().bounds;
    let field = app.screen().layout("id:Trial width")?.unwrap().bounds;
    assert!(sample.size.width.0 > 0. && sample.size.width.0 <= stage.size.width.0 - 30.);
    assert!(field.origin.x.0 > stage.origin.x.0 + stage.size.width.0);
    app.press("id:trial-Reset")?;
    app.wait_for("id:trial-Copy Tailwind")?;
    app.press("id:Close playground")?;
    app.wait_for("id:asset-0")?;
    app.press("id:try-asset-0")?;
    app.press("id:trial-160")?;
    app.press("id:trial-Insert")?;
    assert_eq!(app.screen().count("id:Playground")?, 0);
    app.press("id:Component playground")?;
    app.wait_for("id:Trial stage")?;
    app.press_key("escape")?;
    assert_eq!(app.screen().count("id:Playground")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn file_status_manager_and_canvas_badge() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.viewport.height = px(1000.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press("id:Edit statuses")?;
    app.press("id:status-up-3")?;
    app.press("id:Apply statuses")?;
    app.press_key("shift+s")?;
    app.press_at("id:canvas", point(px(340.), px(220.)))?;
    app.press("id:Ready for dev")?;
    app.press("id:choose-status-3")?;
    app.press("id:Confirm ready")?;
    app.wait_for("id:canvas-status-4")?;
    app.press("id:canvas-status-4")?;
    app.press("id:Edit statuses")?;
    app.press("id:status-delete-3")?;
    app.press("id:Apply statuses")?;
    app.wait_for("id:status-target-3")?;
    app.press("id:status-target-3")?;
    app.press("id:Apply statuses")?;
    assert_eq!(app.screen().count("id:canvas-status-4")?, 0);
    app.press_key("ctrl+z")?;
    app.wait_for("id:canvas-status-4")?;
    app.press_key("escape")?;
    app.press("id:Browse statuses")?;
    app.press("id:status-filter-2")?;
    app.wait_for("id:focus-layer-4")?;
    Ok(())
}
