use super::*;
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn variable_filters_alias_modes_and_creation() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("Variables")?;
    let rect = |id: &str| {
        let layout = app.screen().layout(&format!("id:{id}")).unwrap().unwrap();
        assert!(!layout.clipped, "{id}");
        layout.bounds
    };
    let collection = rect("Variable collection");
    let name = rect("Collection name");
    let count = rect("Collection count");
    assert!(count.origin.x.0 >= name.origin.x.0 + name.size.width.0 + 8.);
    let light = rect("Apply Light");
    let dark = rect("Apply Dark");
    assert!(light.origin.y.0 >= collection.origin.y.0 + collection.size.height.0);
    assert!(dark.origin.x.0 >= light.origin.x.0 + light.size.width.0 + 4.);
    assert_eq!((light.size.height.0, dark.size.height.0), (24., 24.));
    app.press("id:var-filter-Colors")?;
    assert_eq!(app.screen().count("id:var-0-true")?, 0);
    app.press("id:var-group-Light")?;
    app.type_text("id:var-search", "Light/PURPLE")?;
    assert_eq!(app.screen().input_text("id:var-5-true")?, Some("8638E5"));
    app.press("id:Clear variable search")?;
    assert_eq!(app.screen().input_text("id:var-search")?, Some(""));
    app.press("id:var-filter-Numbers")?;
    assert!(app.shows("No matching variables"));
    app.press("id:var-group-Radius")?;
    let edit = |app: &mut Headless, id: &str, value: &str| -> Result<(), String> {
        app.clear(id)?;
        app.type_text(id, value)?;
        app.submit(id)
    };
    edit(&mut app, "id:var-1-false", "Control")?;
    assert_eq!(app.screen().input_text("id:var-1-false")?, Some("Small"));
    app.clear("id:var-1-true")?;
    app.type_text("id:var-1-true", "=Radius/Control * 4")?;
    app.wait_for("id:formula-result-1")?;
    app.submit("id:var-1-true")?;
    app.press("id:apply-1")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("16"));
    app.press("Variables")?;
    edit(&mut app, "id:var-1-true", "=Radius/Control")?;
    app.press("id:apply-1")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("4"));
    app.press("Variables")?;
    edit(&mut app, "id:mode-name", "Compact")?;
    edit(&mut app, "id:var-0-true", "9")?;
    app.press("File")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("9"));
    app.press("Variables")?;
    app.press("id:mode-Default")?;
    app.press("File")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("4"));
    app.press("Variables")?;
    app.press("id:pin-mode-Compact")?;
    app.press("File")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("9"));
    app.press("Variables")?;
    app.press("id:inherit-mode")?;
    app.press("File")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("4"));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("9"));
    app.press("Variables")?;
    app.type_text("id:var-search", "missing")?;
    app.press("id:Create variable")?;
    assert_eq!(app.screen().input_text("id:var-search")?, Some(""));
    assert_eq!(
        app.screen().input_text("id:var-0-false")?,
        Some("Variable 7")
    );
    app.press("id:remove-3")?;
    app.press("id:Add variable")?;
    assert_eq!(
        app.screen().input_text("id:var-0-false")?,
        Some("Variable 8")
    );
    app.press("id:Toggle variable groups")?;
    assert_eq!(app.screen().count("id:var-group-Radius")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn motion_easing_follows_selection_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:tool-false-2")?;
    assert_eq!(app.screen().count("id:Easing")?, 0);
    let time = app.screen().layout("id:Current time")?.unwrap().bounds;
    let ruler = app.screen().layout("id:time-0")?.unwrap().bounds;
    assert!(ruler.origin.x.0 > time.origin.x.0 + time.size.width.0);
    assert!((time.origin.y.0 + 12. - ruler.origin.y.0 - 24.).abs() < 2.);
    for ids in [
        [
            "Play motion",
            "Auto key",
            "Current time",
            "Timeline properties",
            "Timeline controls",
        ],
        [
            "Loop motion",
            "Playback speed",
            "Previous keyframe",
            "Next keyframe",
            "Easing",
        ],
    ] {
        if ids[0] == "Loop motion" {
            app.press("id:Timeline controls")?;
        }
        let mut right = 0.;
        for id in ids {
            let layout = app.screen().layout(&format!("id:{id}"))?.unwrap();
            assert!(!layout.clipped, "{id}");
            let b = layout.bounds;
            assert!(b.origin.x.0 >= right + 4., "{id}");
            {
                assert_eq!(b.size.height.0, 24., "{id}");
            }
            right = b.origin.x.0 + b.size.width.0;
        }
    }
    app.press("id:Toggle keyframe")?;
    app.press("id:layer-1")?;
    app.press("id:Toggle keyframe")?;
    app.press("id:Easing")?;
    app.wait_for("id:Easing-3")?;
    app.press_key("escape")?;
    assert!(app.shows("Linear"));
    app.press("id:Easing")?;
    app.press("id:Easing-1")?;
    assert!(app.shows("Ease in"));
    app.press("id:layer-0")?;
    assert!(app.shows("Linear"));
    app.press("id:layer-1")?;
    assert!(app.shows("Ease in"));
    app.press_key("mod+z")?;
    assert!(app.shows("Linear"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn nudge_preferences_apply_to_arrows_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press("id:canvas")?;
    let x = |app: &Headless| {
        app.screen()
            .input_text("id:X")
            .unwrap()
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    let before = x(&app);
    let open = |app: &mut Headless| -> Result<(), String> {
        app.press("id:Main menu")?;
        app.press("id:main-10")?;
        app.press("id:command-Nudge amount…")
    };
    open(&mut app)?;
    let keys = ["id:Small nudge", "id:Big nudge"];
    let orig = keys.map(|key| app.screen().input_text(key).unwrap().unwrap().to_string());
    app.type_text(keys[0], "0.25")?;
    // Moving focus must commit the first input without pressing Enter.
    app.type_text(keys[1], "8")?;
    app.submit(keys[1])?;
    app.press_key("escape")?;
    app.press_key("right")?;
    assert_eq!(x(&app), before + 0.25);
    app.press_key("shift+left")?;
    assert_eq!(x(&app), before - 7.75);
    app.press_key("mod+z")?;
    assert_eq!(x(&app), before);
    open(&mut app)?;
    assert_eq!(app.screen().input_text(keys[0])?, Some("0.25"));
    assert_eq!(app.screen().input_text(keys[1])?, Some("8"));
    for (key, value) in keys.into_iter().zip(orig) {
        app.type_text(key, &value)?;
        app.submit(key)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn property_shortcuts_and_auto_gap_round_trip() -> Result<(), String> {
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
    app.type_text("id:Corner radius", "17")?;
    app.submit("id:Corner radius")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("17"));
    app.press("id:layer-5")?;
    app.press_key("ctrl+alt+c")?;
    app.press("id:layer-4")?;
    let x = app.screen().input_text("id:X")?.unwrap().to_owned();
    let original = app
        .screen()
        .input_text("id:Corner radius")?
        .unwrap()
        .to_owned();
    assert_ne!(original, "17");
    app.press_key("ctrl+alt+v")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("17"));
    assert_eq!(app.screen().input_text("id:X")?, Some(x.as_str()));
    app.press_key("ctrl+alt+v")?;
    app.press_key("ctrl+z")?;
    assert_eq!(
        app.screen().input_text("id:Corner radius")?,
        Some(original.as_str())
    );
    app.press_key("mod+a")?;
    app.press_key("alt+h")?;
    let left = |app: &Headless, i| {
        app.screen()
            .layout(&format!("id:object-{i}"))
            .unwrap()
            .unwrap()
            .bounds
            .origin
            .x
            .0
    };
    assert_eq!(left(&app, 4), left(&app, 5));
    app.press_key("mod+z")?;
    assert!(left(&app, 4) < left(&app, 5));
    app.press_key("shift+a")?;
    let gap = app.screen().input_text("id:Gap")?.unwrap().to_owned();
    app.type_text("id:Gap", "Auto")?;
    app.submit("id:Gap")?;
    assert_eq!(app.screen().input_text("id:Gap")?, Some("Auto"));
    app.press("id:Space between")?;
    assert_eq!(app.screen().input_text("id:Gap")?, Some(gap.as_str()));
    app.press("id:Space between")?;
    app.type_text("id:Gap", "-12")?;
    app.submit("id:Gap")?;
    assert_eq!(app.screen().input_text("id:Gap")?, Some("-12"));
    app.press("id:Include strokes")?;
    app.press("id:Align text baseline")?;
    let positions = [left(&app, 4), left(&app, 5)];
    for button in [
        "id:Canvas stacking-0",
        "id:Canvas stacking-0",
        "id:Canvas stacking-1",
    ] {
        app.press(button)?;
        assert_eq!([left(&app, 4), left(&app, 5)], positions);
    }
    app.type_text("id:Gap", "16")?;
    app.submit("id:Gap")?;
    assert_eq!(app.screen().input_text("id:Gap")?, Some("16"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn design_checks_review_cancel_apply_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(200.)))?;
    app.clear("id:Corner radius")?;
    app.type_text("id:Corner radius", "5")?;
    app.submit("id:Corner radius")?;
    app.wait_for("Checks")?;
    let checks = app.screen().layout("id:Design checks")?.unwrap().bounds;
    let zoom = app.screen().layout("id:View zoom")?.unwrap().bounds;
    assert!(checks.size.width.0 > 24.);
    assert!(checks.origin.x.0 + checks.size.width.0 <= zoom.origin.x.0);
    app.press("id:Design checks")?;
    app.press("id:Checks Entire file")?;
    app.wait_for("id:issue-marker-4")?;
    app.press("id:Checks Current page")?;
    assert_eq!(app.screen().count("id:check-Radius-4-None")?, 0);
    let group = app
        .screen()
        .layout("id:Corner radius suggestions")?
        .unwrap()
        .bounds;
    assert_eq!(group.size.height.0, 40.);
    let caret = app
        .screen()
        .layout("id:check-caret-Radius")?
        .unwrap()
        .bounds;
    assert_eq!(
        group.origin.x.0 + group.size.width.0 - caret.origin.x.0 - caret.size.width.0,
        8.
    );
    app.hover("id:Corner radius suggestions")?;
    assert_eq!(
        app.screen()
            .layout("id:Corner radius suggestions")?
            .unwrap()
            .bounds,
        group
    );
    app.press("id:check-caret-Radius")?;
    let finding = "id:check-Radius-4-None";
    app.wait_for(finding)?;
    let bounds = app.screen().layout(finding)?.unwrap().bounds;
    assert_eq!(bounds.size.height.0, 44.);
    assert_eq!(bounds.origin.x.0, group.origin.x.0 + 8.);
    assert_eq!(bounds.size.width.0, group.size.width.0 - 16.);
    app.hover(finding)?;
    assert_eq!(app.screen().layout(finding)?.unwrap().bounds, bounds);
    assert_eq!(
        app.screen()
            .layout("id:check-caret-Radius")?
            .unwrap()
            .bounds,
        caret
    );
    app.press("id:Corner radius suggestions")?;
    assert_eq!(app.screen().count("id:check-Radius-4-None")?, 0);
    assert_eq!(app.screen().count("id:Search checks")?, 0);
    assert_eq!(app.screen().count("id:Style usage")?, 0);
    app.press("id:Checks filters")?;
    app.wait_for("id:Search checks")?;
    app.press("id:Checks Layout")?;
    app.press("id:Checks actions")?;
    app.wait_for("id:Style usage")?;
    app.press("id:Review layout fixes")?;
    app.press("id:Toggle fix 0")?;
    app.press("id:Cancel fixes")?;
    app.press("id:Review layout fixes")?;
    app.press("id:Toggle fix 0")?;
    app.press("id:Apply fixes")?;
    app.press("id:Design")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("6"));
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text("id:Corner radius")?, Some("5"));
    Ok(())
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn dev_mode_inspects_and_copies_live_selection() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(140.), px(205.)))?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(340.), px(205.)))?;
    app.type_text("id:Width", "176")?;
    app.submit("id:Width")?;
    app.press("id:layer-4")?;
    app.press_key("shift+d")?;
    let origin = app.screen().layout("id:object-4")?.unwrap().bounds.origin;
    app.drag_and_hold("id:object-4", point(px(70.), px(0.)), Default::default())?;
    app.drop_held()?;
    assert_eq!(
        app.screen().layout("id:object-4")?.unwrap().bounds.origin,
        origin
    );
    let timeout = std::time::Duration::from_secs(5);
    app.wait_for_within("id:inspect-width", timeout)?;
    app.wait_for("id:inspect-box")?;
    app.wait_for("Audit")?;
    let checks = app.screen().layout("id:Design checks")?.unwrap().bounds;
    let zoom = app.screen().layout("id:View zoom")?.unwrap().bounds;
    assert!(checks.size.width.0 > 24.);
    assert!(checks.origin.x.0 + checks.size.width.0 <= zoom.origin.x.0);
    app.press("id:Design checks")?;
    app.wait_for("id:Page checks")?;
    assert_eq!(app.screen().count("id:Search checks")?, 0);
    assert_eq!(app.screen().count("id:Style usage")?, 0);
    app.press("id:Checks filters")?;
    app.wait_for("id:Search checks")?;
    app.press("id:Checks Layout")?;
    app.press("id:Checks actions")?;
    app.wait_for("id:Style usage")?;
    assert_eq!(app.screen().count("id:Review layout fixes")?, 0);
    app.press("id:Checks All")?;
    app.press("id:Checks Selection")?;
    app.wait_for("id:Checks Current page")?;
    app.press("id:Checks Current page")?;
    assert_eq!(app.screen().count("id:inspect-box")?, 0);
    app.press("id:Inspect plugins")?;
    assert_eq!(app.screen().count("id:Page checks")?, 0);
    app.wait_for("id:Dev plugins")?;
    assert_eq!(app.screen().count("id:Plugin options")?, 0);
    assert_eq!(app.screen().count("id:Dev run file")?, 0);
    app.type_text("id:Search plugins", "missing-example-plugin")?;
    app.wait_for("No results")?;
    app.clear("id:Search plugins")?;
    app.press("id:Plugin filter")?;
    app.press("id:Saved plugins")?;
    app.wait_for("No saved plugins")?;
    app.press("id:Plugin filter")?;
    app.press("id:All plugins")?;
    assert_eq!(app.screen().count("id:inspect-box")?, 0);
    app.press("id:Inspect properties")?;
    app.wait_for("id:inspect-box")?;
    assert!(app.shows("100 × 100"));
    app.press("id:Inspect format")?;
    app.press("id:format-CSS (rem)")?;
    app.press("id:Copy CSS")?;
    assert!(
        app.screen()
            .clipboard()
            .unwrap()
            .contains("width: 6.25rem;")
    );
    app.press_key("escape")?;
    app.press("id:Inspect format")?;
    app.press("id:format-JSON")?;
    app.wait_for("id:Inspect JSON")?;
    app.press("id:Inspect format")?;
    app.press("id:format-CSS")?;
    assert!(app.shows("width: 100px;"));
    app.press("id:inspect-width")?;
    assert_eq!(app.screen().clipboard(), Some("width: 100px;"));
    app.wait_for("id:Editor notice")?;
    // The headless platform records the request without an OS acknowledgement.
    assert!(app.shows("Copy requested"));
    assert!(!app.shows("OK"));
    // Another action remains accessible without first dismissing the feedback.
    app.press("id:inspect-copy-Layout")?;
    let copied = app.screen().clipboard().unwrap().to_string();
    assert!(copied.contains("width: 100px;") && !copied.contains("opacity:"));
    app.press_key("escape")?;
    app.press("id:Inspect colors")?;
    app.press("id:inspect-color-RGB")?;
    app.press("id:inspect-#D9D9D9")?;
    assert_eq!(app.screen().clipboard(), Some("rgb(217 217 217)"));
    app.press_key("escape")?;
    app.press("id:Inspect colors")?;
    app.press("id:inspect-color-Hex")?;
    app.press("id:inspect-List")?;
    app.press("id:layer-5")?;
    app.press("id:inspect-width")?;
    assert_eq!(app.screen().clipboard(), Some("176px"));
    app.press_key("escape")?;
    app.press("id:layer-4")?;
    app.press("id:inspect-width")?;
    assert_eq!(app.screen().clipboard(), Some("100px"));
    app.press_key("escape")?;
    app.press("id:inspect-#D9D9D9")?;
    assert_eq!(app.screen().clipboard(), Some("#D9D9D9"));
    app.press_key("escape")?;
    app.press("id:inspect-Code")?;
    app.press("id:Copy CSS")?;
    assert!(app.screen().clipboard().unwrap().contains("width: 100px;"));
    app.press_key("escape")?;
    app.press("id:inspect-Layer properties")?;
    assert!(app.screen().layout("id:inspect-width")?.is_none());
    app.press("id:inspect-Layer properties")?;
    app.press_key("shift+d")?;
    app.wait_for_within("id:Width", timeout)?;
    Ok(())
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn dev_mode_saves_embedded_original_without_source() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let dir = std::path::PathBuf::from(std::env::var_os("MICRON_PROJECTS_DIR").unwrap());
    let source = dir.join("embedded-inspect.html");
    let target = dir.join("dev-original.png");
    std::fs::write(&source,"<title>Inspect image</title><main><img width='40' height='20' src='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAIAAAB7QOjdAAAAD0lEQVR4nGNgZGJmYWUDAAA/ABYhutRUAAAAAElFTkSuQmCC'></main>").unwrap();
    app.on_pick_paths(vec![source.clone()])?;
    app.press("id:Main menu")?;
    app.press("id:main-2")?;
    app.press("Open project…")?;
    let timeout = std::time::Duration::from_secs(10);
    app.wait_for_within("Inspect image", timeout)?;
    std::fs::remove_file(source).unwrap();
    app.press("id:layer-0")?;
    app.press("id:tool-false-3")?;
    app.press("id:inspect-Layer properties")?;
    app.press("id:inspect-Assets")?;
    app.wait_for_within("2 × 1 · PNG", timeout)?;
    let save = app
        .screen()
        .layout_nodes()
        .into_iter()
        .filter_map(|n| n.test_id)
        .find(|id| id.starts_with("inspect-save-"))
        .unwrap()
        .to_string();
    app.on_pick_save_path(Some(target.clone()))?;
    app.press(&format!("id:{save}"))?;
    app.wait_for_within("Export complete", timeout)?;
    assert_eq!(
        std::fs::read(&target).unwrap(),
        [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 1,
            8, 2, 0, 0, 0, 123, 64, 232, 221, 0, 0, 0, 15, 73, 68, 65, 84, 120, 156, 99, 96, 100,
            98, 102, 97, 101, 3, 0, 0, 63, 0, 22, 33, 186, 212, 84, 0, 0, 0, 0, 73, 69, 78, 68,
            174, 66, 96, 130
        ]
    );
    std::fs::remove_file(target).unwrap();
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn motion_strip_editing() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:tool-false-2")?;
    let edit = |app: &mut Headless, id: &str, value: &str| -> Result<(), String> {
        app.clear(id)?;
        app.type_text(id, value)?;
        app.submit(id)
    };
    app.press("id:Fold timeline")?;
    assert_eq!(app.screen().count("id:time-0")?, 0);
    app.press("id:Fold timeline")?;
    app.press("id:Zoom in timeline")?;
    assert_eq!(app.screen().count("id:time-2000")?, 0);
    app.press("id:Timeline controls")?;
    app.press("id:Pan later")?;
    assert_eq!(app.screen().count("id:time-0")?, 0);
    app.press("id:Fit timeline")?;
    app.press("id:Timeline tracks")?;
    app.press("id:Keyframe track")?;
    app.press("id:Choose track 8")?;
    app.press("id:Keyframe track")?;
    app.press("id:Choose track 11")?;
    for id in [12, 13, 14, 15, 16, 17] {
        app.press("id:Keyframe track")?;
        app.press(&format!("id:Choose track {id}"))?;
    }
    app.press("id:Keyframe track")?;
    app.press("id:Choose track 0")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    edit(&mut app, "id:Opacity", "35")?;
    assert_eq!(app.screen().input_text("id:Opacity")?, Some("35%"));
    assert!(app.shows("1000 ms"));
    assert_eq!(app.screen().count("id:key-0")?, 1);
    assert_eq!(app.screen().count("id:key-1000")?, 1);
    edit(&mut app, "id:Cubic Bezier", "0.42,0,1,1")?;
    assert!(app.shows("Custom"));
    app.press("id:Edit curve")?;
    app.drag(
        "id:curve-handle-0",
        point(px(12.), px(-15.)),
        Default::default(),
    )?;
    assert_ne!(
        app.screen().input_text("id:Cubic Bezier")?,
        Some("0.42, 0, 1, 1")
    );
    app.press("id:Edit curve")?;
    let y = app
        .screen()
        .layout("id:Resize timeline")?
        .unwrap()
        .bounds
        .origin
        .y
        .0;
    app.drag(
        "id:Resize timeline",
        point(px(0.), px(-42.)),
        Default::default(),
    )?;
    assert!(
        app.screen()
            .layout("id:Resize timeline")?
            .unwrap()
            .bounds
            .origin
            .y
            .0
            < y - 30.
    );
    app.press("id:Snap interval")?;
    app.press("id:Snap interval-1")?;
    let center = |id: &str| {
        let b = app.screen().layout(id).unwrap().unwrap().bounds;
        b.origin.x.0 + b.size.width.0 / 2.
    };
    let dx = center("id:time-1200") - center("id:time-1000");
    app.drag("id:key-1000", point(px(dx), px(0.)), Default::default())?;
    assert_eq!(app.screen().count("id:key-1200")?, 1);
    assert!(app.shows("Custom"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().count("id:key-1000")?, 1);
    app.press("id:key-0")?;
    app.hold_keys("shift", true)?;
    app.press("id:key-1000")?;
    app.hold_keys("shift", false)?;
    app.drag("id:key-1000", point(px(dx), px(0.)), Default::default())?;
    assert_eq!(app.screen().count("id:key-200")?, 1);
    assert_eq!(app.screen().count("id:key-1200")?, 1);
    app.hold_keys("ctrl", true)?;
    app.press("id:key-200")?;
    app.hold_keys("ctrl", false)?;
    app.press("Later")?;
    assert_eq!(app.screen().count("id:key-200")?, 1);
    assert_eq!(app.screen().count("id:key-1300")?, 1);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn timeline_units_grid_and_playback_are_explicit_choices() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:tool-false-2")?;
    app.press("id:Timeline controls")?;
    app.press("id:Playback speed")?;
    app.press_key("up")?;
    app.press_key("enter")?;
    assert!(app.shows("0.5×"));
    app.press("id:Timeline properties")?;
    let before = app.screen().layout("id:Timeline panel")?.unwrap().bounds;
    app.press("id:Timeline Units")?;
    assert_eq!(
        before,
        app.screen().layout("id:Timeline panel")?.unwrap().bounds
    );
    app.press("id:Units-1")?;
    app.press("id:Timeline Frame rate")?;
    app.press("id:Frame rate-0")?;
    assert!(app.shows("24 fps"));
    app.press("id:Timeline Frame rate")?;
    app.press("id:Frame rate-1")?;
    assert_eq!(
        app.screen().input_text("id:Panel duration seconds")?,
        Some("60 f")
    );
    app.press("id:Timeline Grid")?;
    app.press("id:Grid-3")?;
    app.press("id:Close timeline properties")?;
    assert!(app.shows("Snap 50ms"));
    app.press("id:Timeline tracks")?;
    app.clear("id:Current time")?;
    app.type_text("id:Current time", "36")?;
    app.submit("id:Current time")?;
    assert!(app.shows("36 f"));
    app.press("id:Timeline properties")?;
    app.press("id:Timeline Units")?;
    app.press("id:Units-0")?;
    app.press_key("escape")?;
    assert!(app.shows("1200 ms"));
    assert!(app.shows("1200ms"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn font_presets_keep_numeric_inputs_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("t")?;
    app.press_at("id:canvas", point(px(160.), px(200.)))?;
    app.type_text("id:inline-text", "Sample")?;
    app.press_key("escape")?;
    let weight = app.screen().layout("id:Font weight")?.unwrap();
    assert!(!weight.clipped && weight.bounds.size.width.0 >= 32.);
    app.press("id:Weight presets")?;
    app.press("id:Weight presets-5")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("600"));
    app.press("id:Main menu")?;
    app.press("id:main-6")?;
    app.press("id:command-Bold")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("400"));
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("600"));
    let original = app.screen().input_text("id:Font size")?.unwrap().to_owned();
    app.press("id:Size presets")?;
    app.press("id:Size presets-9")?;
    assert_eq!(app.screen().input_text("id:Font size")?, Some("24"));
    app.press_key("mod+z")?;
    assert_eq!(
        app.screen().input_text("id:Font size")?,
        Some(original.as_str())
    );
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn draw_text_resizes_wraps_and_aligns() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("t")?;
    app.press_at("id:canvas", point(px(160.), px(200.)))?;
    app.type_text("id:inline-text", "Sample text across lines")?;
    app.press_key("escape")?;
    app.press_key("shift+d")?;
    app.wait_for("id:inspect-type-preview")?;
    assert_eq!(app.screen().count("id:inspect-box")?, 0);
    app.press("id:Copy text")?;
    assert_eq!(app.screen().clipboard(), Some("Sample text across lines"));
    app.press_key("escape")?;
    app.press_key("shift+d")?;
    app.press("id:tool-false-0")?;
    app.press("id:Blend mode")?;
    app.press("Multiply")?;
    assert!(app.shows("Multiply"));
    app.press_key("mod+z")?;
    assert!(app.shows("Pass through"));
    app.press("id:Fixed size")?;
    for (id, value) in [("id:Width", "50"), ("id:Height", "90")] {
        app.clear(id)?;
        app.type_text(id, value)?;
        app.submit(id)?;
    }
    app.press("id:Auto height")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("50"));
    let wrapped = app
        .screen()
        .input_text("id:Height")?
        .unwrap()
        .parse::<f32>()
        .unwrap();
    app.press("id:Auto width")?;
    assert!(
        app.screen()
            .input_text("id:Width")?
            .unwrap()
            .parse::<f32>()
            .unwrap()
            > 50.
    );
    assert!(
        app.screen()
            .input_text("id:Height")?
            .unwrap()
            .parse::<f32>()
            .unwrap()
            < wrapped
    );
    app.press_key("mod+z")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("50"));
    app.press("id:Weight presets")?;
    app.press("id:Weight presets-5")?;
    assert!(app.shows("Semi Bold"));
    app.press("id:Text align Right")?;
    app.press("id:Text align Bottom")?;
    for id in ["id:Line height", "id:Letter spacing"] {
        assert_eq!(app.screen().count(id)?, 1);
    }
    app.press("id:Text settings")?;
    assert_eq!(app.screen().input_text("id:Font weight")?, Some("600"));
    app.press("id:Text settings")?;
    assert_eq!(app.screen().count("id:Paragraph spacing")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn guide_settings_and_motion_effect_bounds() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.height = px(900.);
    config.viewport.width = px(1440.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:Add guide")?;
    app.press("id:Guide settings")?;
    app.clear("id:Grid size")?;
    app.type_text("id:Grid size", "24")?;
    app.submit("id:Grid size")?;
    app.press("id:Close settings")?;
    app.press("id:Guide visibility")?;
    assert_eq!(app.screen().count("id:Grid overlay")?, 0);
    app.press("id:Guide visibility")?;
    app.wait_for("id:Grid overlay")?;
    app.press("id:Guide settings")?;
    assert_eq!(app.screen().input_text("id:Grid size")?, Some("24"));
    app.press("id:Close settings")?;
    app.press("id:Guide type")?;
    app.press("Columns")?;
    app.press("id:Guide settings")?;
    app.wait_for("id:Guide count")?;
    app.wait_for("id:Guide gutter")?;
    app.press("id:Close settings")?;
    app.press("id:Remove guide")?;
    app.wait_for("id:Add guide")?;
    app.press_key("ctrl+z")?;
    app.wait_for("id:Guide type")?;
    app.press("id:tool-false-2")?;
    app.wheel("id:Inspector scroll", point(px(0.), px(750.)))?;
    app.press("Effects")?;
    app.press("Layer blur")?;
    app.wheel("id:Inspector scroll", point(px(0.), px(300.)))?;
    app.press("id:Effect settings")?;
    let panel = app.screen().layout("id:Property settings")?.unwrap().bounds;
    let strip = app.screen().layout("id:Resize timeline")?.unwrap().bounds;
    assert!(panel.origin.y.0 + panel.size.height.0 <= strip.origin.y.0);
    app.wait_for("id:Blur")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn dev_mode_component_handoff_and_navigation() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::InstanceScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.height = px(1200.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+d")?;
    app.wait_for("id:Compare component")?;
    assert!(app.shows("Caption"));
    app.press("id:Explore component behavior")?;
    app.press_key("escape")?;
    app.wait_for("id:Compare component")?;
    app.press("id:Compare component")?;
    assert!(app.shows("No CSS changes"));
    app.press("id:inspect-Component information")?;
    app.press("id:inspect-Recommended code")?;
    app.press("id:Copy React")?;
    assert!(
        app.screen()
            .clipboard()
            .unwrap()
            .contains("width: \"180px\"")
    );
    app.press("id:Code target Vue")?;
    app.press("id:Copy Vue")?;
    assert!(app.screen().clipboard().unwrap().contains("<script setup"));
    app.press("id:Code target Tailwind")?;
    app.press("id:Copy Tailwind")?;
    assert!(app.screen().clipboard().unwrap().contains("w-[180px]"));
    app.press_key("escape")?;
    app.press("id:Inspect main component")?;
    app.wait_for("id:inspect-Component information")?;
    assert_eq!(app.screen().count("id:Compare component")?, 0);
    app.wait_for("id:Inspect properties")?;
    Ok(())
}

#[nsh_core::prelude::component]
fn DevAssetScene() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        doc.layers[3].kind = 1;
        doc.layers[0].parent = Some(3);
        doc.layers[3].target = Some(1);
        doc.selection = vec![3];
        (doc, catalog)
    }))
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn dev_mode_inspects_interactions_and_nested_assets() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<DevAssetScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.height = px(1200.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+d")?;
    let check_caret = |app: &Headless, title: &str| -> Result<(), String> {
        let header = app
            .screen()
            .layout(&format!("id:inspect-{title}"))?
            .unwrap()
            .bounds;
        let caret = app
            .screen()
            .layout(&format!("id:inspect-caret-{title}"))?
            .unwrap()
            .bounds;
        assert_eq!(
            caret.origin.x + caret.size.width,
            header.origin.x + header.size.width
        );
        Ok(())
    };
    check_caret(&app, "Layer properties")?;
    app.press("id:inspect-caret-Layer properties")?;
    check_caret(&app, "Layer properties")?;
    app.wait_for("id:inspect-destination")?;
    check_caret(&app, "Interactions")?;
    app.press("id:inspect-Interactions")?;
    assert_eq!(app.screen().count("id:inspect-destination")?, 0);
    check_caret(&app, "Assets")?;
    app.press("id:inspect-caret-Assets")?;
    check_caret(&app, "Assets")?;
    app.press("id:inspect-asset-0")?;
    app.wait_for("id:inspect-Component information")?;
    check_caret(&app, "Component information")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn variable_collections_start_empty_and_scope_groups() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::EmptyVariables>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("Variables")?;
    for id in [
        "Variable collection",
        "Toggle variable groups",
        "var-group-Radius",
        "Variable theme actions",
    ] {
        assert_eq!(app.screen().count(&format!("id:{id}"))?, 0);
    }
    app.press("id:Create collection")?;
    app.type_text("id:Collection input", "Brand")?;
    app.submit("id:Collection input")?;
    app.wait_for("id:Collection name")?;
    assert_eq!(app.screen().count("id:Toggle variable groups")?, 0);
    app.press("id:Rename collection")?;
    app.press("id:Delete empty collection")?;
    assert_eq!(app.screen().count("id:Variable collection")?, 0);
    app.press_key("mod+z")?;
    app.wait_for("id:Collection name")?;
    app.press("id:Variable type")?;
    app.press("id:New variable Stroke")?;
    app.wait_for("id:var-group-Stroke")?;
    assert_eq!(app.screen().count("id:var-group-Radius")?, 0);
    app.press("id:Create collection")?;
    app.type_text("id:Collection input", "Layout")?;
    app.press("id:Save collection")?;
    assert_eq!(app.screen().count("id:var-group-Stroke")?, 0);
    app.press("id:Add variable")?;
    app.wait_for("id:var-group-Radius")?;
    app.press("id:Collection Brand")?;
    app.wait_for("id:var-group-Stroke")?;
    app.press("id:Rename collection")?;
    app.clear("id:Collection input")?;
    app.type_text("id:Collection input", "Style")?;
    app.submit("id:Collection input")?;
    app.press("id:Collection Layout")?;
    app.wait_for("id:Collection Style")?;
    app.press_key("mod+z")?;
    app.wait_for("id:Collection Brand")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn motion_clock_and_playhead_keep_exact_offsets() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.width = px(1440.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:layer-1")?;
    app.press("id:tool-false-2")?;
    let bounds = |app: &Headless, id: &str| {
        app.screen()
            .layout(&format!("id:{id}"))
            .unwrap()
            .unwrap()
            .bounds
    };
    let center = |app: &Headless, id: &str| {
        let b = bounds(app, id);
        b.origin.x.0 + b.size.width.0 * 0.5
    };
    let clock = bounds(&app, "Timeline clock");
    assert_eq!((clock.size.width.0, clock.size.height.0), (116., 24.));
    assert_eq!(
        bounds(&app, "Timeline properties").origin.x.0,
        clock.origin.x.0 + 92.
    );
    assert_eq!(center(&app, "Auto key") - center(&app, "Play motion"), 28.);
    let zero = center(&app, "time-0");
    assert!((zero - bounds(&app, "Motion ruler").origin.x.0 - 18.).abs() < 1.);
    assert!((center(&app, "Playhead handle") - zero).abs() < 1.);
    let cell = bounds(&app, "time-1000");
    app.press_at("id:time-1000", point(px(cell.size.width.0 * 0.75), px(26.)))?;
    let expected = cell.origin.x.0 + 0.75 * cell.size.width.0;
    let actual = center(&app, "Playhead handle");
    assert!(
        (actual - expected).abs() < 1.5,
        "{actual} vs {expected}, {cell:?}"
    );
    app.press("id:time-0")?;
    assert_eq!(app.screen().count("id:Recording bar")?, 0);
    app.press("id:Auto key")?;
    app.wait_for("id:Recording bar")?;
    assert_eq!(app.screen().count("id:key-0")?, 0);
    app.press("id:Auto key")?;
    assert_eq!(app.screen().count("id:Recording bar")?, 0);
    for value in ["00:01:037", "bad time"] {
        app.clear("id:Current time")?;
        app.type_text("id:Current time", value)?;
        app.submit("id:Current time")?;
        assert_eq!(
            app.screen().input_text("id:Current time")?,
            Some("00:01:037")
        );
    }
    let dx = center(&app, "time-1200") - center(&app, "time-1000");
    app.drag(
        "id:Playhead handle",
        point(px(dx), px(0.)),
        Default::default(),
    )?;
    let value = app
        .screen()
        .input_text("id:Current time")?
        .unwrap()
        .to_string();
    let ms = value.rsplit(':').next().unwrap().parse::<i32>().unwrap();
    assert!(
        value.starts_with("00:01:") && (ms - 237).abs() < 5,
        "{value}"
    );
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn layout_edge_shortcuts_and_drag_undo() -> Result<(), String> {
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
    app.press_key("mod+a")?;
    app.press_key("shift+a")?;
    let width = |app: &Headless| {
        app.screen()
            .input_text("id:Width")
            .unwrap()
            .unwrap()
            .to_owned()
    };
    let hug = width(&app);
    let edge = "id:resize-6-1-0";
    assert!(app.screen().layout(edge)?.unwrap().bounds.size.height.0 > 12.);
    app.drag(edge, point(px(60.), px(0.)), Default::default())?;
    let fixed = width(&app);
    assert_ne!(fixed, hug);
    app.press(edge)?;
    app.press(edge)?;
    assert_eq!(width(&app), hug);
    app.press_key("mod+z")?;
    assert_eq!(width(&app), fixed);
    app.press("id:layer-4")?;
    let child = width(&app);
    app.hold_keys("alt", true)?;
    app.press("id:resize-4-1-0")?;
    app.press("id:resize-4-1-0")?;
    app.hold_keys("alt", false)?;
    assert_ne!(width(&app), child);
    app.press_key("mod+z")?;
    assert_eq!(width(&app), child);
    app.drag(
        "id:resize-4-1-0",
        point(px(60.), px(0.)),
        Default::default(),
    )?;
    assert_eq!(width(&app), "160");
    app.press("id:layer-6")?;
    app.type_text("id:Width", "420")?;
    app.submit("id:Width")?;
    app.press("id:layer-4")?;
    assert_eq!(width(&app), "250");
    app.press("id:Absolute position")?;
    assert_eq!(app.screen().count("id:Width sizing")?, 0);
    app.press_key("mod+z")?;
    app.wait_for("id:Width sizing")?;
    app.type_text("id:Width", "123.625")?;
    app.submit("id:Width")?;
    app.press("id:layer-6")?;
    app.type_text("id:Width", "480")?;
    app.submit("id:Width")?;
    app.press("id:layer-4")?;
    assert_eq!(width(&app), "123.625");
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn alignment_keys_stay_inside_the_focused_layout_box() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.height = px(1350.);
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
    app.type_text("id:Width", "490")?;
    app.submit("id:Width")?;
    app.type_text("id:Height", "180")?;
    app.submit("id:Height")?;
    let origin = |app: &Headless| {
        app.screen()
            .layout("id:object-4")
            .unwrap()
            .unwrap()
            .bounds
            .origin
    };
    app.press("id:alignment-0")?;
    let start = origin(&app);
    app.press_key("right")?;
    assert_eq!(origin(&app).x.0 - start.x.0, 110.);
    app.press_key("d")?;
    assert_eq!(origin(&app).x.0 - start.x.0, 220.);
    app.press_key("s")?;
    assert_eq!(origin(&app).y.0 - start.y.0, 80.);
    app.press_key("w")?;
    app.press_key("a")?;
    assert_eq!(origin(&app), start);
    app.press_key("x")?;
    assert_eq!(app.screen().input_text("id:Gap")?, Some("Auto"));
    app.press_key("x")?;
    app.press_key("b")?;
    app.press("id:layer-4")?;
    app.press_key("s")?;
    assert_eq!(app.screen().count("id:alignment-0")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn grid_track_controls() -> Result<(), String> {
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
    app.press("id:Grid")?;
    app.type_text("id:Column tracks", "80px Auto 2fr")?;
    app.press_key("enter")?;
    assert_eq!(app.screen().input_text("id:Columns")?, Some("3"));
    assert_eq!(
        app.screen().input_text("id:Column tracks")?,
        Some("80px 1fr 2fr")
    );
    app.type_text("id:Columns", "2")?;
    app.submit("id:Columns")?;
    assert_eq!(app.screen().input_text("id:Columns")?, Some("2"));
    assert_eq!(
        app.screen().input_text("id:Column tracks")?,
        Some("80px 1fr")
    );
    app.type_text("id:Columns", "4")?;
    app.submit("id:Columns")?;
    assert_eq!(
        app.screen().input_text("id:Column tracks")?,
        Some("80px 1fr 2fr 1fr")
    );
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn responsive_presets_and_flow_drag() -> Result<(), String> {
    use nsh_testing::{TouchAction, TouchPointer};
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
    let width = app.screen().input_text("id:Width")?.unwrap().to_owned();
    let heading = app.screen().layout("id:Responsive layout")?.unwrap().bounds;
    assert_eq!(heading.size.height.0, 24.);
    let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
    for axis in ["Width", "Height"] {
        let input = bounds(&format!("id:{axis}"));
        let mode = bounds(&format!("id:{axis} sizing"));
        assert!(input.size.width.0 >= 40., "{axis} {input:?}");
        assert!(input.origin.x.0 + input.size.width.0 <= mode.origin.x.0 + 1.);
    }
    for id in [
        "id:Individual padding",
        "id:Canvas stacking",
        "id:Space between",
        "id:Include strokes",
        "id:Clip content",
    ] {
        let b = bounds(id);
        assert!((b.origin.x.0 - heading.origin.x.0).abs() <= 1.);
        assert!(
            (b.size.width.0 - heading.size.width.0).abs() <= 1.,
            "{id} {b:?} vs {heading:?}"
        );
    }
    app.press("id:Individual padding")?;
    app.wait_for("id:Padding top")?;
    app.wait_for("id:Padding right")?;
    app.press("id:Individual padding")?;
    app.wait_for("id:Padding")?;
    let caret = app
        .screen()
        .layout("id:fold-Responsive layout")?
        .unwrap()
        .bounds;
    assert_eq!(
        caret.origin.x.0 + caret.size.width.0,
        heading.origin.x.0 + heading.size.width.0
    );
    app.press("id:Responsive layout")?;
    for device in ["Phone", "Tablet", "Desktop"] {
        app.wait_for(&format!("id:responsive-{device}"))?;
    }
    app.press("id:preset-Phone")?;
    assert!(app.shows("iPhone 14 Plus"));
    assert_eq!(app.screen().input_text("id:Width")?, Some(width.as_str()));
    app.press("id:Responsive layout")?;
    app.press("id:layer-4")?;
    let tick = |app: &mut Headless, a| app.touch(&[TouchPointer::new(1, vec![a])]);
    tick(
        &mut app,
        TouchAction::Down {
            target: "id:object-4".into(),
            position: Some(point(px(20.), px(20.))),
        },
    )?;
    tick(
        &mut app,
        TouchAction::Move {
            position: point(px(60.), px(20.)),
        },
    )?;
    assert_eq!(app.screen().count("id:Flow insertion")?, 1);
    tick(&mut app, TouchAction::Cancel)?;
    assert_eq!(app.screen().count("id:Flow insertion")?, 0);
    app.hold_keys("ctrl", true)?;
    app.drag("id:object-4", point(px(0.), px(140.)), Default::default())?;
    app.hold_keys("ctrl", false)?;
    assert_eq!(app.screen().count("id:Width sizing")?, 0);
    app.press_key("mod+z")?;
    app.wait_for("id:Width sizing")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn font_library_and_project_replacement() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.viewport.width = px(390.);
    config.viewport.height = px(900.);
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    let browse = app.screen().layout("id:Browse statuses")?.unwrap().bounds;
    let edit = app.screen().layout("id:Edit statuses")?.unwrap().bounds;
    let page = app.screen().layout("id:Page section")?.unwrap().bounds;
    assert_eq!(browse.size.height.0, 24.);
    assert_eq!(browse.origin.x.0 - page.origin.x.0, 16.);
    assert_eq!(
        edit.origin.x.0 - browse.origin.x.0 - browse.size.width.0,
        8.
    );
    assert!((edit.size.width.0 - browse.size.width.0).abs() <= 1.);
    app.press_key("t")?;
    app.press_at("id:canvas", point(px(160.), px(200.)))?;
    app.type_text("id:inline-text", "Sample")?;
    app.press_key("escape")?;

    app.press("id:Font family")?;
    app.type_text("id:Search fonts", "Lato")?;
    app.press("id:favorite-Lato")?;
    app.press("id:fonts-1")?;
    app.press("id:Font family-7")?;
    app.press("id:Type details")?;
    app.press("id:Small caps")?;
    app.press("id:Kerning")?;
    app.press("id:Bullets")?;
    app.press("id:Type details")?;
    let fonts = app.screen().layout("id:Project fonts")?.unwrap().bounds;
    assert_eq!(fonts.size.height.0, 40.);
    app.press("id:Project fonts")?;
    let font = app.screen().layout("id:dependency-Lato")?.unwrap().bounds;
    assert_eq!(font.size.height.0, 24.);
    assert_eq!(font.origin.x, fonts.origin.x);
    let caret = app
        .screen()
        .layout("id:fold-Project fonts")?
        .unwrap()
        .bounds;
    assert_eq!(
        caret.origin.x.0 + caret.size.width.0,
        fonts.origin.x.0 + fonts.size.width.0
    );
    app.press("id:dependency-Lato")?;
    let option = app.screen().layout("id:Font family-0")?.unwrap().bounds;
    assert_eq!(option.size.height.0, 32.);
    let panel = app
        .screen()
        .layout("id:Project font popover")?
        .unwrap()
        .bounds;
    assert_eq!(panel.size.width.0, 240.);
    assert!(panel.origin.x.0 >= 8. && panel.origin.x.0 + panel.size.width.0 <= 382.);
    app.press("id:fonts-1")?;
    app.wait_for("id:Font family-7")?;
    app.press("id:fonts-0")?;
    app.type_text("id:Search fonts", "Inter")?;
    app.press("id:Font family-0")?;
    app.wait_for("id:Replace across pages")?;
    let confirm = app
        .screen()
        .layout("id:Replace across pages")?
        .unwrap()
        .bounds;
    assert!(
        confirm.origin.y.0 + confirm.size.height.0 <= panel.origin.y.0 + panel.size.height.0,
        "{confirm:?} {panel:?}"
    );
    app.press("id:Close font replacement")?;
    app.wait_for("id:dependency-Lato")?;
    assert_eq!(app.screen().count("id:Search fonts")?, 0);
    app.set_viewport(nsh_core::geometry::Size::new(px(1200.), px(900.)))?;
    app.press("id:dependency-Lato")?;
    let panel = app
        .screen()
        .layout("id:Project font popover")?
        .unwrap()
        .bounds;
    let fonts = app.screen().layout("id:Project fonts")?.unwrap().bounds;
    assert!(panel.origin.x.0 + panel.size.width.0 <= fonts.origin.x.0);
    app.press("id:Replace across pages")?;
    app.wait_for("id:dependency-Lato")?;
    app.wait_for("id:Project font popover")?;
    app.press("id:Font family-0")?;
    app.press("id:Replace across pages")?;
    assert_eq!(app.screen().count("id:Project font popover")?, 0);
    app.wait_for("id:dependency-Inter")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn behaviour_controls_and_session_reset() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.drag("id:canvas", point(px(220.), px(90.)), Default::default())?;
    app.press("id:Prototype")?;
    app.press("id:Choose behaviour")?;
    assert_eq!(app.screen().count("id:Remove behaviour")?, 0);
    app.press("id:behaviour-Input")?;
    app.press("id:Choose behaviour")?;
    app.wait_for("id:Remove behaviour")?;
    app.press("id:Remove behaviour")?;
    app.press("id:Choose behaviour")?;
    assert_eq!(app.screen().count("id:Remove behaviour")?, 0);
    app.press("id:behaviour-Input")?;
    app.press_key("alt+mod+enter")?;
    app.wait_for("id:input-4")?;
    app.type_text("id:input-4", "Test 文字")?;
    assert_eq!(app.screen().input_text("id:input-4")?, Some("Test 文字"));
    app.press("Exit preview")?;
    app.press_key("alt+mod+enter")?;
    app.wait_for("id:input-4")?;
    assert_eq!(app.screen().input_text("id:input-4")?, Some(""));
    app.press("Exit preview")?;
    for kind in [
        "Button",
        "Checkbox",
        "Switch",
        "Radio",
        "Slider",
        "Tabs",
        "Select",
        "Dialog",
        "Tooltip",
        "Accordion",
        "Scroll area",
    ] {
        app.press("id:Prototype")?;
        app.press("id:Choose behaviour")?;
        app.press(&format!("id:behaviour-{kind}"))?;
        if matches!(kind, "Tabs" | "Select" | "Accordion" | "Scroll area") {
            let key = "id:Child names (comma separated)";
            app.type_text(key, "One, Two")?;
            app.submit(key)?;
        }
        app.press_key("alt+mod+enter")?;
        app.wait_for("id:control-4")?;
        match kind {
            "Tabs" => app.press("id:tab-4-1")?,
            "Accordion" => app.press("id:accordion-4-0")?,
            "Slider" => app.drag("id:control-4", point(px(40.), px(0.)), Default::default())?,
            "Scroll area" => {}
            _ => app.press("id:activate-4")?,
        }
        if kind == "Select" {
            app.press("id:option-4-1")?
        }
        if kind == "Dialog" {
            app.wait_for("id:Close dialog")?;
            app.press_key("escape")?
        }
        app.press("Exit preview")?;
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn motion_dynamics_and_formats() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:tool-false-2")?;
    app.press("id:Toggle keyframe")?;
    app.press("id:Timeline tracks")?;
    app.press("id:Motion formats")?;
    for title in ["GIF", "Lottie JSON", "dotLottie", "MP4", "WebM"] {
        app.wait_for(&format!("id:{title}"))?
    }
    app.press("id:Motion formats")?;
    app.press("id:Motion settings")?;
    app.press("id:Reduce motion in preview")?;
    app.press("id:Ease all tracks")?;
    app.clear("id:Stiffness")?;
    app.type_text("id:Stiffness", "220")?;
    app.press("id:Apply spring")?;
    app.press("id:+100 ms")?;
    app.press_key("mod+z")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn position_constraint_geometry_and_mixed_pins() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.height = px(1000.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    for x in [140., 380.] {
        app.press_key("r")?;
        app.press_at("id:canvas", point(px(x), px(240.)))?;
    }
    app.press_key("mod+a")?;
    app.press_key("alt+mod+g")?;
    app.press("id:layer-4")?;
    app.wait_for("id:constraint-map")?;
    let bounds = |id: &str| {
        let item = app.screen().layout(&format!("id:{id}")).unwrap().unwrap();
        assert!(!item.clipped, "{id}");
        item.bounds
    };
    let x = bounds("Horizontal constraint");
    let y = bounds("Vertical constraint");
    let map = bounds("constraint-map");
    let center = bounds("constraint-center");
    assert_eq!(
        (x.size.height.0, y.size.height.0, map.size.height.0),
        (24., 24., 56.)
    );
    assert_eq!(x.origin.y, map.origin.y);
    assert_eq!(y.origin.y.0 - x.origin.y.0, 32.);
    assert!((map.size.width.0 - x.size.width.0).abs() <= 1.);
    assert!((map.origin.x.0 - x.origin.x.0 - x.size.width.0 - 8.).abs() <= 1.);
    assert_eq!(center.size.height.0, 24.);
    assert_eq!(center.origin.y.0 - map.origin.y.0, 16.);
    app.press("id:Horizontal constraint")?;
    app.press("id:constraint-0-4")?;
    app.press("id:Vertical constraint")?;
    app.press("id:constraint-1-4")?;
    app.wait_for("Scale")?;
    app.press_key("mod+a")?;
    app.wait_for("Mixed")?;
    app.press("id:constraint-pin-0-1")?;
    app.press("id:constraint-pin-1-0")?;
    assert!(!app.shows("Mixed"));
    app.press_key("mod+z")?;
    app.wait_for("Mixed")?;
    app.press("id:constraint-center")?;
    assert!(!app.shows("Mixed"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn compact_workspace_navigation_and_selection_rulers() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.width = px(1040.);
    config.viewport.height = px(900.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:compact-modes")?;
    app.press("id:tool-false-3")?;
    app.wait_for("id:tool-true-23")?;
    app.press("id:tool-false-1")?;
    app.press("id:View zoom")?;
    app.press("id:Compact navigation")?;
    assert_eq!(
        app.screen()
            .layout("id:rail-0")?
            .unwrap()
            .bounds
            .size
            .width
            .0,
        40.
    );
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(180.), px(200.)))?;
    app.wait_for("id:position-section")?;
    assert!(
        app.screen()
            .layout("id:position-section")?
            .unwrap()
            .bounds
            .size
            .height
            .0
            <= 140.
    );
    app.press_key("shift+r")?;
    app.wait_for("id:ruler-x")?;
    app.wait_for("id:ruler-y")?;
    let start = app
        .screen()
        .layout("id:ruler-x")?
        .unwrap()
        .bounds
        .origin
        .x
        .0;
    let obj = app.screen().layout("id:object-4")?.unwrap().bounds;
    app.drag("id:object-4", point(px(24.), px(0.)), Default::default())?;
    let end = app
        .screen()
        .layout("id:ruler-x")?
        .unwrap()
        .bounds
        .origin
        .x
        .0;
    let moved = app.screen().layout("id:object-4")?.unwrap().bounds;
    assert_eq!(end - start, 24., "{start} {end} {obj:?} {moved:?}");
    app.press_key("shift+r")?;
    assert_eq!(app.screen().count("id:ruler-x")?, 0);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn compact_workspace_local_tabs_save_switch_and_reopen() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.width = px(1440.);
    config.viewport.height = px(900.);
    let mut app = Headless::start(config).unwrap();
    let timeout = std::time::Duration::from_secs(12);
    app.first_render()?;
    app.press("id:View zoom")?;
    app.press("id:File tabs")?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(190.), px(210.)))?;
    app.wait_for("id:object-4")?;
    app.press("id:file-new")?;
    app.wait_for_within("id:file-tab-0", timeout)?;
    app.press("id:file-tab-0")?;
    app.wait_for_within("id:object-4", timeout)?;
    let bounds = app.screen().layout("id:object-4")?.unwrap().bounds;
    assert_eq!(bounds.size.width.0, 100.);
    app.press("id:file-close-1")?;
    app.press("id:file-reopen")?;
    app.wait_for_within("id:file-close-0", timeout)?;
    assert_eq!(app.screen().count("id:object-4")?, 0);
    app.press("id:file-close-current")?;
    app.wait_for_within("id:object-4", timeout)?;
    app.wait_for("id:file-reopen")?;
    assert_eq!(app.screen().count("id:file-tab-1")?, 0);
    Ok(())
}

#[nsh_core::prelude::component]
fn NestedInspectorScene() -> impl nsh_core::prelude::IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = crate::scene();
        doc.layers[3].kind = 1;
        for _ in 0..5 {
            let mut instance = doc.layers[0].clone();
            instance.instance = true;
            instance.source = Some(0);
            instance.parent = Some(3);
            doc.layers.push(instance);
        }
        doc.order = vec![3, 4, 5, 6, 7, 8, 2, 1, 0];
        doc.selection = vec![3];
        (doc, catalog)
    }))
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn nested_inspector_disclosures() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<NestedInspectorScene>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.height = px(1200.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.wait_for("id:More nested instances")?;
    for expected in [4, 5, 4] {
        let mut visible = 0;
        for id in 4..=8 {
            visible += app.screen().count(&format!("id:nested-instance-{id}"))?;
        }
        assert_eq!(visible, expected);
        app.press("id:More nested instances")?;
    }
    app.press("id:Nested instances")?;
    assert_eq!(app.screen().count("id:More nested instances")?, 0);
    app.press("id:Nested instances")?;
    app.wait_for("id:More nested instances")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn motion_rotation_preserves_full_turns() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:tool-false-2")?;
    app.press("id:Auto key")?;
    app.press("id:time-1000")?;
    app.clear("id:Rotation")?;
    app.type_text("id:Rotation", "720")?;
    app.submit("id:Rotation")?;
    app.press("id:time-0")?;
    assert_eq!(app.screen().input_text("id:Rotation")?, Some("0°"));
    app.press("id:time-1000")?;
    assert_eq!(app.screen().input_text("id:Rotation")?, Some("720°"));
    Ok(())
}
