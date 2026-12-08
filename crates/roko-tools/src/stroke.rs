use roko_core::{Command, Error, Rect, Result};
use std::collections::BTreeSet;

pub const MAX_STROKE_PIXELS: usize = 65536;

pub struct Stroke {
    width: u32,
    height: u32,
    layer: u64,
    rgba: [u8; 4],
    pixels: BTreeSet<(u32, u32)>,
    previous: Option<(i32, i32)>,
    region: Option<Rect>,
}

impl Stroke {
    pub fn new(width: u32, height: u32, layer: u64, rgba: [u8; 4]) -> Result<Self> {
        if width == 0 || height == 0 || width > 1024 || height > 1024 {
            return Err(Error::Dimensions);
        }
        if layer == 0 {
            return Err(Error::InvalidLayerId(layer));
        }
        Ok(Self {
            width,
            height,
            layer,
            rgba,
            pixels: BTreeSet::new(),
            previous: None,
            region: None,
        })
    }

    pub fn lift(&mut self) {
        self.previous = None;
    }

    pub fn with_region(mut self, region: Option<Rect>) -> Result<Self> {
        self.region = region
            .map(|rect| crate::region::validate(rect, self.width, self.height))
            .transpose()?;
        Ok(self)
    }

    pub fn sample(&mut self, x: u32, y: u32) -> Result<()> {
        if x >= self.width || y >= self.height {
            self.lift();
            return Err(Error::InvalidRect);
        }
        let end = (x as i32, y as i32);
        let (mut x, mut y) = self.previous.unwrap_or(end);
        let dx = (end.0 - x).abs();
        let dy = -(end.1 - y).abs();
        let sx = if x < end.0 { 1 } else { -1 };
        let sy = if y < end.1 { 1 } else { -1 };
        let mut error = dx + dy;
        loop {
            if self
                .region
                .is_none_or(|rect| crate::region::contains(rect, x as u32, y as u32))
            {
                self.pixels.insert((y as u32, x as u32));
            }
            if self.pixels.len() > MAX_STROKE_PIXELS {
                return Err(Error::Limit);
            }
            if (x, y) == end {
                break;
            }
            let doubled = error * 2;
            if doubled >= dy {
                error += dy;
                x += sx;
            }
            if doubled <= dx {
                error += dx;
                y += sy;
            }
        }
        self.previous = Some(end);
        Ok(())
    }

    pub fn pixels(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.pixels.iter().map(|&(y, x)| (x, y))
    }

    pub fn color(&self) -> [u8; 4] {
        self.rgba
    }

    pub fn layer(&self) -> u64 {
        self.layer
    }

    pub fn finish(self) -> Result<Vec<Command>> {
        if self.pixels.is_empty() {
            return Err(Error::EmptyBatch);
        }
        if self.pixels.len() > MAX_STROKE_PIXELS {
            return Err(Error::Limit);
        }
        let mut runs: Vec<Rect> = Vec::new();
        for (y, x) in self.pixels {
            if let Some(last) = runs.last_mut()
                && last.y == y
                && last.x + last.width == x
            {
                last.width += 1;
                continue;
            }
            if runs.len() == roko_core::MAX_COMMANDS {
                return Err(Error::Limit);
            }
            runs.push(Rect {
                x,
                y,
                width: 1,
                height: 1,
            });
        }
        Ok(runs
            .into_iter()
            .map(|rect| Command::WritePixels {
                layer: self.layer,
                rgba: self.rgba.repeat(rect.width as usize),
                rect,
            })
            .collect())
    }
}
