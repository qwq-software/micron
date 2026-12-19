use nsh_core::{
    element::Root,
    geometry::{point, px},
    platform::{Idiom, Os},
};
use nsh_testing::Headless;

mod drawing;
mod motion;
mod panels;
mod projects;
mod scale;
mod services;

// The headless layout API reports pre-transform coordinates. Include the
// native wrapper's presentation transform when checking an in-flight drag.
fn presentation(
    app: &mut Headless,
    layer: usize,
) -> impl Fn(&Headless, &str) -> nsh_core::geometry::Bounds<nsh_core::geometry::Points> + use<> {
    use nsh_core::{MountItem, TransformKind};
    use std::sync::{Arc, Mutex};
    let placement = app.screen().id(&format!("id:placement-{layer}")).unwrap();
    let target = format!("id:object-{layer}");
    let offset = Arc::new(Mutex::new([0., 0.]));
    let out = offset.clone();
    app.observe(move |_, batch| {
        for item in &batch.items {
            if let MountItem::ViewStyle { id, style } = item
                && *id == placement
            {
                let mut delta = [0., 0.];
                for op in style.transform.ops() {
                    match op.kind {
                        TransformKind::TranslateX => delta[0] += op.value,
                        TransformKind::TranslateY => delta[1] += op.value,
                        _ => {}
                    }
                }
                *out.lock().unwrap() = delta;
            }
        }
    });
    move |app, id| {
        let mut rect = app.screen().layout(id).unwrap().unwrap().bounds;
        if id == target {
            let [x, y] = *offset.lock().unwrap();
            rect.origin.x.0 += x;
            rect.origin.y.0 += y;
        }
        rect
    }
}
