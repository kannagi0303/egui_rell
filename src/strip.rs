use crate::{LayoutLength, taffy_styles::points, template::TemplateAxis};
use egui::{Rect, pos2};

/// Splits a finite paint slot into adjacent rows or columns without mounting a root.
///
/// Each part pairs a length with its intrinsic size in logical points. Only
/// Auto uses the intrinsic size. Pixel and Auto reserve space before positive
/// Star lengths share the remainder. Overflow is clipped at the slot edge.
/// A zero-sized part retains its index. Use a full element tree for wrapping,
/// minimum or maximum constraints, nested controls, or independent scrolling.
pub fn split_strip(
    rect: Rect,
    axis: TemplateAxis,
    parts: &[(LayoutLength, f32)],
) -> impl Iterator<Item = Rect> + '_ {
    let (mut start, end) = match axis {
        TemplateAxis::Rows => (rect.top(), rect.bottom()),
        TemplateAxis::Cols => (rect.left(), rect.right()),
    };
    let end = end.max(start);
    let fixed = |&(length, intrinsic): &(LayoutLength, f32)| match length {
        LayoutLength::Pixel(px) => points(px),
        LayoutLength::Auto => points(intrinsic),
        LayoutLength::Star(_) => 0.,
    };
    let weight = |&(length, _): &(LayoutLength, f32)| match length {
        LayoutLength::Star(w) => f64::from(points(w)),
        _ => 0.,
    };
    let reserved = parts.iter().map(fixed).sum::<f32>();
    let total = parts.iter().map(weight).sum::<f64>();
    let free = f64::from((end - start - reserved).max(0.));
    parts.iter().map(move |part| {
        let size = if total > 0. && weight(part) > 0. {
            (free * weight(part) / total) as f32
        } else {
            fixed(part)
        };
        let previous = start;
        start = (start + size).min(end);
        match axis {
            TemplateAxis::Rows => {
                Rect::from_min_max(pos2(rect.left(), previous), pos2(rect.right(), start))
            }
            TemplateAxis::Cols => {
                Rect::from_min_max(pos2(previous, rect.top()), pos2(start, rect.bottom()))
            }
        }
    })
}
