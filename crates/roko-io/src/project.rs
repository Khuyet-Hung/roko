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
const VERSION: u32 = 4;
mod tags;
use tags::{TagMetadata, deserialize_tags};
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
    #[serde(default, deserialize_with = "deserialize_palette")]
    palette: Option<Vec<[u8; 4]>>,
    #[serde(default, deserialize_with = "deserialize_animation")]
    animation: Option<AnimationMetadata>,
    #[serde(default, deserialize_with = "deserialize_tags")]
    tags: Option<TagMetadata>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerMetadata {
    id: u64,
    name: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnimationMetadata {
    last_frame_id: u64,
    frames: Vec<FrameMetadata>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameMetadata {
    id: u64,
    duration_ms: u32,
}

fn deserialize_animation<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<AnimationMetadata>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    AnimationMetadata::deserialize(deserializer).map(Some)
}

fn deserialize_palette<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<Vec<[u8; 4]>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Vec::<[u8; 4]>::deserialize(deserializer).map(Some)
}

pub fn write_project(mut writer: impl Write, document: &Document) -> Result<()> {
    let metadata = Metadata {
        tags: Some(TagMetadata::from_document(document)),
        animation: Some(AnimationMetadata {
            last_frame_id: document.last_frame_id(),
            frames: document
                .frames()
                .iter()
                .map(|frame| FrameMetadata {
                    id: frame.id(),
                    duration_ms: frame.duration_ms(),
                })
                .collect(),
        }),
        document_id: document.id().to_owned(),
        width: document.width(),
        height: document.height(),
        revision: document.revision(),
        last_layer_id: document.last_layer_id(),
        palette: Some(document.palette().to_vec()),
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
    for frame in document.frames() {
        for layer in frame.layers() {
            writer.write_all(layer.pixels())?;
        }
    }
    Ok(())
}

pub fn read_project(mut reader: impl Read) -> Result<Document> {
    let mut magic = [0; 8];
    reader.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(Error::Format("magic"));
    }
    let version = read_u32(&mut reader)?;
    if !(1..=VERSION).contains(&version) {
        return Err(Error::Format("unsupported version"));
    }
    let length = read_u32(&mut reader)? as usize;
    if length > MAX_METADATA_BYTES {
        return Err(Error::Format("metadata limit"));
    }
    let mut json = vec![0; length];
    reader.read_exact(&mut json)?;
    let metadata: Metadata = serde_json::from_slice(&json)?;
    let palette = match (version, metadata.palette) {
        (1, None) => roko_core::DEFAULT_PALETTE.to_vec(),
        (2..=4, Some(colors)) if colors.len() <= roko_core::MAX_PALETTE_COLORS => colors,
        _ => return Err(Error::Format("palette")),
    };
    let animation = match (version, metadata.animation) {
        (1 | 2, None) => AnimationMetadata {
            last_frame_id: 1,
            frames: vec![FrameMetadata {
                id: 1,
                duration_ms: roko_core::DEFAULT_FRAME_DURATION_MS,
            }],
        },
        (3 | 4, Some(animation)) => animation,
        _ => return Err(Error::Format("animation")),
    };
    let bytes = canvas_byte_len(metadata.width, metadata.height)?;
    let tags = match (version, metadata.tags) {
        (1..=3, None) => roko_core::Tags::default(),
        (4, Some(tags)) => tags.into_tags(),
        _ => return Err(Error::Format("tags")),
    };
    if metadata.layers.len() > MAX_LAYERS
        || animation.frames.is_empty()
        || animation.frames.len() > roko_core::MAX_FRAMES
        || metadata.layers.len() * animation.frames.len() * bytes
            > roko_core::MAX_DOCUMENT_RASTER_BYTES
    {
        return Err(Error::Format("cel limit"));
    }
    Document::new(
        metadata.document_id.clone(),
        metadata.width,
        metadata.height,
    )?;
    let mut frames = Vec::with_capacity(animation.frames.len());
    for frame in animation.frames {
        roko_core::Frame::from_layers(frame.id, frame.duration_ms, vec![])?;
        let mut layers = Vec::with_capacity(metadata.layers.len());
        for layer in &metadata.layers {
            let mut pixels = vec![0; bytes];
            reader.read_exact(&mut pixels)?;
            layers.push(Layer::from_pixels(layer.id, layer.name.clone(), pixels)?);
        }
        frames.push(roko_core::Frame::from_layers(
            frame.id,
            frame.duration_ms,
            layers,
        )?);
    }
    if reader.read(&mut [0; 1])? != 0 {
        return Err(Error::Format("trailing bytes"));
    }
    Ok(Document::from_animation(
        metadata.document_id,
        metadata.width,
        metadata.height,
        metadata.revision,
        metadata.last_layer_id,
        palette,
        roko_core::Animation {
            last_frame_id: animation.last_frame_id,
            frames,
        },
    )?
    .with_tags(tags)?)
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
