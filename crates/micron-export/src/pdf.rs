use resvg::usvg::{Group, Node};

// svg2pdf allocates a bitmap for each filtered group before clipping it to the page.
// Check the transformed region rather than the (possibly much smaller) page bounds.
fn fits_filters(group: &Group) -> bool {
    if !group.filters().is_empty() {
        let Some(bounds) = group.layer_bounding_box().transform(group.transform()) else {
            return false;
        };
        return bounds.width().ceil() * bounds.height().ceil() <= 32_000_000.;
    }
    group.children().iter().all(|node| {
        if let Node::Group(child) = node
            && !fits_filters(child)
        {
            return false;
        }
        let mut ok = true;
        node.subroots(|root| ok &= fits_filters(root));
        ok
    })
}
pub(super) fn vector(paths: &str) -> Result<Vec<u8>, String> {
    let tree =
        resvg::usvg::Tree::from_str(paths, &Default::default()).map_err(|e| e.to_string())?;
    if !fits_filters(tree.root()) {
        return Err("PDF effect too large. Reduce scale or effect size.".into());
    }
    let conversion = svg2pdf::ConversionOptions {
        raster_scale: 1.,
        embed_text: false,
        ..Default::default()
    };
    svg2pdf::to_pdf(&tree, conversion, svg2pdf::PageOptions { dpi: 72. }).map_err(|e| e.to_string())
}
pub(super) fn raster(w: u32, h: u32, pixels: &[u8], icc: &[u8]) -> Result<Vec<u8>, String> {
    use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};
    let mut pdf = Pdf::new();
    let [root, pages, id, img, stream] = [1, 2, 3, 4, 5].map(Ref::new);
    let name = Name(b"Art");
    pdf.catalog(root).pages(pages);
    pdf.pages(pages).kids([id]).count(1);
    let mut page = pdf.page(id);
    page.media_box(Rect::new(0., 0., w as f32, h as f32))
        .parent(pages)
        .contents(stream);
    page.resources().x_objects().pair(name, img);
    page.finish();
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(pixels, 6);
    let mut image = pdf.image_xobject(img, &compressed);
    image.filter(Filter::FlateDecode);
    image.width(w as i32).height(h as i32).bits_per_component(8);
    image.color_space().icc_based(Ref::new(6));
    image.finish();
    pdf.icc_profile(Ref::new(6), icc).n(3);
    let mut content = Content::new();
    content
        .transform([w as f32, 0., 0., h as f32, 0., 0.])
        .x_object(name);
    pdf.stream(stream, &content.finish());
    Ok(pdf.finish())
}

#[test]
fn rejects_oversized_effect_before_rendering() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><filter id="f" filterUnits="userSpaceOnUse" width="10000" height="10000"><feGaussianBlur stdDeviation="2"/></filter><g filter="url(#f)"><rect width="10" height="10"/></g></svg>"##;
    let tree = resvg::usvg::Tree::from_str(svg, &Default::default()).unwrap();
    assert!(!fits_filters(tree.root()));
}

#[test]
fn plain_paths_stay_vector_and_filters_embed_pixels() {
    for filtered in [false, true] {
        let effect = if filtered {
            r#"filter="url(#blur)""#
        } else {
            ""
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">
            <defs><filter id="blur"><feGaussianBlur stdDeviation="1"/></filter></defs>
            <rect x="4" y="4" width="24" height="24" {effect}/></svg>"#
        );
        let pdf = vector(&svg).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        let marker = b"/Subtype /Image";
        assert_eq!(
            pdf.windows(marker.len()).any(|part| part == marker),
            filtered
        );
    }
}
