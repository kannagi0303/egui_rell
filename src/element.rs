use egui::Id;

use crate::template::TemplateSizing;

use crate::contracts::{
    ElementLayoutContract, HorizontalAlignment, LayoutLength, VerticalAlignment,
};

/// Spacing on the four sides of an element.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Insets {
    /// Reserves the same spacing on each side.
    pub const fn uniform(points: f32) -> Self {
        Self {
            left: points,
            right: points,
            top: points,
            bottom: points,
        }
    }
}

/// A layout element that contains other elements or carries an app-owned leaf role.
///
/// Rebuild the tree from the current app state. Use [Self::with_id] on leaves
/// that need stable egui identity when sibling branches are added or removed.
#[derive(Clone, Debug)]
pub struct UiElement<Role> {
    pub(crate) kind: ElementKind<Role>,
    pub(crate) layout: ElementLayoutContract,
    pub(crate) id: Option<Id>,
    pub(crate) padding: Insets,
    pub(crate) initial_offset: f32,
    pub(crate) reveal: Option<egui::Align>,
    pub(crate) shrink_to_fit: bool,
    pub(crate) template_sizing: Option<TemplateSizing>,
    pub(crate) content_alignment: Option<(HorizontalAlignment, VerticalAlignment)>,
}

#[derive(Clone, Debug)]
pub(crate) enum ElementKind<Role> {
    Block(Role),
    Spacer,
    Decorated {
        role: Role,
        content: Box<UiElement<Role>>,
    },
    Stack {
        axis: Axis,
        children: Vec<UiElement<Role>>,
        gap: f32,
    },
    Overlay {
        base: Box<UiElement<Role>>,
        layers: Vec<UiElement<Role>>,
    },
    Popup {
        anchor: Box<UiElement<Role>>,
        panel: Option<Box<UiElement<Role>>>,
        placement: PopupPlacement,
    },
    VerticalScroll {
        content: Box<UiElement<Role>>,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Axis {
    Horizontal,
    Vertical,
}

/// Places a popup relative to its anchor in the same viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopupPlacement {
    /// Show below the anchor.
    #[default]
    Below,
    /// Show above the anchor.
    Above,
}

/// Creates a leaf with an application-defined role for measurement and drawing.
pub fn block<Role>(role: Role) -> UiElement<Role> {
    UiElement::new(ElementKind::Block(role))
}

/// Stacks children as rows. Height controls each child's main-axis sizing.
pub fn rows<Role>(children: impl IntoIterator<Item = UiElement<Role>>) -> UiElement<Role> {
    UiElement::new(ElementKind::Stack {
        axis: Axis::Vertical,
        children: children.into_iter().collect(),
        gap: 0.0,
    })
}

/// Stacks children as columns. Width controls each child's main-axis sizing.
pub fn cols<Role>(children: impl IntoIterator<Item = UiElement<Role>>) -> UiElement<Role> {
    UiElement::new(ElementKind::Stack {
        axis: Axis::Horizontal,
        children: children.into_iter().collect(),
        gap: 0.0,
    })
}

impl<Role> UiElement<Role> {
    pub(crate) fn new(kind: ElementKind<Role>) -> Self {
        Self {
            kind,
            layout: ElementLayoutContract::default(),
            id: None,
            padding: Insets::default(),
            initial_offset: 0.0,
            reveal: None,
            shrink_to_fit: false,
            template_sizing: None,
            content_alignment: None,
        }
    }

    /// Replaces the element sizing and alignment contract.
    pub fn with_layout(mut self, layout: ElementLayoutContract) -> Self {
        self.layout = layout;
        self
    }

    /// Sets width. On the main axis, star widths share the space left after auto and fixed widths.
    pub fn width(mut self, width: LayoutLength) -> Self {
        self.layout.width = width;
        self
    }

    /// Sets height. On the main axis, star heights share the space left after auto and fixed heights.
    pub fn height(mut self, height: LayoutLength) -> Self {
        self.layout.height = height;
        self
    }

    /// Allows the main-axis allocation to shrink under pressure, up to its
    /// minimum size. Useful for a measured label beside fixed actions.
    pub fn shrink_to_fit(mut self) -> Self {
        self.shrink_to_fit = true;
        self
    }

    /// Reserves inner space. On a leaf, its paint slot excludes the padding.
    pub fn padding(mut self, padding: Insets) -> Self {
        self.padding = padding;
        self
    }

    /// Aligns a leaf's measured content inside its padded element rectangle.
    /// By default, the paint slot fills that rectangle.
    pub fn content_alignment(
        mut self,
        horizontal: HorizontalAlignment,
        vertical: VerticalAlignment,
    ) -> Self {
        self.content_alignment = Some((horizontal, vertical));
        self
    }

    /// Adds spacing between children of a row or column stack.
    pub fn gap(mut self, points: f32) -> Self {
        if let ElementKind::Stack { gap, .. } = &mut self.kind {
            *gap = points;
        }
        self
    }

    /// Gives the element a stable viewport-wide ID. IDs must be unique per viewport.
    pub fn with_id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draws a decoration over the element's allocated outer rectangle before
    /// drawing its children. The children still supply the intrinsic size.
    ///
    /// Use the decoration role for a frame background, border, or hover
    /// feedback. Padding added to the returned element is inside the frame.
    pub fn decorate(mut self, role: Role) -> Self {
        let layout = self.layout;
        let template_sizing = self.template_sizing.take();
        let shrink_to_fit = self.shrink_to_fit;
        self.layout = ElementLayoutContract::new(LayoutLength::Auto, LayoutLength::Star(1.0));
        let mut frame = Self::new(ElementKind::Decorated {
            role,
            content: Box::new(self),
        })
        .with_layout(layout);
        frame.template_sizing = template_sizing;
        frame.shrink_to_fit = shrink_to_fit;
        frame
    }

    /// Places layers over a base element. Layer alignment applies inside the overlay.
    ///
    /// The base drives intrinsic sizing. Layers are painted in the supplied order.
    pub fn overlay(base: Self, layers: impl IntoIterator<Item = Self>) -> Self {
        Self::new(ElementKind::Overlay {
            base: Box::new(base),
            layers: layers.into_iter().collect(),
        })
    }

    /// Attaches an optional panel to an anchor element.
    ///
    /// The anchor determines the inline size. The panel is positioned by the
    /// same layout tree and paints above ordinary content in the viewport.
    /// The application controls openness by supplying or omitting the panel.
    /// Choose placement based on available space when the anchor is near an edge.
    pub fn popup(anchor: Self, panel: Option<Self>, placement: PopupPlacement) -> Self {
        // Preserve the anchor's outer layout when the panel branch appears.
        let layout = anchor.layout;
        let mut anchor = anchor;
        let shrink_to_fit = anchor.shrink_to_fit;
        anchor.layout = ElementLayoutContract::new(LayoutLength::Auto, LayoutLength::Star(1.0));
        let mut popup = Self::new(ElementKind::Popup {
            anchor: Box::new(anchor),
            panel: panel.map(Box::new),
            placement,
        })
        .with_layout(layout);
        popup.shrink_to_fit = shrink_to_fit;
        popup
    }

    /// Restores the offset of a vertical scroll element when it first appears
    /// or returns after being absent. Subsequent passes retain the live offset.
    pub fn initial_scroll_offset(mut self, offset: f32) -> Self {
        if offset.is_finite() {
            self.initial_offset = offset.max(0.0);
        }
        self
    }

    /// Requests alignment within the nearest vertical scroll ancestor.
    /// Set this only on the pass handling the request. The last request wins.
    pub fn scroll_into_view(mut self, alignment: egui::Align) -> Self {
        self.reveal = Some(alignment);
        self
    }

    /// Clips a vertically scrollable branch. Size this element with a finite height.
    ///
    /// The explicit ID preserves scroll position as the surrounding tree changes.
    pub fn vertical_scroll(id: Id, content: Self) -> Self {
        Self::new(ElementKind::VerticalScroll {
            content: Box::new(content),
        })
        .with_id(id)
    }
}
