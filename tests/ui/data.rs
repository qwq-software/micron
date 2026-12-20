use micron_document::document::{self, Layer};
pub fn variables() -> Vec<document::Variable> {
    [
        ("Radius", "Control", "4"),
        ("Radius", "Small", "2"),
        ("Radius", "None", "0"),
        ("Dark", "Blue", "0D99FF"),
        ("Light", "Blue", "0D99FF"),
        ("Light", "Purple", "8638E5"),
    ]
    .into_iter()
    .enumerate()
    .map(|(id, (group, name, value))| document::Variable {
        formula: None,
        collection: "Collection 1".into(),
        modes: None,
        alias: None,
        id: id as u64,
        group: group.into(),
        name: name.into(),
        value: value.into(),
    })
    .collect()
}

pub fn document() -> document::Document {
    let mut d = document::Document::blank();
    d.title = "Micron".into();
    d.pages = vec!["⭐ Icon".into(), "🧩 Components".into(), "🖥️ UI".into()];
    d.backgrounds.resize(3, Default::default());
    d.page = 1;
    d.variables = variables();
    let names = [
        "Symbol / Compass / 24",
        "Prototype destination",
        "Example / 示例导航",
        "Light / Components",
    ];
    for (i, name) in names.into_iter().enumerate() {
        let mut layer = Layer::new(name, 1);
        layer.x = i as i32 * 400;
        (layer.w, layer.h) = if i == 0 { (24, 24) } else { (240, 96) };
        layer.filled = i != 0;
        layer.component = i < 3;
        d.layers.push(layer);
    }
    d.order = (0..d.layers.len()).rev().collect();
    d.selection = vec![0];
    d
}
