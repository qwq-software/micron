use crate::*;
pub(crate) use micron_vector::faces::markup;

pub(crate) fn paint(ed: Editor, i: usize, x: f32, y: f32) {
    let l = ed.get(i);
    if l.locked || ed.ancestors_match(i, |_, p| p.locked) {
        return;
    }
    let seed = seed(&l, ed.zoom_factor(), x, y);
    if !seed.iter().all(|v| (0.0..=1.0).contains(v)) {
        return;
    }
    let mut l = l;
    if ed.vector.get() == Some(i)
        && l.points.is_empty()
        && let Some(points) = micron_vector::editable_points(&l)
    {
        micron_vector::set_path(&mut l, points);
    }
    match toggle(&mut l, seed) {
        Ok(()) => ed.edit(i, |layer| *layer = l),
        Err(msg) => ed.notify(msg),
    }
}
pub(crate) fn toggle(l: &mut Layer, seed: [f64; 2]) -> Result<(), &'static str> {
    micron_vector::faces::toggle(l, seed, BLUE)
}

pub(crate) fn seed(l: &Layer, z: f32, x: f32, y: f32) -> [f64; 2] {
    let z = z as f64;
    let (w, h) = (l.exact(2), l.exact(3));
    let (dx, dy) = (x as f64 / z - w / 2., y as f64 / z - h / 2.);
    let (s, c) = (l.angle as f64).to_radians().sin_cos();
    let seed = [
        0.5 + (c * dx + s * dy) / w * if l.flip_x { -1. } else { 1. },
        0.5 + (c * dy - s * dx) / h * if l.flip_y { -1. } else { 1. },
    ];
    seed
}
