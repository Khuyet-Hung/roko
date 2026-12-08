use crate::Editor;
use roko_session::Version;

#[derive(Clone, Copy, Debug)]
pub struct FrameObservation<'a> {
    pub document: Option<&'a Version>,
    pub painted_preview: Option<&'a Version>,
}

impl Editor {
    pub fn frame_observation(&self) -> FrameObservation<'_> {
        let document = self.controller.current().map(|info| &info.version);
        let painted_preview = self
            .canvas
            .painted_version()
            .filter(|version| Some(*version) == document);
        FrameObservation {
            document,
            painted_preview,
        }
    }
}
