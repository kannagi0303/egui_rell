use std::collections::HashSet;

use egui::{Id, Vec2};
use taffy::prelude::*;
use taffy::{
    AlignSelf, Layout, LayoutInput, LayoutOutput, Overflow, Position, compute_leaf_layout,
};

use crate::contracts::{LayoutLength, VerticalAlignment};
use crate::element::{Axis, ElementKind, PopupPlacement, UiElement};
use crate::host::{LayoutError, MeasureSpace};
use crate::taffy_styles::{
    direction, element_style, horizontal_cross, points, stack_style, vertical_main, weight_scale,
};

pub(crate) struct Entry<'a, Role> {
    pub element: &'a UiElement<Role>,
    pub parent: Option<usize>,
    pub subtree_end: usize,
    pub popup_root: bool,
    pub id: Id,
    pub layout: Layout,
    pub leaf_content: Option<Layout>,
    /// Height of the immediate content branch for a scroll viewport.
    pub scroll_content_height: Option<f32>,
}

struct Pending<'a, Role> {
    element: &'a UiElement<Role>,
    parent: Option<usize>,
    subtree_end: usize,
    popup_root: bool,
    id: Id,
    node: NodeId,
    frame: Option<NodeId>,
    content: Option<NodeId>,
}

struct Builder<'a, Role> {
    tree: TaffyTree<usize>,
    pending: Vec<Pending<'a, Role>>,
    explicit_ids: HashSet<Id>,
    scope: Id,
}

pub(crate) fn solve<'a, Role>(
    root: &'a UiElement<Role>,
    size: Vec2,
    scope: Id,
    measure: &mut impl FnMut(&Role, MeasureSpace) -> Vec2,
) -> Result<Vec<Entry<'a, Role>>, LayoutError> {
    let mut builder = Builder {
        tree: TaffyTree::new(),
        pending: Vec::new(),
        explicit_ids: HashSet::new(),
        scope,
    };
    builder.tree.disable_rounding();
    let available = Size {
        width: AvailableSpace::Definite(size.x),
        height: AvailableSpace::Definite(size.y),
    };
    let mut frame_style = stack_style(Axis::Vertical, 0.0);
    frame_style.size = Size {
        width: length(size.x),
        height: length(size.y),
    };
    let mut root_style = element_style(root, Axis::Vertical, 1.0);
    // The window content surface is the root's allocation. Root decorations
    // and children still use normal element sizing within that surface.
    if matches!(root.layout.width, LayoutLength::Auto) {
        root_style.align_self = Some(AlignSelf::STRETCH);
    }
    if matches!(root.layout.height, LayoutLength::Auto) {
        root_style.flex_grow = 1.0;
        root_style.flex_basis = length(0.0);
    }
    let root_node = builder.add(root, None, scope.with("root"), root_style)?;
    let frame = builder
        .tree
        .new_with_children(frame_style, &[root_node])
        .expect("valid layout node");
    compute_layout(
        &mut builder.tree,
        frame,
        available,
        &builder.pending,
        measure,
    );
    let floating_layers = builder
        .pending
        .iter()
        .filter(|entry| entry.frame.is_some())
        .count();
    for _ in 0..floating_layers {
        if !position_floating_layers(&mut builder.tree, &builder.pending) {
            break;
        }
        compute_layout(
            &mut builder.tree,
            frame,
            available,
            &builder.pending,
            measure,
        );
    }

    Ok(builder
        .pending
        .into_iter()
        .map(|entry| {
            let mut layout = *builder.tree.layout(entry.node).expect("valid layout node");
            if let Some(frame) = entry.frame {
                let wrapper = builder.tree.layout(frame).expect("valid overlay frame");
                layout.location.x += wrapper.location.x;
                layout.location.y += wrapper.location.y;
            }
            let content = entry
                .content
                .map(|content| *builder.tree.layout(content).expect("valid content node"));
            let (leaf_content, scroll_content_height) = match entry.element.kind {
                ElementKind::Block(_) => (content, None),
                ElementKind::VerticalScroll { .. } => {
                    (None, content.map(|layout| layout.size.height))
                }
                _ => (None, None),
            };
            Entry {
                element: entry.element,
                parent: entry.parent,
                subtree_end: entry.subtree_end,
                popup_root: entry.popup_root,
                id: entry.id,
                layout,
                leaf_content,
                scroll_content_height,
            }
        })
        .collect())
}

fn compute_layout<Role>(
    tree: &mut TaffyTree<usize>,
    frame: NodeId,
    available: Size<AvailableSpace>,
    pending: &[Pending<'_, Role>],
    measure: &mut impl FnMut(&Role, MeasureSpace) -> Vec2,
) {
    tree.compute_layout_with_measure(frame, available, |input, _, index, style| {
        measure_leaf(
            input,
            index.map(|index| &pending[*index].element.kind),
            style,
            measure,
        )
    })
    .expect("valid layout tree");
}

// Resolve absolute layer geometry from the measured owner. A nested absolute
// frame can depend on its parent's new size, so re-run the same tree only when
// its frame style changed. Each pass resolves at least one level of nesting.
fn position_floating_layers<Role>(
    tree: &mut TaffyTree<usize>,
    pending: &[Pending<'_, Role>],
) -> bool {
    let mut changed = false;
    for entry in pending {
        let Some(frame) = entry.frame else { continue };
        let owner = &pending[entry.parent.expect("valid floating layer owner")];
        let owner_layout = tree.layout(owner.node).expect("valid floating layer owner");
        let previous = tree.style(frame).expect("valid floating layer style");
        let mut style = previous.clone();
        if entry.popup_root {
            let ElementKind::Popup { placement, .. } = owner.element.kind else {
                unreachable!("popup frame must belong to an anchor");
            };
            let top = match placement {
                PopupPlacement::Above => {
                    -tree.layout(frame).expect("valid popup frame").size.height
                }
                PopupPlacement::Below => owner_layout.size.height,
            };
            style.inset.top = length(top);
        } else {
            let padding = owner_layout.padding;
            style.inset = taffy::geometry::Rect {
                left: length(padding.left),
                right: auto(),
                top: length(padding.top),
                bottom: auto(),
            };
            style.size = Size {
                width: length((owner_layout.size.width - padding.left - padding.right).max(0.0)),
                height: length((owner_layout.size.height - padding.top - padding.bottom).max(0.0)),
            };
        }
        if style != *previous {
            tree.set_style(frame, style).expect("valid floating layer");
            changed = true;
        }
    }
    changed
}

impl<'a, Role> Builder<'a, Role> {
    fn add(
        &mut self,
        element: &'a UiElement<Role>,
        parent: Option<usize>,
        path: Id,
        mut style: Style,
    ) -> Result<NodeId, LayoutError> {
        let id = match element.id {
            Some(id) if self.explicit_ids.insert(id) => self.scope.with(("element", id)),
            Some(_) => return Err(LayoutError::DuplicateElementId),
            None => path,
        };
        let index = self.pending.len();
        let node = self
            .tree
            .new_leaf(Style::default())
            .expect("valid layout style");
        self.pending.push(Pending {
            element,
            parent,
            subtree_end: 0,
            popup_root: false,
            id,
            node,
            frame: None,
            content: None,
        });
        let mut children = Vec::new();
        match &element.kind {
            ElementKind::Block(_) => {
                let content = if let Some((horizontal, vertical)) = element.content_alignment {
                    style.justify_content = vertical_main(vertical);
                    let mut content_style = stack_style(Axis::Vertical, 0.0);
                    content_style.align_self =
                        Some(horizontal_cross(horizontal, LayoutLength::Auto));
                    if vertical == VerticalAlignment::Stretch {
                        content_style.flex_grow = 1.0;
                    }
                    let content = self.tree.new_leaf(content_style).expect("valid leaf style");
                    self.pending[index].content = Some(content);
                    children.push(content);
                    content
                } else {
                    node
                };
                self.tree
                    .set_node_context(content, Some(index))
                    .expect("valid leaf");
            }
            ElementKind::Spacer => {}
            ElementKind::Decorated { content, .. } => {
                let mut content_style = element_style(content, Axis::Vertical, 1.0);
                // When the frame is Auto, keep its child's intrinsic height.
                content_style.flex_basis = auto();
                content_style.flex_shrink = 1.0;
                children.push(self.add(content, Some(index), id.with(0), content_style)?);
            }
            ElementKind::Stack {
                axis,
                children: elements,
                gap,
            } => {
                style.flex_direction = direction(*axis);
                style.gap = Size {
                    width: length(points(*gap)),
                    height: length(points(*gap)),
                };
                let scale = weight_scale(elements, *axis);
                for (child_index, child) in elements.iter().enumerate() {
                    let style = element_style(child, *axis, scale);
                    children.push(self.add(child, Some(index), id.with(child_index), style)?);
                }
            }
            ElementKind::Overlay { base, layers } => {
                children.push(self.add(
                    base,
                    Some(index),
                    id.with(0),
                    element_style(base, Axis::Vertical, 1.0),
                )?);
                for (layer_index, layer) in layers.iter().enumerate() {
                    let mut wrapper = stack_style(Axis::Vertical, 0.0);
                    wrapper.position = Position::Absolute;
                    wrapper.inset = taffy::geometry::Rect {
                        left: length(points(element.padding.left)),
                        right: length(points(element.padding.right)),
                        top: length(points(element.padding.top)),
                        bottom: length(points(element.padding.bottom)),
                    };
                    wrapper.justify_content = vertical_main(layer.layout.vertical_alignment);
                    let pending_index = self.pending.len();
                    let layer_node = self.add(
                        layer,
                        Some(index),
                        id.with(layer_index + 1),
                        element_style(layer, Axis::Vertical, 1.0),
                    )?;
                    let frame = self
                        .tree
                        .new_with_children(wrapper, &[layer_node])
                        .expect("valid overlay frame");
                    self.pending[pending_index].frame = Some(frame);
                    children.push(frame);
                }
            }
            ElementKind::Popup { anchor, panel, .. } => {
                let mut anchor_style = element_style(anchor, Axis::Vertical, 1.0);
                // Keep the intrinsic anchor size in auto-sized wrappers.
                anchor_style.flex_basis = auto();
                children.push(self.add(anchor, Some(index), id.with(0), anchor_style)?);
                if let Some(panel) = panel {
                    let mut wrapper = stack_style(Axis::Vertical, 0.0);
                    wrapper.position = Position::Absolute;
                    wrapper.inset.left = length(0.0);
                    wrapper.inset.right = length(0.0);
                    let panel_index = self.pending.len();
                    let mut panel_style = element_style(panel, Axis::Vertical, 1.0);
                    panel_style.flex_basis = auto();
                    let panel_node = self.add(panel, Some(index), id.with(1), panel_style)?;
                    let frame = self
                        .tree
                        .new_with_children(wrapper, &[panel_node])
                        .expect("valid popup frame");
                    self.pending[panel_index].frame = Some(frame);
                    self.pending[panel_index].popup_root = true;
                    children.push(frame);
                }
            }
            ElementKind::VerticalScroll { content } => {
                style.overflow.y = Overflow::Hidden;
                let mut content_style = element_style(content, Axis::Vertical, 1.0);
                content_style.flex_grow = 0.0;
                content_style.flex_basis = auto();
                let child = self.add(content, Some(index), id.with(0), content_style)?;
                self.pending[index].content = Some(child);
                children.push(child);
            }
        }
        self.pending[index].subtree_end = self.pending.len();
        self.tree.set_style(node, style).expect("valid layout node");
        self.tree
            .set_children(node, &children)
            .expect("valid child nodes");
        Ok(node)
    }
}

fn measure_leaf<Role>(
    input: LayoutInput,
    element: Option<&ElementKind<Role>>,
    style: &Style,
    measure: &mut impl FnMut(&Role, MeasureSpace) -> Vec2,
) -> LayoutOutput {
    compute_leaf_layout(
        input,
        style,
        |_, _| 0.0,
        |known, available| {
            let Some(ElementKind::Block(role)) = element else {
                return Size::ZERO;
            };
            let measured = measure(
                role,
                MeasureSpace {
                    known_width: known.width,
                    known_height: known.height,
                    available_width: available.width.into_option(),
                    available_height: available.height.into_option(),
                },
            );
            Size {
                width: points(measured.x),
                height: points(measured.y),
            }
        },
    )
}
