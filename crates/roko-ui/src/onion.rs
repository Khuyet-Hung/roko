use roko_session::{DocumentInfo, Preview, Version};

pub(crate) const ONION_TINTS: [[u8; 3]; 2] = [[255, 80, 80], [80, 160, 255]];

pub(crate) struct Onion {
    pub enabled: bool,
    pub previous: bool,
    pub next: bool,
    pub opacity: u8,
    pub context: Option<(Version, u64)>,
    pub neighbors: [Option<u64>; 2],
    pub cache: Vec<Preview>,
    pub failed: bool,
    settings: (bool, bool, bool, u8),
}

impl Default for Onion {
    fn default() -> Self {
        Self {
            enabled: false,
            previous: true,
            next: true,
            opacity: 25,
            context: None,
            neighbors: [None; 2],
            cache: Vec::new(),
            failed: false,
            settings: (false, true, true, 25),
        }
    }
}

impl Onion {
    pub fn sync(&mut self, info: Option<&DocumentInfo>, frame: Option<u64>) {
        let settings = (self.enabled, self.previous, self.next, self.opacity);
        let context = info
            .zip(frame)
            .filter(|_| self.enabled)
            .map(|(info, frame)| (info.version.clone(), frame));
        if self.context != context {
            self.cache.clear();
            self.failed = false;
            self.context = context;
        }
        if self.settings != settings {
            self.failed = false;
            self.settings = settings;
        }
        self.neighbors = [None; 2];
        if self.enabled
            && self.opacity != 0
            && let Some((info, frame)) = info.zip(frame)
            && let Some(index) = info.frames.iter().position(|value| value.id == frame)
        {
            if self.previous {
                self.neighbors[0] = index.checked_sub(1).map(|index| info.frames[index].id);
            }
            if self.next {
                self.neighbors[1] = info.frames.get(index + 1).map(|value| value.id);
            }
        }
        self.cache
            .retain(|preview| self.neighbors.contains(&Some(preview.frame)));
    }

    pub fn accept(&mut self, mut preview: Preview) {
        if self.enabled
            && self
                .context
                .as_ref()
                .is_some_and(|(version, _)| version == &preview.version)
            && self.neighbors.contains(&Some(preview.frame))
            && !self.cache.iter().any(|value| value.frame == preview.frame)
            && preview.width <= 1024
            && preview.height <= 1024
            && preview.rgba.len() == preview.width as usize * preview.height as usize * 4
            && self.cache.len() < 2
        {
            preview.png = std::sync::Arc::from([]);
            self.cache.push(preview);
        }
    }
}

pub(crate) fn tint_rgba(rgba: &[u8], tint: [u8; 3], opacity: u8) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| {
            let alpha = ((u16::from(pixel[3]) * u16::from(opacity.min(100)) + 50) / 100) as u8;
            if alpha == 0 {
                [0; 4]
            } else {
                [tint[0], tint[1], tint[2], alpha]
            }
        })
        .collect()
}
