use micron_document::document::{Document, Layer, validate};

fn stack(n: usize) -> Document {
    let mut d = Document::blank();
    d.layers = vec![Layer::new("Frame", 0); n];
    for (i, layer) in d.layers.iter_mut().enumerate() {
        layer.kind = 1;
        layer.parent = i.checked_sub(1);
    }
    d.order = (0..n).collect();
    d
}

#[test]
fn depth_limit_is_independent_of_paint_order() {
    for reverse in [true, false] {
        let mut d = stack(130);
        if reverse {
            d.order.reverse();
        }
        assert!(validate(&d).is_err());
        d.layers[129].parent = Some(127);
        validate(&d).unwrap();
        d.layers[0].parent = Some(2);
        assert!(validate(&d).is_err());
    }
}

#[test]
fn selection_cannot_reference_deleted_or_duplicate_layers() {
    let mut d = stack(3);
    d.order.pop();
    for selection in [vec![1, 1], vec![2], vec![usize::MAX]] {
        d.selection = selection;
        assert!(validate(&d).is_err());
    }
    d.selection = vec![0, 1];
    validate(&d).unwrap();
    d.order = vec![0, 0];
    assert!(validate(&d).is_err());
}

#[test]
fn full_page_selection_and_deep_shared_ancestry() {
    let mut d = stack(10_000);
    for layer in &mut d.layers[128..] {
        layer.parent = Some(127);
    }
    d.selection = d.order.clone();
    let start = std::time::Instant::now();
    validate(&d).unwrap();
    eprintln!("10k layer validation {:?}", start.elapsed());
    d.order.remove(127);
    d.selection.clear();
    assert!(validate(&d).is_err());
}
