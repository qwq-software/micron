//! Bounded, process-local reuse. Compressed members are generated here, never
//! copied from untrusted input. Asset identity uses weak ownership plus SHA-256.
use super::*;
type DigestKey = [u8; 32];
type Member = (DigestKey, Vec<u8>);
type CachedMember = (DigestKey, Arc<Vec<u8>>);
static MEMBERS: LazyLock<Mutex<HashMap<String, CachedMember>>> = LazyLock::new(Mutex::default);
pub(super) fn compressed(out: &mut Writer, path: &str, bytes: &[u8]) -> io::Result<()> {
    let opts = SimpleFileOptions::default()
        .last_modified_time(zip::DateTime::default())
        .compression_method(CompressionMethod::Zstd)
        .compression_level(Some(1));
    if bytes.len() < 1024 {
        out.start_file(
            path,
            SimpleFileOptions::default()
                .last_modified_time(zip::DateTime::default())
                .compression_method(CompressionMethod::Stored),
        )?;
        return out.write_all(bytes);
    }
    // A font path is already derived from SHA-256 by the writer.
    let key: DigestKey = if path.ends_with(".font") {
        digest(path.as_bytes())
    } else {
        digest(bytes)
    };
    // Cache by exact input digest even for large, mostly unchanged pages.
    // Never hold the shared cache lock while compressing or copying a member.
    let cached = MEMBERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(path)
        .filter(|(k, _)| *k == key)
        .map(|(_, data)| data.clone());
    let member = if let Some(data) = cached {
        data
    } else {
        let mut one = Writer::new(Cursor::new(Vec::new()));
        one.start_file(path, opts)?;
        one.write_all(bytes)?;
        let data = Arc::new(one.finish()?.into_inner());
        const LIMIT: usize = 32 * 1024 * 1024;
        if data.len() <= LIMIT {
            let mut map = MEMBERS.lock().unwrap_or_else(|e| e.into_inner());
            map.remove(path);
            // Component-heavy designs can churn through hundreds of small
            // members between two saves. Retain expensive page members first.
            if map.len() >= 512 {
                map.retain(|name, _| {
                    name.starts_with("pages/") || name.ends_with(".font") || name == "tree.kiwi"
                });
            }
            if map.len() >= 512
                || map.values().map(|(_, v)| v.len()).sum::<usize>() + data.len() > LIMIT
            {
                map.clear()
            }
            map.insert(path.into(), (key, data.clone()));
        }
        data
    };
    let mut cached = ZipArchive::new(Cursor::new(member.as_slice()))?;
    out.raw_copy_file(cached.by_index_raw(0)?)?;
    Ok(())
}
pub(super) struct Asset {
    pub key: String,
    pub path: String,
    pub bytes: Vec<u8>,
    uri: Weak<str>,
}
#[derive(Default)]
pub(super) struct Cache {
    assets: HashMap<usize, Arc<Asset>>,
    preview: Option<Member>,
}
impl Cache {
    pub fn asset(&mut self, b: &document::Bitmap) -> io::Result<Arc<Asset>> {
        let ptr = b.uri.as_ptr() as usize;
        if let Some(a) = self.assets.get(&ptr)
            && a.uri.upgrade().is_some()
        {
            return Ok(a.clone());
        }
        let (mime, data) = b.uri.split_once(',').ok_or_else(invalid)?;
        let ext = match mime {
            "data:image/png;base64" => "png",
            "data:image/jpeg;base64" => "jpg",
            _ => return Err(invalid()),
        };
        let mut bytes = STANDARD.decode(data).map_err(|_| invalid())?;
        // One content-addressed asset keeps poster, movie and version history together.
        let ext = if let Some(movie) = &b.video {
            bytes.extend_from_slice(movie);
            bytes.extend_from_slice(&(movie.len() as u32).to_le_bytes());
            "movie"
        } else {
            ext
        };
        let hash = hex_digest(&bytes);
        let asset = Arc::new(Asset {
            key: format!("sha256:{hash}"),
            path: format!("assets/{hash}.{ext}"),
            bytes,
            uri: Arc::downgrade(&b.uri),
        });
        if self.assets.len() >= 256
            || self.assets.values().map(|a| a.bytes.len()).sum::<usize>() + asset.bytes.len()
                > 64 * 1024 * 1024
        {
            self.assets.clear()
        }
        self.assets.insert(ptr, asset.clone());
        Ok(asset)
    }
    pub fn thumbnail(
        &mut self,
        key: DigestKey,
        render: impl FnOnce() -> io::Result<Vec<u8>>,
    ) -> io::Result<&[u8]> {
        if self.preview.as_ref().is_none_or(|(k, _)| *k != key) {
            self.preview = Some((key, render()?));
        }
        Ok(&self.preview.as_ref().unwrap().1)
    }
}
