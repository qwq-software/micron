//! Flat snapshots share root assets. Only explicit checkpoints add numbers; draft writes
//! copy compressed members without decoding or re-encoding historical documents.
use super::*;

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub time: u64,
    pub author: String,
    pub title: String,
    pub automatic: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}
impl Entry {
    fn valid(&self) -> bool {
        self.description.len() <= 1024 && self.author.len() <= 512 && self.title.len() <= 512
    }
}

const INDEX: &str = "versions/index.json";
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Catalog {
    pub ids: Vec<u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub entries: BTreeMap<u64, Entry>,
    pub assets: BTreeMap<String, u64>,
}
pub(super) fn catalog<R: Read + Seek>(reader: &mut Reader<R>) -> Result<Catalog, &'static str> {
    if reader.zip.index_for_name(INDEX).is_none() {
        return Ok(Catalog::default());
    }
    let c: Catalog = serde_json::from_slice(&reader.bytes(INDEX, 4 * MIB)?).map_err(|_| BAD)?;
    if c.ids.is_empty()
        || c.ids.len() > reader.zip.len() / 6
        || c.entries
            .iter()
            .any(|(id, e)| !e.valid() || c.ids.binary_search(id).is_err())
        || c.ids[0] == 0
        || c.ids.windows(2).any(|p| p[0] >= p[1])
    {
        return Err(BAD);
    }
    Ok(c)
}

pub fn timeline(path: &Path) -> io::Result<Vec<(u64, Entry)>> {
    let mut reader = Reader::new(fs::File::open(path)?).map_err(|_| invalid())?;
    let mut c = catalog(&mut reader).map_err(|_| invalid())?;
    Ok(c.ids
        .into_iter()
        .rev()
        .map(|id| (id, c.entries.remove(&id).unwrap_or_default()))
        .collect())
}
pub fn list(path: &Path) -> io::Result<Vec<u64>> {
    let mut reader = Reader::new(fs::File::open(path)?).map_err(|_| invalid())?;
    Ok(catalog(&mut reader).map_err(|_| invalid())?.ids)
}

pub fn version(path: &Path, id: u64) -> Option<Document> {
    let mut reader = Reader::new(fs::File::open(path).ok()?).ok()?;
    catalog(&mut reader).ok()?.ids.binary_search(&id).ok()?;
    reader.prefix = format!("versions/{id}/");
    snapshot(&mut reader).ok()
}

/// Deferred read keeps at most one external snapshot in memory at a time.
pub struct External {
    pub id: u64,
    pub entry: Entry,
    pub load: Box<dyn FnOnce() -> io::Result<Vec<u8>>>,
}
// Inputs are either freshly encoded or already validated by the caller. Never
// copy a previous current page or an asset no longer used by any snapshot.
pub fn carry(
    current: Vec<u8>,
    old: Option<&[u8]>,
    external: impl FnOnce() -> io::Result<Vec<External>>,
    append: Option<Entry>,
) -> io::Result<Vec<u8>> {
    assemble(current, old, external, None, append)
}
pub fn assemble(
    current: Vec<u8>,
    old: Option<&[u8]>,
    external: impl FnOnce() -> io::Result<Vec<External>>,
    before: Option<(Vec<u8>, Entry)>,
    append: Option<Entry>,
) -> io::Result<Vec<u8>> {
    let mut previous = old
        .map(|buf| Reader::new(Cursor::new(buf)).map_err(|_| invalid()))
        .transpose()?;
    let mut c = previous
        .as_mut()
        .map(catalog)
        .transpose()
        .map_err(|_| invalid())?
        .unwrap_or_default();
    let external = if c.ids.is_empty() {
        external()?
    } else {
        vec![]
    };
    if c.ids.is_empty() && external.is_empty() && append.is_none() {
        return Ok(current);
    }
    let mut out = Writer::new(Cursor::new(Vec::new()));
    let mut assets = BTreeMap::new();
    let mut budget = MAX;
    let mut copy = |src: &mut Reader<Cursor<&[u8]>>,
                    raw: &[u8],
                    prefix: &str,
                    history: bool|
     -> io::Result<()> {
        for i in 0..src.zip.len() {
            let f = src.zip.by_index_raw(i)?;
            let name = f.name().to_owned();
            let target = if name.starts_with("assets/") {
                if history && !c.assets.contains_key(&name) {
                    continue;
                }
                let size = if let Some(&size) = c.assets.get(&name) {
                    size
                } else if let Some(&size) = assets.get(&name) {
                    size
                } else if name.ends_with(".font") {
                    f.size()
                } else {
                    // Newly encoded assets are stored verbatim. Inspect headers only.
                    let start = f.data_start() as usize;
                    let end = start.checked_add(f.size() as usize).ok_or_else(invalid)?;
                    let bytes = raw.get(start..end).ok_or_else(invalid)?;
                    let (w, h) = ::image::ImageReader::new(Cursor::new(bytes))
                        .with_guessed_format()?
                        .into_dimensions()
                        .map_err(|_| invalid())?;
                    u64::from(w) * u64::from(h) * 4
                };
                if !prefix.is_empty() {
                    c.assets.insert(name.clone(), size);
                }
                if assets.insert(name.clone(), size).is_some() {
                    continue;
                }
                name
            } else if history {
                if !name.starts_with("versions/") || name == INDEX {
                    continue;
                }
                name
            } else {
                format!("{prefix}{name}")
            };
            budget = budget.checked_sub(f.size()).ok_or_else(invalid)?;
            out.raw_copy_file_rename(f, target)?;
        }
        Ok(())
    };
    copy(
        &mut Reader::new(Cursor::new(current.as_slice())).map_err(|_| invalid())?,
        &current,
        "",
        false,
    )?;
    if let (Some(r), Some(raw)) = (&mut previous, old) {
        copy(r, raw, "", true)?;
    }
    for snapshot in external {
        let bytes = (snapshot.load)()?;
        let id = snapshot.id;
        if snapshot.entry != Entry::default() {
            c.entries.insert(id, snapshot.entry);
        }
        if id <= c.ids.last().copied().unwrap_or(0) {
            return Err(invalid());
        }
        let mut src = Reader::new(Cursor::new(bytes.as_slice())).map_err(|_| invalid())?;
        if src.zip.index_for_name(INDEX).is_some() {
            return Err(invalid());
        }
        copy(&mut src, &bytes, &format!("versions/{id}/"), false)?;
        c.ids.push(id);
    }
    for (raw, entry) in before
        .as_ref()
        .map(|(buf, e)| (buf, e.clone()))
        .into_iter()
        .chain(append.map(|e| (&current, e)))
    {
        let id = c
            .ids
            .last()
            .copied()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(invalid)?;
        let mut src = Reader::new(Cursor::new(raw.as_slice())).map_err(|_| invalid())?;
        copy(&mut src, raw, &format!("versions/{id}/"), false)?;
        c.ids.push(id);
        c.entries.insert(id, entry);
    }
    if assets.values().sum::<u64>() > MAX {
        return Err(invalid());
    }
    finish(out, &c, budget)
}

fn finish(mut out: Writer, catalog: &Catalog, budget: u64) -> io::Result<Vec<u8>> {
    if catalog.entries.values().any(|entry| !entry.valid()) {
        return Err(invalid());
    }
    let index = serde_json::to_vec(catalog)?;
    if index.len() as u64 > budget.min(4 * MIB) {
        return Err(invalid());
    }
    out.start_file(
        INDEX,
        SimpleFileOptions::default().last_modified_time(zip::DateTime::default()),
    )?;
    out.write_all(&index)?;
    let bytes = out.finish()?.into_inner();
    Reader::new(Cursor::new(&bytes)).map_err(|_| invalid())?;
    Ok(bytes)
}

/// Rewrite only the history index after checking the expected revision.
pub fn annotated(
    bytes: &[u8],
    id: u64,
    expected: &Entry,
    entry: Entry,
) -> io::Result<Option<Vec<u8>>> {
    let mut reader = Reader::new(Cursor::new(bytes)).map_err(|_| invalid())?;
    let mut c = catalog(&mut reader).map_err(|_| invalid())?;
    if c.ids.is_empty() {
        return Ok(None);
    }
    if c.ids.binary_search(&id).is_err()
        || c.entries.get(&id).unwrap_or(&Entry::default()) != expected
    {
        return Err(invalid());
    }
    c.entries.insert(id, entry);
    let mut out = Writer::new(Cursor::new(Vec::new()));

    for i in 0..reader.zip.len() {
        let file = reader.zip.by_index_raw(i)?;
        if file.name() != INDEX {
            out.raw_copy_file(file)?;
        }
    }
    finish(out, &c, MAX).map(Some)
}
