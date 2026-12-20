use super::*;
pub(super) struct Reader<R: Read + Seek> {
    pub(super) zip: ZipArchive<R>,
    used: HashSet<String>,
    pub(super) prefix: String,
    fonts: HashMap<String, Arc<Vec<u8>>>,
    images: micron_document::bitmaps::BitmapCache<String, { document::MAX_PROJECT_BYTES }>,
}
impl<R: Read + Seek> Reader<R> {
    pub(super) fn new(mut r: R) -> Result<Self, &'static str> {
        if r.seek(io::SeekFrom::End(0)).map_err(|_| BAD)? > MAX {
            return Err(BAD);
        }
        r.rewind().map_err(|_| BAD)?;
        let mut sig = [0; 4];
        if r.read_exact(&mut sig).is_err() || sig != *b"PK\x03\x04" {
            return Err(OLD);
        }
        let zip = ZipArchive::new(r).map_err(|_| BAD)?;
        if zip.len() > 2 * document::MAX_LAYERS + 505
            || zip.decompressed_size().is_none_or(|n| n > MAX.into())
        {
            return Err(BAD);
        }
        Ok(Self {
            zip,
            used: HashSet::new(),
            prefix: String::new(),
            fonts: Default::default(),
            images: Default::default(),
        })
    }
    pub(super) fn bytes(&mut self, path: &str, limit: u64) -> Result<Vec<u8>, &'static str> {
        let path = if path.starts_with("assets/") {
            path.to_owned()
        } else {
            format!("{}{path}", self.prefix)
        };
        if !self.used.insert(path.clone()) {
            return Err(BAD);
        }
        let file = self.zip.by_name(&path).map_err(|_| BAD)?;
        let size = file.size();
        if size > limit
            || !matches!(
                file.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated | CompressionMethod::Zstd
            )
        {
            return Err(BAD);
        }
        let mut bytes = Vec::with_capacity((size + 1).min(8 * MIB) as usize);
        file.take(size + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| BAD)?;
        if bytes.len() as u64 != size {
            return Err(BAD);
        }
        Ok(bytes)
    }
    fn json<T: DeserializeOwned>(&mut self, path: &str) -> Result<T, &'static str> {
        serde_json::from_slice(&self.bytes(path, 64 * MIB)?).map_err(|_| BAD)
    }
    fn manifest(&mut self) -> Result<Manifest, &'static str> {
        let m: Manifest =
            serde_json::from_slice(&self.bytes("manifest.json", 2 * MIB)?).map_err(|_| BAD)?;
        if m.format != "micron" || !matches!(m.version, 2 | 3) {
            return Err(OLD);
        }
        if m.thumbnail != "thumbnail.png" || m.pages.is_empty() || m.pages.len() > 500 {
            return Err(BAD);
        }
        parse_id(&m.document_id, "doc_")?;
        for p in &m.pages {
            parse_id(&p.id, "page_")?;
            if p.path != format!("pages/{}.json", p.id) {
                return Err(BAD);
            }
        }
        Ok(m)
    }
    fn thumbnail(&mut self) -> Result<Vec<u8>, &'static str> {
        let png = self.bytes("thumbnail.png", MIB)?;
        let (w, h) =
            ::image::ImageReader::with_format(Cursor::new(&png), ::image::ImageFormat::Png)
                .into_dimensions()
                .map_err(|_| BAD)?;
        if w > 368 || h > 220 {
            return Err(BAD);
        }
        Ok(png)
    }
}

pub fn card(path: &Path) -> Result<(String, document::Bitmap), &'static str> {
    let mut reader = Reader::new(fs::File::open(path).map_err(|_| BAD)?)?;
    let title = reader.manifest()?.title;
    let png = reader.thumbnail()?;
    let bitmap = document::Bitmap::load(&png)?;
    Ok((title, bitmap))
}
pub fn read<R: Read + Seek>(r: R) -> Result<Document, &'static str> {
    read_with_history(r, |_, _, _| Ok(()))
}
/// Stage only: a visitor must not publish data until the entire archive passes validation.
pub fn read_with_history<R: Read + Seek>(
    r: R,
    mut stage: impl FnMut(u64, history::Entry, Document) -> Result<(), &'static str>,
) -> Result<Document, &'static str> {
    let mut reader = Reader::new(r)?;
    let mut catalog = history::catalog(&mut reader)?;
    for id in &catalog.ids {
        reader.prefix = format!("versions/{id}/");
        stage(
            *id,
            catalog.entries.remove(id).unwrap_or_default(),
            snapshot(&mut reader)?,
        )?;
    }
    if reader.images.count() + reader.fonts.len() != catalog.assets.len()
        || !catalog.assets.iter().all(|(k, n)| {
            if let Some(b) = reader.fonts.get(k) {
                return b.len() as u64 == *n;
            }
            reader
                .images
                .get(k)
                .is_some_and(|b| *n == u64::from(b.w) * u64::from(b.h) * 4)
        })
    {
        return Err(BAD);
    }
    reader.prefix.clear();
    let doc = snapshot(&mut reader)?;
    if reader.used.len() != reader.zip.len() {
        return Err(BAD);
    }
    Ok(doc)
}
// Check the asset boundary before Layer deserialization can invoke the bitmap
// decoder. Ignore unrelated fields without building a JSON tree per layer.
#[derive(Deserialize)]
struct PageProbe {
    nodes: Vec<NodeProbe>,
}
#[derive(Deserialize)]
struct NodeProbe {
    properties: Option<LayerProbe>,
}
#[derive(Deserialize)]
struct LayerProbe {
    style: StyleProbe,
}
#[derive(Deserialize)]
struct StyleProbe {
    bitmap: Option<()>,
}
fn page_from_bytes(bytes: &[u8]) -> Result<Page, &'static str> {
    #[cfg(not(target_arch = "wasm32"))]
    if bytes.len() >= 8 * 1024 * 1024 {
        let workers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4);
        if workers > 1 {
            return parallel_read(bytes, workers);
        }
    }
    let probe: PageProbe = serde_json::from_slice(bytes).map_err(|_| BAD)?;
    if probe.nodes.len() > document::MAX_LAYERS
        || probe.nodes.iter().any(|n| {
            n.properties
                .as_ref()
                .is_some_and(|p| p.style.bitmap.is_some())
        })
    {
        return Err(BAD);
    }
    serde_json::from_slice(bytes).map_err(|_| BAD)
}
// Borrow node boundaries from the JSON parser. Keep the bitmap guard on
// every node before constructing its Layer, including in worker threads.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn parallel_read(bytes: &[u8], workers: usize) -> Result<Page, &'static str> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct BorrowedPage<'a> {
        background: document::Background,
        #[serde(borrow)]
        nodes: Vec<&'a serde_json::value::RawValue>,
    }
    let page: BorrowedPage<'_> = serde_json::from_slice(bytes).map_err(|_| BAD)?;
    if page.nodes.len() > document::MAX_LAYERS {
        return Err(BAD);
    }
    let mut nodes = Vec::with_capacity(page.nodes.len());
    std::thread::scope(|scope| {
        let mut jobs = Vec::new();
        for chunk in page.nodes.chunks(page.nodes.len().div_ceil(workers).max(1)) {
            jobs.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, move || {
                        chunk
                            .iter()
                            .map(|raw| {
                                let probe: NodeProbe =
                                    serde_json::from_str(raw.get()).map_err(|_| BAD)?;
                                if probe.properties.is_some_and(|l| l.style.bitmap.is_some()) {
                                    return Err(BAD);
                                }
                                serde_json::from_str::<Node>(raw.get()).map_err(|_| BAD)
                            })
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .map_err(|_| BAD)?,
            );
        }
        for job in jobs {
            nodes.extend(job.join().map_err(|_| BAD)??);
        }
        Ok::<_, &'static str>(())
    })?;
    Ok(Page {
        background: page.background,
        nodes,
    })
}
pub(super) fn snapshot<R: Read + Seek>(reader: &mut Reader<R>) -> Result<Document, &'static str> {
    let m = reader.manifest()?;
    reader.thumbnail()?;
    let mut index: Index = reader.json("document.json")?;
    let packed = if m.version == 3 {
        if !index.nodes.is_empty() || !index.order.is_empty() || !index.selection.is_empty() {
            return Err(BAD);
        }
        let (nodes, order, selection) = packed::decode(&reader.bytes("tree.kiwi", 4 * MIB)?)?;
        index.nodes = nodes;
        Some((order, selection))
    } else {
        None
    };
    if index.nodes.len() > document::MAX_LAYERS || index.assets.len() > index.nodes.len() {
        return Err(BAD);
    }
    let mut ids = HashMap::with_capacity(index.nodes.len());
    for (i, id) in index.nodes.iter().enumerate() {
        parse_id(id, "node_")?;
        if ids.insert(id.as_str(), i).is_some() {
            return Err(BAD);
        }
    }
    let resolve = |id: &String| ids.get(id.as_str()).copied().ok_or(BAD);
    let (order, selection) = match packed {
        Some(pair) => pair,
        None => (
            index.order.iter().map(resolve).collect::<Result<_, _>>()?,
            index
                .selection
                .iter()
                .map(resolve)
                .collect::<Result<_, _>>()?,
        ),
    };
    let mut embedded_fonts = Vec::new();
    let mut left = FONT_LIMIT;
    if index.fonts.len() > 128 {
        return Err(BAD);
    }
    let mut seen = HashSet::new();
    for hash in index.fonts {
        if hash.len() != 64
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            || !seen.insert(hash.clone())
        {
            return Err(BAD);
        }
        let path = format!("assets/{hash}.font");
        let font = if let Some(b) = reader.fonts.get(&path) {
            b.clone()
        } else {
            let b = reader.bytes(&path, FACE_LIMIT.min(left) as u64)?;
            if b.is_empty() || hex_digest(&b) != hash {
                return Err(BAD);
            }
            let data = Arc::new(b);
            reader.fonts.insert(path, data.clone());
            data
        };
        left = left.checked_sub(font.len()).ok_or(BAD)?;
        embedded_fonts.push(font);
    }
    let mut d = Document {
        embedded_fonts,
        fig_source: if index.has_fig_source {
            Some(reader.bytes("source.fig", MAX)?.into())
        } else {
            None
        },
        archive_id: parse_id(&m.document_id, "doc_")?,
        version: VERSION,
        title: m.title,
        statuses: index.statuses,
        collections: index.collections,
        variables: reader.json("variables/collections.json")?,
        page: m.pages.iter().position(|p| p.id == index.page).ok_or(BAD)?,
        pages: vec![],
        backgrounds: vec![],
        selection,
        order,
        layers: vec![],
    };
    let mut links: BTreeMap<String, Link> = reader.json("prototypes/interactions.json")?;
    // Append directly to the final layer buffer. Track the permutation with
    // small indices instead of initializing and then draining Option<Layer>.
    let mut occupied = vec![false; ids.len()];
    let mut destinations = Vec::with_capacity(ids.len());
    d.layers.reserve_exact(ids.len());
    let mut images = HashMap::new();
    for (page, p) in m.pages.into_iter().enumerate() {
        let mut data = page_from_bytes(&reader.bytes(&p.path, MAX)?)?;
        data.background.archive_id = parse_id(&p.id, "page_")?;
        d.pages.push(p.name);
        d.backgrounds.push(data.background);
        for node in data.nodes {
            let i = resolve(&node.id)?;
            if std::mem::replace(&mut occupied[i], true) {
                return Err(BAD);
            }
            let mut l: Layer = match (node.component, node.properties) {
                (Some(path), None) if path == format!("components/{}.json", node.id) => {
                    let bytes = reader.bytes(&path, 64 * MIB)?;
                    let probe: LayerProbe = serde_json::from_slice(&bytes).map_err(|_| BAD)?;
                    if probe.style.bitmap.is_some() {
                        return Err(BAD);
                    }
                    serde_json::from_slice(&bytes).map_err(|_| BAD)?
                }
                (None, Some(props)) => props,
                _ => return Err(BAD),
            };
            if l.page != 0
                || l.source.is_some()
                || l.parent.is_some()
                || l.master_part.is_some()
                || l.target.is_some()
                || l.interaction.is_some()
            {
                return Err(BAD);
            }
            l.archive_id = parse_id(&node.id, "node_")?;
            l.page = page;
            l.parent = node.parent.as_ref().map(resolve).transpose()?;
            l.source = node.source.as_ref().map(resolve).transpose()?;
            l.master_part = node.master_part.as_ref().map(resolve).transpose()?;
            if let Some(link) = links.remove(&node.id) {
                l.target = link.target.as_ref().map(resolve).transpose()?;
                l.interaction = link.interaction;
            }
            if let Some(key) = node.image_ref {
                if !images.contains_key(&key) {
                    let path = index.assets.get(&key).ok_or(BAD)?;
                    let hash = key.strip_prefix("sha256:").ok_or(BAD)?;
                    if hash.len() != 64
                        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
                        || !matches!(
                            path.strip_prefix(&format!("assets/{hash}")),
                            Some(".png" | ".jpg" | ".movie")
                        )
                    {
                        return Err(BAD);
                    }
                    let image = if let Some(found) = reader.images.get(path) {
                        found.clone()
                    } else {
                        let movie = path.ends_with(".movie");
                        let bytes = reader.bytes(path, if movie { MOVIE_MAX } else { 24 * MIB })?;
                        if hex_digest(&bytes) != hash {
                            return Err(BAD);
                        }
                        reader.images.get_or_decode(path.clone(), BAD, |budget| {
                            if movie {
                                let (payload, len) = bytes.split_last_chunk::<4>().ok_or(BAD)?;
                                let split = payload
                                    .len()
                                    .checked_sub(u32::from_le_bytes(*len) as usize)
                                    .ok_or(BAD)?;
                                let (poster, source) = payload.split_at(split);
                                let mut b = budget.load(poster)?;
                                b.attach_video(source.to_vec())?;
                                Ok(b)
                            } else {
                                budget.load(&bytes)
                            }
                        })?
                    };
                    images.insert(key.clone(), image);
                }
                l.style.bitmap = Some(images[&key].clone());
            }
            destinations.push(i);
            d.layers.push(l);
        }
    }
    if !links.is_empty() || images.len() != index.assets.len() {
        return Err(BAD);
    }
    if destinations.len() != ids.len() {
        return Err(BAD);
    }
    // Unique, complete destination IDs guarantee that each swap fixes a slot.
    for i in 0..destinations.len() {
        while destinations[i] != i {
            let to = destinations[i];
            destinations.swap(i, to);
            d.layers.swap(i, to);
        }
    }
    document::validate(&d).map_err(|_| BAD)?;
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::preview;
    #[test]
    fn archive_probe_rejects_inline_assets_before_decode() {
        for input in [
            r#"{"style":{"bitmap":"data:image/png;base64,a"}}"#,
            r#"{"style":{"bit\u006dap":"abc"}}"#,
            r#"{"style":{"bitmap":null,"bitmap":"abc"}}"#,
        ] {
            assert!(serde_json::from_str::<LayerProbe>(input).is_err());
            let page = format!(r#"{{"nodes":[{{"properties":{input}}}]}}"#);
            assert!(serde_json::from_str::<PageProbe>(&page).is_err());
        }
        assert!(serde_json::from_str::<LayerProbe>(r#"{"style":{"bitmap":null}}"#).is_ok());
    }
    #[test]
    fn repeated_images_share_one_member_and_decode_once() {
        let mut d = Document::blank();
        let png = preview(&d).unwrap();
        let mut l = Layer::new("Picture", 0);
        l.filled = true;
        l.style.bitmap = Some(document::Bitmap::load(&png).unwrap());
        d.layers = vec![l; 100];
        d.order = (0..100).collect();
        prepare(&mut d);
        let encoder = Encoder::new(preview);
        let bytes = encoder.encode(&d).unwrap();
        assert_eq!(bytes, encoder.encode(&d).unwrap());
        let mut reader = Reader::new(Cursor::new(&bytes)).unwrap();
        assert_eq!(
            reader
                .zip
                .file_names()
                .filter(|s| s.starts_with("assets/"))
                .count(),
            1
        );
        let path = format!("assets/{}.png", hex_digest(&png));
        assert_eq!(reader.bytes(&path, MIB).unwrap(), png);
        let page = reader.manifest().unwrap().pages.remove(0).path;
        let json = String::from_utf8(reader.bytes(&page, MIB).unwrap()).unwrap();
        assert!(!json.contains("base64"));
        assert_eq!(json.matches("sha256:").count(), 100);
        let loaded = read(Cursor::new(&bytes)).unwrap();
        assert!(loaded == d);
        let pixels = |i: usize| &loaded.layers[i].style.bitmap.as_ref().unwrap().pixels;
        assert!(Arc::ptr_eq(pixels(0), pixels(99)));
        let pos = reader.zip.by_name(&path).unwrap().data_start() as usize;
        let mut bad = bytes;
        bad[pos] ^= 1;
        let mut card = Reader::new(Cursor::new(&bad)).unwrap();
        card.manifest().unwrap();
        card.thumbnail().unwrap();
        assert!(read(Cursor::new(&bad)).is_err());
        assert!(read(Cursor::new(serde_json::to_vec(&d).unwrap())).is_err());
    }
}
