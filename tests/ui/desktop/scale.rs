use super::*;
#[test]
#[ignore = "large catalog interaction"]
fn large_catalog_interaction() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::LargeCatalogScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    let now = std::time::Instant::now();
    app.first_render()?;
    eprintln!("open {:?}", now.elapsed());
    let mounted = |app: &Headless, prefix: &str| {
        app.screen()
            .layout_nodes()
            .into_iter()
            .filter_map(|n| n.test_id)
            .filter(|id| id.starts_with(prefix))
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
    };
    let initial = mounted(&app, "layer-");
    eprintln!(
        "sidebar {} canvas {}",
        initial.len(),
        mounted(&app, "object-").len()
    );
    assert!(!initial.is_empty() && initial.len() < 128);
    assert!(mounted(&app, "object-").len() < 1000);
    app.wheel("id:Layer viewport", point(px(0.), px(960.)))?;
    let scrolled = mounted(&app, "layer-");
    assert!(scrolled.iter().any(|id| !initial.contains(id)));
    let canvas = app.screen().id("id:canvas")?;
    for val in ["210", "240"] {
        let start = std::time::Instant::now();
        app.clear("id:Width")?;
        eprintln!("clear {:?}", start.elapsed());
        let start = std::time::Instant::now();
        app.type_text("id:Width", val)?;
        eprintln!("type {:?}", start.elapsed());
        let start = std::time::Instant::now();
        app.submit("id:Width")?;
        eprintln!("width {:?}", start.elapsed());
        assert_eq!(app.screen().input_text("id:Width")?, Some(val));
        assert_eq!(canvas, app.screen().id("id:canvas")?);
    }
    let start = std::time::Instant::now();
    app.press_key("ctrl+z")?;
    eprintln!("undo {:?}", start.elapsed());
    assert_eq!(app.screen().input_text("id:Width")?, Some("210"));
    Ok(())
}

#[test]
#[ignore = "large catalog continuous drag"]
fn continuous_catalog_drag() -> Result<(), String> {
    use nsh_testing::{TouchAction, TouchPointer};
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::LargeCatalogScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    // Start the drag on the visible card at a known world-to-screen scale.
    app.press_key("shift+2")?;
    app.press_key("shift+0")?;
    let target = "id:object-6";
    let presented = presentation(&mut app, 6);
    let x = |app: &Headless| presented(app, target).origin.x.0;
    let start = x(&app);
    let canvas = app.screen().id("id:canvas")?;
    // Headless dispatch uses untransformed layout coordinates. The card is
    // centred by Fit selection, so press 8pt inside its displayed top left.
    let viewport = app.screen().layout("id:canvas")?.unwrap().bounds;
    let card = app.screen().layout(target)?.unwrap().bounds;
    let sx = viewport.origin.x.0 + viewport.size.width.0 / 2. - card.size.width.0 / 2. + 8.
        - card.origin.x.0;
    let sy = viewport.origin.y.0 + viewport.size.height.0 / 2. - card.size.height.0 / 2. + 8.
        - card.origin.y.0;
    let tick = |app: &mut Headless, action| app.touch(&[TouchPointer::new(1, vec![action])]);
    tick(
        &mut app,
        TouchAction::Down {
            target: target.into(),
            position: Some(point(px(sx), px(sy))),
        },
    )?;
    let t = std::time::Instant::now();
    tick(&mut app, TouchAction::Pause { duration: None })?;
    eprintln!("pause {:?}", t.elapsed());
    let mut times = vec![];
    for i in 1..=32 {
        let t = std::time::Instant::now();
        tick(
            &mut app,
            TouchAction::Move {
                position: point(px(sx + i as f32 * 4.), px(sy + i as f32)),
            },
        )?;
        times.push(t.elapsed());
    }

    let first = times.remove(0);
    times.sort();
    eprintln!(
        "drag first {first:?} median {:?} p95 {:?}",
        times[15], times[29]
    );
    let preview = x(&app);
    assert!((preview - start - 128.).abs() < 10., "{start} -> {preview}");
    let t = std::time::Instant::now();
    tick(&mut app, TouchAction::Up)?;
    eprintln!("drop {:?}", t.elapsed());
    assert_eq!(canvas, app.screen().id("id:canvas")?);
    assert_eq!(preview, x(&app));
    app.press_key("ctrl+z")?;
    assert_eq!(x(&app), start);
    Ok(())
}

#[test]
#[ignore = "mixed-script rich text layout"]
fn rich_article_resize() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::RichArticleScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let mut times = vec![];
    for width in ["320", "240", "300", "220", "280"] {
        app.clear("id:Width")?;
        app.type_text("id:Width", width)?;
        let t = std::time::Instant::now();
        app.submit("id:Width")?;
        times.push(t.elapsed());
        assert_eq!(app.screen().input_text("id:Width")?, Some(width));
        assert!(app.screen().layout("id:object-0")?.is_some());
    }
    times.sort();
    eprintln!("rich resize median {:?}", times[2]);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn motion_presets_edit_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:layer-1")?;
    app.press("id:tool-false-2")?;
    assert_eq!(app.screen().count("id:Duration seconds")?, 0);
    app.press("id:Transform origin")?;
    app.press("id:Origin 0 100")?;
    assert_eq!(app.screen().input_text("id:Origin Y")?, Some("100%"));
    app.press_key("Escape")?;
    app.clear("id:Current time")?;
    app.type_text("id:Current time", "00:00:250")?;
    app.submit("id:Current time")?;
    app.press("id:Add animation")?;
    app.press("id:Add Scale")?;
    app.wait_for("id:Apply animation")?;
    assert_eq!(app.screen().input_text("id:Animation Delay")?, Some("250"));
    app.press("id:Browse animations")?;
    app.press("id:Animations Libraries")?;
    app.press("id:Animations Custom")?;
    app.press("id:Animation view")?;
    app.press("id:Animation filter")?;
    app.press("id:Filter Cycle")?;
    assert_eq!(app.screen().count("id:Preset Position")?, 0);
    app.wait_for("id:Preset Pulse")?;
    app.press("id:Preset Pulse")?;
    app.wait_for("id:Animation 2")?;
    app.wait_for("id:Animation 4")?;
    app.press_key("mod+z")?;
    assert_eq!(app.screen().count("id:Animation 2")?, 0);
    assert_eq!(app.screen().count("id:Animation 4")?, 0);
    app.press("id:Animation presets")?;
    app.press("id:Transform origin")?;
    app.wait_for("id:Origin X")?;
    app.wait_for("id:Animation browser")?;
    app.press("id:Transform origin")?;
    app.type_text("id:Search animations", "pos")?;
    assert_eq!(app.screen().count("id:Preset Scale")?, 0);
    app.press("id:Preset Position")?;
    app.press("id:Animation Direction")?;
    app.press("id:Animation option Right")?;
    app.clear("id:Animation Distance")?;
    app.type_text("id:Animation Distance", "150")?;
    app.press("id:Apply animation")?;
    app.press("id:Animation 1")?;
    assert_eq!(
        app.screen().input_text("id:Animation Distance")?,
        Some("150")
    );
    app.press("id:Close animations")?;
    app.press("id:Preview track 1")?;
    app.press("id:Preview track 1")?;
    app.press("id:Remove animation")?;
    assert_eq!(app.screen().count("id:Animation 1")?, 0);
    app.press_key("mod+z")?;
    app.wait_for("id:Animation 1")?;
    app.press("id:layer-2")?;
    app.press("id:Animation presets")?;
    app.press("id:Animations Libraries")?;
    app.press("id:Reuse animation 1 1")?;
    assert_eq!(
        app.screen().input_text("id:Animation Distance")?,
        Some("150")
    );
    app.press("id:Apply animation")?;
    app.wait_for("id:Animation 1")?;
    app.press_key("mod+z")?;
    assert_eq!(app.screen().count("id:Animation 1")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn prototype_agent_only_for_frames_preserves_draft() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(140.), px(180.)))?;
    app.press_key("alt+mod+g")?;
    app.press("id:Prototype")?;
    for _ in 0..2 {
        app.press("id:Prototype with Agent")?;
        app.wait_for("id:chat")?;
        assert_eq!(app.screen().count("id:Floating agent")?, 0);
        assert_eq!(
            app.screen().input_text("id:chat")?,
            Some("Make this screen a wired prototype")
        );
        assert_eq!(app.screen().count("id:Prompt selection")?, 1);
    }
    let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
    let card = bounds("id:Find and add missing interactions");
    let composer = bounds("id:Agent composer");
    assert_eq!(bounds("id:Prototype with Agent").size.height.0, 24.);
    assert_eq!(card.size.height.0, 42.);
    assert_eq!(card.size.width, composer.size.width);
    assert_eq!(bounds("id:Prompt selection").size.height.0, 20.);
    assert_eq!(composer.size.height.0, 162.);
    assert_eq!(bounds("id:Send AI").size.width.0, 24.);
    app.press("id:Remove prompt context")?;
    assert_eq!(app.screen().count("id:Prompt selection")?, 0);
    app.press("id:Attach selection")?;
    app.press("id:Find and add missing interactions")?;
    assert_eq!(
        app.screen().input_text("id:chat")?,
        Some("Find and add missing interactions")
    );
    app.clear("id:chat")?;
    app.type_text("id:chat", "Connect checkout to confirmation")?;
    app.press("id:Chat history")?;
    app.wait_for("id:Back to chat")?;
    let recent = app.screen().layout("id:Back to chat")?.unwrap().bounds;
    let title = app
        .screen()
        .layout("Connect checkout to confirmation")?
        .unwrap()
        .bounds;
    assert_eq!(recent.size.height.0, 48.);
    assert_eq!(title.origin.x.0 - recent.origin.x.0, 50.);
    app.press("id:Prototype with Agent")?;
    app.wait_for("id:chat")?;
    assert_eq!(
        app.screen().input_text("id:chat")?,
        Some("Connect checkout to confirmation")
    );
    app.press("id:Design")?;
    assert_eq!(
        app.screen().count("id:Find and add missing interactions")?,
        0
    );
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn prototype_preferences_and_command_selection() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(140.), px(180.)))?;
    app.press("id:Prototype")?;
    app.wait_for("id:Prototype position")?;
    assert_eq!(app.screen().count("id:Prototype with Agent")?, 0);
    app.press("id:Prototype position")?;
    assert!(app.shows("Sticky (stop at top edge)"));
    app.press("id:Prototype position-2")?;
    assert!(app.shows("Sticky"));
    app.press_key("mod+z")?;
    assert!(app.shows("Scroll with parent"));
    app.press("id:Prototype position")?;
    app.press("id:Prototype position-1")?;
    assert!(app.shows("Fixed"));
    app.press("id:Add interaction")?;
    app.press("id:trigger-Hover")?;
    app.press("id:Prototype transition")?;
    app.press("id:Prototype transition-1")?;
    for val in ["0", "10001", "425"] {
        app.clear("id:Transition duration")?;
        app.type_text("id:Transition duration", val)?;
        if val == "425" {
            let field = app.screen().id("id:Transition duration")?;
            app.fast_forward(std::time::Duration::from_secs(4))?;
            assert_eq!(field, app.screen().id("id:Transition duration")?);
        }
        app.submit("id:Transition duration")?;
        assert_eq!(app.shows("Enter 1–10000 ms"), val != "425");
    }
    app.press("id:Prototype transition")?;
    app.press("id:Prototype transition-1")?;
    assert_eq!(
        app.screen().input_text("id:Transition duration")?,
        Some("425")
    );
    app.press("id:Prototype action")?;
    app.press("id:Prototype action-1")?;
    assert_eq!(app.screen().count("id:Transition duration")?, 0);
    app.press("id:Prototype action")?;
    app.press("id:Prototype action-0")?;
    assert_eq!(
        app.screen().input_text("id:Transition duration")?,
        Some("425")
    );
    app.press("Remove interaction")?;
    app.press("id:Design")?;
    app.press_key("mod+k")?;
    app.wait_for("id:actions-query")?;
    assert_eq!(app.screen().count("id:tool-palette")?, 0);
    app.wait_for("id:Command selection")?;
    app.press_key("escape")?;
    app.wait_for("id:tool-palette")?;
    app.press_key("mod+k")?;
    app.press("id:Clear command selection")?;
    assert_eq!(app.screen().count("id:Command selection")?, 0);
    app.press_key("escape")?;
    app.wait_for("id:tool-palette")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn marquee_preview_and_three_snap_lines() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    for x in [100., 270.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(210.)))?;
    }
    let pos = presentation(&mut app, 4);
    let dx = pos(&app, "id:object-5").origin.x.0 - pos(&app, "id:object-4").origin.x.0;
    assert_eq!(
        pos(&app, "id:object-4").origin.x.0 - pos(&app, "id:canvas").origin.x.0,
        100.
    );
    let reference = pos(&app, "id:object-4");
    app.drag_and_hold(
        "id:resize-5--1-0",
        point(px(reference.size.width.0 - dx + 2.), px(0.)),
        Default::default(),
    )?;
    let guide = pos(&app, "id:Snap vertical");
    assert_eq!(guide.size.width.0, 1.);
    assert_eq!(guide.size.height, reference.size.height);
    assert_eq!(guide.origin.y, reference.origin.y);
    app.drop_held()?;
    assert_eq!(app.screen().count("id:Snap vertical")?, 0);
    app.press_key("mod+z")?;
    app.drag_and_hold(
        "id:object-4",
        point(px(dx - 2.), px(2.)),
        Default::default(),
    )?;
    assert_eq!(pos(&app, "id:object-4"), pos(&app, "id:object-5"));
    assert_eq!(app.screen().count("id:Snap horizontal")?, 3);
    assert_eq!(app.screen().count("id:Snap vertical")?, 3);
    app.drop_held()?;
    assert_eq!(app.screen().count("id:Snap vertical")?, 0);
    app.press_key("mod+z")?;
    let canvas = app.screen().layout("id:canvas")?.unwrap().bounds.size;
    app.drag_and_hold(
        "id:canvas",
        point(
            px(40. - canvas.width.0 / 2.),
            px(120. - canvas.height.0 / 2.),
        ),
        Default::default(),
    )?;
    assert_eq!(app.screen().count("id:Layer outline")?, 2);
    assert_eq!(app.screen().count("id:Selection size")?, 1);
    let preview = pos(&app, "id:Selection bounds");
    for id in [4, 5] {
        let ring = pos(&app, &format!("id:smart-center-{id}"));
        let layer = pos(&app, &format!("id:object-{id}"));
        assert_eq!(ring.size.width.0, 12.);
        assert!((ring.origin.x.0 + 6. - layer.origin.x.0 - layer.size.width.0 / 2.).abs() < 1.);
    }
    app.drop_held()?;
    assert_eq!(app.screen().count("id:Layer outline")?, 2);
    app.wait_for("id:resize-selection-1-1")?;
    assert_eq!(preview, pos(&app, "id:Selection bounds"));
    assert_eq!(app.screen().count("id:Selection size")?, 1);
    let before = pos(&app, "id:object-5");
    app.drag_and_hold(
        "id:resize-selection-1-1",
        point(px(56.), px(36.)),
        Default::default(),
    )?;
    assert!(pos(&app, "id:object-5").size.width > before.size.width);
    app.press_key("escape")?;
    app.drop_held()?;
    assert_eq!(pos(&app, "id:object-5"), before);
    app.drag(
        "id:resize-selection-1-1",
        point(px(80.), px(20.)),
        Default::default(),
    )?;
    assert!(pos(&app, "id:object-5").size.width > before.size.width);
    app.press_key("mod+z")?;
    assert_eq!(pos(&app, "id:object-5"), before);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn equal_spacing_shows_both_gaps_and_respects_bypass() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    for x in [80., 240., 460.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(180.)))?;
    }
    let drag = |app: &mut Headless| {
        app.drag_and_hold("id:object-6", point(px(-57.), px(0.)), Default::default())
    };
    drag(&mut app)?;
    assert_eq!(app.screen().count("id:Equal spacing")?, 2);
    app.drop_held()?;
    assert_eq!(app.screen().count("id:Equal spacing")?, 0);
    app.press_key("ctrl+z")?;
    app.hold_keys("ctrl", true)?;
    drag(&mut app)?;
    assert_eq!(app.screen().count("id:Equal spacing")?, 0);
    app.drop_held()?;
    app.hold_keys("ctrl", false)?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn grid_gutter_drag_matches_row_gap_and_undoes() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(1440.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    let rect = |app: &Headless, id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
    let draw = |app: &mut Headless, x, y| -> Result<(), String> {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(y)))?;
        Ok(())
    };
    draw(&mut app, 80., 100.)?;
    let tile = rect(&app, "id:object-4");
    let step = tile.size.height.0 + 24.;
    draw(&mut app, 80., 100. + step)?;
    draw(&mut app, 460., 100.)?;
    app.drag(
        "id:resize-6-1-1",
        point(px(0.), px(step)),
        Default::default(),
    )?;
    let before = rect(&app, "id:object-6");
    let target = tile.origin.x.0 + tile.size.width.0 + 24.;
    let movement = point(px(target + 3. - before.origin.x.0), px(1.));
    app.drag_and_hold("id:object-6", movement, Default::default())?;
    assert_eq!(app.screen().count("id:Equal spacing")?, 2);
    assert_eq!(app.screen().count("id:Snap horizontal")?, 2);
    app.drop_held()?;
    assert_eq!(rect(&app, "id:object-6").origin.x.0, target);
    assert_eq!(app.screen().count("id:Equal spacing")?, 0);
    app.press_key("ctrl+z")?;
    assert_eq!(rect(&app, "id:object-6"), before);
    app.hold_keys("ctrl", true)?;
    app.drag_and_hold("id:object-6", movement, Default::default())?;
    assert_eq!(app.screen().count("id:Equal spacing")?, 0);
    app.drop_held()?;
    app.hold_keys("ctrl", false)?;
    assert_eq!(rect(&app, "id:object-6").origin.x.0, target + 3.);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn continuous_shape_resize() -> Result<(), String> {
    use nsh_testing::{TouchAction, TouchPointer};
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    let tick = |app: &mut Headless, action| app.touch(&[TouchPointer::new(1, vec![action])]);
    for (k, name) in ["Rectangle", "Ellipse", "Polygon", "Star"]
        .into_iter()
        .enumerate()
    {
        app.press("id:tool-menu-2")?;
        app.press(name)?;
        app.drag("id:canvas", point(px(160.), px(120.)), Default::default())?;
        let object = format!("id:object-{}", k + 4);
        let width = |app: &Headless| {
            app.screen()
                .layout(&object)
                .unwrap()
                .unwrap()
                .bounds
                .size
                .width
                .0
        };
        let start = width(&app);
        let overlay = app.screen().layout("id:Canvas selection")?.unwrap().bounds;
        assert_eq!(overlay.size.width.0, start);
        assert_eq!(app.screen().count("id:Layer outline")?, 1);
        assert_eq!(app.screen().count(&format!("id:resize-{}-1-1", k + 4))?, 1);
        let canvas = app.screen().id("id:canvas")?;
        tick(
            &mut app,
            TouchAction::Down {
                target: format!("id:resize-{}-1-1", k + 4),
                position: Some(point(px(6.), px(6.))),
            },
        )?;
        tick(
            &mut app,
            TouchAction::Move {
                position: point(px(7.), px(7.)),
            },
        )?;
        assert_eq!(width(&app), start, "{name} changed on jitter");
        let mut times = Vec::new();
        for step in 1..=24 {
            let dx = if step % 2 == 0 { step * 12 } else { -step * 3 };
            let now = std::time::Instant::now();
            tick(
                &mut app,
                TouchAction::Move {
                    position: point(px(6. + dx as f32), px(6. + step as f32 * 5.)),
                },
            )?;
            times.push(now.elapsed());
            assert!(
                (width(&app) - start - dx as f32).abs() < 6.,
                "{name} step {step}, width {}",
                width(&app)
            );
        }
        times.sort();
        eprintln!("{name} resize median {:?} p95 {:?}", times[12], times[22]);
        let preview = width(&app);
        tick(&mut app, TouchAction::Up)?;
        assert_eq!(canvas, app.screen().id("id:canvas")?);
        assert_eq!(width(&app), preview);
        app.press_key("ctrl+z")?;
        assert_eq!(width(&app), start);
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn rotated_multi_selection_resize_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    for key in ["r", "o"] {
        app.press_key(key)?;
        app.drag("id:canvas", point(px(160.), px(80.)), Default::default())?;
    }
    app.press_key("mod+a")?;
    app.press("id:Rotate 90")?;
    let selection = app.screen().layout("id:Selection bounds")?.unwrap().bounds;
    assert_eq!(selection.size.width, px(80.));
    assert_eq!(selection.size.height, px(160.));
    app.drag(
        "id:resize-selection-1-0",
        point(px(40.), px(0.)),
        Default::default(),
    )?;
    let resized = app.screen().layout("id:object-4")?.unwrap().bounds;
    assert_eq!(resized.size.width, px(160.));
    assert_eq!(resized.size.height, px(120.));
    let after = app.screen().layout("id:Selection bounds")?.unwrap().bounds;
    assert_eq!(after.origin, selection.origin);
    assert_eq!(after.size.width, px(120.));
    app.press_key("mod+z")?;
    assert_eq!(
        app.screen().layout("id:Selection bounds")?.unwrap().bounds,
        selection
    );
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn component_caption_tracks_rotated_selection() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.drag("id:canvas", point(px(324.), px(178.)), Default::default())?;
    app.press("id:Make component")?;
    for turn in 1..=4 {
        app.press("id:Rotate 90")?;
        let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
        let object = bounds("id:object-4");
        let label = bounds("id:canvas-label-4");
        let delta = if turn % 2 == 0 { 0. } else { 73. };
        assert!(
            (label.origin.x.0 - object.origin.x.0 - delta).abs() < 1.,
            "{turn}: {label:?} {object:?}"
        );
        assert!((label.origin.y.0 - object.origin.y.0 + delta + 18.).abs() < 1.);
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn rotated_resize_uses_canvas_delta() -> Result<(), String> {
    use nsh_testing::{TouchAction, TouchPointer};
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    for (id, name) in [(4, "Rectangle"), (5, "Ellipse")] {
        app.press("id:tool-menu-2")?;
        app.press(name)?;
        app.drag("id:canvas", point(px(160.), px(80.)), Default::default())?;
        for turn in 1..=3 {
            app.press("id:Rotate 90")?;
            let bounds = |name: &str| app.screen().layout(name).unwrap().unwrap().bounds;
            let object = bounds(&format!("id:object-{id}"));
            let action = bounds("id:selection-Actions…");
            let size = bounds("id:Selection size");
            let cx = object.origin.x.0 + object.size.width.0 / 2.;
            let cy = object.origin.y.0 + object.size.height.0 / 2.;
            let (w, h) = if turn == 2 { (160., 80.) } else { (80., 160.) };
            assert!((size.origin.x.0 + size.size.width.0 / 2. - cx).abs() < 1.);
            assert!((size.origin.y.0 - cy - h / 2. - 7.).abs() < 1.);
            assert!((action.origin.x.0 + action.size.width.0 - cx - w / 2. - 3.).abs() < 1.);
            assert!(action.origin.y.0 + action.size.height.0 < cy - h / 2.);
        }
        // After 270°, the local left edge is on the bottom. Headless
        // touch dispatch needs the handle ID and reports page-space deltas.
        let object = format!("id:object-{id}");
        let bounds = app.screen().layout(&object)?.unwrap().bounds;
        app.touch(&[TouchPointer::new(
            1,
            vec![
                TouchAction::Down {
                    target: format!("id:resize-{id}--1-0"),
                    position: Some(point(px(6.), px(6.))),
                },
                TouchAction::Move {
                    position: point(px(6.), px(38.)),
                },
                TouchAction::Up,
            ],
        )])?;
        let after = app.screen().layout(&object)?.unwrap().bounds;
        assert_eq!(after.size.width.0, bounds.size.width.0 + 32., "{name}");
        assert_eq!(after.size.height, bounds.size.height);
        app.press_key("ctrl+z")?;
        assert_eq!(
            app.screen().layout(&object)?.unwrap().bounds.size,
            bounds.size
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn sidebar_toggle_preserves_canvas() -> Result<(), String> {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    for (root, id) in [
        (Root::of::<crate::SidebarScene>(), 87),
        (Root::of::<crate::LargeCatalogScene>(), 6),
    ] {
        let mut config = nsh_engine::EngineConfig::new(root);
        config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
        config.environment.os = Os::Windows;
        config.environment.idiom = Idiom::Desktop;
        let mut app = Headless::start(config).unwrap();
        app.first_render()?;
        // Bring the distant selection into the viewport before measuring retention.
        if id == 87 {
            app.press_key("shift+2")?;
        }
        let object = format!("id:object-{id}");
        let layer = app.screen().id(&object)?;
        let canvas = app.screen().id("id:canvas")?;
        let width = |app: &Headless| {
            app.screen()
                .layout("id:canvas")
                .unwrap()
                .unwrap()
                .bounds
                .size
                .width
                .0
        };
        let original = width(&app);
        let viewport = app.screen().id("id:Layer viewport")?;
        app.wheel("id:Layer viewport", point(px(0.), px(960.)))?;
        let visible = |app: &Headless| {
            app.screen()
                .texts()
                .into_iter()
                .filter(|t| t.starts_with("Rectangle ") || *t == "Catalog card")
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let scrolled = visible(&app);
        assert!(!scrolled.is_empty());
        let ops = Arc::new(AtomicUsize::new(0));
        let count = ops.clone();
        app.observe(move |_, batch| {
            count.fetch_add(batch.items.len(), Ordering::Relaxed);
        });
        for _ in 0..3 {
            for button in ["Minimize UI", "Expand UI"] {
                ops.store(0, Ordering::Relaxed);
                let t = std::time::Instant::now();
                app.press(&format!("id:{button}"))?;
                eprintln!(
                    "toggle {id} {button} {:?} ops {}",
                    t.elapsed(),
                    ops.load(Ordering::Relaxed)
                );
                assert_eq!(canvas, app.screen().id("id:canvas")?);
                assert_eq!(layer, app.screen().id(&object)?);
                assert_eq!(app.shows("Layers"), button == "Expand UI");
                if button == "Minimize UI" {
                    assert!(width(&app) > original);
                } else {
                    assert_eq!(width(&app), original);
                    assert_eq!(viewport, app.screen().id("id:Layer viewport")?);
                    assert_eq!(scrolled, visible(&app));
                }
            }
        }
    }
    Ok(())
}

#[nsh_core::prelude::component]
fn ClippedSelection() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        let mut frame = micron_document::document::Layer::new("Clip", 1);
        frame.kind = 1;
        frame.clip = true;
        frame.w = 240;
        frame.h = 96;
        let mut child = micron_document::document::Layer::new("Illumination", 1);
        child.parent = Some(4);
        child.component = true;
        child.w = frame.w;
        child.h = 48;
        let mut sibling = micron_document::document::Layer::new("Adjacent", 1);
        sibling.x = frame.w;
        sibling.h = frame.h;
        doc.layers.extend([frame, child, sibling]);
        doc.order.extend([4, 5, 6]);
        doc.selection = vec![5];
        crate::center_pointer_scene(&mut doc);
        (doc, catalog)
    }))
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn clipped_component_keeps_complete_selection() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<ClippedSelection>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.width = px(1440.);
    config.viewport.height = px(900.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+0")?;
    app.wait_for("id:Canvas selection")?;
    let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
    let selection = bounds("id:Canvas selection");
    let outline = bounds("id:Layer outline");
    assert_eq!(selection.size, outline.size);
    assert_eq!(selection.size.width, bounds("id:object-5").size.width);
    for x in [-1, 1] {
        for y in [-1, 1] {
            let handle = bounds(&format!("id:resize-5-{x}-{y}"));
            assert_eq!(handle.size.width.0, 12.);
            assert_eq!(handle.size.height.0, 12.);
        }
    }
    app.hover("id:object-6")?;
    app.wait_for("id:Canvas hover")?;
    assert_eq!(app.screen().count("id:Layer outline")?, 2);
    assert_eq!(app.screen().count("id:Canvas selection")?, 1);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn continuous_auto_layout_preview() -> Result<(), String> {
    use nsh_testing::{TouchAction, TouchPointer};
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    for x in [100., 270.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(210.)))?;
    }
    app.press_key("mod+a")?;
    app.press_key("shift+a")?;
    let tick = |app: &mut Headless, action| app.touch(&[TouchPointer::new(1, vec![action])]);
    let width = |app: &Headless, id: &str| {
        app.screen()
            .layout(id)
            .unwrap()
            .unwrap()
            .bounds
            .size
            .width
            .0
    };
    for tool in ["v", "k"] {
        app.press_key(tool)?;
        let frame = "id:object-6";
        let start = width(&app, frame);
        let child = width(&app, "id:object-4");
        tick(
            &mut app,
            TouchAction::Down {
                target: "id:resize-6-1-0".into(),
                position: Some(point(px(6.), px(6.))),
            },
        )?;
        let mut times = vec![];
        for dx in [42., 80., 30., 105., 55., 90.] {
            let now = std::time::Instant::now();
            tick(
                &mut app,
                TouchAction::Move {
                    position: point(px(6. + dx), px(6.)),
                },
            )?;
            times.push(now.elapsed());
            assert!(
                (width(&app, frame) - start - dx).abs() < 6.,
                "{tool} at {dx}"
            );
        }
        times.sort();
        eprintln!("{tool} auto layout median {:?}", times[3]);
        if tool == "k" {
            assert!(width(&app, "id:object-4") > child);
        }
        let preview = width(&app, frame);
        tick(&mut app, TouchAction::Up)?;
        assert_eq!(width(&app, frame), preview);
        app.press_key("ctrl+z")?;
        assert_eq!(width(&app, frame), start);
    }
    Ok(())
}

#[nsh_core::prelude::component]
fn NestedTokens() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        for (i, name) in ["Tokens", "Theme", "Row", "Swatch"].into_iter().enumerate() {
            let mut l = micron_document::document::Layer::new(name, 1);
            l.kind = if i == 3 { 2 } else { 1 };
            l.parent = (i > 0).then_some(i + 3);
            l.w = 240 - 50 * i as i32;
            l.h = 120 - 20 * i as i32;
            l.clip = i == 0;
            l.is_group = i == 1;
            l.style.container = i == 2;
            doc.layers.push(l);
            doc.order.push(i + 4);
        }
        doc.selection = vec![4];
        crate::center_pointer_scene(&mut doc);
        (doc, catalog)
    }))
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn clicks_descend_from_selected_frame_into_auto_layout() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<NestedTokens>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+0")?;
    for i in 5..=7 {
        app.press("id:object-7")?;
        let selection = app.screen().layout("id:Canvas selection")?.unwrap().bounds;
        let layer = app
            .screen()
            .layout(&format!("id:object-{i}"))?
            .unwrap()
            .bounds;
        assert_eq!(selection.size, layer.size, "selected layer {i}");
    }
    Ok(())
}

#[nsh_core::prelude::component]
fn ContextLayers() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        for (i, name) in ["Backdrop", "Ring"].into_iter().enumerate() {
            let mut l = micron_document::document::Layer::new(name, 1);
            l.kind = if i == 0 { 2 } else { 7 };
            l.w = if i == 0 { 180 } else { 100 };
            l.h = 100;
            l.filled = i == 0;
            l.stroke = i == 1;
            l.style.weight = 8;
            doc.layers.push(l);
            doc.order.push(i + 4);
        }
        doc.selection = vec![5];
        crate::center_pointer_scene(&mut doc);
        (doc, catalog)
    }))
}

fn context_selects_backdrop(selector: &str) -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<ContextLayers>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+0")?;
    app.right_click(selector)?;
    app.wait_for("id:context-Select layer")?;
    let selection = app
        .screen()
        .layout("id:Canvas selection")?
        .map(|n| n.bounds.size);
    let backdrop = app.screen().layout("id:object-4")?.unwrap().bounds.size;
    assert_eq!(selection, Some(backdrop));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn context_hollow_layer_passes_through_to_backdrop() -> Result<(), String> {
    context_selects_backdrop("id:object-5")
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn context_canvas_resolves_underlying_geometry() -> Result<(), String> {
    context_selects_backdrop("id:canvas")
}

fn hover_backdrop(selector: &str) -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<ContextLayers>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+0")?;
    app.hover(selector)?;
    let bounds = |id: &str| -> Result<_, String> { Ok(app.screen().layout(id)?.map(|n| n.bounds)) };
    assert_eq!(
        bounds("id:Canvas hover")?.map(|b| b.size),
        Some(bounds("id:object-4")?.unwrap().size)
    );
    assert_eq!(
        bounds("id:Canvas selection")?.unwrap().size,
        bounds("id:object-5")?.unwrap().size
    );
    app.hover("id:Width")?;
    assert_eq!(app.screen().count("id:Canvas hover")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn hover_hollow_layer_highlights_backdrop() -> Result<(), String> {
    hover_backdrop("id:object-5")
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn hover_canvas_resolves_underlying_geometry() -> Result<(), String> {
    hover_backdrop("id:canvas")
}
