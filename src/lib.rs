//! XAML-like element layout for egui.
//!
//! Compose one element tree per egui viewport, then call [show] from its host
//! UI. The layout pass assigns slots before the render callback draws leaves.
//! All dimensions are logical egui points.

#![forbid(unsafe_code)]

mod contracts;
mod control_row;
mod element;
mod host;
mod lowering;
mod scrollbar;
mod slot;
mod strip;
mod taffy_styles;
pub mod template;
mod viewport_geometry;

pub use contracts::{ElementLayoutContract, HorizontalAlignment, LayoutLength, VerticalAlignment};
pub use control_row::{LayoutSize, SharedSizeGroupContract, SingleLineControlRowContract};
pub use element::{Insets, PopupPlacement, UiElement, block, cols, rows};
pub use host::{LayoutError, MeasureSpace, scroll_offset, show};
pub use slot::Slot;
pub use strip::split_strip;
