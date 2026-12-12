use std::collections::HashMap;

use egui::{Id, Sense, Ui, UiBuilder, Vec2};

use crate::element::{ElementKind, UiElement};
use crate::lowering::{Entry, solve};
use crate::scrollbar;
use crate::slot::Slot;
use crate::viewport_geometry::{Geometry, apply_wheel, project};

/// Constraints known while measuring a leaf's content rectangle.
///
/// An available dimension of None means the leaf should report its intrinsic size
/// on that axis. A known dimension takes precedence over available space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasureSpace {
    pub known_width: Option<f32>,
    pub known_height: Option<f32>,
    pub available_width: Option<f32>,
    pub available_height: Option<f32>,
}

/// A mount or tree contract violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    /// This viewport already mounted a root during the current egui pass.
    AlreadyMounted,
    /// Multiple elements use the same explicit ID.
    DuplicateElementId,
    /// The host UI must provide a finite content rectangle.
    UnboundedHost,
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::AlreadyMounted => "egui_rell already mounted a root in this viewport and pass",
            Self::DuplicateElementId => "egui_rell element IDs must be unique within a viewport",
            Self::UnboundedHost => "egui_rell requires a finite host UI rectangle",
        })
    }
}

impl std::error::Error for LayoutError {}

#[derive(Clone, Default)]
struct ViewportState {
    mounted: bool,
    scroll: HashMap<Id, f32>,
}

/// egui can recreate a viewport with the same ID and restart its pass counter.
/// Reset the mount guard on the actual begin-pass event, including on reopen.
#[derive(Default)]
struct MountGuard;

impl egui::Plugin for MountGuard {
    fn debug_name(&self) -> &'static str {
        "egui_rell"
    }

    fn input_hook(&mut self, context: &egui::Context, input: &mut egui::RawInput) {
        context.data_mut(|data| {
            data.get_temp_mut_or_default::<ViewportState>(viewport_scope(input.viewport_id))
                .mounted = false;
        });
    }
}

fn viewport_scope(viewport: egui::ViewportId) -> Id {
    Id::unique(("egui_rell", viewport))
}

/// Last committed vertical offset for an explicit scroll ID in this viewport.
/// Returns None when the scroll branch was absent from the previous pass.
/// Read it before or after show, outside the render callback.
pub fn scroll_offset(context: &egui::Context, id: Id) -> Option<f32> {
    let scope = viewport_scope(context.viewport_id());
    context.data_mut(|data| {
        data.get_temp_mut_or_default::<ViewportState>(scope)
            .scroll
            .get(&scope.with(("element", id)))
            .copied()
    })
}

/// Lays out the viewport root and renders visible leaves and decorations in tree order.
///
/// Call once per egui viewport per pass in a bounded host UI. Measurement may
/// run more than once for a leaf, so it should read state without emitting
/// events. Rendering can use the allocated [Slot] to draw or handle input.
pub fn show<Role>(
    ui: &mut Ui,
    root: &UiElement<Role>,
    mut measure: impl FnMut(&Role, MeasureSpace) -> Vec2,
    mut render: impl FnMut(&Role, &mut Slot<'_>),
) -> Result<(), LayoutError> {
    let available = ui.available_rect_before_wrap();
    if !available.is_finite() {
        return Err(LayoutError::UnboundedHost);
    }
    let context = ui.ctx().clone();
    let scope = viewport_scope(context.viewport_id());
    context.plugin_or_default::<MountGuard>();
    let mut previous_scroll = context.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<ViewportState>(scope);
        if state.mounted {
            return Err(LayoutError::AlreadyMounted);
        }
        state.mounted = true;
        Ok(std::mem::take(&mut state.scroll))
    })?;

    let entries = match solve(root, available.size().max(Vec2::ZERO), scope, &mut measure) {
        Ok(entries) => entries,
        Err(error) => {
            context.data_mut(|data| {
                let state = data.get_temp_mut_or_default::<ViewportState>(scope);
                state.mounted = false;
                state.scroll = previous_scroll;
            });
            return Err(error);
        }
    };

    for entry in &entries {
        if entry.scroll_content_height.is_some() {
            previous_scroll
                .entry(entry.id)
                .or_insert(entry.element.initial_offset);
        }
    }
    let clip = ui.clip_rect().intersect(available);
    let mut geometry = Vec::with_capacity(entries.len());
    project(
        &entries,
        available.min,
        clip,
        &previous_scroll,
        &mut geometry,
    );

    if crate::viewport_geometry::reveal(&entries, &geometry, &mut previous_scroll) {
        project(
            &entries,
            available.min,
            clip,
            &previous_scroll,
            &mut geometry,
        );
    }

    let pointer_over_host = ui.rect_contains_pointer(clip);
    let offset_changed = context.input_mut(|input| {
        let Some(pointer) = input.pointer.hover_pos() else {
            return false;
        };
        if !pointer_over_host {
            return false;
        }
        apply_wheel(
            pointer,
            &mut input.smooth_scroll_delta.y,
            &entries,
            &geometry,
            &mut previous_scroll,
        )
    });
    if offset_changed {
        project(
            &entries,
            available.min,
            clip,
            &previous_scroll,
            &mut geometry,
        );
    }

    let mut next_scroll = HashMap::new();
    let popup_depth = geometry
        .iter()
        .map(|item| item.popup_depth)
        .max()
        .unwrap_or(0);
    for depth in 0..=popup_depth {
        paint_depth(
            ui,
            &entries,
            &geometry,
            depth,
            &mut render,
            &mut next_scroll,
        );
    }
    context
        .data_mut(|data| data.get_temp_mut_or_default::<ViewportState>(scope).scroll = next_scroll);
    ui.advance_cursor_after_rect(available);
    Ok(())
}

fn paint_depth<Role>(
    ui: &mut Ui,
    entries: &[Entry<'_, Role>],
    geometry: &[Geometry],
    depth: usize,
    render: &mut impl FnMut(&Role, &mut Slot<'_>),
    next_scroll: &mut HashMap<Id, f32>,
) {
    let mut scroll_ancestors = Vec::<usize>::new();
    for (index, entry) in entries.iter().enumerate() {
        let item = &geometry[index];
        if item.popup_depth == depth {
            if entry.popup_root && item.clip.is_positive() {
                ui.interact(item.clip, entry.id.with("popup-background"), Sense::click());
            }
            if entry.scroll_content_height.is_some() {
                scroll_ancestors.push(index);
            }
            let drawing = match &entry.element.kind {
                ElementKind::Block(role) => Some((role, item.content_rect, item.clip)),
                ElementKind::Decorated { role, .. } => {
                    Some((role, item.outer_rect, item.outer_clip))
                }
                _ => None,
            };
            if let Some((role, rect, clip)) = drawing
                && clip.is_positive()
            {
                let mut leaf = ui.new_child(
                    UiBuilder::new()
                        .scope_id(entry.id)
                        .layout(egui::Layout::top_down(egui::Align::Min))
                        .max_rect(rect),
                );
                leaf.set_clip_rect(clip);
                render(
                    role,
                    &mut Slot {
                        ui: &mut leaf,
                        id: entry.id,
                        rect,
                        clip,
                    },
                );
            }
        }
        while let Some(&scroll) = scroll_ancestors.last() {
            let scroll_entry = &entries[scroll];
            if scroll_entry.subtree_end != index + 1 {
                break;
            }
            scroll_ancestors.pop();
            let view = &geometry[scroll];
            let offset = scrollbar::show(
                ui,
                scroll_entry.id,
                view.content_rect,
                view.child_clip,
                view.offset,
                view.max_offset,
            );
            next_scroll.insert(scroll_entry.id, offset);
        }
    }
}
