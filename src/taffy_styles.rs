use taffy::AlignSelf;
use taffy::prelude::*;

use crate::contracts::{HorizontalAlignment, LayoutLength, VerticalAlignment};
use crate::element::{Axis, Insets, UiElement};
use crate::template::TemplateSizing;

pub(crate) fn element_style<Role>(element: &UiElement<Role>, parent: Axis, scale: f32) -> Style {
    let contract = element.layout;
    let mut style = stack_style(Axis::Vertical, 0.0);
    style.padding = padding(element.padding);
    style.size = Size {
        width: dimension(contract.width),
        height: dimension(contract.height),
    };
    style.min_size = Size {
        width: length(points(contract.min_width)),
        height: length(points(contract.min_height)),
    };
    style.max_size = Size {
        width: maximum(contract.min_width, contract.max_width),
        height: maximum(contract.min_height, contract.max_height),
    };
    style.align_self = Some(match parent {
        Axis::Horizontal => vertical_cross(contract.vertical_alignment, contract.height),
        Axis::Vertical => horizontal_cross(contract.horizontal_alignment, contract.width),
    });
    let main = main_length(element, parent);
    style.flex_shrink = if element.shrink_to_fit { 1.0 } else { 0.0 };
    if let LayoutLength::Star(weight) = main {
        style.flex_grow = star_weight(weight) * scale;
        style.flex_basis = length(0.0);
    }
    if let Some(sizing) = element.template_sizing {
        apply_template_sizing(&mut style, parent, sizing);
    }
    style
}

pub(crate) fn stack_style(axis: Axis, gap: f32) -> Style {
    Style {
        display: Display::Flex,
        flex_direction: direction(axis),
        gap: Size {
            width: length(gap),
            height: length(gap),
        },
        ..Style::default()
    }
}

pub(crate) fn direction(axis: Axis) -> FlexDirection {
    match axis {
        Axis::Horizontal => FlexDirection::Row,
        Axis::Vertical => FlexDirection::Column,
    }
}

fn main_length<Role>(element: &UiElement<Role>, axis: Axis) -> LayoutLength {
    match element.template_sizing {
        Some(TemplateSizing::Star(weight)) => return LayoutLength::Star(weight),
        Some(_) => return LayoutLength::Auto,
        None => {}
    }
    let layout = element.layout;
    match axis {
        Axis::Horizontal => layout.width,
        Axis::Vertical => layout.height,
    }
}

pub(crate) fn weight_scale<Role>(children: &[UiElement<Role>], axis: Axis) -> f32 {
    let minimum = children
        .iter()
        .filter_map(|child| match main_length(child, axis) {
            LayoutLength::Star(weight) if star_weight(weight) > 0.0 => Some(star_weight(weight)),
            _ => None,
        })
        .fold(1.0, f32::min);
    minimum.recip()
}

fn star_weight(weight: f32) -> f32 {
    let weight = points(weight);
    if weight == 0.0 {
        0.0
    } else {
        weight.clamp(0.000_001, 1_000_000.0)
    }
}

pub(crate) fn points(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn dimension(value: LayoutLength) -> Dimension {
    match value {
        LayoutLength::Pixel(value) => length(points(value)),
        LayoutLength::Star(weight) if star_weight(weight) == 0.0 => length(0.0),
        LayoutLength::Auto | LayoutLength::Star(_) => auto(),
    }
}

fn maximum(min: f32, max: f32) -> LengthPercentageAuto {
    if max.is_finite() {
        length(points(max).max(points(min)))
    } else {
        auto()
    }
}

fn padding(insets: Insets) -> taffy::geometry::Rect<LengthPercentage> {
    taffy::geometry::Rect {
        left: length(points(insets.left)),
        right: length(points(insets.right)),
        top: length(points(insets.top)),
        bottom: length(points(insets.bottom)),
    }
}

pub(crate) fn horizontal_cross(alignment: HorizontalAlignment, width: LayoutLength) -> AlignSelf {
    match (alignment, width) {
        (_, LayoutLength::Star(weight)) if star_weight(weight) > 0.0 => AlignSelf::STRETCH,
        (HorizontalAlignment::Left, _) | (HorizontalAlignment::Stretch, LayoutLength::Pixel(_)) => {
            AlignSelf::START
        }
        (HorizontalAlignment::Center, _) => AlignSelf::CENTER,
        (HorizontalAlignment::Right, _) => AlignSelf::END,
        (HorizontalAlignment::Stretch, _) => AlignSelf::STRETCH,
    }
}

fn vertical_cross(alignment: VerticalAlignment, height: LayoutLength) -> AlignSelf {
    match (alignment, height) {
        (_, LayoutLength::Star(weight)) if star_weight(weight) > 0.0 => AlignSelf::STRETCH,
        (VerticalAlignment::Top, _) | (VerticalAlignment::Stretch, LayoutLength::Pixel(_)) => {
            AlignSelf::START
        }
        (VerticalAlignment::Center, _) => AlignSelf::CENTER,
        (VerticalAlignment::Bottom, _) => AlignSelf::END,
        (VerticalAlignment::Stretch, _) => AlignSelf::STRETCH,
    }
}

pub(crate) fn vertical_main(alignment: VerticalAlignment) -> JustifyContent {
    match alignment {
        VerticalAlignment::Top | VerticalAlignment::Stretch => JustifyContent::START,
        VerticalAlignment::Center => JustifyContent::CENTER,
        VerticalAlignment::Bottom => JustifyContent::END,
    }
}

/// Applies the existing v2 template child sizing rules on the parent's axis.
fn apply_template_sizing(style: &mut Style, axis: Axis, sizing: TemplateSizing) {
    let (size, min, max) = match axis {
        Axis::Horizontal => (
            &mut style.size.width,
            &mut style.min_size.width,
            &mut style.max_size.width,
        ),
        Axis::Vertical => (
            &mut style.size.height,
            &mut style.min_size.height,
            &mut style.max_size.height,
        ),
    };
    style.flex_shrink = 1.0;
    match sizing {
        // An auto slot honors a resolved block's preferred element size.
        TemplateSizing::Auto => {}
        TemplateSizing::Star(_) => {
            // Keep the normalized weight, basis and element bounds.
            *size = length(0.0);
        }
        TemplateSizing::FixedPx(value) => {
            let value = value.max(0.0);
            *size = length(value);
            *min = length(value);
            *max = length(value);
            style.flex_shrink = 0.0;
        }
        TemplateSizing::ClampPx {
            min: minimum,
            ideal,
            max: maximum,
        } => {
            let minimum = minimum.max(0.0);
            let maximum = maximum.max(minimum);
            *size = length(ideal.clamp(minimum, maximum));
            *min = length(minimum);
            *max = length(maximum);
        }
    }
}
