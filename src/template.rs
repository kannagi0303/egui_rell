//! Reusable XAML-like templates carried over from v2.

use crate::element::{ElementKind, UiElement};

/// Container axis used by `rows(...)` and `cols(...)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateAxis {
    /// Vertical row slots: `[a] / [b] / [c]`.
    Rows,
    /// Horizontal column slots: `[a] [b] [c]`.
    Cols,
}

/// Reusable layout template node.
#[derive(Debug, Clone, PartialEq)]
pub enum TemplateNode<Content> {
    /// Splits children into vertical row slots.
    Rows(Vec<TemplateChild<Content>>),
    /// Splits children into horizontal column slots.
    Cols(Vec<TemplateChild<Content>>),
    /// Coarse leaf role. The owning page decides how to paint it.
    Block(Content),
}

impl<Content> TemplateNode<Content> {
    pub fn axis(&self) -> Option<TemplateAxis> {
        match self {
            Self::Rows(_) => Some(TemplateAxis::Rows),
            Self::Cols(_) => Some(TemplateAxis::Cols),
            Self::Block(_) => None,
        }
    }
}

/// Parent-axis sizing semantics for a child slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TemplateSizing {
    /// Content/intrinsic size on the parent axis.
    Auto,
    /// Weighted share of remaining parent-axis space.
    Star(f32),
    /// Exact parent-axis size in logical pixels.
    FixedPx(f32),
    /// Ideal parent-axis size in logical pixels, bounded by min/max.
    ClampPx { min: f32, ideal: f32, max: f32 },
}

/// A child entry inside `rows(...)` or `cols(...)`.
#[derive(Debug, Clone, PartialEq)]
pub enum TemplateChild<Content> {
    Auto(TemplateNode<Content>),
    Star {
        weight: f32,
        child: TemplateNode<Content>,
    },
    FixedPx {
        px: f32,
        child: TemplateNode<Content>,
    },
    ClampPx {
        min: f32,
        ideal: f32,
        max: f32,
        child: TemplateNode<Content>,
    },
    /// Fixed spacing along the parent container's main axis.
    Gap(f32),
}

/// Creates vertical row slots: `[a] / [b] / [c]`.
pub fn rows<Content>(
    children: impl IntoIterator<Item = TemplateChild<Content>>,
) -> TemplateNode<Content> {
    TemplateNode::Rows(children.into_iter().collect())
}

/// Creates horizontal column slots: `[a] [b] [c]`.
pub fn cols<Content>(
    children: impl IntoIterator<Item = TemplateChild<Content>>,
) -> TemplateNode<Content> {
    TemplateNode::Cols(children.into_iter().collect())
}

/// Marks a coarse paint boundary owned by the current page/section.
pub fn block<Content>(content: Content) -> TemplateNode<Content> {
    TemplateNode::Block(content)
}

/// Builds a vertical list of auto-sized block rows.
///
/// This keeps page templates focused on layout intent instead of repeating
/// `rows([auto(block(...)), ...])` for simple settings/section lists.
pub fn auto_block_rows<Content>(
    contents: impl IntoIterator<Item = Content>,
) -> TemplateNode<Content> {
    rows(contents.into_iter().map(|content| auto(block(content))))
}

/// Sizes a child by its intrinsic/content size on the parent axis.
pub fn auto<Content>(child: TemplateNode<Content>) -> TemplateChild<Content> {
    TemplateChild::Auto(child)
}

/// Gives a child a weighted share of remaining parent-axis space.
pub fn star<Content>(weight: f32, child: TemplateNode<Content>) -> TemplateChild<Content> {
    TemplateChild::Star {
        weight: weight.max(0.0),
        child,
    }
}

/// Fills remaining parent-axis space with the default star weight.
///
/// Use `star(weight, node)` when the relative weight matters; use `fill(node)`
/// when the child simply consumes the remaining space.
pub fn fill<Content>(child: TemplateNode<Content>) -> TemplateChild<Content> {
    star(1.0, child)
}

/// Reserves an exact parent-axis size in logical pixels.
pub fn fixed_px<Content>(px: f32, child: TemplateNode<Content>) -> TemplateChild<Content> {
    TemplateChild::FixedPx {
        px: px.max(0.0),
        child,
    }
}

/// Reserves an ideal parent-axis size bounded by min/max logical pixels.
pub fn clamp_px<Content>(
    min: f32,
    ideal: f32,
    max: f32,
    child: TemplateNode<Content>,
) -> TemplateChild<Content> {
    let min = min.max(0.0);
    let max = max.max(min);
    TemplateChild::ClampPx {
        min,
        ideal: ideal.clamp(min, max),
        max,
        child,
    }
}

/// Inserts fixed spacing along the parent container's main axis.
///
/// In `cols([...])`, this becomes horizontal space; in `rows([...])`,
/// this becomes vertical space.
pub fn gap<Content>(size: f32) -> TemplateChild<Content> {
    TemplateChild::Gap(size.max(0.0))
}

impl<Content> TemplateNode<Content> {
    /// Builds a RELL element tree using a plain leaf for every block.
    pub fn into_element(self) -> UiElement<Content> {
        self.into_element_with(crate::block)
    }

    /// Resolves a block role to a leaf or a composed element subtree.
    ///
    /// Every branch is mounted under the same viewport root by [crate::show].
    pub fn into_element_with<Role>(
        self,
        mut resolve_block: impl FnMut(Content) -> UiElement<Role>,
    ) -> UiElement<Role> {
        self.resolve(&mut resolve_block)
    }

    fn resolve<Role>(
        self,
        resolve_block: &mut impl FnMut(Content) -> UiElement<Role>,
    ) -> UiElement<Role> {
        match self {
            Self::Rows(children) => crate::rows(
                children
                    .into_iter()
                    .map(|child| child.resolve(resolve_block)),
            ),
            Self::Cols(children) => crate::cols(
                children
                    .into_iter()
                    .map(|child| child.resolve(resolve_block)),
            ),
            Self::Block(content) => resolve_block(content),
        }
    }
}

impl<Content> TemplateChild<Content> {
    fn resolve<Role>(
        self,
        resolve_block: &mut impl FnMut(Content) -> UiElement<Role>,
    ) -> UiElement<Role> {
        let (child, sizing) = match self {
            Self::Auto(child) => (child, TemplateSizing::Auto),
            Self::Star { weight, child } => (child, TemplateSizing::Star(weight)),
            Self::FixedPx { px, child } => (child, TemplateSizing::FixedPx(px)),
            Self::ClampPx {
                min,
                ideal,
                max,
                child,
            } => (child, TemplateSizing::ClampPx { min, ideal, max }),
            Self::Gap(size) => {
                let mut spacer = UiElement::new(ElementKind::Spacer);
                spacer.template_sizing = Some(TemplateSizing::FixedPx(size));
                return spacer;
            }
        };
        let mut element = child.resolve(resolve_block);
        element.template_sizing = Some(sizing);
        element
    }
}
