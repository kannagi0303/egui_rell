# egui_rell

A XAML-like element layout library for egui 0.37. Compose rows, columns, overlays,
and scrollable branches using a shared sizing and alignment contract. Your
application supplies intrinsic measurements, draws within the allocated slots,
and owns its widget state.

```rust
use egui_rell::{LayoutLength::*, block, cols, show};

fn content(ui: &mut egui::Ui) -> Result<(), egui_rell::LayoutError> {
    let root = cols([
        block("Navigation").width(Pixel(140.0)),
        block("Content").width(Star(1.0)),
        block("Inspector").width(Star(2.0)),
    ]).gap(8.0);

    show(
        ui,
        &root,
        |_, _| egui::vec2(80.0, 24.0),
        |label, slot| { slot.label(egui::Label::new(*label)); },
    )
}
```

Mount one root in a bounded host per egui viewport and pass. Use `Auto` for
measured content size, `Pixel` for fixed logical points, and `Star` for a
weighted share of remaining main-axis space. Minimum and maximum sizes constrain
each allocation. Explicit element IDs help preserve focus and scroll state when
the tree changes.

Use `Slot` for clipped custom painting, interaction, and supported egui
controls. A vertical scroll branch supports wheel, trackpad and a draggable overlay
scrollbar. Overlays stack branches inside an element. Use
`UiElement::popup(anchor, panel, placement)` to place an optional panel above or
below an anchor in the same viewport. The caller owns whether the popup is open
and chooses above or below placement. A wide panel shifts horizontally to stay
inside the host when possible. Panels wider than the host are clipped.

Existing XAML-like templates can keep their parent-axis sizing vocabulary:

~~~rust
use egui_rell::template::{block, clamp_px, cols, fill, gap};

let root = cols([
    clamp_px(100.0, 160.0, 220.0, block("Navigation")),
    gap(8.0),
    fill(block("Content")),
]).into_element();
~~~

Use `into_element_with` to resolve a role to a composed element branch. Mount
the result with the same `show` entry point.

Use `decorate(role)` for a frame, background or hover affordance around a
composed element. A decoration receives the outer rectangle and paints before
its children. An element with a preferred width can use `shrink_to_fit()` to
give up space to fixed actions when a row narrows.

Use `scroll_offset(ctx, id)` to save a scroll position before switching pages.
Apply `initial_scroll_offset(points)` to restore it on entry. For a one-shot
selection change, mark the target with `scroll_into_view(egui::Align::Center)`.
The framework resolves the target even if it starts outside the clip.

For custom painting within an allocated slot, `split_strip` divides a row
or column of measured and weighted parts without creating another layout tree.

MIT licensed.
