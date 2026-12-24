//! `.glyphproj` container: magic + header JSON + embedded assets + CRC32.
//!
//! Layout (little-endian):
//! - 10 bytes: `GLYPHPROJ` + version byte (1)
//! - u32: header length; header JSON (`format`, `version`, `document`)
//! - u32: asset count; each: u32 key length, key, u64 data length, data
//! - u32: CRC32 of every preceding byte
//!
//! The header carries the document as flexible JSON so an older reader can
//! report `recipeNeedsNewerVersion`-style errors instead of crashing.

use crate::model::{Document, Document as Doc, FORMAT, VERSION};
use glyph_core::{codes, GlyphError, GlyphResult};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;

const MAGIC: &[u8; 9] = b"GLYPHPROJ";
const MAX_HEADER: usize = 16 * 1024 * 1024;
const MAX_ASSET: usize = 512 * 1024 * 1024;
const MAX_ASSETS: usize = 256;

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn read_u32(data: &[u8], at: &mut usize) -> Result<u32, String> {
    if *at + 4 > data.len() {
        return Err("truncated project file".into());
    }
    let v = u32::from_le_bytes([data[*at], data[*at + 1], data[*at + 2], data[*at + 3]]);
    *at += 4;
    Ok(v)
}

fn read_u64(data: &[u8], at: &mut usize) -> Result<u64, String> {
    if *at + 8 > data.len() {
        return Err("truncated project file".into());
    }
    let mut b = [0u8; 8];
    b.copy_from_slice(&data[*at..*at + 8]);
    *at += 8;
    Ok(u64::from_le_bytes(b))
}

/// Serialize a document into `.glyphproj` bytes.
pub fn encode(doc: &Document) -> GlyphResult<Vec<u8>> {
    doc.validate()
        .map_err(|e| GlyphError::new(codes::IO_ERROR, e))?;
    let header = json!({
        "format": FORMAT,
        "version": VERSION,
        "document": serde_json::to_value(doc).map_err(|e| GlyphError::new(codes::IO_ERROR, e.to_string()))?,
    });
    let header =
        serde_json::to_vec(&header).map_err(|e| GlyphError::new(codes::IO_ERROR, e.to_string()))?;
    let mut out = Vec::with_capacity(header.len() + 4096);
    out.extend_from_slice(MAGIC);
    out.push(VERSION as u8);
    out.extend_from_slice(&(header.len() as u32).to_le_bytes());
    out.extend_from_slice(&header);
    out.extend_from_slice(&(doc.assets.len() as u32).to_le_bytes());
    for (k, data) in &doc.assets {
        out.extend_from_slice(&(k.len() as u32).to_le_bytes());
        out.extend_from_slice(k.as_bytes());
        out.extend_from_slice(&(data.len() as u64).to_le_bytes());
        out.extend_from_slice(data);
    }
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    Ok(out)
}

fn parse_header(header: &[u8]) -> GlyphResult<Json> {
    let v: Json = serde_json::from_slice(header)
        .map_err(|e| GlyphError::recipe_malformed(format!("project header is not JSON: {e}")))?;
    if v.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err(GlyphError::recipe_malformed("not a GLYPH project file"));
    }
    let ver = v.get("version").and_then(|x| x.as_u64()).unwrap_or(0);
    if ver == 0 || ver > VERSION as u64 {
        return Err(GlyphError::recipe_needs_newer_version(ver));
    }
    Ok(v)
}

/// Decode `.glyphproj` bytes. Never panics on malformed input.
pub fn decode(data: &[u8]) -> GlyphResult<Document> {
    decode_lenient(data).map_err(GlyphError::recipe_malformed)
}

fn decode_lenient(data: &[u8]) -> Result<Document, String> {
    if data.len() < MAGIC.len() + 1 + 4 + 4 {
        return Err("file is too small to be a GLYPH project".into());
    }
    if &data[..MAGIC.len()] != MAGIC {
        return Err("missing GLYPH project signature".into());
    }
    let file_ver = data[MAGIC.len()];
    if file_ver == 0 || file_ver > VERSION as u8 {
        return Err(format!(
            "project was saved by a newer GLYPH version (format {file_ver})"
        ));
    }
    let body_end = data.len() - 4;
    let stored = u32::from_le_bytes([
        data[body_end],
        data[body_end + 1],
        data[body_end + 2],
        data[body_end + 3],
    ]);
    if crc32(&data[..body_end]) != stored {
        return Err("project checksum mismatch (file is damaged)".into());
    }
    let mut at = MAGIC.len() + 1;
    let hlen = read_u32(data, &mut at)? as usize;
    if hlen > MAX_HEADER || at + hlen > body_end {
        return Err("project header length is out of range".into());
    }
    let header = &data[at..at + hlen];
    at += hlen;
    let hv = parse_header(header).map_err(|e| format!("{}: {}", e.code, e.message))?;
    let mut doc_val = hv
        .get("document")
        .cloned()
        .ok_or("project header has no document")?;
    let n = read_u32(data, &mut at)? as usize;
    if n > MAX_ASSETS {
        return Err("project has too many embedded assets".into());
    }
    let mut assets: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for _ in 0..n {
        let klen = read_u32(data, &mut at)? as usize;
        if klen > 256 || at + klen > body_end {
            return Err("asset key is out of range".into());
        }
        let key = String::from_utf8(data[at..at + klen].to_vec())
            .map_err(|_| "asset key is not UTF-8".to_string())?;
        at += klen;
        let dlen = read_u64(data, &mut at)? as usize;
        if dlen > MAX_ASSET || at + dlen > body_end {
            return Err("asset data is truncated".into());
        }
        assets.insert(key, data[at..at + dlen].to_vec());
        at += dlen;
    }
    if at != body_end {
        return Err("unexpected trailing data in project".into());
    }
    // Normalise through serde defaults so older documents gain new fields.
    if let Some(obj) = doc_val.as_object_mut() {
        obj.entry("flow")
            .or_insert_with(|| json!({ "nodes": [], "edges": [], "view": {} }));
        obj.entry("timeline").or_insert_with(|| json!({}));
        obj.entry("export").or_insert_with(|| json!({}));
        obj.entry("crop")
            .or_insert_with(|| json!({ "x": 0.0, "y": 0.0, "w": 1.0, "h": 1.0 }));
        obj.entry("textLayers").or_insert_with(|| json!([]));
    }
    let mut doc: Doc =
        serde_json::from_value(doc_val).map_err(|e| format!("project document is invalid: {e}"))?;
    doc.assets = assets;
    doc.validate()?;
    Ok(doc)
}
