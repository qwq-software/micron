use nsh_core::prelude::*;
mod data;

#[native_module("micron/tests")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

fn scene() -> (micron_document::document::Document, micron_catalog::Data) {
    (
        data::document(),
        micron_catalog::decode_catalog(include_bytes!("catalog.json")).unwrap(),
    )
}

// Headless selector gestures use layout centers before the camera transform.
// Center the initial selection at the origin so page and layout coordinates
// agree, preserving relative positions and drag distances.
#[cfg(test)]
fn center_pointer_scene(doc: &mut micron_document::document::Document) {
    let selected = &doc.layers[*doc.selection.last().unwrap()];
    let center = (selected.x + selected.w / 2, selected.y + selected.h / 2);
    for layer in &mut doc.layers {
        layer.x -= center.0;
        layer.y -= center.1;
    }
}

/// UI integration test window.
#[component]
pub fn App() -> impl IntoElement {
    let seeded = std::env::var("MICRON_TEST_SCENE").as_deref() == Ok("seeded");
    micron::desktop(if seeded { Some(scene) } else { None })
}

#[cfg(test)]
mod desktop;

#[cfg(test)]
#[component]
fn InstanceScene() -> impl IntoElement {
    micron::desktop(Some(|| {
        use micron_document::document::{Exposure, Layer};
        let (mut doc, catalog) = scene();
        let mut master = Layer::new("Button", 1);
        master.kind = 1;
        master.component = true;
        master.w = 180;
        master.h = 60;
        let mut label = Layer::new("Title", 1);
        label.parent = Some(0);
        label.kind = 4;
        label.content = "Default".into();
        label.style.exposure = Some(Exposure {
            name: "Caption".into(),
            fill: true,
            ..Default::default()
        });
        doc.layers = vec![master.clone(), label.clone()];
        for (root, title) in [(2, "First"), (4, "Second")] {
            let mut instance = master.clone();
            instance.x = root * 120;
            instance.source = Some(0);
            instance.instance = true;
            let mut child = label.clone();
            child.x = instance.x;
            child.master_part = Some(1);
            child.parent = Some(root as usize);
            child.content = title.into();
            child.overrides.insert("content".into());
            doc.layers.extend([instance, child]);
        }
        master.name = "Alternate".into();
        master.x = 800;
        label.x = 800;
        label.parent = Some(6);
        label.content = "Alternate title".into();
        doc.layers.extend([master, label]);
        let mut slot = Layer::new("Icon slot", 1);
        slot.kind = 1;
        slot.parent = Some(0);
        slot.style.exposure = Some(Exposure {
            slot: true,
            ..Default::default()
        });
        doc.layers.push(slot.clone());
        for root in [2, 4] {
            slot.parent = Some(root);
            slot.master_part = Some(8);
            doc.layers.push(slot.clone());
        }
        doc.order = (0..11).collect();
        doc.selection = vec![2];
        (doc, catalog)
    }))
}

#[cfg(test)]
#[component]
fn VariantScene() -> impl IntoElement {
    micron::desktop(Some(|| {
        use micron_document::document::Layer;
        let (mut doc, catalog) = scene();
        let mut set = Layer::new("Switch", 1);
        set.kind = 1;
        set.component = true;
        set.w = 320;
        set.h = 140;
        let mut off = set.clone();
        off.name = "Size=S, Enabled=False".into();
        off.parent = Some(0);
        off.w = 72;
        off.h = 36;
        let mut on = off.clone();
        on.x += 100;
        on.w = 96;
        on.name = "Enabled=True, Size=S".into();
        let mut instance = off.clone();
        instance.parent = None;
        instance.source = Some(1);
        instance.instance = true;
        instance.name = "My switch".into();
        instance.y += 180;
        doc.layers = vec![set, off, on, instance];
        doc.order = vec![0, 2, 1, 3];
        doc.selection = vec![0];
        (doc, catalog)
    }))
}

#[cfg(test)]
#[component]
fn FaceScene() -> impl IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = scene();
        let mut l = micron_document::document::Layer::new("Crossed path", 1);
        l.kind = 3;
        l.w = 200;
        l.h = 200;
        l.filled = false;
        l.stroke = true;
        l.points = vec![(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
        l.style.regions = vec![(0, 3, None), (0, 2, None), (1, 3, None)];
        doc.layers = vec![l];
        doc.order = vec![0];
        doc.selection = vec![0];
        (doc, catalog)
    }))
}

#[cfg(test)]
#[component]
fn SlotScene() -> impl IntoElement {
    micron::desktop(Some(|| {
        use micron_document::document::{Exposure, Layer};
        let (mut doc, catalog) = scene();
        let mut owner = Layer::new("Owner", 1);
        owner.kind = 1;
        owner.component = true;
        owner.x = -300;
        owner.y = 0;
        owner.w = 180;
        owner.h = 120;
        let mut slot = owner.clone();
        slot.component = false;
        slot.name = "Slot".into();
        slot.parent = Some(0);
        slot.style.exposure = Some(Exposure {
            slot: true,
            slot_limit: 1,
            ..Default::default()
        });
        let mut instance = owner.clone();
        instance.instance = true;
        instance.source = Some(0);
        instance.x = 0;
        let mut target = slot.clone();
        target.master_part = Some(1);
        target.parent = Some(2);
        target.x = 0;
        let mut badge = Layer::new("Badge", 1);
        badge.x = 240;
        badge.y = 20;
        badge.w = 40;
        badge.h = 40;
        badge.component = true;
        let mut item = badge.clone();
        item.instance = true;
        item.source = Some(4);
        item.y = 100;
        doc.layers = vec![owner, slot, instance, target, badge, item];
        doc.order = (0..6).collect();
        doc.selection = vec![5];
        center_pointer_scene(&mut doc);
        (doc, catalog)
    }))
}

#[cfg(test)]
#[component]
fn LargeCatalogScene() -> impl IntoElement {
    micron::desktop(Some(|| {
        use micron_document::document::Layer;
        let (mut doc, catalog) = scene();
        doc.layers.clear();
        for k in 0..1652 {
            let base = doc.layers.len();
            let mut card = Layer::new("Catalog card", 1);
            card.component = true;
            card.kind = 1;
            card.w = 240;
            card.h = 180;
            card.x = (k % 40) * 260;
            card.y = (k / 40) * 200;
            if k > 0 {
                card.instance = true;
                card.source = Some(0);
            }
            doc.layers.push(card);
            for n in 1..=5 {
                let mut l = Layer::new(["", "Photo", "Details", "Name", "Price", "Buy"][n], 1);
                l.parent = Some(base + if n == 3 || n == 4 { 2 } else { 0 });
                l.x = doc.layers[base].x + 8;
                l.y = doc.layers[base].y + n as i32 * 26;
                l.w = 160;
                l.h = 21;
                if n == 2 {
                    l.kind = 1;
                    l.h = 78;
                }
                if n == 3 || n == 4 {
                    l.kind = 4;
                    l.content = format!("Order {k}");
                    l.overrides.insert("content".into());
                }
                if k > 0 {
                    l.master_part = Some(n)
                }
                doc.layers.push(l);
            }
        }
        doc.order = (0..doc.layers.len()).collect();
        doc.selection = vec![6];
        (doc, catalog)
    }))
}

#[cfg(test)]
#[component]
fn RichArticleScene() -> impl IntoElement {
    micron::desktop(Some(|| {
        use micron_document::document::{Layer, Run, Size};
        let (mut doc, catalog) = scene();
        let mut text = Layer::new("Article", 1);
        text.kind = 4;
        text.w = 280;
        text.h = 180;
        text.style.sizing = [Size::Fixed, Size::Hug];
        text.style.max_lines = 6;
        for i in 0..256 {
            let start = text.content.len();
            text.content.push_str("设计👩‍💻 Cafe\u{301} 2026 ");
            let end = text.content.len();
            text.style.runs.push(Run {
                custom_family: None,
                start,
                end,
                color: 0x113355 + i,
                family: 0,
                weight: if i % 2 == 0 { 400 } else { 700 },
            });
        }
        doc.layers = vec![text];
        doc.selection = vec![0];
        doc.order = vec![0];
        (doc, catalog)
    }))
}

#[cfg(test)]
#[test]
#[ignore = "requires empty isolated settings"]
fn first_launch_profile_persists_and_can_be_edited() -> Result<(), String> {
    use nsh_core::element::Root;
    use nsh_testing::Headless;
    let start = || {
        let mut config = nsh_engine::EngineConfig::new(Root::of::<micron::App>());
        config.environment.os = nsh_core::platform::Os::Windows;
        config.environment.idiom = nsh_core::platform::Idiom::Desktop;
        Headless::start(config).unwrap()
    };
    let mut app = start();
    app.first_render()?;
    assert_eq!(app.screen().count("id:Settings")?, 0);
    app.press("id:Get started")?;
    assert!(app.shows("Enter a name (1–40 characters)"));
    app.type_text("id:Display name", "  яна  ")?;
    app.press("id:TraditionalChinese")?;
    assert!(app.shows("開始使用"));
    assert!(app.shows("顯示名稱"));
    app.press("id:Japanese")?;
    assert!(app.shows("始める"));
    app.press("id:German")?;
    assert!(app.shows("Loslegen"));
    app.press("id:Russian")?;
    assert!(app.shows("Начать"));
    app.press("id:Get started")?;
    app.wait_for("id:Settings")?;
    assert!(app.shows("Я"));
    drop(app);
    let mut app = start();
    app.first_render()?;
    assert_eq!(app.screen().count("id:Get started")?, 0);
    app.press("id:Settings")?;
    assert!(app.shows("Настройки"));
    assert_eq!(app.screen().input_text("id:Display name")?, Some("яна"));
    app.clear("id:Display name")?;
    app.type_text("id:Display name", "Sam")?;
    app.press("id:French")?;
    app.press("id:Save settings")?;
    assert!(app.shows("S"));
    app.press("id:Create project")?;
    assert!(app.shows("S"));
    assert!(app.shows("Calques"));
    Ok(())
}

#[cfg(test)]
#[component]
fn EmptyVariables() -> impl IntoElement {
    micron::desktop(Some(|| {
        (
            micron_document::document::Document::blank(),
            micron_catalog::Data::default(),
        )
    }))
}

#[cfg(test)]
#[component]
fn SidebarScene() -> impl IntoElement {
    micron::desktop(Some(|| {
        let (mut doc, catalog) = scene();
        doc.layers = (0..88)
            .map(|i| {
                let mut layer =
                    micron_document::document::Layer::new(&format!("Rectangle {i}"), doc.page);
                layer.x = i * 400;
                layer.w = 349;
                layer.h = 178;
                layer
            })
            .collect();
        doc.order = (0..88).collect();
        doc.selection = vec![87];
        (doc, catalog)
    }))
}
