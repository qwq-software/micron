use resvg::usvg;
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

pub(crate) fn raster_options(has_text: bool) -> usvg::Options<'static> {
    let mut opt = usvg::Options::default();
    if has_text {
        let fallback = usvg::FontResolver::default_fallback_selector();
        let resolve: usvg::FallbackSelectionFn = Box::new(move |ch, used, db| {
            use usvg::fontdb::{Family, Query};
            let weight = used
                .first()
                .and_then(|id| db.face(*id))
                .map(|f| f.weight)
                .unwrap_or_default();
            for family in [
                "Noto Sans SC",
                "PingFang SC",
                "Hiragino Sans GB",
                "Microsoft YaHei",
                "Noto Sans CJK SC",
                "Noto Sans",
            ] {
                let Some(id) = db.query(&Query {
                    families: &[Family::Name(family)],
                    weight,
                    ..Default::default()
                }) else {
                    continue;
                };
                if !used.contains(&id)
                    && db.with_face_data(id, |bytes, index| {
                        skrifa::FontRef::from_index(bytes, index)
                            .ok()
                            .and_then(|face| skrifa::charmap::Charmap::new(&face).map(ch))
                            .is_some()
                    }) == Some(true)
                {
                    return Some(id);
                }
            }
            fallback(ch, used, db)
        });
        // Missing glyphs can otherwise rescan every installed font for each line.
        // IDs are local to a database; never reuse hits after a caller forks it.
        opt.font_resolver.select_fallback = Box::new(move |ch, used, db| {
            use usvg::fontdb::ID;
            type Choices = std::collections::HashMap<(char, Vec<ID>), Option<ID>>;
            thread_local! {static CHOICES:std::cell::RefCell<Choices>=std::cell::RefCell::default();}
            if used.len() > 16 || !FONTS.get().is_some_and(|fonts| Arc::ptr_eq(fonts, db)) {
                return resolve(ch, used, db);
            }
            let key = (ch, used.to_vec());
            if let Some(hit) = CHOICES.with(|c| c.borrow().get(&key).copied()) {
                return hit;
            }
            let found = resolve(ch, used, db);
            CHOICES.with(|c| {
                let mut c = c.borrow_mut();
                if c.len() >= 2048 {
                    c.clear();
                }
                c.insert(key, found);
            });
            found
        });
        opt.fontdb = active();
    }
    opt
}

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

use crate::{Layer, document};
use std::sync::{Arc, OnceLock};
use usvg::fontdb::{Database, Family, Query, Weight};

static FONTS: OnceLock<Arc<Database>> = OnceLock::new();
fn database() -> &'static Arc<Database> {
    FONTS.get_or_init(|| {
        let mut db = Database::new();
        for &(_, bytes) in BUNDLED {
            db.load_font_data(bytes.to_vec())
        }
        db.load_system_fonts();
        db.set_sans_serif_family("Inter");
        Arc::new(db)
    })
}
fn face(name: &str, weight: i32) -> Option<usvg::fontdb::ID> {
    let db = active();
    thread_local! { static FACES: std::cell::RefCell<std::collections::HashMap<(usize,String,i32),Option<usvg::fontdb::ID>>> = Default::default(); }
    FACES.with_borrow_mut(|cache| {
        let key = (Arc::as_ptr(&db) as usize, name.to_owned(), weight);
        if cache.len() >= 512 {
            cache.clear()
        }
        *cache
            .entry(key)
            .or_insert_with(|| resolve(&db, name, weight))
    })
}
pub fn installed(name: &str) -> bool {
    face(name, 400).is_some()
}
pub fn families() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut names: Vec<_> = database()
            .faces()
            .filter_map(|f| f.families.first())
            .filter(|(n, _)| document::valid_family(n) && !n.starts_with('.'))
            .map(|(name, _)| name.clone())
            .collect();
        names.sort_by_cached_key(|s| s.to_lowercase());
        names.dedup();
        names
    })
}

// Axis tags and ranges belong to a face, not necessarily the whole family.
pub(crate) fn axis_targets(source: &Layer) -> impl Fn(&Layer) -> bool + Copy + use<> {
    let id = face(source.font_name(), source.weight());
    move |l| l.kind == 4 && !l.locked && id.is_some() && face(l.font_name(), l.weight()) == id
}

pub fn axes(l: &Layer) -> Vec<(String, f32, f32, f32)> {
    use skrifa::MetadataProvider;
    let Some(id) = face(l.font_name(), l.weight()) else {
        return vec![];
    };
    active()
        .with_face_data(id, |data, index| {
            let Ok(font) = skrifa::FontRef::from_index(data, index) else {
                return vec![];
            };
            font.axes()
                .iter()
                .filter(|a| !a.is_hidden())
                .take(32)
                .map(|a| {
                    (
                        a.tag().to_string(),
                        a.min_value(),
                        a.default_value(),
                        a.max_value(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}
pub fn features(l: &Layer) -> Vec<([u8; 4], u32)> {
    let mut tags = vec![];
    if l.style.typography.small_caps {
        tags.push((*b"smcp", 1))
    }
    if l.style.typography.no_kerning {
        tags.push((*b"kern", 0))
    }
    tags
}
// Match the SVG shaper for advanced styles. Keep native fallback for missing
// glyphs so e.g. a CJK run in an otherwise Latin face remains measurable.
pub fn advance(l: &Layer, descriptor: &str, s: &str) -> Option<f32> {
    use harfrust::{
        Feature, ShapeOptions, ShaperData, ShaperInstance, Tag, UnicodeBuffer, Variation,
    };
    use skrifa::MetadataProvider;
    let opt = &l.style.typography;
    if s.is_empty()
        || (opt.family.is_none()
            && opt.axes.is_empty()
            && !opt.small_caps
            && !opt.no_kerning
            && l.style.runs.iter().all(|r| r.custom_family.is_none()))
    {
        return None;
    }
    let (weight, rest) = descriptor.split_once(' ')?;
    let (_, name) = rest.split_once(' ')?;
    let weight = weight.parse().ok()?;
    let id = face(name, weight)?;
    active().with_face_data(id, |data, index| {
        let font = harfrust::FontRef::from_index(data, index).ok()?;
        let em = font
            .metrics(
                skrifa::instance::Size::unscaled(),
                skrifa::instance::LocationRef::default(),
            )
            .units_per_em;
        let mut variations: Vec<_> = l
            .variations()
            .map(|(k, v)| Variation {
                tag: Tag::from_be_bytes(k.as_bytes().try_into().unwrap()),
                value: if k=="wght"{weight as f32}else{v},
            })
            .collect();
        if !opt.axes.contains_key("opsz") {
            variations.push(Variation {
                tag: Tag::new(b"opsz"),
                value: l.font_px(),
            })
        }
        let instance = ShaperInstance::from_variations(&font, &variations);
        thread_local! {
            static SHAPERS: std::cell::RefCell<std::collections::HashMap<usvg::fontdb::ID,std::rc::Rc<ShaperData>>> = Default::default();
        }
        let data = SHAPERS.with_borrow_mut(|cache|{
            if cache.len()>=32 && !cache.contains_key(&id){cache.clear()}
            cache.entry(id).or_insert_with(||std::rc::Rc::new(ShaperData::new(&font))).clone()
        });
        let shaper = data.shaper(&font).instance(Some(&instance)).build();
        let features: Vec<_> = features(l)
            .into_iter()
            .map(|(tag, v)| Feature::new(Tag::new(&tag), v, ..))
            .collect();
        let mut buf = UnicodeBuffer::new();
        buf.push_str(s);
        buf.guess_segment_properties();
        let result = shaper.shape(buf, ShapeOptions::new().features(&features));
        if em == 0 || result.glyph_infos().iter().any(|g| g.glyph_id == 0) {
            return None;
        }
        Some(
            result
                .glyph_positions()
                .iter()
                .map(|p| p.x_advance as f32)
                .sum::<f32>()
                * l.font_px()
                / em as f32,
        )
    })?
}
pub fn variations_css(l: &Layer) -> String {
    if l.style.typography.axes.is_empty() {
        return String::new();
    }
    l.variations()
        .map(|(tag, n)| format!("'{tag}' {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

// The system database remains the only automatic source for new projects.
// An imported font must not silently become an asset of an unrelated file.
static ACTIVE: std::sync::RwLock<Option<Arc<Database>>> = std::sync::RwLock::new(None);
fn active() -> Arc<Database> {
    ACTIVE
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| database().clone())
}
fn editable(data: &[u8]) -> bool {
    use skrifa::raw::TableProvider;
    if data.len() > micron_project::FACE_LIMIT || data.starts_with(b"ttcf") {
        return false;
    }
    let Ok(font) = skrifa::FontRef::new(data) else {
        return false;
    };
    // Full editable or installable embedding only. No preview-only fonts,
    // bitmap-only fonts, collections or ambiguous permission combinations.
    font.os2()
        .is_ok_and(|t| matches!(t.fs_type() & !0x100, 0 | 8))
        && font.cmap().is_ok()
        && font.head().is_ok()
        && font.name().is_ok()
}
fn source(b: &Arc<Vec<u8>>) -> usvg::fontdb::Source {
    usvg::fontdb::Source::Binary(b.clone())
}
pub(crate) fn same_family(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

// Keep the spelling supplied by the font, including localized family names.
pub(crate) fn family_label(name: &str) -> String {
    let name = name.trim();
    let db = active();
    face(name, 400)
        .and_then(|id| db.face(id))
        .and_then(|f| {
            f.families
                .iter()
                .find(|(family, _)| same_family(family, name))
        })
        .map_or_else(|| name.to_owned(), |(family, _)| family.clone())
}

fn resolve(db: &Database, name: &str, weight: i32) -> Option<usvg::fontdb::ID> {
    let name = name.trim();
    let query = |family: &str| {
        db.query(&Query {
            families: &[Family::Name(family)],
            weight: Weight(weight as u16),
            ..Default::default()
        })
    };
    // fontdb matches literally. Retry with the installed spelling only on a miss.
    query(name).or_else(|| {
        let (family, _) = db
            .faces()
            .flat_map(|f| &f.families)
            .find(|(family, _)| same_family(family, name))?;
        query(family)
    })
}
pub(crate) fn collect(doc: &document::Document) -> Vec<Arc<Vec<u8>>> {
    let mut result = vec![];
    visit(&doc.layers, &doc.order, &doc.embedded_fonts, |bytes| {
        let existing = doc
            .embedded_fonts
            .iter()
            .find(|b| std::ptr::eq(b.as_slice(), bytes));
        result.push(
            existing
                .cloned()
                .unwrap_or_else(|| Arc::new(bytes.to_vec())),
        )
    });
    result
}
pub(crate) fn visit(
    layers: &[Layer],
    order: &[usize],
    embedded: &[Arc<Vec<u8>>],
    mut accept: impl FnMut(&[u8]),
) -> usize {
    let mut used = std::collections::BTreeSet::new();
    for &i in order {
        let Some(l) = layers.get(i).filter(|l| l.kind == 4) else {
            continue;
        };
        used.insert((l.font_name(), l.weight()));
        for r in &l.style.runs {
            used.insert((r.font_name(), r.weight));
        }
    }
    if used.is_empty() {
        return 0;
    }
    let mut local = Database::new();
    for b in embedded {
        if editable(b) {
            local.load_font_source(source(b));
        }
    }
    let db = database();
    let mut left = micron_project::FONT_LIMIT;
    let mut count = 0;
    let mut skipped = 0;
    let mut seen = std::collections::HashSet::new();
    for (name, w) in used {
        let home = resolve(&local, name, w);
        let system = resolve(db, name, w);
        let distance = |d: &Database, id| {
            d.face(id)
                .map_or(i32::MAX, |f| (i32::from(f.weight.0) - w).abs())
        };
        let use_local = home
            .is_some_and(|i| distance(&local, i) <= system.map_or(i32::MAX, |j| distance(db, j)));
        let (d, id) = if use_local {
            (&local, home)
        } else {
            (db.as_ref(), system)
        };
        let Some(id) = id else {
            skipped += 1;
            continue;
        };
        if !seen.insert((use_local, id)) {
            continue;
        }
        let accepted = d.with_face_data(id, |data, index| {
            if count < 128 && index == 0 && data.len() <= left && editable(data) {
                left -= data.len();
                accept(data);
                count += 1;
                true
            } else {
                false
            }
        });
        if accepted != Some(true) {
            skipped += 1;
        }
    }
    skipped
}
pub(crate) fn activate(data: &[Arc<Vec<u8>>]) {
    if data.is_empty() {
        return;
    }
    use crate::{register_font, spawn};
    static TOTAL: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
    let mut total = TOTAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut db = active();
    let mut added = false;
    for b in data {
        if *total + b.len() > micron_project::FONT_LIMIT || !editable(b) {
            continue;
        }
        let mut probe = Database::new();
        probe.load_font_source(source(b));
        let Some(f) = probe.faces().next() else {
            continue;
        };
        let Some((name, _)) = f.families.first() else {
            continue;
        };
        if !document::valid_family(name)
            || resolve(&db, name, i32::from(f.weight.0))
                .and_then(|id| db.face(id))
                .is_some_and(|known| known.weight == f.weight)
        {
            continue;
        }
        Arc::make_mut(&mut db).load_font_source(source(b));
        *total += b.len();
        added = true;
        let registration = register_font(b.as_slice());
        spawn(async move {
            if let Err(err) = registration.await {
                eprintln!("Project font: {err}")
            }
        });
    }
    if added {
        *ACTIVE.write().unwrap_or_else(|e| e.into_inner()) = Some(db);
    }
}
