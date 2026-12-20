use super::*;

pub(super) fn eligible(ed: Editor, i: usize) -> bool {
    let l = ed.get(i);
    matches!(l.kind, 2 | 3 | 7)
        && l.style.bitmap.as_ref().is_none_or(|b| b.video.is_none())
        && !l.locked
        && !l.component
        && !l.instance
        && l.master_part.is_none()
        && l.source.is_none()
        && !ed.ancestors_match(i, |_, p| p.locked || p.instance)
        && ed.others.with(Vec::is_empty)
        && !ed.preview.get()
        && ed.motion.mode.get() != 3
}

// A fixed 3x3 mesh. Include the endpoints and midpoint exactly in the PNG so
// reopening an applied mesh recovers all nine colours without new file fields.
fn mesh_image(colors: [u32; 9]) -> image::RgbaImage {
    image::RgbaImage::from_fn(257, 257, |x, y| {
        let col = (x / 128).min(1);
        let row = (y / 128).min(1);
        let base = (row * 3 + col) as usize;
        let (u, v) = (x - col * 128, y - row * 128);
        let channel = |shift: u32| {
            let c = |i: usize| (colors[base + i] >> shift) & 255;
            let mix = |i| c(i) * (128 - u) + c(i + 1) * u;
            ((mix(0) * (128 - v) + mix(3) * v + 8192) / 16384) as u8
        };
        image::Rgba([channel(16), channel(8), channel(0), 255])
    })
}
pub(super) fn mesh_seed(l: &Layer) -> [u32; 9] {
    if let Some(b) = &l.style.bitmap
        && b.w > 0
        && b.h > 0
    {
        return std::array::from_fn(|n| {
            let (x, y) = (
                (n % 3) * (b.w - 1) as usize / 2,
                (n / 3) * (b.h - 1) as usize / 2,
            );
            let k = (y * b.w as usize + x) * 4;
            u32::from_be_bytes([0, b.pixels[k], b.pixels[k + 1], b.pixels[k + 2]])
        });
    }
    [
        l.fill, 0xbdb4ff, 0x6282ff, 0xffbfb2, 0xfce8ff, 0x70d3fe, 0xff80af, 0xffbc84, 0x7cebd8,
    ]
}
fn mesh_bitmap(colors: [u32; 9]) -> Result<media::Bitmap, &'static str> {
    let mut buf = std::io::Cursor::new(Vec::new());
    mesh_image(colors)
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|_| "Invalid image")?;
    media::Bitmap::load(buf.get_ref())
}
pub(super) fn controls(
    ed: Editor,
    i: usize,
    colors: Signal<[u32; 9]>,
    point: Signal<usize>,
    value: Signal<(f32, f32, f32)>,
) -> View {
    let grid = view()
        .w(px(208.))
        .h(px(104.))
        .child(dynamic(move || {
            let data = mesh_image(colors.get());
            view().child(
                ui::element::image(ImageSrc::rgba(257, 257, data.into_raw()))
                    .w(px(208.))
                    .h(px(104.)),
            )
        }))
        .children((0..9).map(move |n| {
            button()
                .absolute()
                .left(px(4. + (n % 3) as f32 * 92.))
                .top(px(4. + (n / 3) as f32 * 40.))
                .test_id(&format!("mesh-{n}"))
                .w(px(16.))
                .h(px(16.))
                .rounded(px(8.))
                .bg(move || rgb(if point.get() == n { BLUE } else { 0xffffff }))
                .items_center()
                .justify_center()
                .on_press(move || {
                    point.set(n);
                    value.set(hsv(colors.get()[n]))
                })
                .child(
                    view()
                        .w(px(12.))
                        .h(px(12.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(rgb(0xffffff))
                        .bg(move || rgb(colors.get()[n])),
                )
        }));
    view().px(px(16.)).pt(px(8.)).gap(px(8.)).child(grid).child(
        row()
            .h(px(24.))
            .child(label("Mesh gradient"))
            .child(spacer())
            .child(
                outline()
                    .px(px(8.))
                    .h(px(24.))
                    .test_id("Apply mesh")
                    .tooltip(tip("Apply as image fill"))
                    .on_press(move || {
                        if ed.selected.get() != Some(i) || !eligible(ed, i) {
                            return;
                        }
                        match mesh_bitmap(colors.get()) {
                            Ok(b) => {
                                ed.edit(i, |l| {
                                    l.bindings.remove("Fill");
                                    l.filled = true;
                                    l.style.gradient = 0;
                                    l.style.clear_stops();
                                    l.style.image_mode = 3;
                                    l.style.bitmap = Some(b)
                                });
                                ed.popup.set("")
                            }
                            Err(msg) => ed.notify(msg),
                        }
                    })
                    .child(label("Apply")),
            ),
    )
}
#[test]
fn mesh_roundtrip() {
    let mut l = Layer::new("Source", 0);
    let colors = [0, 0, 0xffffff, 0, 0, 0xffffff, 0, 0, 0xffffff];
    l.style.bitmap = Some(mesh_bitmap(colors).unwrap());
    assert_eq!(mesh_seed(&l), colors);
}
