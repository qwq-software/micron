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
    // Node identity is only meaningful for siblings inside the mounted viewport.
    app.press_key("shift+1")?;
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
        doc.layers[2].style.gradient = 1;
        doc.layers[2].style.alpha = 60;
        doc.layers[2].style.end_color = 0x445566;
        doc.layers[2].style.stops = vec![(25, 0x112233), (75, 0x112233)];
        doc.layers[2].style.stop_alpha = vec![28, 37, 81, 69];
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

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn inspector_numeric_units_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.drag("id:canvas", point(px(160.), px(80.)), Default::default())?;
    for (id, input, display) in [
        ("id:Rotation", "-45°", "-45°"),
        ("id:Opacity", "70%", "70%"),
        ("id:Width", "50%", "Invalid"),
        ("id:Width", "123.625 px", "123.625"),
        ("id:Opacity", "35°", "Invalid"),
        ("id:Rotation", "90°%", "Invalid"),
    ] {
        app.clear(id)?;
        app.type_text(id, input)?;
        app.submit(id)?;
        assert_eq!(app.screen().input_text(id)?, Some(display), "{id} {input}");
    }
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("160"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_weight_multi_selection_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.viewport.height = px(1400.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    let field = "id:Stroke weight";
    let set = |app: &mut Headless, value: &str| -> Result<(), String> {
        app.clear(field)?;
        app.type_text(field, value)?;
        app.submit(field)
    };
    for (x, width) in [(190., "1.125"), (390., "1.375")] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(200.)))?;
        app.press("id:Add stroke")?;
        set(&mut app, width)?;
        assert_eq!(app.screen().input_text(field)?, Some(width));
    }
    app.press_key("mod+a")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    set(&mut app, "2.625 px")?;
    assert_eq!(app.screen().input_text(field)?, Some("2.625"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    app.press("id:tool-false-0")?;
    app.drag(
        "id:slider-Stroke weight",
        point(px(-100.), px(0.)),
        Default::default(),
    )?;
    assert_eq!(app.screen().input_text(field)?, Some("1"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    for (id, width) in [("id:layer-4", "1.125"), ("id:layer-5", "1.375")] {
        app.press(id)?;
        assert_eq!(app.screen().input_text(field)?, Some(width));
    }
    app.drag(
        "id:slider-Stroke weight",
        point(px(-100.), px(0.)),
        Default::default(),
    )?;
    assert_eq!(app.screen().input_text(field)?, Some("1"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("1.375"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn individual_corners_multi_edit_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.height = px(1400.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    let set = |app: &mut Headless, field: &str, value: &str| -> Result<(), String> {
        app.clear(field)?;
        app.type_text(field, value)?;
        app.submit(field)
    };
    for (x, radius) in [(190., "8"), (390., "12")] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(200.)))?;
        set(&mut app, "id:Corner radius", radius)?;
    }
    app.press_key("mod+a")?;
    app.press("id:Individual corners")?;
    let corners = [
        "id:Top left",
        "id:Top right",
        "id:Bottom left",
        "id:Bottom right",
    ];
    for field in corners {
        assert_eq!(app.screen().input_text(field)?, Some("Mixed"), "{field}");
    }
    for (field, value) in corners.into_iter().zip(["4", "6", "10", "14"]) {
        set(&mut app, field, value)?;
        assert_eq!(app.screen().input_text(field)?, Some(value));
    }
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("Mixed"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text("id:Bottom right")?, Some("Mixed"));
    for (id, original) in [("id:layer-4", "8"), ("id:layer-5", "12")] {
        app.press(id)?;
        assert_eq!(app.screen().input_text("id:Corner radius")?, Some("Mixed"));
        for (field, value) in corners.into_iter().zip(["4", "6", "10", original]) {
            assert_eq!(app.screen().input_text(field)?, Some(value), "{id} {field}");
        }
    }
    for field in corners {
        set(&mut app, field, "9")?;
    }
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("9"));
    set(&mut app, "id:Corner radius", "0")?;
    set(&mut app, "id:Bottom left", "17")?;
    app.press("id:tool-false-0")?;
    app.drag(
        "id:slider-Corner radius",
        point(px(-100.), px(0.)),
        Default::default(),
    )?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("0"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text("id:Bottom left")?, Some("17"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_crossing_preserves_color_and_alpha() -> Result<(), String> {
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
    app.press("id:Fill type")?;
    app.press("id:Fill type-1")?;
    let edit = |app: &mut Headless, id: &str, value: &str| -> Result<(), String> {
        app.clear(id)?;
        app.type_text(id, value)?;
        app.submit(id)
    };
    let color = "id:Picker hex";
    let alpha = "id:Picker opacity";
    let position = "id:Stop position";
    for (c, a) in [("19ACFE", "37"), ("FB7140", "81")] {
        app.press("id:Add stop")?;
        edit(&mut app, color, c)?;
        edit(&mut app, alpha, a)?;
    }
    edit(&mut app, position, "75%")?;
    app.press("id:Reverse gradient")?;
    assert_eq!(app.screen().input_text(position)?, Some("25"));
    assert_eq!(app.screen().input_text(color)?, Some("FB7140"));
    assert_eq!(app.screen().input_text(alpha)?, Some("81"));
    edit(&mut app, color, "##FF0000")?;
    assert_eq!(app.screen().input_text(color)?, Some("FB7140"));
    edit(&mut app, alpha, "31%%")?;
    assert_eq!(app.screen().input_text(alpha)?, Some("81"));
    edit(&mut app, alpha, "50 / 2 %")?;
    assert_eq!(app.screen().input_text(alpha)?, Some("25"));
    app.press("id:Remove stop")?;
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
    assert_eq!(app.screen().input_text(color)?, Some("19ACFE"));
    assert_eq!(app.screen().input_text(alpha)?, Some("37"));
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    app.press("id:swatch-Fill color")?;
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "id:Gradient ramp".into(),
                position: Some(point(px(56.), px(12.))),
            },
            TouchAction::Up,
        ],
    )])?;
    assert_eq!(app.screen().input_text(position)?, Some("25"));
    assert_eq!(app.screen().input_text(color)?, Some("FB7140"));
    assert_eq!(app.screen().input_text(alpha)?, Some("25"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn selection_colors_gradient_alpha_is_per_stop() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<MixedColors>());
    config.viewport.height = px(1400.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:Selection colors")?;
    let field = "id:selection-alpha-112233-37";
    assert_eq!(app.screen().input_text(field)?, Some("37"));
    app.clear(field)?;
    app.type_text(field, "25%")?;
    app.submit(field)?;
    for (hex, alpha) in [
        ("112233", "25"),
        ("112233", "81"),
        ("123456", "28"),
        ("445566", "69"),
    ] {
        assert_eq!(
            app.screen()
                .input_text(&format!("id:selection-alpha-{hex}-{alpha}"))?,
            Some(alpha)
        );
    }
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("37"));
    app.press_key("mod+shift+z")?;
    assert_eq!(
        app.screen().input_text("id:selection-alpha-112233-25")?,
        Some("25")
    );
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn selection_colors_unchanged_hex_preserves_redo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<MixedColors>());
    config.viewport.height = px(1400.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:Selection colors")?;
    app.clear("id:selection-123456")?;
    app.type_text("id:selection-123456", "778899")?;
    app.submit("id:selection-123456")?;
    app.wait_for("id:selection-778899")?;
    app.press_key("mod+z")?;
    app.wait_for("id:selection-123456")?;
    app.press("id:selection-swatch-123456-100")?;
    app.wait_for("id:Picker hex")?;
    use nsh_testing::{TouchAction, TouchPointer};
    let tick = |app: &mut Headless, action| app.touch(&[TouchPointer::new(1, vec![action])]);
    tick(
        &mut app,
        TouchAction::Down {
            target: "id:SV".into(),
            position: Some(point(px(32.), px(64.))),
        },
    )?;
    assert_ne!(app.screen().input_text("id:Picker hex")?, Some("123456"));
    assert_eq!(app.screen().count("id:selection-123456")?, 1);
    tick(&mut app, TouchAction::Cancel)?;
    assert_eq!(app.screen().input_text("id:Picker hex")?, Some("123456"));
    app.clear("id:Picker hex")?;
    app.type_text("id:Picker hex", "123456")?;
    app.submit("id:Picker hex")?;
    app.press("id:Close color")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().count("id:selection-778899")?, 1);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn picker_multi_edit_preserves_untouched_channels() -> Result<(), String> {
    for stroke in [false, true] {
        let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
        config.viewport.height = px(1400.);
        config.environment.os = Os::Windows;
        config.environment.idiom = Idiom::Desktop;
        let mut app = Headless::start(config).unwrap();
        app.first_render()?;
        app.press("id:add-page")?;
        let edit = |app: &mut Headless, id: &str, value: &str| -> Result<(), String> {
            app.clear(id)?;
            app.type_text(id, value)?;
            app.submit(id)
        };
        let hex = "id:Picker hex";
        let alpha = "id:Picker opacity";
        let swatch = if stroke {
            "id:swatch-Stroke color"
        } else {
            "id:swatch-Fill color"
        };
        for (x, c, a) in [(190., "123456", "32"), (390., "ABCDEF", "76")] {
            app.press_key("r")?;
            app.press_at("id:canvas", point(px(x), px(200.)))?;
            if stroke {
                app.press("id:Add stroke")?;
            }
            app.press(swatch)?;
            edit(&mut app, hex, c)?;
            edit(&mut app, alpha, a)?;
            app.press("id:Close color")?;
        }
        app.press_key("mod+a")?;
        app.press(swatch)?;
        edit(&mut app, hex, "4477CC")?;
        app.press("id:Close color")?;
        for (layer, a) in [("id:layer-4", "32"), ("id:layer-5", "76")] {
            app.press(layer)?;
            app.press(swatch)?;
            assert_eq!(app.screen().input_text(hex)?, Some("4477CC"));
            assert_eq!(app.screen().input_text(alpha)?, Some(a), "{layer}");
            app.press("id:Close color")?;
        }
        app.press_key("mod+z")?;
        app.press_key("mod+a")?;
        app.press(swatch)?;
        edit(&mut app, alpha, "55")?;
        app.press("id:Close color")?;
        for (layer, c) in [("id:layer-4", "123456"), ("id:layer-5", "ABCDEF")] {
            app.press(layer)?;
            app.press(swatch)?;
            assert_eq!(app.screen().input_text(alpha)?, Some("55"));
            assert_eq!(app.screen().input_text(hex)?, Some(c), "{layer}");
            app.press("id:Close color")?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn picker_page_same_hex_preserves_redo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    let page = "id:Page color";
    let original = app.screen().input_text(page)?.unwrap().to_owned();
    app.clear(page)?;
    app.type_text(page, "DDAAFF")?;
    app.submit(page)?;
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(page)?, Some(original.as_str()));
    app.press("id:Page swatch")?;
    app.clear("id:Picker hex")?;
    app.type_text("id:Picker hex", &original)?;
    app.submit("id:Picker hex")?;
    app.press("id:Close color")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text(page)?, Some("DDAAFF"));
    Ok(())
}

fn mixed_opacity_scene() -> Result<Headless, String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.height = px(1400.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press("id:tool-false-0")?;
    for (x, a) in [(190., "32"), (390., "76")] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(200.)))?;
        app.clear("id:Opacity")?;
        app.type_text("id:Opacity", a)?;
        app.submit("id:Opacity")?;
    }
    app.press_key("mod+a")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("Mixed"));
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn opacity_multi_reset_and_undo() -> Result<(), String> {
    let mut app = mixed_opacity_scene()?;
    app.press("id:Reset opacity")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("100%"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("Mixed"));
    for (id, a) in [("id:layer-4", "32%"), ("id:layer-5", "76%")] {
        app.press(id)?;
        assert_eq!(app.screen().input_text("id:Opacity")?, Some(a));
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn opacity_multi_sampled_keys() -> Result<(), String> {
    let mut app = mixed_opacity_scene()?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    app.clear("id:Opacity")?;
    app.type_text("id:Opacity", "55%")?;
    app.submit("id:Opacity")?;
    app.press("id:time-0")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("Mixed"));
    app.press("id:time-1000")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("55%"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn opacity_multi_redundant_edits_preserve_redo() -> Result<(), String> {
    let mut app = mixed_opacity_scene()?;
    app.drag(
        "id:slider-Opacity",
        point(px(160.), px(0.)),
        Default::default(),
    )?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("100%"));
    let enter = |app: &mut Headless, value: &str| -> Result<(), String> {
        app.clear("id:Opacity")?;
        app.type_text("id:Opacity", value)?;
        app.submit("id:Opacity")?;
        Ok(())
    };
    enter(&mut app, "60")?;
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("100%"));
    app.press("id:Reset opacity")?;
    enter(&mut app, "100%")?;
    app.drag(
        "id:slider-Opacity",
        point(px(160.), px(0.)),
        Default::default(),
    )?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("60%"));
    Ok(())
}

fn corner_selection() -> Result<Headless, String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.height = px(1400.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    for x in [190., 390.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(200.)))?;
    }
    app.press_key("mod+a")?;
    app.press("id:Individual corners")?;
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn corner_smoothing_repeated_edits_undo_once() -> Result<(), String> {
    let mut app = corner_selection()?;
    app.press("id:Open corner smoothing")?;
    let field = "id:Corner smoothing";
    assert_eq!(app.screen().input_text(field)?, Some("0%"));
    app.press("id:iOS smoothing")?;
    app.press("id:iOS smoothing")?;
    app.clear(field)?;
    app.type_text(field, "60%")?;
    app.submit(field)?;
    app.drag(
        "id:slider-Corner smoothing",
        point(px(13.), px(0.)),
        Default::default(),
    )?;
    assert_eq!(app.screen().input_text(field)?, Some("60%"));
    app.press("id:Close settings")?;
    app.press_key("mod+z")?;
    app.press("id:Open corner smoothing")?;
    assert_eq!(app.screen().input_text(field)?, Some("0%"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn corner_same_value_preserves_redo() -> Result<(), String> {
    let mut app = corner_selection()?;
    let set = |app: &mut Headless, id: &str, value: &str| -> Result<(), String> {
        app.clear(id)?;
        app.type_text(id, value)?;
        app.submit(id)
    };
    let radius = "id:Corner radius";
    let top = "id:Top left";
    set(&mut app, radius, "8")?;
    set(&mut app, top, "12")?;
    assert_eq!(app.screen().input_text(radius)?, Some("Mixed"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(radius)?, Some("8"));
    set(&mut app, radius, "8")?;
    set(&mut app, top, "8")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text(top)?, Some("12"));
    assert_eq!(app.screen().input_text("id:Top right")?, Some("8"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn corner_clamped_radial_edits_undo_once() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    let radius = "id:Corner radius";
    for name in ["Star", "Polygon"] {
        app.press("id:tool-menu-2")?;
        app.press(name)?;
        app.drag("id:canvas", point(px(160.), px(120.)), Default::default())?;
        assert_eq!(app.screen().input_text(radius)?, Some("0"));
        for input in ["500", "1000"] {
            app.clear(radius)?;
            app.type_text(radius, input)?;
            app.submit(radius)?;
            let value = app
                .screen()
                .input_text(radius)?
                .unwrap()
                .parse::<i32>()
                .unwrap();
            assert!((1..=60).contains(&value), "{name} {value}");
        }
        app.press_key("mod+z")?;
        assert_eq!(app.screen().input_text(radius)?, Some("0"), "{name}");
    }
    Ok(())
}

fn stroke_scene() -> Result<Headless, String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.viewport.height = px(1400.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    for x in [190., 390.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(200.)))?;
        app.press("id:Add stroke")?;
    }
    app.press_key("mod+a")?;
    Ok(app)
}

fn stroke_input(app: &mut Headless, field: &str, value: &str) -> Result<(), String> {
    app.clear(field)?;
    app.type_text(field, value)?;
    app.submit(field)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_fractional_same_width_preserves_redo() -> Result<(), String> {
    let mut app = stroke_scene()?;
    let field = "id:Stroke weight";
    stroke_input(&mut app, field, "1.375")?;
    stroke_input(&mut app, field, "1.125")?;
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("1.375"));
    stroke_input(&mut app, field, "1.375 px")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("1.125"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_repeated_position_and_join_preserve_redo() -> Result<(), String> {
    let mut app = stroke_scene()?;
    app.press("id:tool-false-0")?;
    app.press("id:Outside")?;
    app.press("id:Bevel")?;
    let field = "id:Stroke weight";
    stroke_input(&mut app, field, "4")?;
    app.press_key("mod+z")?;
    app.press("id:Outside")?;
    app.press("id:Bevel")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("4"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_custom_mixed_patterns_and_undo() -> Result<(), String> {
    let mut app = stroke_scene()?;
    let field = "id:Dash pattern";
    for (id, value) in [("id:layer-4", "2 4 6 8"), ("id:layer-5", "3 5 7 9")] {
        app.press(id)?;
        app.press("id:Stroke settings")?;
        app.press("id:Line style")?;
        app.press("id:Custom")?;
        stroke_input(&mut app, field, value)?;
        app.press("id:Close settings")?;
    }
    app.press_key("mod+a")?;
    app.press("id:Stroke settings")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    stroke_input(&mut app, field, "2 4 6 8")?;
    stroke_input(&mut app, field, "2, 4, 6, 8")?;
    assert_eq!(app.screen().input_text(field)?, Some("2 4 6 8"));
    app.press("id:Close settings")?;
    app.press_key("mod+z")?;
    app.press("id:Stroke settings")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_mixed_line_styles_and_repeated_gap() -> Result<(), String> {
    let mut app = stroke_scene()?;
    let gap = "id:Dash gap";
    app.press("id:layer-5")?;
    app.press("id:Stroke settings")?;
    app.press("id:Line style")?;
    app.press("id:Dashed")?;
    stroke_input(&mut app, gap, "9")?;
    app.press("id:Close settings")?;
    app.press_key("mod+a")?;
    app.press("id:Stroke settings")?;
    assert_eq!(app.screen().count(gap)?, 0);
    app.press("id:Line style")?;
    app.press("id:Dashed")?;
    assert_eq!(app.screen().input_text(gap)?, Some("Mixed"));
    stroke_input(&mut app, gap, "9")?;
    stroke_input(&mut app, gap, "9 px")?;
    app.press("id:Line style")?;
    app.press("id:Dashed")?;
    assert_eq!(app.screen().input_text(gap)?, Some("9"));
    app.press("id:Close settings")?;
    app.press_key("mod+z")?;
    app.press("id:Stroke settings")?;
    assert_eq!(app.screen().input_text(gap)?, Some("Mixed"));
    Ok(())
}

fn profile_scene() -> Result<Headless, String> {
    let mut app = stroke_scene()?;
    // Resize the desktop window as well as the test surface.
    app.set_viewport(nsh_core::geometry::Size::new(px(1440.), px(800.)))?;
    Ok(app)
}

fn open_profile_editor(app: &mut Headless) -> Result<(), String> {
    app.press("id:tool-false-0")?;
    app.press("id:Width profile")?;
    app.press("id:Edit width profile")?;
    app.wait_for("id:50%")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn profile_tab_applies_to_mixed_selection_and_undo() -> Result<(), String> {
    let mut app = profile_scene()?;
    app.press("id:layer-4")?;
    open_profile_editor(&mut app)?;
    stroke_input(&mut app, "id:50%", "75")?;
    app.press("id:Close settings")?;
    app.press("id:tool-false-1")?;
    app.press_key("mod+a")?;
    app.press("id:Stroke settings")?;
    app.press("id:Stroke tab-0")?;
    app.press("id:Close settings")?;
    app.press("id:layer-4")?;
    open_profile_editor(&mut app)?;
    assert_eq!(app.screen().input_text("id:50%")?, Some("100"));
    app.press("id:Close settings")?;
    app.press_key("mod+z")?;
    app.press("id:layer-4")?;
    app.press("id:Width profile")?;
    app.press("id:Edit width profile")?;
    assert_eq!(app.screen().input_text("id:50%")?, Some("75"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn profile_sample_multi_edit_preserves_neighbors() -> Result<(), String> {
    let mut app = profile_scene()?;
    app.press("id:layer-4")?;
    open_profile_editor(&mut app)?;
    stroke_input(&mut app, "id:25%", "35")?;
    stroke_input(&mut app, "id:50%", "75")?;
    app.press("id:Close settings")?;
    app.press_key("mod+a")?;
    app.press("id:Width profile")?;
    app.press("id:Edit width profile")?;
    assert_eq!(app.screen().input_text("id:50%")?, Some("Mixed"));
    stroke_input(&mut app, "id:50%", "65")?;
    stroke_input(&mut app, "id:50%", "65%")?;
    assert_eq!(app.screen().input_text("id:50%")?, Some("65"));
    assert_eq!(app.screen().input_text("id:25%")?, Some("Mixed"));
    app.press("id:Close settings")?;
    app.press_key("mod+z")?;
    for (id, quarter, middle) in [("id:layer-4", "35", "75"), ("id:layer-5", "100", "100")] {
        app.press(id)?;
        app.press("id:Width profile")?;
        app.press("id:Edit width profile")?;
        assert_eq!(app.screen().input_text("id:25%")?, Some(quarter));
        assert_eq!(app.screen().input_text("id:50%")?, Some(middle));
        app.press("id:Close settings")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn profile_reselect_preserves_reversed_preset() -> Result<(), String> {
    let mut app = profile_scene()?;
    app.press("id:tool-false-0")?;
    app.press("id:Width profile")?;
    app.press("id:Width profile-1")?;
    app.press("id:Reverse profile")?;
    app.press("id:Width profile")?;
    app.press("id:Width profile-1")?;
    app.press("id:Width profile")?;
    app.press("id:Edit width profile")?;
    assert_eq!(app.screen().input_text("id:0%")?, Some("0"));
    assert_eq!(app.screen().input_text("id:100%")?, Some("100"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn profile_tall_window_after_resize() -> Result<(), String> {
    let mut app = profile_scene()?;
    app.set_viewport(nsh_core::geometry::Size::new(px(1440.), px(1400.)))?;
    app.press("id:tool-false-0")?;
    for x in [6., 40., 76.] {
        app.press_at("id:Width profile", point(px(x), px(12.)))?;
        app.press("id:Width profile-1")?;
    }
    app.press("id:Width profile")?;
    app.press("id:Edit width profile")?;
    assert_eq!(app.screen().input_text("id:50%")?, Some("50"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn profile_dynamic_tab_preserves_custom_curve_and_converts_brush() -> Result<(), String> {
    let mut app = profile_scene()?;
    app.press("id:layer-5")?;
    open_profile_editor(&mut app)?;
    stroke_input(&mut app, "id:50%", "73")?;
    app.press("id:Close settings")?;
    app.press("id:tool-false-1")?;
    app.press("id:layer-4")?;
    app.press("id:Stroke settings")?;
    app.press("id:Stroke tab-2")?;
    app.press("id:Close settings")?;
    app.press_key("mod+a")?;
    app.press("id:Stroke settings")?;
    app.press("id:Stroke tab-1")?;
    app.press("id:Close settings")?;
    app.press("id:tool-false-0")?;
    for (id, middle) in [("id:layer-4", "100"), ("id:layer-5", "73")] {
        app.press(id)?;
        app.press("id:Width profile")?;
        app.press("id:Edit width profile")?;
        assert_eq!(app.screen().input_text("id:50%")?, Some(middle));
        app.press("id:Close settings")?;
    }
    Ok(())
}

fn choose_stroke_option(app: &mut Headless, name: &str, choice: usize) -> Result<(), String> {
    app.press(&format!("id:{name}"))?;
    app.press(&format!("id:{name}-{choice}"))
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_position_mixed_and_undo() -> Result<(), String> {
    let mut app = stroke_scene()?;
    app.press("id:layer-4")?;
    choose_stroke_option(&mut app, "Stroke position", 2)?;
    app.press_key("mod+a")?;
    assert!(app.shows("Mixed"));
    choose_stroke_option(&mut app, "Stroke position", 0)?;
    assert!(app.shows("Inside"));
    assert!(!app.shows("Mixed"));
    app.press_key("mod+z")?;
    assert!(app.shows("Mixed"));
    for (id, position) in [("id:layer-4", "Outside"), ("id:layer-5", "Inside")] {
        app.press(id)?;
        assert!(app.shows(position));
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_sides_mixed_and_undo() -> Result<(), String> {
    let mut app = stroke_scene()?;
    app.press("id:layer-4")?;
    choose_stroke_option(&mut app, "Stroke sides", 1)?;
    app.press_key("mod+a")?;
    let mixed = "id:Stroke sides mixed";
    assert_eq!(app.screen().count(mixed)?, 1);
    choose_stroke_option(&mut app, "Stroke sides", 0)?;
    assert_eq!(app.screen().count(mixed)?, 0);
    app.press_key("mod+z")?;
    assert_eq!(app.screen().count(mixed)?, 1);
    app.press("id:tool-false-0")?;
    assert_eq!(app.screen().count(mixed)?, 1);
    choose_stroke_option(&mut app, "Stroke sides", 1)?;
    assert_eq!(app.screen().count(mixed)?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_menu_repeat_preserves_redo() -> Result<(), String> {
    let mut app = stroke_scene()?;
    for (name, choice) in [("Stroke position", 1), ("Stroke sides", 4)] {
        choose_stroke_option(&mut app, name, choice)?;
        stroke_input(&mut app, "id:Stroke weight", "3.125")?;
        app.press_key("mod+z")?;
        choose_stroke_option(&mut app, name, choice)?;
        app.press_key("mod+shift+z")?;
        assert_eq!(
            app.screen().input_text("id:Stroke weight")?,
            Some("3.125"),
            "{name}"
        );
        app.press_key("mod+z")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_sides_ignore_ellipse_in_selection() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    for (key, x) in [("o", 190.), ("r", 390.)] {
        app.press_key(key)?;
        app.press_at("id:canvas", point(px(x), px(200.)))?;
        app.press("id:Add stroke")?;
        assert_eq!(
            app.screen().count("id:Stroke sides")?,
            usize::from(key == "r")
        );
    }
    choose_stroke_option(&mut app, "Stroke sides", 2)?;
    app.press_key("mod+a")?;
    assert_eq!(app.screen().count("id:Stroke sides mixed")?, 0);
    stroke_input(&mut app, "id:Stroke weight", "4")?;
    app.press_key("mod+z")?;
    choose_stroke_option(&mut app, "Stroke sides", 2)?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text("id:Stroke weight")?, Some("4"));
    Ok(())
}

fn paint_selection_scene() -> Result<Headless, String> {
    let mut app = profile_scene()?;
    app.press("id:tool-false-0")?;
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_blend_mixed_and_undo() -> Result<(), String> {
    let mut app = paint_selection_scene()?;
    app.press("id:layer-4")?;
    app.press("id:Blend mode")?;
    app.press("Multiply")?;
    app.press_key("mod+a")?;
    assert!(app.shows("Mixed"));
    app.press("id:Blend mode")?;
    app.press("id:Blend mode-0")?;
    assert!(app.shows("Pass through"));
    app.press_key("mod+z")?;
    assert!(app.shows("Mixed"));
    for (id, mode) in [("id:layer-4", "Multiply"), ("id:layer-5", "Pass through")] {
        app.press(id)?;
        assert!(app.shows(mode));
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_repeat_blend_keeps_redo() -> Result<(), String> {
    let mut app = paint_selection_scene()?;
    app.press("id:Blend mode")?;
    app.press("Multiply")?;
    app.press_key("mod+z")?;
    app.press("id:Blend mode")?;
    app.press("id:Blend mode-0")?;
    app.press_key("mod+shift+z")?;
    assert!(app.shows("Multiply"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_repeat_solid_keeps_redo() -> Result<(), String> {
    let mut app = paint_selection_scene()?;
    stroke_input(&mut app, "id:Opacity", "43")?;
    app.press_key("mod+z")?;
    app.press("id:Fill type")?;
    app.press("id:Fill type-0")?;
    app.press("id:Close color")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("43%"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_reopen_gradient_preserves_radial_stops() -> Result<(), String> {
    let mut app = paint_selection_scene()?;
    app.press("id:layer-4")?;
    app.press("id:Fill type")?;
    app.press("id:Fill type-1")?;
    app.press("id:paint-type-2")?;
    assert_eq!(app.screen().count("id:Gradient angle")?, 0);
    app.press("id:Add stop")?;
    stroke_input(&mut app, "id:Picker hex", "19ACFE")?;
    app.press("id:Close color")?;
    app.press("id:Fill type")?;
    app.press("id:Fill type-1")?;
    assert_eq!(app.screen().count("id:Gradient angle")?, 0);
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
    assert_eq!(app.screen().input_text("id:Stop position")?, Some("50"));
    assert_eq!(app.screen().input_text("id:Picker hex")?, Some("19ACFE"));
    app.press("id:paint-type-1")?;
    app.wait_for("id:Gradient angle")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_gradient_only_converts_solid_layers() -> Result<(), String> {
    let mut app = paint_selection_scene()?;
    app.press("id:layer-4")?;
    app.press("id:Fill type")?;
    app.press("id:Fill type-1")?;
    app.press("id:paint-type-2")?;
    app.press("id:Close color")?;
    app.press_key("mod+a")?;
    app.press("id:Fill type")?;
    app.press("id:Fill type-1")?;
    app.press("id:Close color")?;
    assert!(app.shows("100% · Mixed"));
    for (id, kind) in [
        ("id:layer-4", "100% · Radial"),
        ("id:layer-5", "100% · Linear"),
    ] {
        app.press(id)?;
        assert!(app.shows(kind), "{id} {kind}");
    }
    app.press_key("mod+z")?;
    app.press("id:layer-4")?;
    assert!(app.shows("100% · Radial"));
    app.press("id:layer-5")?;
    assert!(!app.shows("100% · Linear"));
    Ok(())
}

fn linear_gradient_scene() -> Result<Headless, String> {
    let mut app = paint_selection_scene()?;
    for (id, angle) in [("id:layer-4", "30"), ("id:layer-5", "315")] {
        app.press(id)?;
        app.press("id:Fill type")?;
        app.press("id:Fill type-1")?;
        stroke_input(&mut app, "id:Gradient angle", angle)?;
        assert_eq!(app.screen().input_text("id:Gradient angle")?, Some(angle));
        app.press("id:Close color")?;
    }
    app.press_key("mod+a")?;
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_angle_multi_edit_and_undo() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    let angle = "id:Gradient angle";
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text(angle)?, Some("Mixed"));
    stroke_input(&mut app, angle, "-90°")?;
    assert_eq!(app.screen().input_text(angle)?, Some("270"));
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    for (id, expected) in [("id:layer-4", "30"), ("id:layer-5", "315")] {
        app.press(id)?;
        app.press("id:swatch-Fill color")?;
        assert_eq!(app.screen().input_text(angle)?, Some(expected));
        app.press("id:Close color")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_angle_equivalent_input_keeps_redo() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:layer-5")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:Rotate gradient")?;
    assert_eq!(app.screen().input_text("id:Gradient angle")?, Some("45"));
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Gradient angle", "-45°")?;
    app.press("id:Close color")?;
    app.press_key("mod+shift+z")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Gradient angle")?, Some("45"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_angle_rotate_records_key_without_changing_base() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:layer-4")?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:Rotate gradient")?;
    app.press("id:Close color")?;
    for (time, expected) in [("id:time-0", "30"), ("id:time-1000", "120")] {
        app.press(time)?;
        app.press("id:swatch-Fill color")?;
        assert_eq!(
            app.screen().input_text("id:Gradient angle")?,
            Some(expected),
            "{time}"
        );
        app.press("id:Close color")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_angle_rotate_each_layer_and_record_shared_angle() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    let angle = "id:Gradient angle";
    app.press("id:swatch-Fill color")?;
    app.press("id:Rotate gradient")?;
    app.press("id:Close color")?;
    for (id, expected) in [("id:layer-4", "120"), ("id:layer-5", "45")] {
        app.press(id)?;
        app.press("id:swatch-Fill color")?;
        assert_eq!(app.screen().input_text(angle)?, Some(expected));
        app.press("id:Close color")?;
    }
    app.press_key("mod+a")?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, angle, "75°")?;
    app.press("id:Close color")?;
    for (time, expected) in [("id:time-0", "Mixed"), ("id:time-1000", "75")] {
        app.press(time)?;
        app.press("id:swatch-Fill color")?;
        assert_eq!(app.screen().input_text(angle)?, Some(expected), "{time}");
        app.press("id:Close color")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_angle_reverse_restores_stop_on_undo() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:layer-5")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:Add stop")?;
    stroke_input(&mut app, "id:Stop position", "25")?;
    stroke_input(&mut app, "id:Picker hex", "1166BB")?;
    stroke_input(&mut app, "id:Picker opacity", "43")?;
    app.press("id:Reverse gradient")?;
    assert_eq!(app.screen().input_text("id:Stop position")?, Some("75"));
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    app.press("id:swatch-Fill color")?;
    use nsh_testing::{TouchAction, TouchPointer};
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "id:Gradient ramp".into(),
                position: Some(point(px(56.), px(12.))),
            },
            TouchAction::Up,
        ],
    )])?;
    assert_eq!(app.screen().input_text("id:Stop position")?, Some("25"));
    assert_eq!(app.screen().input_text("id:Picker hex")?, Some("1166BB"));
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("43"));
    assert_eq!(app.screen().input_text("id:Gradient angle")?, Some("315"));
    Ok(())
}

fn gradient_key_scene() -> Result<Headless, String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:layer-5")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker hex", "114477")?;
    app.press("id:stop-1")?;
    stroke_input(&mut app, "id:Picker hex", "CC8833")?;
    app.press("id:Close color")?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    app.press("id:swatch-Fill color")?;
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_key_reverse_preserves_base() -> Result<(), String> {
    let mut app = gradient_key_scene()?;
    app.press("id:Reverse gradient")?;
    app.press("id:Close color")?;
    for (time, start, end) in [
        ("id:time-0", "114477", "CC8833"),
        ("id:time-1000", "CC8833", "114477"),
    ] {
        app.press(time)?;
        app.press("id:swatch-Fill color")?;
        assert_eq!(
            app.screen().input_text("id:Picker hex")?,
            Some(start),
            "{time}"
        );
        app.press("id:stop-1")?;
        assert_eq!(
            app.screen().input_text("id:Picker hex")?,
            Some(end),
            "{time}"
        );
        app.press("id:Close color")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_key_reselect_keeps_sampled_color() -> Result<(), String> {
    let mut app = gradient_key_scene()?;
    stroke_input(&mut app, "id:Picker hex", "4477BB")?;
    app.press("id:stop-0")?;
    assert_eq!(app.screen().input_text("id:Picker hex")?, Some("4477BB"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_key_end_shows_sampled_opacity() -> Result<(), String> {
    let mut app = gradient_key_scene()?;
    stroke_input(&mut app, "id:Picker opacity", "42")?;
    app.press("id:stop-1")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("42"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_key_multi_reverse_protects_asymmetric_stops() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:layer-4")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:Add stop")?;
    stroke_input(&mut app, "id:Stop position", "25")?;
    app.press("id:Close color")?;
    app.press_key("mod+a")?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    app.press("id:swatch-Fill color")?;
    assert!(app.press("id:Reverse gradient").is_err());
    app.press("id:Rotate gradient")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_key_symmetric_reverse_preserves_redo() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:layer-5")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker hex", "114477")?;
    app.press("id:stop-1")?;
    stroke_input(&mut app, "id:Picker hex", "114477")?;
    app.press("id:Rotate gradient")?;
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:Reverse gradient")?;
    app.press("id:Close color")?;
    app.press_key("mod+shift+z")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Gradient angle")?, Some("45"));
    Ok(())
}

fn mixed_gradient_scene() -> Result<Headless, String> {
    let mut app = paint_selection_scene()?;
    app.press("id:layer-4")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker opacity", "81")?;
    app.press("id:Close color")?;
    app.press("id:layer-5")?;
    app.press("id:Fill type")?;
    app.press("id:Fill type-1")?;
    app.press("id:Close color")?;
    app.press_key("mod+a")?;
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_multi_end_does_not_fade_solid() -> Result<(), String> {
    let mut app = mixed_gradient_scene()?;
    app.press("id:swatch-Fill color")?;
    app.press("id:stop-1")?;
    stroke_input(&mut app, "id:Picker opacity", "37")?;
    app.press("id:Close color")?;
    app.press("id:layer-4")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("81"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_multi_key_end_does_not_fade_solid() -> Result<(), String> {
    let mut app = mixed_gradient_scene()?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:stop-1")?;
    stroke_input(&mut app, "id:Picker opacity", "37")?;
    app.press("id:Close color")?;
    app.press("id:layer-4")?;
    app.press("id:time-1000")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("81"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_multi_opacity_targets_individual_endpoints() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker opacity", "63")?;
    app.press("id:stop-1")?;
    stroke_input(&mut app, "id:Picker opacity", "29")?;
    app.press("id:Close color")?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        app.press("id:swatch-Fill color")?;
        assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("63"));
        app.press("id:stop-1")?;
        assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("29"));
        app.press("id:Close color")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_multi_end_resolves_per_layer_and_undo() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    for (id, opacity) in [("id:layer-4", "17"), ("id:layer-5", "73")] {
        app.press(id)?;
        app.press("id:swatch-Fill color")?;
        if id == "id:layer-4" {
            app.press("id:Add stop")?;
            stroke_input(&mut app, "id:Picker hex", "112233")?;
        }
        app.press("id:stop-1")?;
        stroke_input(&mut app, "id:Picker opacity", opacity)?;
        app.press("id:Close color")?;
    }
    app.press_key("mod+a")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:stop-1")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("73"));
    stroke_input(&mut app, "id:Picker hex", "CC7799")?;
    stroke_input(&mut app, "id:Picker opacity", "55")?;
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    for (id, opacity) in [("id:layer-4", "17"), ("id:layer-5", "73")] {
        app.press(id)?;
        app.press("id:swatch-Fill color")?;
        app.press("id:stop-1")?;
        assert_eq!(app.screen().input_text("id:Picker hex")?, Some("CC7799"));
        assert_eq!(app.screen().input_text("id:Picker opacity")?, Some(opacity));
        app.press("id:Close color")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_multi_repeat_end_keeps_redo() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:swatch-Fill color")?;
    app.press("id:stop-1")?;
    stroke_input(&mut app, "id:Picker opacity", "42")?;
    stroke_input(&mut app, "id:Picker opacity", "85")?;
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:stop-1")?;
    stroke_input(&mut app, "id:Picker opacity", "42")?;
    app.press("id:Close color")?;
    app.press_key("mod+shift+z")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:stop-1")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("85"));
    Ok(())
}

fn solid_primary_scene() -> Result<Headless, String> {
    let mut app = paint_selection_scene()?;
    app.press("id:layer-4")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker opacity", "81")?;
    app.press("id:Close color")?;
    app.press("id:Fill type")?;
    app.press("id:Fill type-1")?;
    stroke_input(&mut app, "id:Picker hex", "1188BB")?;
    app.press("id:Close color")?;
    app.press_key("mod+a")?;
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_solid_preserves_gradient_start() -> Result<(), String> {
    let mut app = solid_primary_scene()?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().count("id:Gradient ramp")?, 0);
    stroke_input(&mut app, "id:Picker hex", "CC7733")?;
    app.press("id:Close color")?;
    for (id, color) in [("id:layer-5", "CC7733"), ("id:layer-4", "1188BB")] {
        app.press(id)?;
        app.press("id:swatch-Fill color")?;
        assert_eq!(
            app.screen().input_text("id:Picker hex")?,
            Some(color),
            "{id}"
        );
        app.press("id:Close color")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_solid_preserves_gradient_opacity() -> Result<(), String> {
    let mut app = solid_primary_scene()?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker opacity", "37")?;
    app.press("id:Close color")?;
    app.press("id:layer-4")?;
    // Switching to solid exposes the overall fill alpha instead of the stop alpha.
    app.press("id:Fill type")?;
    app.press("id:Fill type-0")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("81"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_solid_key_skips_gradient() -> Result<(), String> {
    let mut app = solid_primary_scene()?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker hex", "CC7733")?;
    stroke_input(&mut app, "id:Picker opacity", "37")?;
    app.press("id:Close color")?;
    for (id, color, opacity) in [
        ("id:layer-5", "CC7733", "37"),
        ("id:layer-4", "1188BB", "81"),
    ] {
        app.press(id)?;
        app.press("id:time-1000")?;
        app.press("id:swatch-Fill color")?;
        assert_eq!(
            app.screen().input_text("id:Picker hex")?,
            Some(color),
            "{id}"
        );
        assert_eq!(
            app.screen().input_text("id:Picker opacity")?,
            Some(opacity),
            "{id}"
        );
        app.press("id:Close color")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_solid_inline_respects_fill_kind() -> Result<(), String> {
    let mut app = solid_primary_scene()?;
    stroke_input(&mut app, "id:Fill color", "CC7733")?;
    for (id, color) in [("id:layer-5", "CC7733"), ("id:layer-4", "1188BB")] {
        app.press(id)?;
        assert_eq!(
            app.screen().input_text("id:Fill color")?,
            Some(color),
            "{id}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_solid_inline_gradient_preserves_solid() -> Result<(), String> {
    let mut app = mixed_gradient_scene()?;
    stroke_input(&mut app, "id:Fill color", "CC7733")?;
    for (id, color) in [("id:layer-5", "CC7733"), ("id:layer-4", "D9D9D9")] {
        app.press(id)?;
        assert_eq!(
            app.screen().input_text("id:Fill color")?,
            Some(color),
            "{id}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_solid_unchanged_mixed_keeps_redo() -> Result<(), String> {
    let mut app = solid_primary_scene()?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker opacity", "42")?;
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker opacity", "100")?;
    app.press("id:Close color")?;
    app.press_key("mod+shift+z")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("42"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_solid_same_kind_batch_and_undo() -> Result<(), String> {
    let mut app = paint_selection_scene()?;
    stroke_input(&mut app, "id:Fill color", "2255AA")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker opacity", "37")?;
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        app.press("id:swatch-Fill color")?;
        assert_eq!(app.screen().input_text("id:Picker hex")?, Some("2255AA"));
        assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("100"));
        app.press("id:Close color")?;
    }
    Ok(())
}

fn mixed_stroke_scene() -> Result<Headless, String> {
    let mut app = paint_selection_scene()?;
    app.press("id:layer-4")?;
    app.press("id:swatch-Stroke color")?;
    stroke_input(&mut app, "id:Picker hex", "115599")?;
    stroke_input(&mut app, "id:Picker opacity", "83")?;
    app.press("id:Close color")?;
    app.press("id:Remove stroke")?;
    assert_eq!(app.screen().count("id:Stroke color")?, 0);
    app.press_key("mod+a")?;
    Ok(app)
}

fn check_inactive_stroke(app: &mut Headless) -> Result<(), String> {
    app.press("id:layer-4")?;
    assert_eq!(app.screen().count("id:Stroke color")?, 0);
    app.press("id:Add stroke")?;
    app.press("id:swatch-Stroke color")?;
    assert_eq!(app.screen().input_text("id:Picker hex")?, Some("115599"));
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("83"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_stroke_picker_skips_missing() -> Result<(), String> {
    let mut app = mixed_stroke_scene()?;
    app.press("id:swatch-Stroke color")?;
    stroke_input(&mut app, "id:Picker hex", "DD7722")?;
    app.press("id:Close color")?;
    assert_eq!(app.screen().input_text("id:Stroke color")?, Some("DD7722"));
    check_inactive_stroke(&mut app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_stroke_inline_skips_missing() -> Result<(), String> {
    let mut app = mixed_stroke_scene()?;
    stroke_input(&mut app, "id:Stroke color", "DD7722")?;
    assert_eq!(app.screen().input_text("id:Stroke color")?, Some("DD7722"));
    check_inactive_stroke(&mut app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_stroke_opacity_skips_missing() -> Result<(), String> {
    let mut app = mixed_stroke_scene()?;
    app.press("id:swatch-Stroke color")?;
    stroke_input(&mut app, "id:Picker opacity", "34")?;
    app.press("id:Close color")?;
    check_inactive_stroke(&mut app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_stroke_key_skips_missing() -> Result<(), String> {
    let mut app = mixed_stroke_scene()?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    stroke_input(&mut app, "id:Stroke alpha", "34")?;
    app.press("id:swatch-Stroke color")?;
    stroke_input(&mut app, "id:Picker hex", "DD7722")?;
    app.press("id:Close color")?;
    app.press("id:layer-4")?;
    app.press("id:Add stroke")?;
    app.press("id:time-1000")?;
    assert_eq!(app.screen().input_text("id:Stroke alpha")?, Some("83"));
    assert_eq!(app.screen().input_text("id:Stroke color")?, Some("115599"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_stroke_visible_batch_and_undo() -> Result<(), String> {
    let mut app = paint_selection_scene()?;
    app.press("id:swatch-Stroke color")?;
    stroke_input(&mut app, "id:Picker hex", "DD7722")?;
    stroke_input(&mut app, "id:Picker opacity", "73")?;
    stroke_input(&mut app, "id:Picker opacity", "27")?;
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        app.press("id:swatch-Stroke color")?;
        assert_eq!(app.screen().input_text("id:Picker hex")?, Some("DD7722"));
        assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("73"));
        app.press("id:Close color")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_stroke_missing_does_not_consume_redo() -> Result<(), String> {
    let mut app = mixed_stroke_scene()?;
    app.press("id:swatch-Stroke color")?;
    stroke_input(&mut app, "id:Picker opacity", "54")?;
    stroke_input(&mut app, "id:Picker opacity", "29")?;
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    app.press("id:swatch-Stroke color")?;
    stroke_input(&mut app, "id:Picker opacity", "54")?;
    app.press("id:Close color")?;
    app.press_key("mod+shift+z")?;
    app.press("id:swatch-Stroke color")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("29"));
    app.press("id:Close color")?;
    check_inactive_stroke(&mut app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_solid_inline_alpha_skips_gradient() -> Result<(), String> {
    let mut app = solid_primary_scene()?;
    app.press("id:tool-false-2")?;
    stroke_input(&mut app, "id:Fill alpha", "34")?;
    assert_eq!(app.screen().input_text("id:Fill alpha")?, Some("34"));
    app.press("id:layer-4")?;
    assert_eq!(app.screen().input_text("id:Fill alpha")?, Some("81"));
    Ok(())
}

fn inactive_stroke_geometry() -> Result<Headless, String> {
    let mut app = stroke_scene()?;
    app.press("id:layer-4")?;
    stroke_input(&mut app, "id:Stroke weight", "7")?;
    choose_stroke_option(&mut app, "Stroke position", 2)?;
    app.press("id:Remove stroke")?;
    app.press_key("mod+a")?;
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_inactive_not_mixed() -> Result<(), String> {
    let app = inactive_stroke_geometry()?;
    assert_eq!(app.screen().input_text("id:Stroke weight")?, Some("1"));
    assert!(app.shows("Inside"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_inactive_preserves_width() -> Result<(), String> {
    let mut app = inactive_stroke_geometry()?;
    stroke_input(&mut app, "id:Stroke weight", "2.75")?;
    assert_eq!(app.screen().input_text("id:Stroke weight")?, Some("2.75"));
    app.press("id:layer-4")?;
    app.press("id:Add stroke")?;
    assert_eq!(app.screen().input_text("id:Stroke weight")?, Some("7"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_inactive_preserves_position() -> Result<(), String> {
    let mut app = inactive_stroke_geometry()?;
    choose_stroke_option(&mut app, "Stroke position", 1)?;
    app.press("id:layer-4")?;
    app.press("id:Add stroke")?;
    assert!(app.shows("Outside"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_inactive_preserves_dash_pattern() -> Result<(), String> {
    let mut app = inactive_stroke_geometry()?;
    app.press("id:Stroke settings")?;
    app.press("id:Line style")?;
    app.press("id:Custom")?;
    stroke_input(&mut app, "id:Dash pattern", "3 4 5 6")?;
    app.press("id:Close settings")?;
    app.press("id:layer-4")?;
    app.press("id:Add stroke")?;
    app.press("id:Stroke settings")?;
    assert_eq!(app.screen().count("id:Dash pattern")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_inactive_width_key() -> Result<(), String> {
    let mut app = inactive_stroke_geometry()?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    stroke_input(&mut app, "id:Stroke weight", "12")?;
    app.press("id:layer-4")?;
    app.press("id:Add stroke")?;
    app.press("id:time-1000")?;
    assert_eq!(app.screen().input_text("id:Stroke weight")?, Some("7"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_inactive_sides_and_redundant_width_keep_redo() -> Result<(), String> {
    let mut app = inactive_stroke_geometry()?;
    choose_stroke_option(&mut app, "Stroke sides", 1)?;
    stroke_input(&mut app, "id:Stroke weight", "4")?;
    app.press_key("mod+z")?;
    stroke_input(&mut app, "id:Stroke weight", "1")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text("id:Stroke weight")?, Some("4"));
    app.press("id:layer-4")?;
    app.press("id:Add stroke")?;
    app.press_key("mod+a")?;
    assert_eq!(app.screen().count("id:Stroke sides mixed")?, 1);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_inactive_dash_gap_is_excluded_from_mixed_value_and_edit() -> Result<(), String> {
    let mut app = stroke_scene()?;
    for (id, gap) in [("id:layer-5", "9"), ("id:layer-4", "13")] {
        app.press(id)?;
        app.press("id:Stroke settings")?;
        app.press("id:Line style")?;
        app.press("id:Dashed")?;
        stroke_input(&mut app, "id:Dash gap", gap)?;
        app.press("id:Close settings")?;
    }
    app.press("id:Remove stroke")?;
    app.press_key("mod+a")?;
    app.press("id:Stroke settings")?;
    assert_eq!(app.screen().input_text("id:Dash gap")?, Some("9"));
    stroke_input(&mut app, "id:Dash gap", "17")?;
    assert_eq!(app.screen().input_text("id:Dash gap")?, Some("17"));
    app.press("id:Close settings")?;
    app.press("id:layer-4")?;
    app.press("id:Add stroke")?;
    app.press("id:Stroke settings")?;
    assert_eq!(app.screen().input_text("id:Dash gap")?, Some("13"));
    Ok(())
}

fn inactive_fill_scene(action: &str) -> Result<Headless, String> {
    let mut app = paint_selection_scene()?;
    app.press("id:layer-4")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker hex", "115599")?;
    stroke_input(&mut app, "id:Picker opacity", "83")?;
    app.press("id:Close color")?;
    app.press(action)?;
    app.press_key("mod+a")?;
    Ok(app)
}

fn check_inactive_fill(app: &mut Headless) -> Result<(), String> {
    app.press("id:layer-4")?;
    assert_eq!(app.screen().count("id:Fill color")?, 0);
    app.press("id:Add fill")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Picker hex")?, Some("115599"));
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("83"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_inactive_fill_hidden_inline() -> Result<(), String> {
    let mut app = inactive_fill_scene("id:Toggle fill")?;
    stroke_input(&mut app, "id:Fill color", "CC7733")?;
    assert_eq!(app.screen().input_text("id:Fill color")?, Some("CC7733"));
    check_inactive_fill(&mut app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_inactive_fill_removed_picker() -> Result<(), String> {
    let mut app = inactive_fill_scene("id:Remove fill")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker hex", "CC7733")?;
    app.press("id:Close color")?;
    check_inactive_fill(&mut app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_inactive_fill_opacity() -> Result<(), String> {
    let mut app = inactive_fill_scene("id:Remove fill")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker opacity", "27")?;
    app.press("id:Close color")?;
    check_inactive_fill(&mut app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_inactive_fill_key() -> Result<(), String> {
    let mut app = inactive_fill_scene("id:Toggle fill")?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    stroke_input(&mut app, "id:Fill alpha", "27")?;
    app.press("id:layer-4")?;
    app.press("id:Add fill")?;
    app.press("id:time-1000")?;
    assert_eq!(app.screen().input_text("id:Fill alpha")?, Some("83"));
    Ok(())
}

fn inactive_gradient_scene() -> Result<Headless, String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:layer-4")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker hex", "115599")?;
    app.press("id:stop-1")?;
    stroke_input(&mut app, "id:Picker hex", "CC7733")?;
    app.press("id:Close color")?;
    app.press("id:Toggle fill")?;
    app.press_key("mod+a")?;
    app.press("id:swatch-Fill color")?;
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_inactive_gradient_not_mixed() -> Result<(), String> {
    let app = inactive_gradient_scene()?;
    assert_eq!(app.screen().input_text("id:Gradient angle")?, Some("315"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_inactive_gradient_rotate() -> Result<(), String> {
    let mut app = inactive_gradient_scene()?;
    app.press("id:Rotate gradient")?;
    app.press("id:Close color")?;
    app.press("id:layer-4")?;
    app.press("id:Add fill")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Gradient angle")?, Some("30"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_inactive_gradient_reverse() -> Result<(), String> {
    let mut app = inactive_gradient_scene()?;
    app.press("id:Reverse gradient")?;
    app.press("id:Close color")?;
    app.press("id:layer-4")?;
    app.press("id:Add fill")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Picker hex")?, Some("115599"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_inactive_fill_undo_redo() -> Result<(), String> {
    let mut app = inactive_fill_scene("id:Toggle fill")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Picker opacity", "41")?;
    app.press("id:Close color")?;
    app.press_key("mod+z")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("100"));
    stroke_input(&mut app, "id:Picker opacity", "100")?;
    app.press("id:Close color")?;
    app.press_key("mod+shift+z")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Picker opacity")?, Some("41"));
    app.press("id:Close color")?;
    check_inactive_fill(&mut app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn paint_selection_inactive_gradient_key_ignores_hidden_stops() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:layer-4")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:Add stop")?;
    stroke_input(&mut app, "id:Stop position", "25")?;
    app.press("id:Close color")?;
    app.press("id:Toggle fill")?;
    app.press_key("mod+a")?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    app.press("id:swatch-Fill color")?;
    app.press("id:Reverse gradient")?;
    app.press("id:Rotate gradient")?;
    assert_eq!(app.screen().input_text("id:Gradient angle")?, Some("45"));
    app.press("id:Close color")?;
    app.press("id:layer-4")?;
    app.press("id:Add fill")?;
    app.press("id:time-1000")?;
    app.press("id:swatch-Fill color")?;
    assert_eq!(app.screen().input_text("id:Gradient angle")?, Some("30"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn gradient_match_after_removing_translucent_stop() -> Result<(), String> {
    let mut app = linear_gradient_scene()?;
    app.press("id:layer-4")?;
    stroke_input(&mut app, "id:Width", "84")?;
    app.press("id:swatch-Fill color")?;
    stroke_input(&mut app, "id:Gradient angle", "315")?;
    app.press("id:Add stop")?;
    stroke_input(&mut app, "id:Picker opacity", "32")?;
    app.press("id:Remove stop")?;
    app.press("id:Close color")?;
    app.press_key("mod+k")?;
    app.type_text("id:actions-query", "Select all with same fill")?;
    app.submit("id:actions-query")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("Mixed"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn stroke_match_after_switching_to_bevel() -> Result<(), String> {
    let mut app = stroke_scene()?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        if id == "id:layer-4" {
            stroke_input(&mut app, "id:Width", "84")?;
        }
        app.press("id:Stroke settings")?;
        if id == "id:layer-4" {
            app.press("id:Miter")?;
            stroke_input(&mut app, "id:Miter angle", "45")?;
            assert_eq!(app.screen().input_text("id:Miter angle")?, Some("45°"));
        }
        app.press("id:Bevel")?;
        app.press("id:Close settings")?;
    }
    app.press("id:tool-false-0")?;
    app.press_key("mod+k")?;
    app.type_text("id:actions-query", "Select all with same stroke")?;
    app.submit("id:actions-query")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("Mixed"));
    Ok(())
}

fn text_multi_scene() -> Result<Headless, String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.width = px(1440.);
    config.viewport.height = px(1400.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    for x in [160., 400.] {
        app.press_key("t")?;
        app.press_at("id:canvas", point(px(x), px(200.)))?;
        app.type_text("id:inline-text", "Sample")?;
        app.press_key("escape")?;
    }
    Ok(app)
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_multi_spacing_and_undo() -> Result<(), String> {
    let mut app = text_multi_scene()?;
    let field = "id:Letter spacing";
    stroke_input(&mut app, field, "1.25")?;
    app.press_key("mod+a")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    stroke_input(&mut app, field, "-0.5")?;
    assert_eq!(app.screen().input_text(field)?, Some("-0.5"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_multi_auto_line_height() -> Result<(), String> {
    let mut app = text_multi_scene()?;
    let field = "id:Line height";
    let auto = app.screen().input_text(field)?.unwrap().to_owned();
    app.press_key("mod+a")?;
    stroke_input(&mut app, field, "30.25")?;
    app.press("id:layer-4")?;
    assert_eq!(app.screen().input_text(field)?, Some("30.25"));
    app.press_key("mod+a")?;
    stroke_input(&mut app, field, "Auto")?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        assert_eq!(app.screen().input_text(field)?, Some(auto.as_str()));
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_multi_same_size_keeps_redo() -> Result<(), String> {
    let mut app = text_multi_scene()?;
    app.press_key("mod+a")?;
    let field = "id:Font size";
    stroke_input(&mut app, field, "17.5")?;
    stroke_input(&mut app, field, "23")?;
    app.press_key("mod+z")?;
    stroke_input(&mut app, field, "17.5")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("23"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_multi_repeat_preset_keeps_redo() -> Result<(), String> {
    let mut app = text_multi_scene()?;
    app.press_key("mod+a")?;
    let field = "id:Font size";
    stroke_input(&mut app, field, "16")?;
    stroke_input(&mut app, field, "21")?;
    app.press_key("mod+z")?;
    app.press("id:Size presets")?;
    app.press("id:Size presets-6")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("21"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_multi_paragraph_spacing() -> Result<(), String> {
    let mut app = text_multi_scene()?;
    app.press_key("mod+a")?;
    let field = "id:Paragraph spacing";
    stroke_input(&mut app, field, "6.125")?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        assert_eq!(app.screen().input_text(field)?, Some("6.125"));
    }
    Ok(())
}

fn text_layout_pair() -> Result<Headless, String> {
    let mut app = text_multi_scene()?;
    stroke_input(&mut app, "id:Width", "140")?;
    Ok(app)
}

fn text_layout_matched(app: &mut Headless) -> Result<bool, String> {
    // A second rapid press on the same tree row can activate inline rename.
    app.press("id:layer-4")?;
    app.press("id:layer-5")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("140"));
    app.press_key("mod+k")?;
    app.type_text("id:actions-query", "Select all with same text properties")?;
    app.submit("id:actions-query")?;
    Ok(app.screen().input_text("id:Width")? == Some("Mixed"))
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_layout_horizontal_multi() -> Result<(), String> {
    let mut app = text_layout_pair()?;
    assert!(text_layout_matched(&mut app)?);
    app.press("id:tool-false-0")?;
    app.press("id:Text align Right")?;
    assert!(text_layout_matched(&mut app)?);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_layout_vertical_mixed_undo() -> Result<(), String> {
    let mut app = text_layout_pair()?;
    app.press("id:tool-false-0")?;
    app.press("id:Text align Bottom")?;
    assert!(!text_layout_matched(&mut app)?);
    app.press_key("mod+a")?;
    app.press("id:Text align Bottom")?;
    assert!(text_layout_matched(&mut app)?);
    app.press_key("mod+z")?;
    assert!(!text_layout_matched(&mut app)?);
    app.press_key("mod+shift+z")?;
    assert!(text_layout_matched(&mut app)?);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_layout_line_limit_multi() -> Result<(), String> {
    let mut app = text_layout_pair()?;
    let field = "id:Maximum lines";
    stroke_input(&mut app, field, "3")?;
    app.press_key("mod+a")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    stroke_input(&mut app, field, "2")?;
    assert!(text_layout_matched(&mut app)?);
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_layout_decoration_multi() -> Result<(), String> {
    let mut app = text_layout_pair()?;
    app.press("Underline")?;
    assert!(!text_layout_matched(&mut app)?);
    app.press_key("mod+a")?;
    app.press("Strike")?;
    assert!(text_layout_matched(&mut app)?);
    app.press_key("mod+z")?;
    assert!(!text_layout_matched(&mut app)?);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_layout_mixed_bold() -> Result<(), String> {
    let mut app = text_layout_pair()?;
    app.press("id:Bold")?;
    app.press_key("mod+a")?;
    let field = "id:Font weight";
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    app.press("id:Bold")?;
    assert_eq!(app.screen().input_text(field)?, Some("700"));
    app.press("id:Bold")?;
    assert_eq!(app.screen().input_text(field)?, Some("400"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("700"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_layout_menu_bold_and_undo() -> Result<(), String> {
    let mut app = text_layout_pair()?;
    app.press("id:Bold")?;
    app.press_key("mod+a")?;
    app.press("id:Main menu")?;
    app.press("id:main-6")?;
    app.press("id:command-Bold")?;
    let field = "id:Font weight";
    assert_eq!(app.screen().input_text(field)?, Some("700"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("Mixed"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_layout_repeated_line_limit_preserves_redo() -> Result<(), String> {
    let mut app = text_layout_pair()?;
    app.press_key("mod+a")?;
    let field = "id:Maximum lines";
    stroke_input(&mut app, field, "2")?;
    stroke_input(&mut app, field, "4")?;
    app.press_key("mod+z")?;
    stroke_input(&mut app, field, "2")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text(field)?, Some("4"));
    Ok(())
}

fn text_details_toggle(field: &str) -> Result<(), String> {
    let mut app = text_layout_pair()?;
    app.press_key("mod+a")?;
    app.press("id:Type details")?;
    app.press(field)?;
    assert!(text_layout_matched(&mut app)?);
    app.press_key("mod+z")?;
    app.press("id:layer-4")?;
    app.press("id:Type details")?;
    app.press(field)?;
    assert!(!text_layout_matched(&mut app)?);
    app.press_key("mod+a")?;
    app.press("id:Type details")?;
    app.press(field)?;
    assert!(text_layout_matched(&mut app)?);
    app.press_key("mod+z")?;
    assert!(!text_layout_matched(&mut app)?);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_details_small_caps() -> Result<(), String> {
    text_details_toggle("id:Small caps")
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_details_kerning() -> Result<(), String> {
    text_details_toggle("id:Kerning")
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_details_list_multi() -> Result<(), String> {
    let mut app = text_multi_scene()?;
    app.press_key("mod+a")?;
    app.press("id:Type details")?;
    app.press("id:Bullets")?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        assert_eq!(
            app.screen().input_text("id:Text content")?,
            Some("• Sample")
        );
    }
    app.press_key("mod+z")?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        assert_eq!(app.screen().input_text("id:Text content")?, Some("Sample"));
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_details_repeat_family_keeps_redo() -> Result<(), String> {
    let mut app = text_multi_scene()?;
    app.press_key("mod+a")?;
    let pick = |app: &mut Headless| -> Result<(), String> {
        app.press("id:Font family")?;
        app.type_text("id:Search fonts", "Lato")?;
        app.press("id:Font family-7")
    };
    pick(&mut app)?;
    stroke_input(&mut app, "id:Font size", "29")?;
    app.press_key("mod+z")?;
    pick(&mut app)?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text("id:Font size")?, Some("29"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn text_details_mixed_list() -> Result<(), String> {
    let mut app = text_multi_scene()?;
    app.press("id:Type details")?;
    app.press("id:Numbered list")?;
    app.press_key("mod+a")?;
    if app.screen().count("id:Numbered list")? == 0 {
        app.press("id:Type details")?;
    }
    app.press("id:Numbered list")?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        assert_eq!(
            app.screen().input_text("id:Text content")?,
            Some("1. Sample")
        );
    }
    app.press_key("mod+a")?;
    app.press("id:Type details")?;
    app.press("id:Numbered list")?;
    for id in ["id:layer-4", "id:layer-5"] {
        app.press(id)?;
        assert_eq!(app.screen().input_text("id:Text content")?, Some("Sample"));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn text_axes_pair() -> Result<Headless, String> {
    let mut app = text_layout_pair()?;
    app.press_key("mod+a")?;
    app.press("id:Font family")?;
    app.type_text("id:Search fonts", "STIX Two Text")?;
    app.press("id:font-STIX Two Text")?;
    Ok(app)
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "requires isolated seeded UI environment and variable STIX Two Text"]
fn text_axes_multi_weight() -> Result<(), String> {
    let mut app = text_axes_pair()?;
    app.press("id:Type details")?;
    stroke_input(&mut app, "id:axis-wght", "575")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("575"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("400"));
    Ok(())
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "requires isolated seeded UI environment and variable STIX Two Text"]
fn text_axes_reset_multi() -> Result<(), String> {
    let mut app = text_axes_pair()?;
    stroke_input(&mut app, "id:Font weight", "625")?;
    app.press("id:Type details")?;
    app.press("Reset axes")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("400"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("625"));
    Ok(())
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "requires isolated seeded UI environment and variable STIX Two Text"]
fn text_axes_mixed_weight() -> Result<(), String> {
    let mut app = text_axes_pair()?;
    app.press("id:layer-4")?;
    stroke_input(&mut app, "id:Font weight", "525")?;
    app.press_key("mod+a")?;
    app.press("id:Type details")?;
    assert_eq!(app.screen().input_text("id:axis-wght")?, Some("Mixed"));
    Ok(())
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "requires isolated seeded UI environment and variable STIX Two Text"]
fn text_axes_skip_other_family() -> Result<(), String> {
    let mut app = text_axes_pair()?;
    app.press("id:layer-4")?;
    app.press("id:Font family")?;
    app.type_text("id:Search fonts", "Lato")?;
    app.press("id:Font family-7")?;
    stroke_input(&mut app, "id:Font weight", "700")?;
    app.press_key("mod+a")?;
    app.press("id:Type details")?;
    assert_eq!(app.screen().input_text("id:axis-wght")?, Some("400"));
    stroke_input(&mut app, "id:axis-wght", "550")?;
    app.press("id:layer-4")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("700"));
    app.press("id:layer-5")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("550"));
    Ok(())
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "requires isolated seeded UI environment and variable STIX Two Text"]
fn text_axes_clamp_and_redo() -> Result<(), String> {
    let mut app = text_axes_pair()?;
    app.press("id:Type details")?;
    stroke_input(&mut app, "id:axis-wght", "950")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("700"));
    app.press_key("mod+z")?;
    if app.screen().count("id:axis-wght")? == 0 {
        app.press("id:Type details")?;
    }
    stroke_input(&mut app, "id:axis-wght", "100")?;
    app.press_key("mod+shift+z")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("700"));
    Ok(())
}
