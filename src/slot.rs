use egui::{
    Button, Checkbox, DragValue, Id, Image, Label, Painter, ProgressBar, Rect, Response, Sense,
    Slider, Spinner, TextEdit, Ui,
};

/// The content rectangle of a leaf and its clipped egui drawing and interaction surface.
pub struct Slot<'ui> {
    pub(crate) ui: &'ui mut Ui,
    pub(crate) id: Id,
    pub(crate) rect: Rect,
    pub(crate) clip: Rect,
}

impl Slot<'_> {
    /// Returns the allocated content rectangle in viewport coordinates.
    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// Returns a painter clipped to this slot and all its scroll ancestors.
    pub fn painter(&self) -> Painter {
        self.ui.painter_at(self.clip)
    }

    /// Registers interaction across the slot using its stable element ID.
    pub fn interact(&self, sense: Sense) -> Response {
        // The child Ui also supplies the scroll ancestor clip to egui hit testing.
        self.ui
            .interact(self.rect, self.id.with("interaction"), sense)
    }

    /// Draws an egui button inside the slot.
    pub fn button(&mut self, button: Button<'_>) -> Response {
        self.ui.put(self.rect, button.min_size(self.rect.size()))
    }

    /// Draws an egui checkbox inside the slot.
    pub fn checkbox(&mut self, checkbox: Checkbox<'_>) -> Response {
        self.ui.put(self.rect, checkbox)
    }

    /// Draws an egui slider inside the slot.
    pub fn slider(&mut self, slider: Slider<'_>) -> Response {
        self.ui.put(self.rect, slider)
    }

    /// Draws an egui numeric drag editor inside the slot.
    pub fn drag_value(&mut self, editor: DragValue<'_>) -> Response {
        self.ui.put(self.rect, editor)
    }

    /// Draws an egui image inside the slot, up to the allocated size.
    pub fn image(&mut self, image: Image<'_>) -> Response {
        self.ui.put(self.rect, image.max_size(self.rect.size()))
    }

    /// Draws an egui spinner inside the slot.
    pub fn spinner(&mut self, spinner: Spinner) -> Response {
        self.ui.put(self.rect, spinner)
    }

    /// Draws an egui progress bar inside the slot.
    pub fn progress_bar(&mut self, progress_bar: ProgressBar) -> Response {
        self.ui.put(self.rect, progress_bar)
    }

    /// Draws an egui label inside the slot.
    pub fn label(&mut self, label: Label) -> Response {
        self.ui.put(self.rect, label)
    }

    /// Draws an egui text editor inside the slot using the element ID.
    pub fn text_edit(&mut self, editor: TextEdit<'_>) -> Response {
        self.ui.put(
            self.rect,
            editor
                .id(self.id.with("text_edit"))
                .desired_width(self.rect.width()),
        )
    }
}
