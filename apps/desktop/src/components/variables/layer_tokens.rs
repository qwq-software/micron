use super::*;
fn run(f: impl FnOnce(Editor, Vec<Layer>) + 'static) {
    let runtime = ui::element::Runtime::default();
    let _guard = runtime.enter();
    let (owner, ()) = ui::element::create_root(|| {
        let ed = Editor::new(None);
        let mut layers = vec![Layer::new("Card", 0); 5];
        for l in &mut layers {
            l.kind = 1;
        }
        ed.order.set((0..layers.len()).collect());
        ed.vars.set(defaults());
        f(ed, layers);
    });
    owner.dispose();
}
#[test]
fn copy_resolves_target_mode_preserves_geometry_and_undo() {
    run(|ed, mut ls| {
        let mut vars = defaults();
        assert!(activate(&mut vars, "Compact", true));
        vars[0].value = "9".into();
        assert!(activate(&mut vars, "Default", false));
        ed.vars.set(vars);
        ls[0].radius = 4;
        ls[0].bindings.insert("Radius".into(), 0);
        ls[0].style.blend = Some("multiply".into());
        ls[1].variable_mode = Some("Compact".into());
        ls[2].parent = Some(1);
        ls[2].radius = 2;
        ls[2].bindings.insert("Radius".into(), 1);
        ls[3].locked = true;
        ls[4].parent = Some(3);
        ed.layers.set(ls);
        ed.select(vec![0]);
        ed.copy_properties();
        ed.select(vec![2, 4]);
        ed.paste_properties();
        assert_eq!(ed.get(2).bindings["Radius"], 0);
        assert_eq!(
            (
                ed.get(2).radius,
                ed.get(2).style.blend.clone(),
                ed.get(2).parent
            ),
            (9, Some("multiply".into()), Some(1))
        );
        assert!(ed.get(4).bindings.is_empty());
        ed.history(false);
        assert_eq!((ed.get(2).radius, ed.get(2).bindings["Radius"]), (2, 1));
        ed.history(true);
        assert_eq!(ed.get(2).radius, 9);
    });
}
#[test]
fn apply_spacing_keeps_vertical_and_grid_layout() {
    run(|ed, mut ls| {
        let mut vars = defaults();
        vars[0].group = "Space".into();
        ed.vars.set(vars.clone());
        for (i, flow) in [1, 3].into_iter().enumerate() {
            ls[i].style.container = true;
            ls[i].flow = flow;
            ls[i].gap = 15;
        }
        ls[0].style.distribute = true;
        ed.layers.set(ls);
        ed.select(vec![0, 1]);
        apply(ed, &vars[0]);
        assert_eq!(ed.layers.with(Vec::len), 5);
        assert_eq!((ed.get(0).flow, ed.get(1).flow), (1, 3));
        for i in [0, 1] {
            assert_eq!((ed.get(i).gap, ed.get(i).bindings["Space"]), (4, 0));
        }
        assert!(!ed.get(0).style.distribute);
        ed.history(false);
        assert_eq!(ed.get(1).gap, 15);
        assert!(ed.get(0).style.distribute);
    });
}
#[test]
fn select_instances_by_master_skips_locked_and_hidden_branches() {
    run(|ed, mut ls| {
        ls[0].component = true;
        for l in &mut ls[1..] {
            l.instance = true;
            l.source = Some(0);
        }
        ls[3].locked = true;
        ls[4].parent = Some(3);
        ed.layers.set(ls);
        for seed in [0, 1] {
            ed.select(vec![seed]);
            ed.select_similar("Select all instances");
            let mut ids = ed.ids();
            ids.sort();
            assert_eq!(ids, [1, 2]);
        }
        ed.layers.update(|ls| {
            ls[3].locked = false;
            ls[3].visible = false;
        });
        ed.select(vec![0]);
        ed.select_similar("Select all instances");
        assert_eq!(ed.ids().len(), 2);
    });
}
#[test]
fn token_identity_survives_matching_values_and_independent_overrides() {
    let mut main = Layer::new("Main", 0);
    main.component = true;
    main.radius = 4;
    main.bindings.insert("Radius".into(), 0);
    let mut local = main.clone();
    local.instance = true;
    local.source = Some(0);
    local.override_fields(|l| {
        l.bindings.insert("Radius".into(), 1);
    });
    assert!(local.overrides.contains("radius"));
    let mut next = main.clone();
    next.bindings.insert("Fill".into(), 3);
    next.bindings.insert("Radius".into(), 2);
    local.inherit_changes(&main, &next);
    assert_eq!((local.bindings["Fill"], local.bindings["Radius"]), (3, 1));
    let mut pushed = next.clone();
    pushed.apply_overrides_from(&local);
    assert_eq!(pushed.bindings["Radius"], 1);
    assert!(local.reset_field(&next, "radius"));
    assert_eq!(local.bindings["Radius"], 2);
    local.override_fields(|l| l.radius = 10);
    assert!(!local.bindings.contains_key("Radius"));
    next.apply_overrides_from(&local);
    assert!(!next.bindings.contains_key("Radius"));
}

#[test]
fn master_rebind_and_manual_detach_survive_archive() {
    run(|ed, mut ls| {
        ls[0].component = true;
        ls[1] = ls[0].clone();
        ls[1].instance = true;
        ls[1].source = Some(0);
        ed.layers.set(ls);
        ed.select(vec![0]);
        apply(ed, &defaults()[0]);
        assert_eq!(ed.get(1).bindings["Radius"], 0);
        ed.select(vec![1]);
        apply(ed, &defaults()[1]);
        ed.select(vec![0]);
        apply(ed, &defaults()[2]);
        let bytes = project::archive::encode(&ed.snapshot()).unwrap();
        let doc = project::archive::read(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(doc.layers[0].bindings["Radius"], 2);
        assert_eq!(doc.layers[1].bindings["Radius"], 1);
        assert!(doc.layers[1].overrides.contains("radius"));
        ed.restore(doc);
        ed.modify_layers(vec![1], |l| l.radius = 8);
        assert!(!ed.get(1).bindings.contains_key("Radius"));
        ed.select(vec![0]);
        apply(ed, &defaults()[0]);
        assert_eq!(ed.get(1).radius, 8);
    });
}

#[test]
fn fill_token_replaces_gradient_and_stale_clipboard_uses_snapshot() {
    run(|ed, mut ls| {
        let mut vars = defaults();
        vars[0].group = "Light".into();
        vars[0].value = "123456".into();
        ed.vars.set(vars.clone());
        ls[0].style.gradient = 1;
        ls[0].style.stops.push((50, 0xabcdef));
        ed.layers.set(ls);
        ed.select(vec![0]);
        apply(ed, &vars[0]);
        assert_eq!(ed.get(0).style.gradient, 0);
        assert!(ed.get(0).style.stops.is_empty());
        ed.copy_properties();
        ed.vars.set(vec![]);
        ed.select(vec![1]);
        ed.paste_properties();
        assert_eq!(ed.get(1).fill, 0x123456);
        assert!(ed.get(1).bindings.is_empty());
    });
}
