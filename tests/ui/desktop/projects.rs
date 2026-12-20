use super::*;
// Run with the isolated projects and settings directories from scripts/test-ui.sh.
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn menu_files_and_wheel_zoom() -> Result<(), String> {
    let dir = std::path::PathBuf::from(std::env::var_os("MICRON_PROJECTS_DIR").unwrap())
        .join(format!("dialogs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let menu = |app: &mut Headless, label: &str| -> Result<(), String> {
        let n = app.screen().file_requests().len();
        app.press("id:Main menu")?;
        app.press("id:main-2")?;
        app.press(label)?;
        assert_eq!(app.screen().file_requests().len(), n + 1, "{label}");
        Ok(())
    };
    app.on_pick_save_path(None)?;
    menu(&mut app, "Save project as…")?;
    app.on_pick_paths(vec![])?;
    menu(&mut app, "Open project…")?;
    for (label, ext, signature) in [
        ("Save project as…", "micron", b"PK\x03\x04".as_slice()),
        ("Export PNG", "png", b"\x89PNG"),
        ("Export JPEG", "jpeg", b"\xff\xd8"),
        ("Export SVG", "svg", b"<svg"),
        ("Export HTML", "html", b"<!doctype html>"),
        ("Export PDF", "pdf", b"%PDF"),
    ] {
        let path = dir.join(format!("saved.{ext}"));
        assert!(!path.exists());
        app.on_pick_save_path(Some(path.clone()))?;
        menu(&mut app, label)?;
        app.wait_for_within(
            if ext == "micron" {
                "Project saved"
            } else {
                "Export complete"
            },
            std::time::Duration::from_secs(15),
        )?;
        assert!(
            std::fs::read(&path).unwrap().starts_with(signature),
            "{ext}"
        );
        std::fs::remove_file(path).unwrap();
        app.press_key("escape")?;
    }
    for action in ["Save PNG…", "Save SVG…", "Save HTML…", "Save project as…"] {
        app.press("Share")?;
        let id = format!("id:{action}");
        let layout = app.screen().layout(&id)?.unwrap();
        assert!(!layout.clipped, "{action}");
        let n = app.screen().file_requests().len();
        app.on_pick_save_path(None)?;
        app.press(&id)?;
        assert_eq!(app.screen().file_requests().len(), n + 1, "{action}");
        app.press_key("escape")?;
    }
    std::fs::remove_dir(dir).unwrap();
    let stable = |a: &Headless| {
        [
            "id:canvas",
            "id:canvas-toolbar",
            "id:tool-true-4",
            "id:object-0",
        ]
        .map(|s| a.screen().id(s).unwrap())
    };
    let before = stable(&app);
    app.press_key("t")?;
    // Keep the edited line inside the viewport at 231% around the wheel focus.
    let canvas = app.screen().layout("id:canvas")?.unwrap().bounds;
    let y = canvas.size.height.0 / 3.;
    app.press_at("id:canvas", point(px(300.), px(y)))?;
    app.type_text("id:inline-text", "Selection test")?;
    app.press_key("ctrl+a")?;
    assert_eq!(before, stable(&app));
    let input = app.screen().id("id:inline-text")?;
    let layout = app.screen().layout("id:canvas-toolbar")?;
    app.hold_keys("ctrl", true)?;
    for (step, dy) in [-36., -42., -48., -60., 60., 48., 42., 36.]
        .into_iter()
        .cycle()
        .take(32)
        .enumerate()
    {
        app.wheel("id:canvas", point(px(0.), px(dy)))?;
        if step == 3 {
            assert!(app.shows("231%"));
            let line = app.screen().layout("id:inline-text")?.unwrap().bounds;
            let center = canvas.size.height.0 * 0.5;
            let expected = canvas.origin.y.0 + center + (y - center) * (186_f32 * 0.0045).exp();
            assert!((line.origin.y.0 - expected).abs() < 2.);
        }
        assert_eq!(
            before[..3],
            ["id:canvas", "id:canvas-toolbar", "id:tool-true-4"]
                .map(|s| app.screen().id(s).unwrap())
        );
        assert_eq!(input, app.screen().id("id:inline-text")?);
        assert_eq!(layout, app.screen().layout("id:canvas-toolbar")?);
        assert_eq!(
            app.screen().input_text("id:inline-text")?,
            Some("Selection test")
        );
    }
    app.hold_keys("ctrl", false)?;
    let start = app
        .screen()
        .layout("id:inline-text")?
        .unwrap()
        .bounds
        .origin;
    for (dx, dy) in [(160., 0.), (0., 140.), (-160., 0.), (0., -140.)] {
        app.wheel("id:canvas", point(px(dx), px(dy)))?;
        assert_eq!(input, app.screen().id("id:inline-text")?);
    }
    let end = app
        .screen()
        .layout("id:inline-text")?
        .unwrap()
        .bounds
        .origin;
    assert!((end.x.0 - start.x.0).abs() < 1. && (end.y.0 - start.y.0).abs() < 1.);
    app.press_key("ctrl+a")?;
    app.type_text("id:inline-text", "Micron 中文")?;
    assert_eq!(
        app.screen().input_text("id:inline-text")?,
        Some("Micron 中文")
    );
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn path_type_and_flatten_undo_as_single_edits() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("o")?;
    app.press_at("id:canvas", point(px(140.), px(200.)))?;
    app.press("id:More")?;
    app.press("id:Flatten")?;
    assert!(app.screen().count("Flatten")? > 0);
    assert_eq!(app.screen().count("id:Flatten")?, 0);
    app.press_key("ctrl+z")?;
    app.press_key("t")?;
    app.press_at("id:canvas", point(px(360.), px(250.)))?;
    app.press_key("escape")?;
    app.press_key("ctrl+a")?;
    app.wait_for("id:Apply path text")?;
    app.press("id:tool-menu-4")?;
    app.press("Text on path")?;
    assert_eq!(app.screen().count("id:layer-6")?, 1);
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().count("id:layer-6")?, 0);
    assert_eq!(app.screen().count("id:layer-5")?, 1);
    app.press_key("ctrl+a")?;
    app.press("id:Reverse direction")?;
    app.press("id:Baseline-1")?;
    app.press("id:Apply path text")?;
    app.wait_for("id:layer-6")?;
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().count("id:layer-6")?, 0);
    Ok(())
}
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn drag_keeps_lower_layer_behind_front_sibling() -> Result<(), String> {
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
    let order = |app: &Headless| {
        app.screen()
            .layout_nodes()
            .into_iter()
            .filter_map(|n| n.test_id)
            .filter(|s| s.starts_with("object-"))
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
    };
    let initial = order(&app);
    assert_eq!(initial, ["object-4", "object-5"]);
    let presented = presentation(&mut app, 4);
    let origin = |app: &Headless| presented(app, "id:object-4").origin.x.0;
    app.press_key("shift+d")?;
    app.drag_and_hold("id:layer-4", point(px(0.), px(-32.)), Default::default())?;
    app.drop_held()?;
    assert_eq!(order(&app), initial, "inspection reordered siblings");
    app.press_key("shift+d")?;
    app.drag_and_hold("id:layer-4", point(px(0.), px(-32.)), Default::default())?;
    app.drop_held()?;
    assert_eq!(order(&app), ["object-5", "object-4"]);
    app.press_key("mod+z")?;
    assert_eq!(order(&app), initial);
    let start = origin(&app);
    app.drag_and_hold("id:object-4", point(px(150.), px(0.)), Default::default())?;
    assert!((origin(&app) - start - 150.).abs() < 6.);
    assert_eq!(order(&app), initial, "drag changed native sibling order");
    let preview_x = origin(&app);
    app.drop_held()?;
    assert_eq!(origin(&app), preview_x, "drop jumped from preview position");
    assert_eq!(order(&app), initial);
    app.press_key("mod+z")?;
    assert_eq!(origin(&app), start);
    assert_eq!(order(&app), initial);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn import_html_then_export_its_wrapped_text() -> Result<(), String> {
    let dir = std::path::PathBuf::from(std::env::var_os("MICRON_PROJECTS_DIR").unwrap());
    let source = dir.join("Sample.HTM");
    let output = dir.join("result.html");
    let markup = "<title>Card page</title><style>:root{--brand:#abc;--accent:var(--brand)}.card {width:160px; padding:12px; background:var(--accent);animation:fade 1s linear both}@keyframes fade{from{opacity:0}to{opacity:1}}</style><section class=card>Wrapped editable text in the card</section>";
    std::fs::write(&source, markup).unwrap();
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.viewport.height = px(1400.);
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.on_pick_paths(vec![source.clone()])?;
    app.press("id:Main menu")?;
    app.press("id:main-2")?;
    app.press("Open project…")?;
    app.wait_for_within("Card page", std::time::Duration::from_secs(10))?;
    app.on_pick_save_path(Some(output.clone()))?;
    app.press("Share")?;
    app.press("id:Save HTML…")?;
    app.wait_for_within("Export complete", std::time::Duration::from_secs(10))?;
    let result = std::fs::read_to_string(output).unwrap();
    assert!(result.contains("#AABBCC") && result.matches("<text ").count() >= 2);
    assert_eq!(std::fs::read_to_string(source).unwrap(), markup);
    app.press_key("escape")?;
    app.press("id:expand-0")?;
    app.press("id:layer-1")?;
    app.press_key("shift+d")?;
    app.wait_for("id:inspect-background")?;
    app.hover("id:inspect-token---accent")?;
    app.wait_for("id:inspect-token-value")?;
    app.press("id:inspect-token---accent")?;
    assert!(
        app.screen()
            .clipboard()
            .unwrap()
            .contains("var(--accent, #AABBCC)")
    );
    app.press_key("escape")?;
    app.press("id:Copy CSS")?;
    let css = app.screen().clipboard().unwrap();
    assert!(
        css.contains("@keyframes micron-1-4")
            && css.contains("animation: micron-1-4 1000ms linear 0ms both;")
    );
    assert!(
        app.screen()
            .clipboard()
            .unwrap()
            .contains("background: var(--accent, #AABBCC);")
    );
    app.press_key("escape")?;
    app.press("id:inspect-copy-Style")?;
    let style = app.screen().clipboard().unwrap();
    assert!(style.contains("@keyframes micron-1-4") && !style.contains("width: 160px"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn manual_versions_preview_restore_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let timeout = std::time::Duration::from_secs(5);
    app.press("id:file-options")?;
    app.press("Show version history")?;
    app.wait_for_within("No saved versions", timeout)?;
    for id in [
        "id:Design",
        "id:Prototype",
        "id:Play",
        "id:View zoom",
        "id:Version name",
    ] {
        assert_eq!(app.screen().count(id)?, 0);
    }
    app.press("id:Add version")?;
    app.press("id:Save version")?;
    app.wait_for("id:Version name")?;
    app.type_text("id:Version name", "Discard")?;
    app.press("id:Cancel version edit")?;
    assert!(app.shows("No saved versions"));
    app.press("id:Add version")?;
    app.type_text("id:Version name", "Milestone")?;
    app.press("id:Save version")?;
    app.wait_for_within("id:version-1", timeout)?;
    app.press("id:Close history")?;
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(120.), px(220.)))?;
    app.press("id:file-options")?;
    app.press("Show version history")?;
    assert!(app.screen().layout("id:version-2")?.is_none());
    app.press("id:version-1")?;
    app.wait_for_within("Back to current", timeout)?;
    for mode in ["Side by side", "Overlay", "Pixel changes"] {
        app.press(&format!("id:Compare {mode}"))?;
    }
    app.wait_for("id:Version pixel map")?;
    app.press("id:Compare Wipe")?;
    app.wait_for("id:Compare divider")?;
    app.wait_for("id:Export change report")?;
    app.wait_for("id:Locate change 4")?;
    app.press("id:Compare Preview")?;
    app.press("Back to current")?;
    app.wait_for_within("id:object-4", timeout)?;
    app.press("id:Add version")?;
    app.type_text("id:Version name", "Milestone")?;
    app.press("id:Save version")?;
    app.wait_for_within("id:version-2", timeout)?;
    let copy = std::path::PathBuf::from(std::env::var_os("MICRON_PROJECTS_DIR").unwrap())
        .join(format!("portable-{}.micron", std::process::id()));
    app.on_pick_save_path(Some(copy.clone()))?;
    app.press("id:Main menu")?;
    app.press("id:main-2")?;
    app.press("Save project as…")?;
    app.wait_for_within("Project saved", timeout)?;
    app.press_key("escape")?;
    app.on_pick_paths(vec![copy.clone()])?;
    app.press("id:Main menu")?;
    app.press("id:main-2")?;
    app.press("Open project…")?;
    app.wait_for_gone("Opening project…", timeout)?;
    app.wait_for_gone("id:version-2", timeout)?;
    std::fs::remove_file(copy).unwrap();
    app.press("id:file-options")?;
    app.press("Show version history")?;
    app.wait_for_within("id:version-2", timeout)?;
    app.press("id:version-1")?;
    app.wait_for_within("Restore version", timeout)?;
    app.press("Restore version")?;
    app.press("Confirm restore")?;
    app.wait_for_within("id:object-0", timeout)?;
    app.wait_for_within("id:version-4", timeout)?;
    app.press("id:version-3")?;
    app.wait_for_within("Back to current", timeout)?;
    app.press("Back to current")?;
    app.press_key("ctrl+z")?;
    app.wait_for_within("id:object-4", timeout)?;
    if app.screen().layout("id:Add version")?.is_none() {
        app.press("id:file-options")?;
        app.press("Show version history")?;
    }
    app.press("id:Add version")?;
    app.type_text("id:Version name", "Milestone")?;
    app.press("id:Save version")?;
    app.wait_for_within("id:version-5", timeout)?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn zoom_steps_from_custom_scales() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("100%")?;
    app.type_text("id:Zoom value", "93.4%")?;
    app.submit("id:Zoom value")?;
    app.press("93%")?;
    app.press("Zoom in")?;
    assert!(app.shows("100%"));
    for (start, key, expected) in [
        ("71%", "mod+=", "100%"),
        ("125%", "mod+=", "200%"),
        ("93.4%", "mod+-", "50%"),
        ("25%", "mod+-", "13%"),
        ("1%", "mod+-", "1%"),
        ("6400%", "mod+=", "6400%"),
    ] {
        app.press_key("shift+0")?;
        app.press("100%")?;
        #[cfg(target_os = "windows")]
        for hint in ["Ctrl++", "Ctrl+−", "Shift+0", "Shift+1", "Shift+2"] {
            assert!(app.shows(hint), "missing {hint}");
        }
        app.type_text("id:Zoom value", start)?;
        app.submit("id:Zoom value")?;
        app.press_key(key)?;
        assert!(app.shows(expected), "{start} {key} -> {expected}");
    }
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn prototype_menu_and_presentation_preserve_editing_context() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:Prototype view")?;
    #[cfg(target_os = "windows")]
    assert!(app.shows("Ctrl+Alt+↩") && app.shows("Shift+Space"));
    app.press_key("down")?;
    app.press_key("down")?;
    app.press_key("down")?;
    app.press_key("enter")?;
    app.press("id:Close preview")?;
    app.press("id:Prototype view")?;
    app.press_key("down")?;
    app.press_key("escape")?;
    app.press("id:Play")?;
    app.press("id:Close preview")?;
    app.press_key("mod+a")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("Mixed"));
    app.press("id:Prototype view")?;
    app.press_key("up")?;
    app.press_key("up")?;
    app.press_key("enter")?;
    app.press("id:Next slide")?;
    app.press("id:Restart presentation")?;
    app.press_key("backspace")?;
    app.press("Exit preview")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("Mixed"));
    app.press_key("escape")?;
    app.press("id:Play")?;
    app.press_key("escape")?;
    assert_eq!(app.screen().count("id:Width")?, 0);
    app.press("id:layer-0")?;
    app.press("id:Play")?;
    app.press("id:Next slide")?;
    app.press("Exit preview")?;
    assert_ne!(app.screen().input_text("id:X")?.unwrap(), "0");
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn frame_preview_navigation_and_handoff() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press_key("shift+space")?;
    assert!(app.shows("1 / 4"));
    app.press_key("left")?;
    assert!(app.shows("1 / 4"));
    app.press("id:Next frame")?;
    assert!(app.shows("2 / 4"));
    app.press("id:Restart")?;
    assert!(app.shows("1 / 4"));
    app.press_key("right")?;
    app.press("id:Open in presentation view")?;
    assert!(app.shows("2 / 4"));
    for _ in 0..3 {
        app.press_key("right")?;
    }
    assert!(app.shows("4 / 4"));
    app.press("id:Restart presentation")?;
    assert!(app.shows("2 / 4"));
    app.press_key("escape")?;
    assert_eq!(app.screen().input_text("id:X")?, Some("0"));
    app.press("id:add-page")?;
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(150.), px(185.)))?;
    app.press_key("shift+space")?;
    app.press_key("right")?;
    assert!(app.shows("1 / 1"));
    app.press_key("shift+space")?;
    assert!(!app.shows("1 / 1"));
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn preview_single_frame_project_without_modifying_source() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let path = {
        let path = std::path::PathBuf::from(std::env::var_os("MICRON_PROJECTS_DIR").unwrap())
            .join("screen.html");
        std::fs::write(
            &path,
            "<main style='width:360px;height:500px;background:#adc'><button>Next</button></main>",
        )
        .unwrap();
        path
    };
    let bytes = std::fs::read(&path).unwrap();
    app.on_pick_paths(vec![path.clone()])?;
    app.press("id:Main menu")?;
    app.press("id:main-2")?;
    app.press("Open project…")?;
    app.wait_for_gone("id:layer-3", std::time::Duration::from_secs(10))?;
    app.wait_for_within("id:layer-0", std::time::Duration::from_secs(5))?;
    app.press("id:layer-0")?;
    app.press_key("shift+d")?;
    app.press("id:Copy CSS")?;
    assert!(app.screen().clipboard().unwrap().contains("width:"));
    app.press_key("escape")?;
    app.press_key("shift+d")?;
    app.press_key("shift+space")?;
    app.wait_for_within("id:preview-artwork", std::time::Duration::from_secs(5))?;
    assert!(app.shows("1 / 1"));
    app.press("id:Open in presentation view")?;
    app.press_key("right")?;
    assert!(app.shows("1 / 1"));
    app.press_key("escape")?;
    assert!(std::fs::read(path).unwrap() == bytes);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn motion_custom_duration_and_exact_seek() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:tool-false-2")?;
    app.press("id:Timeline controls")?;
    for (index, mode) in [(1, "Loop"), (2, "Ping-pong"), (0, "Play once")] {
        app.press("id:Loop motion")?;
        app.press(&format!("id:Loop motion-{index}"))?;
        assert!(app.shows(mode));
    }
    assert_eq!(app.screen().count("id:Cubic Bezier")?, 0);
    assert!(!app.shows("Earlier"));
    app.press("id:Timeline tracks")?;
    app.clear("id:Duration seconds")?;
    app.type_text("id:Duration seconds", "4")?;
    app.submit("id:Duration seconds")?;
    app.clear("id:Current time")?;
    app.type_text("id:Current time", "00:01:037")?;
    app.submit("id:Current time")?;
    assert!(app.shows("1037 ms"));
    app.press("id:Toggle keyframe")?;
    app.press("id:time-0")?;
    app.press("id:time-1000")?;
    assert!(app.shows("1037 ms"));
    assert_eq!(app.screen().count("id:Cubic Bezier")?, 1);
    app.press("Later")?;
    assert!(app.shows("1237 ms"));
    app.press("id:track-0-1237")?;
    app.press("Earlier")?;
    assert!(app.shows("1037 ms"));
    app.press("id:time-4000")?;
    app.press("id:Previous keyframe")?;
    assert!(app.shows("1037 ms"));
    let center = |id: &str| {
        let b = app.screen().layout(id).unwrap().unwrap().bounds;
        b.origin.x.0 + b.size.width.0 / 2.
    };
    let dx = center("id:time-2000") - center("id:time-0");
    app.drag("id:time-0", point(px(dx), px(0.)), Default::default())?;
    let value = app.screen().input_text("id:Current time")?.unwrap();
    assert!(
        value.starts_with("00:02:0") || value.starts_with("00:01:9"),
        "{value}"
    );

    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn layer_tree_nest_outdent_and_undo() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:add-page")?;
    app.press_key("shift+0")?;
    for (key, x) in [("r", 100.), ("f", 340.)] {
        app.press_key(key)?;
        app.press_at("id:canvas", point(px(x), px(210.)))?;
    }
    let pos = |app: &Headless, i| {
        app.screen()
            .layout(&format!("id:layer-{i}"))
            .unwrap()
            .unwrap()
            .bounds
            .origin
    };
    let root = pos(&app, 5).x.0;
    assert_eq!(pos(&app, 4).x.0, root);
    app.drag_and_hold("id:layer-4", point(px(12.), px(-32.)), Default::default())?;
    app.wait_for("id:layer-nest-5")?;
    app.drop_held()?;
    assert_eq!(pos(&app, 4).x.0, root + 24., "nest into frame");
    // A frame cannot become its own descendant.
    app.drag_and_hold("id:layer-5", point(px(24.), px(32.)), Default::default())?;
    app.drop_held()?;
    assert_eq!(pos(&app, 5).x.0, root);
    app.press("id:expand-5")?;
    assert_eq!(app.screen().count("id:layer-4")?, 0);
    app.press("id:expand-5")?;
    app.drag_and_hold("id:layer-4", point(px(-32.), px(0.)), Default::default())?;
    app.wait_for("id:layer-insert-4")?;
    app.drop_held()?;
    assert_eq!(pos(&app, 4).x.0, root, "drag left to leave frame");
    app.press_key("mod+z")?;
    assert_eq!(pos(&app, 4).x.0, root + 24.);
    app.press_key("mod+z")?;
    assert_eq!(pos(&app, 4).x.0, root);
    // Drop two siblings as a single selection and undo the whole move.
    app.press_key("r")?;
    app.press_at("id:canvas", point(px(100.), px(370.)))?;
    for i in [4, 6] {
        let dy = pos(&app, 5).y.0 - pos(&app, i).y.0;
        app.drag_and_hold(
            &format!("id:layer-{i}"),
            point(px(0.), px(dy)),
            Default::default(),
        )?;
        app.drop_held()?;
        assert_eq!(pos(&app, i).x.0, root + 24.);
    }
    app.press_key("mod+a")?;
    let first = pos(&app, 6).y.0 < pos(&app, 4).y.0;
    app.drag_and_hold("id:layer-4", point(px(-32.), px(0.)), Default::default())?;
    app.drop_held()?;
    assert_eq!(pos(&app, 4).x.0, root);
    assert_eq!(pos(&app, 6).x.0, root);
    assert_eq!(first, pos(&app, 6).y.0 < pos(&app, 4).y.0);
    app.press_key("mod+z")?;
    assert_eq!(pos(&app, 4).x.0, root + 24.);
    assert_eq!(pos(&app, 6).x.0, root + 24.);
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn drop_project_onto_canvas_opens_an_editable_copy() -> Result<(), String> {
    let dir = std::path::PathBuf::from(std::env::var_os("MICRON_PROJECTS_DIR").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("Drag #1 %.html");
    let html = "<title>Dropped project</title><main>Editable content</main>";
    std::fs::write(&source, html).unwrap();
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    let uri = nsh_core::platform::clipboard::file_url(&source.to_string_lossy());
    app.drop_files("id:canvas", vec![uri])?;
    app.wait_for_within("Dropped project", std::time::Duration::from_secs(10))?;
    app.press("id:layer-0")?;
    app.wait_for("id:resize-0-1-1")?;
    assert_eq!(std::fs::read_to_string(source).unwrap(), html);
    Ok(())
}
