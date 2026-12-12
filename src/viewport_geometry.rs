use std::collections::HashMap;

use egui::{Id, Pos2, Rect, pos2, vec2};

use crate::lowering::Entry;

pub(crate) struct Geometry {
    origin: Pos2,
    pub(crate) child_clip: Rect,
    pub(crate) content_rect: Rect,
    pub(crate) outer_rect: Rect,
    pub(crate) outer_clip: Rect,
    pub(crate) clip: Rect,
    pub(crate) offset: f32,
    pub(crate) max_offset: f32,
    pub(crate) popup_depth: usize,
}

pub(crate) fn project<Role>(
    entries: &[Entry<'_, Role>],
    origin: Pos2,
    clip: Rect,
    offsets: &HashMap<Id, f32>,
    result: &mut Vec<Geometry>,
) {
    result.clear();
    for entry in entries {
        let (origin, clip, popup_depth) = entry.parent.map_or((origin, clip, 0), |parent| {
            let parent = &result[parent];
            let (parent_clip, depth) = if entry.popup_root {
                let popup_clip = if parent.clip.is_positive() {
                    clip
                } else {
                    Rect::NOTHING
                };
                (popup_clip, parent.popup_depth + 1)
            } else {
                (parent.child_clip, parent.popup_depth)
            };
            (parent.origin - vec2(0.0, parent.offset), parent_clip, depth)
        });
        let layout = entry.layout;
        let mut origin = origin + vec2(layout.location.x, layout.location.y);
        // Popups escape ancestor clips. Keep the panel inside the host horizontally
        // without changing the anchor allocation or the chosen vertical placement.
        if entry.popup_root && clip.is_positive() {
            origin.x = origin.x.clamp(
                clip.left(),
                (clip.right() - layout.size.width).max(clip.left()),
            );
        }
        let rect = Rect::from_min_size(origin, vec2(layout.size.width, layout.size.height));
        let content_min = origin + vec2(layout.padding.left, layout.padding.top);
        let content_max = rect.max - vec2(layout.padding.right, layout.padding.bottom);
        let content_rect = Rect::from_min_max(
            content_min,
            pos2(
                content_max.x.max(content_min.x),
                content_max.y.max(content_min.y),
            ),
        );
        let leaf_rect = entry.leaf_content.map_or(content_rect, |content| {
            Rect::from_min_size(
                origin + vec2(content.location.x, content.location.y),
                vec2(content.size.width, content.size.height),
            )
        });
        let (child_clip, max_offset) = entry.scroll_content_height.map_or((clip, 0.0), |height| {
            (
                clip.intersect(content_rect),
                (height - content_rect.height()).max(0.0),
            )
        });
        let offset = offsets
            .get(&entry.id)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, max_offset);
        result.push(Geometry {
            origin,
            child_clip,
            content_rect: leaf_rect,
            outer_rect: rect,
            outer_clip: clip.intersect(rect),
            clip: clip.intersect(content_rect).intersect(leaf_rect),
            offset,
            max_offset,
            popup_depth,
        });
    }
}

pub(crate) fn apply_wheel<Role>(
    pointer: Pos2,
    wheel: &mut f32,
    entries: &[Entry<'_, Role>],
    geometry: &[Geometry],
    offsets: &mut HashMap<Id, f32>,
) -> bool {
    if *wheel == 0.0 {
        return false;
    }
    // Reverse paint order chooses the frontmost visible branch. Unconsumed
    // movement can pass from a nested scroll region to its scroll ancestors.
    let mut target = geometry
        .iter()
        .enumerate()
        .filter(|(_, item)| item.clip.contains(pointer))
        .max_by_key(|(index, item)| (item.popup_depth, *index))
        .map(|(index, _)| index);
    let initial_wheel = *wheel;
    while let Some(index) = target {
        let entry = &entries[index];
        let item = &geometry[index];
        if item.max_offset > 0.0 {
            let offset = (item.offset - *wheel).clamp(0.0, item.max_offset);
            offsets.insert(entry.id, offset);
            *wheel += offset - item.offset;
            if *wheel == 0.0 {
                break;
            }
        }
        target = entry
            .parent
            .filter(|&parent| geometry[parent].popup_depth == item.popup_depth);
    }
    *wheel != initial_wheel
}

// Use the solved outer box even for targets not currently visible. A popup
// starts its own scrolling scope and cannot reposition its anchor's scroller.
pub(crate) fn reveal<Role>(
    entries: &[Entry<'_, Role>],
    geometry: &[Geometry],
    offsets: &mut HashMap<Id, f32>,
) -> bool {
    let mut changed = false;
    for (index, entry) in entries.iter().enumerate() {
        let Some(align) = entry.element.reveal else {
            continue;
        };
        let target = &geometry[index];
        let mut ancestor = entry.parent;
        while let Some(i) = ancestor {
            let view = &geometry[i];
            if target.popup_depth != view.popup_depth {
                break;
            }
            if entries[i].scroll_content_height.is_some() {
                let fraction = align.to_factor();
                let delta = target.outer_rect.top() - view.content_rect.top()
                    + fraction * (target.outer_rect.height() - view.content_rect.height());
                let next = (view.offset + delta).clamp(0.0, view.max_offset);
                offsets.insert(entries[i].id, next);
                changed |= next != view.offset;
                break;
            }
            ancestor = entries[i].parent;
        }
    }
    changed
}
