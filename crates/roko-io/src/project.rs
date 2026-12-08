use crate::atomic::{atomic_write, prepare_write};
use crate::{Error, PreparedFile, Result};
use roko_core::{Document, Layer, MAX_LAYERS, canvas_byte_len};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

const MAGIC: &[u8; 8] = b"ROKO2D\r\n";
const VERSION: u32 = 1;
const MAX_METADATA_BYTES: usize = 64 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    document_id: String,
    width: u32,
    height: u32,
    revision: u64,
    last_layer_id: u64,
    layers: Vec<LayerMetadata>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerMetadata {
    id: u64,
    name: String,
}

pub fn write_project(mut writer: impl Write, document: &Document) -> Result<()> {
    let metadata = Metadata {
        document_id: document.id().to_owned(),
        width: document.width(),
        height: document.height(),
        revision: document.revision(),
        last_layer_id: document.last_layer_id(),
        layers: document
            .layers()
            .iter()
            .map(|l| LayerMetadata {
                id: l.id(),
                name: l.name().to_owned(),
            })
            .collect(),
    };
    let json = serde_json::to_vec(&metadata)?;
    if json.len() > MAX_METADATA_BYTES {
        return Err(Error::Format("metadata limit"));
    }
    writer.write_all(MAGIC)?;
    writer.write_all(&VERSION.to_le_bytes())?;
    writer.write_all(&(json.len() as u32).to_le_bytes())?;
    writer.write_all(&json)?;
    for layer in document.layers() {
        writer.write_all(layer.pixels())?;
    }
    Ok(())
}

pub fn read_project(mut reader: impl Read) -> Result<Document> {
    let mut magic = [0; 8];
    reader.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(Error::Format("magic"));
    }
    if read_u32(&mut reader)? != VERSION {
        return Err(Error::Format("unsupported version"));
    }
    let length = read_u32(&mut reader)? as usize;
    if length > MAX_METADATA_BYTES {
        return Err(Error::Format("metadata limit"));
    }
    let mut json = vec![0; length];
    reader.read_exact(&mut json)?;
    let metadata: Metadata = serde_json::from_slice(&json)?;
    let bytes = canvas_byte_len(metadata.width, metadata.height)?;
    if metadata.layers.len() > MAX_LAYERS {
        return Err(Error::Format("layer limit"));
    }
    Document::new(
        metadata.document_id.clone(),
        metadata.width,
        metadata.height,
    )?;
    let mut layers = Vec::with_capacity(metadata.layers.len());
    for layer in metadata.layers {
        let mut pixels = vec![0; bytes];
        reader.read_exact(&mut pixels)?;
        layers.push(Layer::from_pixels(layer.id, layer.name, pixels)?);
    }
    if reader.read(&mut [0; 1])? != 0 {
        return Err(Error::Format("trailing bytes"));
    }
    Ok(Document::from_parts(
        metadata.document_id,
        metadata.width,
        metadata.height,
        metadata.revision,
        metadata.last_layer_id,
        layers,
    )?)
}

pub fn save_project(path: impl AsRef<Path>, document: &Document) -> Result<()> {
    atomic_write(path.as_ref(), |file| write_project(file, document))
}

pub fn prepare_project(path: impl AsRef<Path>, document: &Document) -> Result<PreparedFile> {
    prepare_write(path.as_ref(), |file| write_project(file, document))
}

pub fn load_project(path: impl AsRef<Path>) -> Result<Document> {
    read_project(File::open(path)?)
}

fn read_u32(reader: &mut impl Read) -> std::io::Result<u32> {
    let mut bytes = [0; 4];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}
