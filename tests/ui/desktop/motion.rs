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
        app.press("id:Canvas stacking")?;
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
    app.press("id:Inspect plugins")?;
    app.wait_for("id:Dev plugins")?;
    app.press("id:Plugin options")?;
    app.wait_for("id:Dev run file")?;
    app.press("id:Plugin options")?;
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
    app.press("id:inspect-Layer properties")?;
    app.wait_for("id:inspect-destination")?;
    app.press("id:inspect-Interactions")?;
    assert_eq!(app.screen().count("id:inspect-destination")?, 0);
    app.press("id:inspect-Assets")?;
    app.press("id:inspect-asset-0")?;
    app.wait_for("id:inspect-Component information")?;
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
