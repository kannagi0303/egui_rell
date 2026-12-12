//! Shared control sizing contracts carried over from the v2 XAML layout layer.

use crate::{LayoutLength, UiElement, cols};

/// Intrinsic or resolved size in logical points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutSize {
    pub width: f32,
    pub height: f32,
}

impl LayoutSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: width.max(0.0),
            height: height.max(0.0),
        }
    }

    pub fn max(self, other: Self) -> Self {
        Self::new(self.width.max(other.width), self.height.max(other.height))
    }

    pub fn to_array(self) -> [f32; 2] {
        [self.width, self.height]
    }
}

/// Fixed height for a row of single-line controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SingleLineControlRowContract {
    pub height: f32,
}

impl SingleLineControlRowContract {
    pub fn new(height: f32) -> Self {
        Self {
            height: height.max(1.0),
        }
    }

    /// Builds the row with the shared control height and inter-cell spacing.
    pub fn row<Role>(
        self,
        children: impl IntoIterator<Item = UiElement<Role>>,
        gap: f32,
    ) -> UiElement<Role> {
        cols(children)
            .height(LayoutLength::Pixel(self.height))
            .gap(gap)
    }
}

/// The largest intrinsic width and height in a group of controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharedSizeGroupContract {
    pub width: f32,
    pub height: f32,
}

impl SharedSizeGroupContract {
    pub fn from_intrinsic_sizes(sizes: &[LayoutSize]) -> Self {
        let size = sizes
            .iter()
            .copied()
            .fold(LayoutSize::ZERO, |current, next| current.max(next));
        Self {
            width: size.width,
            height: size.height,
        }
    }

    /// Returns the shared width and a height that accommodates the row and its content.
    pub fn equal_width_fill_height_child_size(
        self,
        row: SingleLineControlRowContract,
    ) -> LayoutSize {
        LayoutSize::new(self.width, self.height.max(row.height))
    }
}
