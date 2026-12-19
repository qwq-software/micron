// The native canvas and the SVG rasterizer must see the same font files.
macro_rules! face {
    ($file:literal) => {
        (
            $file,
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/", $file)).as_slice(),
        )
    };
}

pub(crate) static BUNDLED: &[(&str, &[u8])] = &[
    face!("Inter_400Regular.ttf"),
    face!("Inter_500Medium.ttf"),
    face!("Inter_700Bold.ttf"),
    face!("NotoSansSC_400Regular.ttf"),
    face!("NotoSerifSC_400Regular.ttf"),
    face!("Lato_400Regular.ttf"),
    face!("Lato_700Bold.ttf"),
    face!("Montserrat_400Regular.ttf"),
    face!("Montserrat_700Bold.ttf"),
    face!("Nunito_400Regular.ttf"),
    face!("Nunito_700Bold.ttf"),
    face!("SpaceGrotesk_400Regular.ttf"),
    face!("SpaceGrotesk_700Bold.ttf"),
    face!("PlayfairDisplay_400Regular.ttf"),
    face!("PlayfairDisplay_700Bold.ttf"),
    face!("SourceSerif4_400Regular.ttf"),
    face!("SourceSerif4_700Bold.ttf"),
    face!("JetBrainsMono_400Regular.ttf"),
    face!("JetBrainsMono_700Bold.ttf"),
];

#[test]
fn bundled_families_resolve_without_system_fonts() {
    use resvg::usvg::fontdb::{Database, Family, Query, Weight};
    let mut db = Database::new();
    for &(file, bytes) in BUNDLED {
        let before = db.faces().count();
        db.load_font_data(bytes.to_vec());
        assert_eq!(db.faces().count(), before + 1, "{file}");
    }
    for name in crate::layout::FONTS {
        if matches!(name, "Arial" | "Georgia" | "Menlo" | "PingFang SC") {
            continue;
        }
        let chinese = matches!(name, "Noto Sans SC" | "Noto Serif SC");
        let weights: &[u16] = match name {
            "Inter" => &[400, 500, 700],
            _ if chinese => &[400],
            _ => &[400, 700],
        };
        for &weight in weights {
            let id = db
                .query(&Query {
                    families: &[Family::Name(name)],
                    weight: Weight(weight),
                    ..Default::default()
                })
                .unwrap_or_else(|| panic!("missing {name} {weight}"));
            assert_eq!(db.face(id).unwrap().weight, Weight(weight), "{name}");
            db.with_face_data(id, |bytes, index| {
                let font = skrifa::FontRef::from_index(bytes, index).unwrap();
                let cmap = skrifa::charmap::Charmap::new(&font);
                for c in (if chinese {
                    "中文设计Aa"
                } else {
                    "Micron012"
                })
                .chars()
                {
                    assert!(cmap.map(c).is_some(), "{name} {weight} missing {c}");
                }
            })
            .unwrap();
        }
    }
}
