use super::*;
/// Keeps media and preview caches local to one renderer. Concurrent saves
/// may fall back to an empty cache instead of waiting for a thumbnail.
pub struct Encoder {
    render: fn(&Document) -> io::Result<Vec<u8>>,
    cache: Mutex<Cache>,
}
impl Encoder {
    pub fn new(render: fn(&Document) -> io::Result<Vec<u8>>) -> Self {
        Self {
            render,
            cache: Mutex::default(),
        }
    }
    pub fn encode(&self, doc: &Document) -> io::Result<Vec<u8>> {
        document::validate(doc).map_err(|_| invalid())?;
        let mut copy;
        let mut seen = HashSet::new();
        let doc = if doc.archive_id == 0
            || doc
                .layers
                .iter()
                .any(|l| l.archive_id == 0 || !seen.insert(l.archive_id))
            || {
                seen.clear();
                doc.backgrounds
                    .iter()
                    .any(|b| b.archive_id == 0 || !seen.insert(b.archive_id))
            } {
            copy = doc.clone();
            prepare(&mut copy);
            &copy
        } else {
            doc
        };
        // Concurrent saves may proceed without waiting for another document's preview.
        match self.cache.try_lock() {
            Ok(mut cache) => self.pack(doc, &mut cache),
            Err(_) => self.pack(doc, &mut Cache::default()),
        }
    }
    fn pack(&self, doc: &Document, cache: &mut Cache) -> io::Result<Vec<u8>> {
        let mut out = Writer::new(Cursor::new(Vec::new()));
        let mut manifest = Manifest {
            format: "micron".into(),
            version: 2,
            document_id: format!("doc_{:016x}", doc.archive_id),
            title: doc.title.clone(),
            pages: vec![],
            thumbnail: "thumbnail.png".into(),
        };
        let mut pages = Vec::new();
        for (name, bg) in doc.pages.iter().zip(&doc.backgrounds) {
            let id = format!("page_{:016x}", bg.archive_id);
            manifest.pages.push(PageRef {
                path: format!("pages/{id}.json"),
                id,
                name: name.clone(),
            });
            pages.push(Page {
                background: bg.clone(),
                nodes: vec![],
            });
        }
        let ids: Vec<_> = doc
            .layers
            .iter()
            .map(|l| format!("node_{:016x}", l.archive_id))
            .collect();
        let id = |i: usize| ids[i].clone();
        let mut links = BTreeMap::new();
        let mut assets = BTreeMap::new();
        let mut preview_key = Sha256::new();
        let mut pixels_left = MAX;
        let mut budget = MAX;
        let mut entry = |path: &str, data: &[u8], json: bool, visual: bool| -> io::Result<()> {
            let limit = match path {
                "manifest.json" => 2 * MIB,
                "thumbnail.png" => MIB,
                "source.fig" => MAX,
                _ if path.starts_with("pages/") => MAX,
                _ if json => 64 * MIB,
                _ if path.ends_with(".movie") => MOVIE_MAX,
                _ => 24 * MIB,
            };
            if data.len() as u64 > limit {
                return Err(invalid());
            }
            budget = budget.checked_sub(data.len() as u64).ok_or_else(invalid)?;
            if visual {
                preview_key.update(Sha256::digest(data));
            }
            if json {
                cache::json(&mut out, path, data)
            } else {
                out.start_file(
                    path,
                    SimpleFileOptions::default()
                        .last_modified_time(zip::DateTime::default())
                        .compression_method(CompressionMethod::Stored),
                )?;
                out.write_all(data)
            }
        };
        entry(
            "manifest.json",
            &serde_json::to_vec(&manifest)?,
            true,
            false,
        )?;
        for (i, layer) in doc.layers.iter().enumerate() {
            let mut l = layer.clone();
            if l.target.is_some() || l.interaction.is_some() {
                links.insert(
                    id(i),
                    Link {
                        target: l.target.take().map(id),
                        interaction: l.interaction.take(),
                    },
                );
            }
            let mut node = Node {
                id: id(i),
                parent: l.parent.take().map(id),
                source: l.source.take().map(id),
                master_part: l.master_part.take().map(id),
                image_ref: None,
                component: None,
                properties: None,
            };
            if let Some(bitmap) = l.style.bitmap.take() {
                let asset = cache.asset(&bitmap)?;
                if !assets.contains_key(&asset.key) {
                    pixels_left = pixels_left
                        .checked_sub(u64::from(bitmap.w) * u64::from(bitmap.h) * 4)
                        .ok_or_else(invalid)?;
                    entry(&asset.path, &asset.bytes, false, false)?;
                    assets.insert(asset.key.clone(), asset.path.clone());
                }
                node.image_ref = Some(asset.key.clone());
            }
            let page = l.page;
            l.page = 0;
            if l.component && !l.instance {
                let path = format!("components/{}.json", node.id);
                entry(&path, &serde_json::to_vec(&l)?, true, page == doc.page)?;
                node.component = Some(path);
            } else {
                node.properties = Some(l);
            }
            pages[page].nodes.push(node);
        }
        for (i, page) in pages.iter().enumerate() {
            entry(
                &manifest.pages[i].path,
                &serde_json::to_vec(&page)?,
                true,
                i == doc.page,
            )?;
        }
        if let Some(bytes) = &doc.fig_source {
            entry("source.fig", bytes, false, false)?;
        }
        let index = Index {
            has_fig_source: doc.fig_source.is_some(),
            collections: doc.collections.clone(),
            page: manifest.pages[doc.page].id.clone(),
            order: doc.order.iter().copied().map(id).collect(),
            selection: doc.selection.iter().copied().map(id).collect(),
            nodes: ids,
            assets,
        };
        entry("document.json", &serde_json::to_vec(&index)?, true, false)?;
        entry(
            "variables/collections.json",
            &serde_json::to_vec(&doc.variables)?,
            true,
            false,
        )?;
        entry(
            "prototypes/interactions.json",
            &serde_json::to_vec(&links)?,
            true,
            false,
        )?;
        preview_key.update(serde_json::to_vec(&index.order)?);
        let png = cache.thumbnail(preview_key.finalize().into(), || (self.render)(doc))?;
        out.start_file(
            "thumbnail.png",
            SimpleFileOptions::default()
                .last_modified_time(zip::DateTime::default())
                .compression_method(CompressionMethod::Stored),
        )?;
        out.write_all(png)?;
        let bytes = out.finish()?.into_inner();
        if bytes.len() as u64 > MAX || png.len() as u64 > budget {
            return Err(invalid());
        }
        Ok(bytes)
    }
}
