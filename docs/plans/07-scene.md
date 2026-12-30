# 07 · Scene

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [03](03-theme-core.md), [04](04-erd-parser.md), [06](06-layout-and-routing.md) · Used by: [08](08-canvas.md), [18](18-export.md)

## Goal

`scene::build` turns an `Erd`, its positions and a palette into a flat list of shapes. This is where a diagram gets its look: entities, icons, titles, colour modes, text sizes and both **Notations**. The canvas and the export only paint these shapes and make no decisions of their own.

## Starting point

`erd::Erd` says what to draw, `layout::positions` says where, `route::route` gives the lines, and `Palette` gives the colours. Sizes and spacing are in `design/spec.md`. Nothing measures text yet.

| File | Change |
|---|---|
| `src/scene.rs` **(new)** | `Shape`, `Scene`, `Measure`, `sizes`, `build` and `notice` |

## Design

### 1. Types

```rust
/// How wide text is. The app asks the window's text system; tests use a fixed width per letter.
pub trait Measure {
    fn width(&self, text: &str, font: Font, size: f32) -> f32;
}

/// The two bundled fonts, in the weights that the design uses.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Font { Text, TextSemiBold, TextBold, Mono }

#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    /// The border lies inside `bounds`.
    Box { bounds: Bounds<f32>, radius: f32, fill: Option<Hex>, border: Option<(Hex, f32)>, dashed: bool },
    /// The corners between the points are rounded by `radius`, which always fits between them.
    Line { points: Vec<Point<f32>>, radius: f32, colour: Hex, width: f32 },
    /// `at` is the left end of the baseline.
    Text { at: Point<f32>, text: String, font: Font, size: f32, colour: Hex },
    /// `name` is a Lucide icon that exists.
    Icon { bounds: Bounds<f32>, name: String, colour: Hex },
}

pub struct Scene {
    /// Everything, including the title. The diagram's frame goes around this.
    pub bounds: Bounds<f32>,
    /// In painting order: lines, then entities, then the title.
    pub shapes: Vec<Shape>,
    /// In the order of `Erd::entities`, for clicks and drags.
    pub entities: Vec<Bounds<f32>>,
}

pub fn sizes(erd: &Erd, measure: &dyn Measure) -> Vec<Size<f32>>;
pub fn build(erd: &Erd, positions: &[Point<f32>], palette: &Palette, measure: &dyn Measure) -> Scene;
/// A box with a short text, for diagram kinds that are not supported yet.
pub fn notice(text: &str, palette: &Palette, measure: &dyn Measure) -> Scene;
```

`sizes` and `build` must agree, so both take row heights, paddings and column widths from one private `Metrics::of(&Entity, measure)`.

How the pieces join up, as step 08 will call them:

```rust
let sizes = scene::sizes(&erd, measure);
let names = erd.entities.iter().map(|e| e.name.as_str()).collect::<Vec<_>>();
let positions = layout::positions(&names, &sizes, &layout::pairs(&erd), diagram.manual.as_ref());
let scene = scene::build(&erd, &positions, &palette, measure);
```

### 2. Entities

A header with an optional icon and the name, then one row per attribute with columns for name, type and notes. Column widths follow the widest entry. `textSize` multiplies all of the entity's measures by 1, 1.25 or 1.5.

The [spec](../../design/spec.md#entities) has a table with fill, border, header and name for `pastel`, `bold`, `outline` and entities without a colour, and [`states.html`](../../design/states.html) shows them all. In short: `pastel` tints the whole entity, `bold` also fills the header, and `outline` only colours the border.

Colours come from `palette.resolve(colour)`, so a named colour follows the theme while a hex colour stays the same. Names go through `Hex::readable`, whose share depends on `palette.is_dark()`.

### 3. Icons

`[icon: user]` draws `icons/user.svg` from the bundled Lucide set. Check that it exists with `gpui_kit::assets::AllAssets.load(&path)`. An unknown name, such as `aws-ec2`, adds no shape, takes no space and is not a mistake.

### 4. Relationships

Each line comes from `route`, called with the "one" side from `layout::pairs` first. It starts at the attribute's row, or at the header if the relationship names only the entity. Its colour is the relationship's own, or `line` from the spec. The ends depend on the notation. The spec gives their [exact measures](../../design/spec.md#relationships):

| End | Crow's foot (default) | Chen |
|---|---|---|
| One | A short bar across the line | `1` |
| Many | Three prongs that open towards the box | `N`; for many-to-many, `N` and `M` |

`route` returns the corners in order, so the first two and the last two points give the direction of each end. Eraser does not document what its Chen notation draws. These labels are our choice.

Two cases that the spec leaves open:

- A relationship from a row to the same row, such as `users > users`, starts 8 units above the row's middle and ends 8 below it. Otherwise the loop would have no height.
- Chen labels are `text`. If the relationship has a colour, they go through `Hex::readable` like names, on `background`.

### 5. Title

`title Billing` is drawn above the entities, aligned left, as the [spec](../../design/spec.md#relationships) says. It is part of the drawing. The diagram's name is not: step 08 draws that on the frame, and it does not appear in exports.

## Tests

In `src/scene.rs`, with a `Measure` that counts 7 units per letter and a palette with fifteen different colours:

| Test | Expected |
|---|---|
| `sizes` and `build` for the sample ERD | `scene.entities` have exactly the sizes from `sizes` and the given positions |
| Every shape of the sample | Lies inside `scene.bounds` |
| A longer attribute name | A wider entity; the type column moves for all rows |
| `[color: red]` in each colour mode | The fills and borders of the table above |
| `[color: #123456]` with two palettes | The same bold header in both. With `[color: red]`, it differs |
| `[icon: user]` and `[icon: aws-ec2]` | One icon shape; none, and the same size as without an icon |
| `>` in both notations | Three prongs at `from` and a bar at `to`; the texts `N` and `1` |
| `users > users` | A line that starts and ends on the right side |
| `textSize large` | Text shapes are 1.5 times as large |
| No entities | No shapes, and bounds of a sensible minimum size |

Run `cargo test scene`.

## Done when

- All tests pass, and nothing in `scene.rs` depends on a window.
- Every rule about looks is in this file. Later steps only paint shapes.
