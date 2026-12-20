use micron_document::document::{self, Document};
use micron_html::import::read;
fn import(bytes: &[u8]) -> Result<Document, &'static str> {
    read(bytes, None).map(|r| r.0)
}
#[test]
fn exported_html_reopens_as_editable_layers_without_private_project_fields() {
    let mut doc=import(br#"<style>.box{background:#fff;width:240px}</style><div class="box">Hello &amp; world</div>"#).unwrap();
    doc.layers[1].name = "A' </g><script>bad()</script>".into();
    doc.layers[1].style.description = "private note".into();
    doc.layers[1].style.include_strokes = true;
    doc.layers[1].style.lock_ratio = true;
    doc.layers[1].style.text_baseline = true;
    doc.layers[2].content = "</text><script>bad()</script>".into();
    doc.layers[2].style.sizing[0] = document::Size::Hug;
    let page = crate::export::encode(&doc.layers, 2, "HTML", None).unwrap();
    let html = std::str::from_utf8(&page).unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(!html.contains("<script>") && !html.contains("private note"));
    let reopened = import(&page).unwrap();
    assert_eq!(reopened.layers.len(), 3);
    assert_eq!(reopened.layers[1].name, doc.layers[1].name);
    assert!(reopened.layers[1].style.lock_ratio);
    assert!(!reopened.layers[2].style.lock_ratio);
    assert!(reopened.layers[1].style.include_strokes && reopened.layers[1].style.text_baseline);
    assert_eq!(reopened.layers[2].content, doc.layers[2].content);
    assert_eq!(reopened.layers[2].parent, Some(1));
}
#[test]
fn embedded_images_share_pixels_and_paint_in_z_order() {
    use base64::Engine;
    let png = resvg::tiny_skia::Pixmap::new(16, 8)
        .unwrap()
        .encode_png()
        .unwrap();
    let src = base64::engine::general_purpose::STANDARD.encode(png);
    let html = format!(
        "<img style='position:absolute;z-index:2;left:36px' src='data:image/png;base64,{src}'><img src='data:image/png;base64,{src}'>"
    );
    let doc = import(html.as_bytes()).unwrap();
    assert_eq!(doc.order, [0, 2, 1]);
    assert_eq!(
        (doc.layers[1].x, doc.layers[1].w, doc.layers[1].h),
        (36, 16, 8)
    );
    let a = doc.layers[1].style.bitmap.as_ref().unwrap();
    let b = doc.layers[2].style.bitmap.as_ref().unwrap();
    assert!(std::sync::Arc::ptr_eq(&a.pixels, &b.pixels));
    let page = crate::export::encode(&doc.layers, 1, "HTML", None).unwrap();
    assert_eq!(
        import(&page).unwrap().layers[1].style.bitmap.as_ref(),
        Some(a)
    );
}
#[test]
fn native_grid_roundtrip_does_not_link_siblings() {
    let (mut doc,missed)=read(br#"<style>.grid{display:grid;grid-template-columns:repeat(2, 1fr);gap:8px;width:208px}.grid button{height:32px;background:#eee}</style><main class=grid><button>Yes</button><button>No</button></main>"#,None).unwrap();
    assert_eq!(missed, 0);
    for l in &mut doc.layers {
        if l.kind == 4 {
            l.style.sizing[0] = document::Size::Hug;
        }
    }
    let html = crate::export::encode(&doc.layers, 1, "HTML", None).unwrap();
    let reopened = read(&html, None).unwrap().0;
    for ls in [&doc.layers, &reopened.layers] {
        assert_eq!((ls[1].flow, ls[1].style.columns, ls[1].gap), (3, 2, 8));
        assert_eq!((ls[2].w, ls[3].x), (100, 108));
        assert!(
            ls.iter().all(|l| !l.component
                && !l.instance
                && l.source.is_none()
                && l.master_part.is_none())
        );
    }
}
#[test]
fn relative_styles_images_and_cycles() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    let css = dir.join("css");
    std::fs::create_dir_all(&css).unwrap();
    let path = dir.join("page.html");
    let source=br#"<link rel=stylesheet href='css/theme.css'><div class='hero'>Demo</div><img src='pic.png'><img src='../blocked.png'>"#;
    std::fs::write(&path, source).unwrap();
    std::fs::write(
        css.join("theme.css"),
        "@import 'base.css';.hero{background-image:url('../pic.png');height:40px}",
    )
    .unwrap();
    std::fs::write(
        css.join("base.css"),
        "@import 'theme.css';.hero{color:#123456}",
    )
    .unwrap();
    std::fs::write(
        dir.join("pic.png"),
        resvg::tiny_skia::Pixmap::new(30, 20)
            .unwrap()
            .encode_png()
            .unwrap(),
    )
    .unwrap();
    // A real file outside the import root must still be rejected.
    std::fs::copy(dir.join("pic.png"), scratch.path().join("blocked.png")).unwrap();
    let (doc, missed) = read(source, Some(&path)).unwrap();
    assert_eq!(missed, 1);
    assert_eq!(doc.layers[4].fill, 0x123456);
    assert_eq!(doc.layers[1].h, 40);
    assert!(doc.layers[1].style.bitmap.is_some());
    assert_eq!(doc.layers[1].style.bitmap, doc.layers[2].style.bitmap);
    let html = crate::export::encode(&doc.layers[..3], 1, "HTML", None).unwrap();
    assert!(!String::from_utf8_lossy(&html).contains("pic.png"));
}

#[test]
fn offline_artwork_survives_project_and_portable_page() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    let source=br#"<link rel=stylesheet href="card.css"><main><img src="missing.png" srcset="logo.svg 1x, large.svg 2x" style="width:120px"><img src="photo.png"><svg width="30" height="30"><circle cx="15" cy="15" r="12" fill="red"/></svg></main>"#;
    let path = dir.join("page.html");
    std::fs::write(&path, source).unwrap();
    std::fs::write(dir.join("card.css"),"main{display:flex;gap:8px;width:240px;height:100px;background:linear-gradient(to right, #112233, #445566, #abcdef 80%, white);box-shadow:0 4px 8px rgba(0, 0, 0, 0.25), inset 1px 2px 3px #334455;border:2px solid rgba(255, 0, 0, 0.5)}").unwrap();
    std::fs::write(dir.join("logo.svg"),br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 30" width="60" height="30"><g transform="translate(5 2)"><path id="wave" fill="#ff8800" d="M0 0 Q20 20 40 0 L40 24 L0 24 Z"/></g></svg>"##).unwrap();
    std::fs::write(
        dir.join("photo.png"),
        resvg::tiny_skia::Pixmap::new(30, 20)
            .unwrap()
            .encode_png()
            .unwrap(),
    )
    .unwrap();
    let result = read(source, Some(&path));
    std::fs::remove_dir_all(&dir).unwrap();
    let (doc, missed) = result.unwrap();
    assert_eq!(missed, 0);
    let bytes = super::archive::encode(&doc).unwrap();
    let saved = super::archive::read(std::io::Cursor::new(bytes)).unwrap();
    let page = crate::export::encode(&saved.layers, 1, "HTML", None).unwrap();
    let markup = std::str::from_utf8(&page).unwrap();
    assert!(!markup.contains("photo.png") && !markup.contains("logo.svg"));
    assert!(markup.contains("linearGradient") && markup.contains("data:image/png"));
    let mut reopened = import(&page).unwrap();
    for d in [&doc, &saved, &reopened] {
        let card = &d.layers[1];
        assert_eq!(card.style.stops, [(40, 0x445566), (80, 0xabcdef)]);
        assert_eq!(
            (card.style.gradient, card.fill, card.style.end_color),
            (1, 0x112233, 0xffffff)
        );
        assert_eq!(
            (card.style.stroke_color, card.style.stroke_alpha),
            (0xff0000, 50)
        );
        assert_eq!((card.style.effect, card.style.strength), (1, 25));
        assert_eq!(card.style.extra_effects.len(), 1);
        let inner = &card.style.extra_effects[0];
        assert_eq!((inner.effect, inner.tint, inner.blur), (0, 0x334455, 3));
        let wave = d.layers.iter().find(|l| l.name == "wave").unwrap();
        let frame = &d.layers[wave.parent.unwrap()];
        assert_eq!(
            (frame.w, frame.h, wave.x - frame.x, wave.w),
            (120, 60, 10, 80)
        );
        assert_eq!((wave.kind, wave.fill), (3, 0xff8800));
        assert_eq!(
            d.layers.iter().filter(|l| l.style.curves.is_some()).count(),
            2
        );
        assert_eq!(
            d.layers.iter().filter(|l| l.style.bitmap.is_some()).count(),
            1
        );
    }
    reopened
        .layers
        .iter_mut()
        .find(|l| l.name == "wave")
        .unwrap()
        .fill = 0x123456;
    let svg = crate::export::encode(&reopened.layers, 1, "SVG", None).unwrap();
    assert!(String::from_utf8_lossy(&svg).contains("#123456"));
    let png = crate::export::encode(&reopened.layers, 1, "PNG", None).unwrap();
    assert!(resvg::tiny_skia::Pixmap::decode_png(&png).is_ok());
}

#[test]
fn svg_with_unsupported_paint_falls_back_as_one_image() {
    let doc=import(br##"<svg width="40" height="20"><defs><linearGradient id="fade" spreadMethod="reflect"><stop stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="10" height="10"/><rect x="10" width="30" height="20" fill="url(#fade)"/></svg>"##).unwrap();
    assert_eq!(doc.layers.len(), 2);
    assert!(doc.layers[1].style.bitmap.is_some());
}

#[test]
fn picture_sources_and_vertical_gradient_render_offline() {
    let source=br##"<picture><source media="print" srcset="unused.png"><source srcset="data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='10'%20height='10'%3E%3Crect%20width='10'%20height='10'/%3E%3C/svg%3E 1x"><img src="missing.png"></picture>"##;
    let (doc, missed) = read(source, None).unwrap();
    assert_eq!(missed, 0);
    assert_eq!(doc.layers.len(), 4);
    assert_eq!(doc.layers[3].kind, 3);
    let doc = import(
        br#"<div style="width:20px;height:100px;background:linear-gradient(red,blue)"></div>"#,
    )
    .unwrap();
    let png = crate::export::encode(&doc.layers, 1, "PNG", None).unwrap();
    let pix = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
    let pixel = pix.pixel(10, 25).unwrap();
    assert!((180..=200).contains(&pixel.red()) && (55..=75).contains(&pixel.blue()));
}

#[test]
fn radial_paint_and_shadow_reset() {
    let doc=import(br#"<div style="background:radial-gradient(circle,rgba(255, 0, 0, 0.5) 20%,rgba(0, 0, 255, 0.5) 75%);box-shadow:1px 2px black,3px 4px red;box-shadow:none"></div>"#).unwrap();
    let l = &doc.layers[1];
    assert_eq!((l.style.gradient, l.style.alpha), (2, 50));
    assert_eq!(l.style.stops, [(20, 0xff0000), (75, 0x0000ff)]);
    assert!(!l.shadow && l.style.extra_effects.is_empty());
}

#[test]
fn dashboard_constraints_survive_both_file_formats() {
    let source=br#"<style>
    main{display:grid;grid-template-columns:64px repeat(2,minmax(0, 1fr));grid-template-rows:48px 90px;gap:8px;width:320px}
    header{grid-column:span 3;display:flex;align-items:baseline;gap:8px;padding-inline:12px 16px}
    aside{grid-row:span 1}section{grid-column:auto / span 2}
    button{flex:0 0 64px;height:24px}
    article{flex:1;min-width:4rem;max-width:14rem;height:24px}
    </style><main><header><button>OK</button><article>Title</article></header><aside></aside><section></section></main>"#;
    let doc = import(source).unwrap();
    let saved =
        super::archive::read(std::io::Cursor::new(super::archive::encode(&doc).unwrap())).unwrap();
    let page = crate::export::encode(&saved.layers, 1, "HTML", None).unwrap();
    let reopened = import(&page).unwrap();
    for doc in [&doc, &saved, &reopened] {
        let find = |name: &str| doc.layers.iter().find(|l| l.name == name).unwrap();
        let main = find("main");
        let head = find("header");
        let panel = find("section");
        let article = find("article");
        assert_eq!(main.style.tracks.as_ref().unwrap()[0], [64, -1, -1]);
        assert_eq!(head.style.span, [3, 1]);
        assert_eq!(head.w, 320);
        assert_eq!(head.style.insets, Some([0, 16, 0, 12]));
        assert!(head.style.text_baseline);
        assert_eq!(
            (panel.style.span, panel.x, panel.y, panel.w),
            ([2, 1], 72, 56, 248)
        );
        assert_eq!(
            (article.style.minimum, article.style.maximum),
            ([64, 0], [224, 0])
        );
        assert!(article.style.sizing[0] == document::Size::Fill);
        assert_eq!((find("button").w, article.w), (64, 220));
    }
}

#[test]
fn aspect_and_inset_use_the_parent_box() {
    let doc=import(br#"<section style="position:relative;width:320px;aspect-ratio:16 / 9"><div style="position:absolute;inset:8px 12px 16px 24px"></div></section>"#).unwrap();
    let parent = &doc.layers[1];
    let child = &doc.layers[2];
    assert_eq!((parent.w, parent.h), (320, 180));
    assert_eq!((child.x, child.y, child.w, child.h), (24, 8, 284, 156));
    assert!(child.style.absolute);
}

#[test]
fn scoped_css_variables_survive_native_archive_without_leaking_into_portable_html() {
    let source=br#"<style>
    :root{--brand:#1267ef;--action:var(--brand);--radius:8px;--body:1.25rem;--unused:123px}
    .card{background:var(--action);border-radius:var(--radius);color:var(--brand);font-size:var(--body)}
    .local{--brand:#aa4422;background:var(--brand);border-bottom-left-radius:12px}
    </style><div class="card">Title</div><div class="card local">Second</div><div style="background:var(--missing,#aaa)"></div>"#;
    let doc = import(source).unwrap();
    let saved =
        super::archive::read(std::io::Cursor::new(super::archive::encode(&doc).unwrap())).unwrap();
    for doc in [&doc, &saved] {
        assert_eq!(doc.collections, ["CSS"]);
        assert_eq!(doc.variables.len(), 5);
        let token = |l: usize, field: &str| {
            doc.variables
                .iter()
                .find(|v| v.id == doc.layers[l].bindings[field])
                .unwrap()
        };
        assert_eq!(token(1, "Fill").alias, Some(token(4, "Fill").id));
        assert_eq!(token(1, "Radius").value, "8");
        assert_eq!(token(4, "Font Size").value, "20");
        assert_eq!(token(2, "Fill").value, "AA4422");
        assert_eq!(token(2, "Fill").id, token(5, "Fill").id);
        assert_ne!(token(4, "Fill").id, token(5, "Fill").id);
        assert!(!doc.layers[2].bindings.contains_key("Radius"));
        assert_eq!(doc.layers[2].style.corners, Some([8, 8, 12, 8]));
        assert!(doc.layers[3].bindings.is_empty());
        assert!(doc.variables.iter().all(|v| v.name != "unused"));
    }
    let html = crate::export::encode(&saved.layers, 1, "HTML", None).unwrap();
    let portable = import(&html).unwrap();
    assert!(portable.variables.is_empty());
    assert!(portable.layers.iter().all(|l| l.bindings.is_empty()));
    assert_eq!(portable.layers[1].fill, 0x1267ef);
}

#[test]
fn side_borders_and_individual_corners_keep_their_geometry() {
    for (side, idx) in [("top", 1), ("right", 2), ("bottom", 3), ("left", 4)] {
        let source = format!(
            "<div style='width:80px;height:40px;border-{side}:3px solid rgba(10, 20, 30, 0.5);border-radius:4px;border-top-right-radius:8px;border-bottom-right-radius:12px'></div>"
        );
        let doc = import(source.as_bytes()).unwrap();
        let page = crate::export::encode(&doc.layers, 1, "HTML", None).unwrap();
        let d = import(&page).unwrap();
        let l = &d.layers[1];
        assert_eq!(l.style.stroke_side, idx);
        assert_eq!(
            (l.style.weight, l.style.stroke_color, l.style.stroke_alpha),
            (3, 0x0a141e, 50)
        );
        assert_eq!(l.radii(), [4, 8, 4, 12]);
        assert_eq!((l.w, l.h), if idx % 2 == 0 { (83, 40) } else { (80, 43) });
    }
}

#[test]
fn css_animation_samples_native_tracks_after_offline_roundtrips() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("index.html");
    let html = br#"<link rel=stylesheet href="motion.css"><div class=tile></div>"#;
    std::fs::write(&path, html).unwrap();
    std::fs::write(dir.join("motion.css"),r#"
        @keyframes fly{
            from { transform: none; opacity:0; border-radius:0px; background-color:#000 }
            to { transform: translate(50%, 20px) rotate(.5turn) scale(1.5); opacity:1; border-radius:20px; background-color:var(--target) }
        }
        .tile{--target:#fff;width:120px;height:80px;background:black;transform-origin:left top;animation:fly 1500ms linear 250ms 2 alternate both}
    "#).unwrap();
    let result = read(html, Some(&path));
    std::fs::remove_dir_all(dir).unwrap();
    let (doc, missed) = result.unwrap();
    assert_eq!(missed, 0);
    let saved =
        super::archive::read(std::io::Cursor::new(super::archive::encode(&doc).unwrap())).unwrap();
    let page = crate::export::encode(&saved.layers, 1, "HTML", None).unwrap();
    assert!(
        std::str::from_utf8(&page)
            .unwrap()
            .contains("@keyframes micron-1-4")
    );
    let portable = import(&page).unwrap();
    for d in [&doc, &saved, &portable] {
        let layer = &d.layers[1];
        assert_eq!(layer.style.motion_origin, [0, 0]);
        assert_eq!(layer.style.keys.len(), 18);
        assert_eq!(layer.style.keys, doc.layers[1].style.keys);
        assert_eq!(d.backgrounds[0].duration_ms, 4000);
        let pose = |t| crate::motion::pose_at(&d.layers, layer, t);
        assert_eq!(pose(100).opacity, 0);
        let mid = pose(1000);
        assert_eq!(
            (mid.w, mid.h, mid.opacity, mid.angle, mid.radius),
            (150, 100, 50, 90, 10)
        );
        assert_eq!(mid.fill, 0x808080);
        assert_eq!(pose(2500).opacity, 50);
        assert_eq!(pose(3250).opacity, 0);
        let end = layer
            .style
            .keys
            .iter()
            .find(|k| k.track == 1 && k.ms == 1750)
            .unwrap();
        assert_eq!((end.x - layer.x, end.y - layer.y), (60, 20));
    }
}

#[test]
fn css_longhands_combine_disjoint_tracks_and_keep_function_commas() {
    let d=import(br#"<style>
    .tile{width:100px;height:40px;animation-name:fade, slide;animation-duration:1s,2s;animation-timing-function:linear,cubic-bezier(0.1,0.2,0.3,0.4);animation-fill-mode:both}
    @keyframes fade{0%,100%{opacity:0}50%{opacity:100%}}
    @keyframes slide{to{transform:translateX(50%)}}
    </style><div class=tile></div>"#).unwrap();
    let l = &d.layers[1];
    assert_eq!(l.style.keys.len(), 5);
    assert_eq!(l.style.keys[0].curve, Some([100, 200, 300, 400]));
    assert_eq!(crate::motion::pose_at(&d.layers, l, 250).opacity, 50);
    assert_eq!(crate::motion::pose_at(&d.layers, l, 2000).x, l.x + 50);
}

#[test]
fn css_split_offsets_animate_transparent_layers_and_independent_transform_lists() {
    let d=import(br#"<style>
    @keyframes tint{to{opacity:0}100%{background-color:red}}
    @keyframes move{to{translate:50% 5px;rotate:45deg;scale:2}}
    </style><div style="width:80px;height:40px;animation-duration:1s,2s;animation-fill-mode:both;animation-name:tint,move;animation-timing-function:linear"></div>"#).unwrap();
    let l = &d.layers[1];
    assert!(l.filled);
    assert_eq!(l.style.alpha, 0);
    let mid = crate::motion::pose_at(&d.layers, l, 500);
    assert_eq!((mid.fill_alpha, mid.opacity), (50, 50));
    let end = crate::motion::pose_at(&d.layers, l, 2000);
    assert_eq!((end.w, end.h, end.angle, end.fill), (160, 80, 45, 0xff0000));
    assert!(
        l.style
            .keys
            .iter()
            .any(|k| k.ms == 2000 && k.track == 1 && k.x == l.x + 40 && k.y == l.y + 5)
    );
}

#[test]
fn dynamic_svg_smil_import_is_native_and_offline() {
    let svg=br##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80">
        <rect width="20" height="20" fill="red">
            <animate attributeName="fill" values="#ff0000;#00ff00;#0000ff" keyTimes="0;0.25;1" dur="2s" fill="freeze"/>
            <animateTransform attributeName="transform" type="translate" from="0 0" to="40 20" dur="2s" fill="freeze"/>
        </rect>
        <circle id="orb" cx="70" cy="20" r="8" fill="blue">
            <animate attributeName="opacity" from="0" to="1" begin="0.5s" dur="1s" repeatCount="2" fill="freeze"/>
            <animate attributeName="opacity" from="0" to="1" begin="click" dur="1s"/>
        </circle>
    </svg>"##;
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("art.svg"), svg).unwrap();
    std::fs::write(dir.join("index.html"), "").unwrap();
    let external = read(
        br#"<img src="art.svg" style="width:240px;height:160px">"#,
        Some(&dir.join("index.html")),
    );
    std::fs::remove_dir_all(dir).unwrap();
    let (external, missed) = external.unwrap();
    assert_eq!(missed, 0);
    let saved = super::archive::read(std::io::Cursor::new(
        super::archive::encode(&external).unwrap(),
    ))
    .unwrap();
    for (doc, scale) in [(import(svg).unwrap(), 1), (saved, 2)] {
        assert_eq!(doc.layers.len(), 4);
        let l = &doc.layers[2];
        assert_eq!(l.name, "Vector");
        let sample = crate::motion::pose_at(&doc.layers, l, 500);
        assert_eq!(sample.fill, 0x00ff00);
        assert_eq!((sample.x - l.x, sample.y - l.y), (10 * scale, 5 * scale));
        let orb = &doc.layers[3];
        assert_eq!(crate::motion::pose_at(&doc.layers, orb, 2000).opacity, 50);
        assert_eq!(doc.backgrounds[0].duration_ms, 3000);
    }
}

#[test]
fn dynamic_svg_nested_motion_and_property_precedence() {
    let mut doc=import(br#"<style>
    @keyframes paint {
        from {background-color:black;border-color:red;border-width:2px;border-radius:4px;opacity:0.2}
        to {background-color:white;border-color:blue;border-width:6px;border-radius:12px;opacity:1}
    }
    </style><section style="width:240px;height:150px;overflow:hidden"><div style="width:100px;height:60px;background:black;border:2px solid red;animation:paint 1s linear both"></div></section>"#).unwrap();
    for id in [1, 2] {
        let layer = &mut doc.layers[id];
        let start = document::Key::from_layer(layer, 0);
        let end = document::Key {
            ms: 1000,
            x: start.x + 40,
            opacity: 60,
            ..start
        };
        layer.style.keys.extend([start, end]);
        layer.style.keys.sort_by_key(|k| (k.ms, k.track));
    }
    for format in ["HTML", "SVG"] {
        let data = crate::export::encode(&doc.layers, 1, format, None).unwrap();
        let text = std::str::from_utf8(&data).unwrap();
        assert_eq!(text.matches("class=\"m-pose-1\"").count(), 2);
        assert_eq!(text.matches("@keyframes micron-2-4 ").count(), 1);
        assert!(
            text.contains("fill: #FFFFFF")
                && text.contains("stroke: #0000FF")
                && text.contains("stroke-width: 6px")
                && text.contains("rx: 12px")
        );
        assert!(!text.contains("<script"));
        if format == "HTML" {
            assert_eq!(
                import(&data).unwrap().layers[2].style.keys,
                doc.layers[2].style.keys
            );
        } else {
            assert!(!text.contains("data-drawing") && !text.contains("data-motion"));
            assert!(resvg::usvg::roxmltree::Document::parse(text).is_ok());
        }
    }
}

#[test]
fn dynamic_svg_embedded_css_and_smil_share_tracks() {
    let doc=import(br#"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="80">
        <style>
        @keyframes shift {from{transform:none;fill:red}to{transform:translate3d(30px,10px,0) scale3d(150%,100%,1);fill:blue}}
        .active {animation:shift 2s linear both}
        </style>
        <rect width="10" height="10" />
        <rect class="active" x="20" y="10" width="40" height="20">
            <animate attributeName="opacity" from="1" to="0" dur="2s" fill="freeze"/>
        </rect>
    </svg>"#).unwrap();
    assert!(doc.layers[2].style.keys.is_empty());
    let l = &doc.layers[3];
    let pose = crate::motion::pose_at(&doc.layers, l, 1000);
    assert_eq!(
        (pose.w, pose.h, pose.opacity, pose.fill),
        (50, 20, 50, 0x800080)
    );
    assert_eq!((pose.x - l.x, pose.y - l.y), (10, 5));
}

#[test]
fn dynamic_svg_path_trim_roundtrip() {
    let mut doc=import(br#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80"><path fill="none" stroke="black" d="M10 10 Q60 70 110 10"/></svg>"#).unwrap();
    let l = &mut doc.layers[2];
    l.style.trim_start = 10;
    l.style.trim_end = 80;
    let first = document::Key {
        track: 19,
        trim_end: 20,
        ..document::Key::from_layer(l, 0)
    };
    l.style.keys = vec![
        first,
        document::Key {
            ms: 1000,
            trim_end: 100,
            ..first
        },
    ];
    for format in ["HTML", "SVG"] {
        let data = crate::export::encode(&doc.layers, 1, format, None).unwrap();
        let source = std::str::from_utf8(&data).unwrap();
        assert!(source.contains("pathLength=\"100\"") && source.contains("--micron-end: 20;"));
        if format == "HTML" {
            let reopened = import(&data).unwrap();
            let layer = &reopened.layers[2];
            assert_eq!((layer.style.trim_start, layer.style.trim_end), (10, 80));
            assert_eq!(
                crate::motion::pose_at(&reopened.layers, layer, 500).trim_end,
                60
            );
        }
    }
}

#[test]
fn editable_svg_gradient_axes_and_disconnected_strokes() {
    let doc=import(br##"<svg width="200" height="100" xmlns="http://www.w3.org/2000/svg">
    <defs>
      <linearGradient id="sky" x2="0%" y2="100%"><stop stop-color="#112233"/><stop offset="40%" stop-color="red"/><stop offset="1" stop-color="#aabbcc"/></linearGradient>
      <radialGradient id="spot"><stop stop-color="white"/><stop offset="1" stop-color="black"/></radialGradient>
    </defs>
    <rect width="100" height="80" fill="url(#sky)" fill-opacity=".6"/>
    <circle cx="140" cy="40" r="30" fill="url(#spot)"/>
    <path fill="none" stroke="blue" stroke-width="3" stroke-linecap="round" stroke-linejoin="bevel" d="M10 80 L60 80 M80 80 Q100 100 120 80"/>
    </svg>"##).unwrap();
    assert_eq!(doc.layers.len(), 6);
    let page = crate::export::encode(&doc.layers, 1, "HTML", None).unwrap();
    let reopened = import(&page).unwrap();
    for d in [&doc, &reopened] {
        let l = &d.layers[2];
        assert_eq!(
            (l.style.gradient, l.style.gradient_angle, l.style.alpha),
            (1, 90, 60)
        );
        assert_eq!((l.fill, l.style.end_color), (0x112233, 0xaabbcc));
        assert_eq!(l.style.stops, [(40, 0xff0000)]);
        assert_eq!(d.layers[3].style.gradient, 2);
        assert!(d.layers[3].style.stops.is_empty());
        let [a, _, _, b, x, y] = d.layers[3].style.gradient_to_layer(60., 60.);
        assert!(
            (a - 60.).abs() < 0.001
                && (b - 60.).abs() < 0.001
                && x.abs() < 0.001
                && y.abs() < 0.001
        );
        let line = &d.layers[4];
        assert_eq!(
            (
                line.w,
                line.style.weight,
                line.style.cap,
                line.style.stroke_join
            ),
            (50, 3, 1, 2)
        );
        assert!(d.layers[5].style.curves.is_some());
    }
}

#[test]
fn typography_computed_units_and_gradient_hard_edges() {
    let doc=import(br#"<section style="font:700 20px/1.5 'Georgia',serif"><u style="letter-spacing:.1em;font-size:150%">Sample</u><del style="line-height:125%;font-size:1.2em">Old</del><code>Code</code></section><div style="height:40px;background:linear-gradient(.25turn,red 0% 30%, blue 30% 65%,white)"></div>"#).unwrap();
    let data = crate::export::encode(&doc.layers, 1, "HTML", None).unwrap();
    let reopened = import(&data).unwrap();
    for d in [&doc, &reopened] {
        let text = |v: &str| d.layers.iter().find(|l| l.content == v).unwrap();
        let s = text("Sample");
        assert_eq!(
            (
                s.font_size,
                s.style.family,
                s.style.font_weight,
                s.style.line_height,
                s.style.tracking,
                s.style.decoration
            ),
            (30, 2, 700, 45, 3, 1)
        );
        let old = text("Old");
        assert_eq!(
            (old.font_size, old.style.line_height, old.style.decoration),
            (24, 30, 2)
        );
        assert_eq!(document::FONTS[text("Code").style.family], "JetBrains Mono");
        let ramp = d.layers.iter().find(|l| l.style.gradient == 1).unwrap();
        assert_eq!(ramp.style.gradient_angle, 0);
        assert_eq!(ramp.style.stops, [(30, 0xff0000), (30, 0xff), (65, 0xff)]);
    }
}

#[test]
fn imported_ellipses_keep_offset_and_stop_opacity() {
    for input in [
        r#"<div style="width:100px;height:100px;background:radial-gradient(ellipse 79% 40% at 33% 24%, white 10%,rgba(0,0,255,0.5) 60%,transparent)"></div>"#,
        r##"<svg width="100" height="100" xmlns="http://www.w3.org/2000/svg"><defs><radialGradient id="g" gradientTransform="matrix(1.58 0 0 0.8 -0.46 -0.16)"><stop offset="10%" stop-color="white"/><stop offset="60%" stop-color="blue" stop-opacity=".5"/><stop offset="1" stop-opacity="0"/></radialGradient></defs><rect width="100" height="100" fill="url(#g)"/></svg>"##,
    ] {
        let doc = import(input.as_bytes()).unwrap();
        let html = crate::export::encode(&doc.layers, 1, "HTML", None).unwrap();
        let reopened = import(&html).unwrap();
        for d in [&doc, &reopened] {
            let l = d.layers.iter().find(|l| l.style.gradient == 2).unwrap();
            assert_eq!(l.style.stop_alpha, [100, 100, 50, 0]);
            assert_eq!(l.style.stops, [(10, 0xffffff), (60, 0xff)]);
            let [a, _, _, b, _, _] = l.style.gradient_to_layer(100., 100.);
            let (x, y) = l.style.gradient_center(100., 100.);
            assert!(
                (a - 158.).abs() < 0.001
                    && (b - 80.).abs() < 0.001
                    && (x - 33.).abs() < 0.001
                    && (y - 24.).abs() < 0.001
            );
        }
    }
}

#[test]
fn dashed_svg_reopens_as_an_editable_stroke() {
    let doc=import(br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="60"><path d="M2 2 L72 44" fill="none" stroke="red" stroke-width="0.75" stroke-dasharray="3 2" stroke-linecap="round"/></svg>"##).unwrap();
    let page = crate::export::encode(&doc.layers, 1, "HTML", None).unwrap();
    let reopened = import(&page).unwrap();
    for d in [&doc, &reopened] {
        let l = d.layers.iter().find(|l| l.stroke).unwrap();
        assert_eq!(l.style.stroke_dash.as_deref(), Some([3, 2].as_slice()));
        assert_eq!(l.style.stroke_width(), 0.75);
        assert_eq!(l.style.cap, 1);
    }
}
