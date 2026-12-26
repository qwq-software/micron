use super::*;
#[cfg(target_os = "windows")]
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn ai_review_updates_current_project_and_undoes_once() -> Result<(), String> {
    use serde_json::{Value, json};
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        time::Duration,
    };
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:layer-1")?;
    app.press("id:tool-true-7")?;
    app.press("Create an icon")?;
    assert_eq!(
        app.screen().input_text("id:Quick prompt")?,
        Some("Create an icon")
    );
    app.clear("id:Quick prompt")?;
    app.press("id:Close quick prompt")?;
    app.press_key("ctrl+enter")?;
    app.wait_for_within("id:Quick prompt", Duration::from_secs(2))?;
    assert_eq!(
        app.screen()
            .layout("id:Floating agent")?
            .unwrap()
            .bounds
            .size
            .width
            .0,
        320.
    );
    assert!(
        app.screen()
            .layout("id:Quick prompt")?
            .unwrap()
            .bounds
            .size
            .width
            .0
            > 200.
    );
    app.type_text("id:Quick prompt", "Update card")?;
    app.press("id:Close quick prompt")?;
    app.press("Agents")?;
    assert_eq!(app.screen().count("Enter your URL, API key and model")?, 0);
    assert_eq!(app.screen().count("id:Chat model")?, 1);
    let add = app.screen().layout("id:Add context")?.unwrap().bounds;
    let send = app.screen().layout("id:Send AI")?.unwrap().bounds;
    assert_eq!(
        add.origin.y.0 + add.size.height.0 / 2.,
        send.origin.y.0 + send.size.height.0 / 2.
    );
    assert_eq!(app.screen().input_text("id:chat")?, Some("Update card"));
    app.submit("id:chat")?;
    app.clear("id:AI endpoint")?;
    app.type_text("id:AI endpoint", &url)?;
    app.press("id:Fetch models")?;
    assert!(app.screen().count("API key required")? > 0);
    let key = format!("fixture-{}", server.local_addr().unwrap().port());
    app.type_text("id:AI key", &key)?;
    app.type_text("id:Agent model", "demo")?;
    app.press("id:Save settings")?;
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let mut held = None;
        for pass in 0..8 {
            let (mut socket, _) = server.accept().unwrap();
            let mut reader = BufReader::new(&socket);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(reader.read_line(&mut headers).unwrap() > 0)
            }
            assert!(headers.starts_with("POST /v1/chat/completions "));
            assert!(
                headers
                    .to_lowercase()
                    .contains(&format!("authorization: bearer {key}"))
            );
            let size = headers
                .to_lowercase()
                .lines()
                .find_map(|l| l.strip_prefix("content-length: ")?.parse::<usize>().ok())
                .unwrap();
            let mut bytes = vec![0; size];
            reader.read_exact(&mut bytes).unwrap();
            let data: Value = serde_json::from_slice(&bytes).unwrap();
            assert!(!data.to_string().contains(&key));
            let content = &data["messages"][1]["content"];
            let ctx: Value = serde_json::from_str(
                content
                    .as_str()
                    .or_else(|| content[0]["text"].as_str())
                    .unwrap(),
            )
            .unwrap();
            let plan = if pass == 7 {
                assert_eq!(data["model"], "vision");
                assert_eq!(data["reasoning_effort"], "low");
                assert_eq!(ctx["request"], "Queued review");
                assert_eq!(ctx["history"][2]["assistant"], "Retry complete");
                assert!(
                    content[1]["image_url"]["url"]
                        .as_str()
                        .unwrap()
                        .starts_with("data:image/png;base64,")
                );
                json!({"message":"## Image received\n- Verified\n```css\ncolor: red;\n```"})
            } else if pass >= 5 {
                assert_eq!(data["model"], "demo");
                assert!(data.get("reasoning_effort").is_none());
                assert_eq!(ctx["history"].as_array().unwrap().len(), 2);
                assert_eq!(ctx["request"], "Don't edit");
                if pass == 5 {
                    held = Some(socket);
                    continue;
                }
                drop(held.take());
                json!({"message":"Retry complete"})
            } else if pass == 3 {
                assert_eq!(ctx["ask_only"], true);
                assert_eq!(ctx["history"][0]["user"], "Create dashboard");
                assert_eq!(ctx["history"][0]["applied"], true);
                json!({"message":"A dashboard frame"})
            } else if pass == 4 {
                assert_eq!(ctx["history"][1]["assistant"], "A dashboard frame");
                json!({"steps":[{"op":"create","kind":"Frame","props":{"name":"Blocked"}}]})
            } else if pass == 2 {
                assert_eq!(ctx["history"], json!([]));
                assert_eq!(ctx["selection"], json!([]));
                assert_eq!(ctx["layers"], json!([]));
                json!({"steps":[{"op":"create","kind":"Frame","props":{"name":"Dashboard","w":300,"h":200}}]})
            } else {
                if pass == 1 {
                    rx.recv_timeout(Duration::from_secs(8)).unwrap();
                }
                assert_eq!(ctx["layers"].as_array().unwrap().len(), 1);
                assert_eq!(ctx["layers"][0]["id"], 1);
                json!({"steps":[{"op":"update","id":1,"props":{"w":310}},{"op":"create","as":"hero","kind":"Frame","props":{"x":400,"y":110,"w":320,"h":140}},{"op":"create","kind":"Text","props":{"parent":"hero","x":410,"y":120,"w":120,"h":32,"content":"Hello"}}]})
            };
            let body = json!({"choices":[{"message":{"content":plan.to_string()}}]}).to_string();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        }
    });
    app.press("id:Send AI")?;
    app.wait_for_within("id:Apply transaction", Duration::from_secs(6))?;
    assert_eq!(app.screen().count("id:object-4")?, 0);
    app.press("id:Apply transaction")?;
    app.press("File")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("310"));
    assert_eq!(app.screen().count("id:object-5")?, 1);
    app.press_key("ctrl+z")?;
    assert_eq!(app.screen().input_text("id:Width")?, Some("240"));
    assert_eq!(app.screen().count("id:object-4")?, 0);
    app.press("Agents")?;
    app.type_text("id:chat", "Resize")?;
    app.submit("id:chat")?;
    app.press("File")?;
    app.press("id:layer-2")?;
    app.press("Agents")?;
    tx.send(()).unwrap();
    app.wait_for_within("Document changed. Ask again.", Duration::from_secs(6))?;
    assert_eq!(app.screen().count("id:Apply transaction")?, 0);
    app.press("File")?;
    app.press("id:add-page")?;
    app.press("Agents")?;
    app.press("id:New chat")?;
    app.type_text("id:chat", "Create dashboard")?;
    app.submit("id:chat")?;
    app.wait_for_within("id:Apply transaction", Duration::from_secs(6))?;
    app.press("id:Apply transaction")?;
    app.press("id:Agent mode")?;
    app.type_text("id:chat", "What is this?")?;
    app.submit("id:chat")?;
    app.wait_for_within("id:Agent answer", Duration::from_secs(6))?;
    app.wait_for_within("A dashboard frame", Duration::from_secs(6))?;
    app.type_text("id:chat", "Don't edit")?;
    app.submit("id:chat")?;
    app.wait_for_within("Ask mode cannot edit layers", Duration::from_secs(6))?;
    assert_eq!(app.screen().count("id:Apply transaction")?, 0);
    assert_eq!(app.screen().count("id:Retry AI")?, 1);
    app.press("id:Retry AI")?;
    // Keep the previous response open until the next HTTP attempt arrives.
    assert!(
        app.wait_for_gone("id:Stop AI", Duration::from_millis(650))
            .is_err()
    );
    app.press("id:Chat model")?;
    app.type_text("id:Session model", "vision")?;
    app.press("id:Reasoning effort")?;
    app.press("id:Chat model")?;
    app.press("id:Add context")?;
    let menu = app.screen().layout("id:Attachment menu")?.unwrap().bounds;
    assert!(
        menu.origin.y.0 + menu.size.height.0
            <= app
                .screen()
                .layout("id:Add context")?
                .unwrap()
                .bounds
                .origin
                .y
                .0
    );
    app.press("id:Capture selection")?;
    app.wait_for_within("id:Remove attachment 0", Duration::from_secs(5))?;
    app.type_text("id:chat", "Queued review")?;
    app.press("id:Queue task")?;
    app.type_text("id:chat", "Second")?;
    app.press("id:Queue task")?;
    app.press("id:Earlier 1")?;
    app.press("id:Remove task 0")?;
    app.press("id:Stop AI")?;
    app.press("id:Retry AI")?;
    app.wait_for_within("Retry complete", Duration::from_secs(6))?;
    app.press("Resume")?;
    app.wait_for_within("Image received", Duration::from_secs(6))?;
    assert_eq!(app.screen().count("id:Copy code")?, 1);
    app.type_text("id:chat", "Draft question")?;
    app.press("id:New chat")?;
    assert_eq!(app.screen().count("A dashboard frame")?, 0);
    app.press("id:Chat history")?;
    assert_eq!(app.screen().count("id:chat")?, 0);
    app.type_text("id:Search chats", "no such saved chat")?;
    assert_eq!(app.screen().count("id:Resume chat 0")?, 0);
    app.clear("id:Search chats")?;
    app.press("id:Resume chat 0")?;
    assert_eq!(app.screen().count("A dashboard frame")?, 1);
    assert_eq!(app.screen().input_text("id:chat")?, Some("Draft question"));
    worker.join().unwrap();
    app.press("File")?;
    assert_eq!(app.screen().count("id:layer-4")?, 1);
    Ok(())
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
#[ignore = "requires isolated seeded UI environment"]
fn update_settings_without_downloading() -> Result<(), String> {
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:Main menu")?;
    app.press("id:main-0")?;
    app.press("id:Settings")?;
    for id in ["Check for updates", "Auto install", "Notify only"] {
        assert!(
            !app.screen().layout(&format!("id:{id}"))?.unwrap().clipped,
            "{id}"
        );
    }
    app.press("id:Auto install")?;
    app.press("id:Close settings")?;
    app.press("id:Settings")?;
    app.press("id:Notify only")?;
    app.press("id:Close settings")
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn automatic_history_checks_changes_and_groups_versions() -> Result<(), String> {
    use std::time::{Duration, SystemTime};
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.clock = nsh_core::time::Clock::manual(SystemTime::now());
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.press("id:layer-0")?;
    app.fast_forward(Duration::from_secs(1801))?;
    app.press("id:file-options")?;
    app.press("Show version history")?;
    assert!(app.shows("No saved versions"));
    app.press("id:Close history")?;
    app.press("id:add-page")?;
    app.fast_forward(Duration::from_secs(32))?;
    app.press("id:file-options")?;
    app.press("Show version history")?;
    app.wait_for("id:autosaves-1")?;
    assert_eq!(app.screen().count("id:version-1")?, 0);
    app.press("id:autosaves-1")?;
    app.press("id:Version filters")?;
    app.press("id:Show autosave versions")?;
    assert_eq!(app.screen().count("id:version-1")?, 0);
    app.press("id:Version filters")?;
    app.press("id:Show autosave versions")?;
    app.fast_forward(Duration::from_secs(1810))?;
    assert_eq!(app.screen().count("id:version-2")?, 0);
    app.press("id:autosaves-1")?;
    app.press("id:edit-version-1")?;
    app.type_text("id:Version name", "Milestone")?;
    app.type_text("id:Version description", "Review this")?;
    app.press("id:Save version")?;
    app.wait_for_gone("id:Cancel version edit", Duration::from_secs(5))?;
    app.wait_for("Milestone")?;
    assert!(app.shows("Review this"));
    assert_eq!(app.screen().count("id:version-2")?, 0);
    app.press("id:Version filters")?;
    app.press("id:Show autosave versions")?;
    app.wait_for("id:version-1")?;
    app.press("id:Add version")?;
    app.type_text("id:Version name", "Hand-off")?;
    app.press("id:Save version")?;
    app.wait_for("id:version-2")?;
    assert!(app.shows("Hand-off"));
    app.press("id:Close history")?;
    app.press_key("ctrl+alt+s")?;
    app.type_text("id:Version name", "Shortcut")?;
    app.press("id:Save version")?;
    app.wait_for("id:version-3")?;
    app.press("id:Version filters")?;
    app.press("id:Only yours")?;
    app.press("id:Version filters")?;
    app.press("id:All")?;
    app.wait_for("id:version-3")?;
    app.press("id:Add version")?;
    app.press_key("escape")?;
    app.wait_for("id:Close history")?;
    assert_eq!(app.screen().count("id:Version name")?, 0);
    app.press_key("escape")?;
    app.wait_for("id:Design")?;
    Ok(())
}

#[test]
#[ignore = "requires isolated seeded UI environment"]
fn draft_timer_ignores_selection_and_preserves_alpha_after_undo() -> Result<(), String> {
    use std::{
        fs,
        path::{Path, PathBuf},
        time::{Duration, SystemTime},
    };
    fn drafts(dir: &Path) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        for item in fs::read_dir(dir).unwrap().flatten() {
            let p = item.path();
            if item.file_type().unwrap().is_dir() {
                paths.extend(drafts(&p))
            } else if p.extension().is_some_and(|x| x == "micron") {
                paths.push(p)
            }
        }
        paths.sort();
        paths
    }
    let dir = PathBuf::from(std::env::var_os("MICRON_PROJECTS_DIR").expect("isolated projects"));
    let mut config = nsh_engine::EngineConfig::new(Root::of::<crate::App>());
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.clock = nsh_core::time::Clock::manual(SystemTime::now());
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    // The timer uses the manual clock, but encoding and disk I/O run on workers.
    let advance = |app: &mut Headless| -> Result<(), String> {
        app.fast_forward(Duration::from_secs(4))?;
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(5));
            app.fast_forward(Duration::from_millis(40))?;
        }
        Ok(())
    };
    let before = drafts(&dir);
    app.press("id:layer-0")?;
    advance(&mut app)?;
    assert_eq!(before, drafts(&dir));
    assert_eq!(app.screen().count("id:Fill alpha")?, 0);
    app.press("id:Add fill")?;
    app.press("id:Fill styles")?;
    app.wait_for("id:Color search")?;
    app.press_key("escape")?;
    app.clear("id:Fill alpha")?;
    app.type_text("id:Fill alpha", "37%")?;
    app.submit("id:Fill alpha")?;
    advance(&mut app)?;
    let files: Vec<_> = drafts(&dir)
        .into_iter()
        .filter(|p| !before.contains(p))
        .collect();
    assert_eq!(files.len(), 1);
    let alpha = || {
        micron::read_project(fs::File::open(&files[0]).unwrap())
            .unwrap()
            .layers[0]
            .style
            .alpha
    };
    assert_eq!(alpha(), 37);
    // Simulate an unavailable destination without relying on OS-specific permissions.
    let saved = files[0].with_extension("saved");
    fs::rename(&files[0], &saved).unwrap();
    fs::create_dir(&files[0]).unwrap();
    app.press_key("ctrl+z")?;
    advance(&mut app)?;
    fs::remove_dir(&files[0]).unwrap();
    fs::rename(&saved, &files[0]).unwrap();
    assert_eq!(alpha(), 37);
    advance(&mut app)?;
    assert_eq!(alpha(), 100);
    let previous = files[0].with_extension("previous");
    assert_eq!(
        micron::read_project(fs::File::open(&previous).unwrap())
            .unwrap()
            .layers[0]
            .style
            .alpha,
        37
    );
    app.press("id:layer-1")?;
    advance(&mut app)?;
    assert_eq!(
        micron::read_project(fs::File::open(previous).unwrap())
            .unwrap()
            .layers[0]
            .style
            .alpha,
        37
    );
    Ok(())
}
