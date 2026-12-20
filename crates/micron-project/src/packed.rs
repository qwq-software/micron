//! Micron v3 fixed Kiwi struct: node IDs, stacking permutation, selection.
//! Use positions only inside this member. Cross-page links retain stable IDs.
use super::*;
use kiwi::{ByteReader, ByteWriter};

pub fn encode(d: &Document) -> Vec<u8> {
    let mut w = ByteWriter::new();
    w.write_var_uint(d.layers.len() as u32);
    for l in &d.layers {
        w.write_var_uint64(l.archive_id);
    }
    for list in [&d.order, &d.selection] {
        w.write_var_uint(list.len() as u32);
        for &i in list {
            w.write_var_uint(i as u32);
        }
    }
    w.into_bytes()
}
type NodeIndex = (Vec<String>, Vec<usize>, Vec<usize>);

pub fn decode(bytes: &[u8]) -> Result<NodeIndex, &'static str> {
    let mut r = ByteReader::new(bytes);
    let n = r.read_var_uint().map_err(|_| BAD)? as usize;
    if n > document::MAX_LAYERS || n > r.remaining() {
        return Err(BAD);
    }
    let mut nodes = Vec::with_capacity(n);
    for _ in 0..n {
        let id = r.read_var_uint64().map_err(|_| BAD)?;
        if id == 0 {
            return Err(BAD);
        }
        nodes.push(format!("node_{id:016x}"));
    }
    let mut list = || {
        let len = r.read_var_uint().map_err(|_| BAD)? as usize;
        if len > n || len > r.remaining() {
            return Err(BAD);
        }
        (0..len)
            .map(|_| {
                let i = r.read_var_uint().map_err(|_| BAD)? as usize;
                (i < n).then_some(i).ok_or(BAD)
            })
            .collect::<Result<Vec<_>, _>>()
    };
    let order = list()?;
    let selection = list()?;
    if r.remaining() != 0 {
        return Err(BAD);
    }
    Ok((nodes, order, selection))
}
#[test]
fn bounded_kiwi_index() {
    let mut d = Document::blank();
    d.layers.push(Layer::new("x", 0));
    d.layers[0].archive_id = u64::MAX;
    d.order = vec![0];
    let mut b = encode(&d);
    assert_eq!(decode(&b).unwrap().0, ["node_ffffffffffffffff"]);
    for n in 0..b.len() {
        assert!(decode(&b[..n]).is_err());
    }
    b.push(0);
    assert!(decode(&b).is_err());
    assert!(decode(&[1, 1, 1, 1, 0]).is_err());
}
