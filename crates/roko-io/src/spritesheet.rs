use crate::{Error, Result};
use roko_core::Document;
use serde::Serialize;
use serde_json::json;
use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
};

pub const MAX_SHEET_DIMENSION: u32 = 8192;
pub const MAX_SHEET_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_SHEET_METADATA_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SheetLayout {
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
    pub cell_width: u32,
    pub cell_height: u32,
}

pub fn spritesheet_layout(
    width: u32,
    height: u32,
    frames: usize,
    columns: u32,
) -> Result<SheetLayout> {
    roko_core::canvas_byte_len(width, height)?;
    if frames == 0 || frames > roko_core::MAX_FRAMES || columns > frames as u32 {
        return Err(Error::Spritesheet("columns must be 0..=frame_count"));
    }
    let columns = if columns == 0 {
        let mut count = 1;
        while count * count < frames as u32 {
            count += 1;
        }
        count
    } else {
        columns
    };
    let rows = (frames as u32).div_ceil(columns);
    let sheet_width = width * columns;
    let sheet_height = height * rows;
    if sheet_width > MAX_SHEET_DIMENSION
        || sheet_height > MAX_SHEET_DIMENSION
        || u64::from(sheet_width) * u64::from(sheet_height) * 4 > MAX_SHEET_BYTES as u64
    {
        return Err(Error::Spritesheet(
            "sheet exceeds 8192 pixels per edge or 64 MiB RGBA",
        ));
    }
    Ok(SheetLayout {
        width: sheet_width,
        height: sheet_height,
        columns,
        rows,
        cell_width: width,
        cell_height: height,
    })
}

#[derive(Debug)]
pub struct PreparedSpritesheet {
    temporary: tempfile::TempDir,
    destination: PathBuf,
    pub layout: SheetLayout,
    pub frame_count: usize,
}

impl PreparedSpritesheet {
    pub fn commit(self) -> Result<()> {
        require_new_destination(&self.destination)?;
        std::fs::rename(self.temporary.path(), &self.destination)?;
        let _ = self.temporary.keep();
        Ok(())
    }
}

fn require_new_destination(path: &Path) -> Result<()> {
    match path.symlink_metadata() {
        Ok(_) => Err(Error::DestinationExists),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

pub fn prepare_spritesheet(
    path: &Path,
    document: &Document,
    columns: u32,
    cancelled: impl Fn() -> bool,
) -> Result<PreparedSpritesheet> {
    let layout = spritesheet_layout(
        document.width(),
        document.height(),
        document.frames().len(),
        columns,
    )?;
    require_new_destination(path)?;
    if cancelled() {
        return Err(Error::Cancelled);
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temporary = tempfile::Builder::new()
        .prefix(".roko-sheet-")
        .tempdir_in(parent)?;
    let mut pixels = vec![0; layout.width as usize * layout.height as usize * 4];
    let mut frames = Vec::with_capacity(document.frames().len());
    for (index, frame) in document.frames().iter().enumerate() {
        if cancelled() {
            return Err(Error::Cancelled);
        }
        let x = index as u32 % layout.columns * document.width();
        let y = index as u32 / layout.columns * document.height();
        let composite = roko_render::composite(&document.snapshot_for_frame(Some(frame.id()))?);
        for row in 0..document.height() as usize {
            let source = row * document.width() as usize * 4;
            let destination = ((y as usize + row) * layout.width as usize + x as usize) * 4;
            let length = document.width() as usize * 4;
            pixels[destination..destination + length]
                .copy_from_slice(&composite[source..source + length]);
        }
        frames.push(json!({"index":index,"frame_id":frame.id().to_string(),"rect":{"x":x,"y":y,"width":document.width(),"height":document.height()},"duration_ms":frame.duration_ms()}));
    }
    let tags: Vec<_> = document.tags().iter().map(|tag| {
        let from = document.frames().iter().position(|frame| frame.id() == tag.start_frame).expect("validated tag");
        let to = document.frames().iter().position(|frame| frame.id() == tag.end_frame).expect("validated tag");
        json!({"tag_id":tag.id.to_string(),"name":tag.name,"start_frame_id":tag.start_frame.to_string(),"end_frame_id":tag.end_frame.to_string(),"from":from,"to":to})
    }).collect();
    let metadata = serde_json::to_vec_pretty(
        &json!({"schema":"roko.spritesheet","version":1,"image":"sheet.png","pixel_format":"rgba8_srgb_straight_alpha","origin":"top_left","layout":layout,"source":{"document_id":document.id(),"revision":document.revision().to_string()},"frames":frames,"tags":tags}),
    )?;
    if metadata.len() > MAX_SHEET_METADATA_BYTES {
        return Err(Error::Spritesheet("metadata exceeds 64 KiB"));
    }
    if cancelled() {
        return Err(Error::Cancelled);
    }
    let mut image = File::create_new(temporary.path().join("sheet.png"))?;
    crate::png::write_rgba_png(&mut image, layout.width, layout.height, &pixels)?;
    image.flush()?;
    image.sync_all()?;
    let mut json = File::create_new(temporary.path().join("sheet.json"))?;
    json.write_all(&metadata)?;
    json.flush()?;
    json.sync_all()?;
    if cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(PreparedSpritesheet {
        temporary,
        destination: path.to_owned(),
        layout,
        frame_count: document.frames().len(),
    })
}
