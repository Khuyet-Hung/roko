#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PixelTool {
    #[default]
    Pencil,
    Eraser,
    Fill,
    Rectangle,
}
