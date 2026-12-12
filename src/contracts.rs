/// Horizontal alignment in the element's parent slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizontalAlignment {
    Left,
    Center,
    Right,
    Stretch,
}

/// Vertical alignment in the element's parent slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalAlignment {
    Top,
    Center,
    Bottom,
    Stretch,
}

/// How an element requests space from its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LayoutLength {
    /// Use the measured content size. On the cross axis, stretch can fill the slot.
    Auto,
    /// Request a fixed size in egui logical points.
    Pixel(f32),
    /// Share remaining main-axis space in proportion to the given positive weight.
    ///
    /// On the cross axis, a positive star fills the available space.
    Star(f32),
}

/// Size constraints and outer alignment, independent of the layout backend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementLayoutContract {
    pub width: LayoutLength,
    pub height: LayoutLength,
    pub min_width: f32,
    pub min_height: f32,
    pub max_width: f32,
    pub max_height: f32,
    pub horizontal_alignment: HorizontalAlignment,
    pub vertical_alignment: VerticalAlignment,
}

impl Default for ElementLayoutContract {
    fn default() -> Self {
        Self {
            width: LayoutLength::Auto,
            height: LayoutLength::Auto,
            min_width: 0.0,
            min_height: 0.0,
            max_width: f32::INFINITY,
            max_height: f32::INFINITY,
            horizontal_alignment: HorizontalAlignment::Stretch,
            vertical_alignment: VerticalAlignment::Stretch,
        }
    }
}

impl ElementLayoutContract {
    /// Creates a contract with the specified width and height.
    pub fn new(width: LayoutLength, height: LayoutLength) -> Self {
        Self {
            width,
            height,
            ..Self::default()
        }
    }

    /// Sets the minimum size in logical points.
    pub fn with_min_size(mut self, width: f32, height: f32) -> Self {
        self.min_width = width;
        self.min_height = height;
        self
    }

    /// Sets the maximum size in logical points. Infinite bounds are open.
    pub fn with_max_size(mut self, width: f32, height: f32) -> Self {
        self.max_width = width;
        self.max_height = height;
        self
    }

    /// Sets alignment within the cross axis of a stack or both axes of an overlay layer.
    pub fn with_alignment(
        mut self,
        horizontal: HorizontalAlignment,
        vertical: VerticalAlignment,
    ) -> Self {
        self.horizontal_alignment = horizontal;
        self.vertical_alignment = vertical;
        self
    }
}
