use egui::{Id, Rect, Sense, Ui, pos2};

/// Draws and handles scrollbar chrome inside the resolved scroll viewport.
/// The viewport and the scrolled content both come from the element tree.
/// Track and thumb geometry express the current scroll ratio within that slot.
pub(crate) fn show(
    ui: &mut Ui,
    id: Id,
    viewport: Rect,
    clip: Rect,
    offset: f32,
    max_offset: f32,
) -> f32 {
    if max_offset <= 0.0 || !clip.is_positive() {
        return offset;
    }

    let style = ui.spacing().scroll;
    let width = style.bar_width.min(viewport.width());
    let track = Rect::from_min_max(
        pos2(viewport.right() - width, viewport.top()),
        viewport.right_bottom(),
    );
    let visible_track = track.intersect(clip);
    if !visible_track.is_positive() {
        return offset;
    }

    let thumb_length = (track.height() * viewport.height() / (viewport.height() + max_offset))
        .clamp(style.handle_min_length.min(track.height()), track.height());
    let travel = track.height() - thumb_length;
    if travel <= 0.0 {
        return offset;
    }
    let thumb_top = track.top() + travel * (offset / max_offset);
    let thumb = Rect::from_min_max(
        pos2(track.left(), thumb_top),
        pos2(track.right(), thumb_top + thumb_length),
    );
    let rail = ui.interact(visible_track, id.with("scroll-track"), Sense::click());
    let mut next_offset = offset;
    if rail.clicked()
        && let Some(pointer) = rail.interact_pointer_pos()
    {
        let fraction = (pointer.y - track.top() - thumb_length / 2.0) / travel;
        next_offset = fraction.clamp(0.0, 1.0) * max_offset;
    }

    let visible_thumb = thumb.intersect(clip);
    let thumb_response = ui.interact(visible_thumb, id.with("scroll-thumb"), Sense::drag());
    // Anchor the drag to the press, excluding pointer motion before it.
    // Absolute displacement also avoids applying a delta twice on a second pass.
    if let Some(delta) = thumb_response.total_drag_delta() {
        let anchor_id = id.with("scroll-drag-start");
        let start = ui.data_mut(|data| {
            if thumb_response.drag_started() {
                data.insert_temp(anchor_id, offset);
            }
            data.get_temp::<f32>(anchor_id).unwrap_or(offset)
        });
        next_offset = (start + delta.y * max_offset / travel).clamp(0.0, max_offset);
    }
    let painter = ui.painter_at(clip);
    let visuals = ui.style().interact(&thumb_response);
    painter.rect_filled(track, visuals.corner_radius, ui.visuals().extreme_bg_color);
    painter.rect_filled(thumb, visuals.corner_radius, visuals.bg_fill);
    if next_offset != offset {
        ui.ctx().request_repaint();
    }
    next_offset
}
