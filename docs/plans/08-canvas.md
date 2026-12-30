# 08 · Canvas

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [05](05-kei-format.md), [07](07-scene.md) · Used by: [09](09-code-editor.md) and every later step with diagrams on screen

## Goal

All **Diagrams** of a file appear together on one **Canvas**, each at its **Placement**. You can pan, zoom and select a diagram. Nothing can be edited or moved yet.

## Starting point

`Shell` shows an empty canvas with the id `canvas` that fills the window, with the code panel floating on it. `kei::read` gives diagrams, and `scene::build` gives their shapes. `gpui_kit` can paint rectangles, paths, text and icons, but has no canvas of its own kind.

| File | Change |
|---|---|
| `src/ui/open_file.rs` **(new)** | `OpenFile` and `OpenDiagram` |
| `src/ui/camera.rs` **(new)** | `Camera`, the pan and zoom arithmetic |
| `src/ui/canvas.rs` **(new)** | Paints scenes; pans, zooms and selects |
| `src/ui/mod.rs`, `src/main.rs` | Modify: show the file named on the command line, or the sample |

## Design

### 1. State

```rust
pub struct OpenFile {
    pub name: String,
    pub path: Option<PathBuf>,
    pub diagrams: Vec<OpenDiagram>,
    pub selected: Option<DiagramId>,
    pub camera: Camera,
}

/// Stays the same when a diagram is renamed. Not saved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DiagramId(pub u64);

pub struct OpenDiagram {
    pub id: DiagramId,
    pub name: String,
    pub code: String,                   // step 09 moves this into an editor
    pub placement: Point<f32>,
    pub manual: Option<kei::Positions>,
    pub erd: Erd,
    pub positions: Vec<Point<f32>>,
    pub scene: Rc<Scene>,
}
```

`OpenFile` is a GPUI entity. `OpenDiagram::rebuild` runs parse, sizes, positions and scene in that order. If `DiagramKind::of` says `Unsupported`, the scene is `scene::notice("Flow charts are not supported yet")` and the code stays untouched. `src/main.rs` opens the first command line argument, or else `assets/samples/example.kei`, which is built in with `include_str!`.

A change of theme must rebuild all scenes: `OpenFile` observes the global `Look` with `cx.observe_global`.

`Measure` from step 07 is implemented here with `window.text_system().shape_line(..).width()` at the size asked for.

### 2. Camera

```rust
/// A canvas point `p` is painted at `pan + p * zoom`, measured from the window's corner.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera { pub pan: Point<f32>, pub zoom: f32 }

impl Camera {
    pub const ZOOM: std::ops::RangeInclusive<f32> = 0.1..=4.0;

    pub fn to_canvas(self, screen: Point<f32>) -> Point<f32>;
    pub fn to_screen(self, canvas: Point<f32>) -> Point<f32>;

    /// Zooms so that the canvas point under `screen` stays where it is.
    pub fn zoom_at(self, screen: Point<f32>, factor: f32) -> Camera {
        let zoom = (self.zoom * factor).clamp(*Self::ZOOM.start(), *Self::ZOOM.end());
        let kept = self.to_canvas(screen);
        Camera { zoom, pan: point(screen.x - kept.x * zoom, screen.y - kept.y * zoom) }
    }

    /// Shows all of `bounds` in the middle of `free`, at 100% at most.
    pub fn fit(bounds: Bounds<f32>, free: Bounds<f32>) -> Camera;
}
```

`free` is the free area that the [spec](../../design/spec.md#window) defines: what the floating panels leave of the window. A file opens with everything in view there. The camera is not saved.

| Input | Effect |
|---|---|
| Drag an empty part of the canvas, or drag with the middle button or while holding Space | Pan |
| Scroll, two-finger scroll | Pan. With Shift, a wheel pans sideways |
| Ctrl or Cmd with scroll, or pinch (`on_pinch`) | Zoom at the pointer |
| `keys!("=")`, `keys!("-")`, `keys!("0")` | Zoom in, zoom out, 100%, around the middle of the free area |
| `keys!("1")` | Fit everything |

`ScrollWheelEvent::delta` is either pixels or lines. Convert it with `delta.pixel_delta(line_height)`. These shortcuts and those of step 12 apply in the key context `Canvas`, which the panel sets together with `track_focus`.

### 3. Painting

Use GPUI's `canvas(prepaint, paint)` element. *Compiled* pattern:

```rust
canvas(
    |bounds, _, _| bounds,
    move |panel, _, window, cx| {
        let at = |p: Point<f32>| panel.origin + point(px(pan.x + p.x * zoom), px(pan.y + p.y * zoom));
        window.paint_quad(quad(Bounds::new(at(b.origin), size(px(b.size.width * zoom), px(b.size.height * zoom))),
            px(radius * zoom), fill, px(border_width), border, BorderStyle::Solid));

        let mut path = PathBuilder::stroke(px(width * zoom));
        path.move_to(at(points[0]));
        for p in &points[1..] { path.line_to(at(*p)); }
        if let Ok(path) = path.build() { window.paint_path(path, colour); }

        let run = TextRun { len: text.len(), font, color: colour, background_color: None, underline: None, strikethrough: None };
        let line = window.text_system().shape_line(text, px(font_size * zoom), &[run], None);
        let height = line.ascent + line.descent;
        line.paint(at(baseline) - point(px(0.), line.ascent), height, TextAlign::Left, None, window, cx).ok();

        window.paint_svg(icon_bounds, "icons/user.svg".into(), None, TransformationMatrix::unit(), colour, cx).ok();
    },
)
.size_full()
```

- Give the floating panels `.occlude()`, or clicks and scrolling in them also reach the canvas.
- Draw the rounded corners of a line with `path.curve_to(end, corner)`.
- Paint only shapes that touch the visible part of the canvas.
- Skip text that would be smaller than 3 pixels. Paint its entity's boxes and lines anyway.
- Paint each diagram's frame and name first, then its scene. The frame is `scene.bounds` with a margin around it. The spec describes both states of the frame, normal and selected. Its border keeps its width on screen at every zoom, unlike everything inside the scene.

### 4. Selecting

`hit(&OpenFile, canvas point) -> Hit` answers what is under the pointer. Later diagrams lie on top, so test them first.

```rust
pub enum Hit { Entity(DiagramId, usize), Diagram(DiagramId), Nothing }
```

`Diagram` covers the frame's area and the name above it. Pressing the button on a diagram selects it. The first diagram is selected when a file opens.

## Tests

| File | Test | Expected |
|---|---|---|
| `src/ui/camera.rs` | `to_canvas` after `to_screen` for several cameras | The same point, within 0.01 |
| | `zoom_at` with 2.0 and at the limits | The point under the pointer stays; the zoom never leaves its range |
| | `fit` for a wide, a tall and a tiny area | Everything is visible; the tiny one is shown at 100% |
| `src/ui/canvas.rs` | `hit` on an entity, on a frame, on a name, between diagrams, and where two diagrams overlap | As described; the later diagram wins |
| `src/ui/tests.rs` | `shows_all_diagrams`: open the example file | Two scenes at their placements, and both frames inside the free area |
| | `scroll_pans`, `ctrl_scroll_zooms` | The camera changes as in the table |
| | `follows_the_theme`: change the mode | The scenes' colours change |
| | `unknown_kinds_are_kept`: a file with a `flow-chart` | A notice is shown, and the code is unchanged |

**Speed.** Add an ignored test, `write_large_sample`, that writes `target/large.kei` with 3 diagrams of 100 entities each, 8 attributes per entity and about 130 relationships per diagram. Then run:

```bash
cargo test write_large_sample -- --ignored
```

```bash
cargo run --release -- target/large.kei
```

Pan and zoom with everything in view. A test with 300 such entities, every shape painted and no graphics card involved, took 2.5 to 5.4 ms per frame in a release build, so there is room below the 16 ms that 60 frames per second allow. Print the time that painting takes when the variable `KEIKAKU_TIMINGS` is set, and report the numbers.

## Done when

- The example file shows two diagrams together, in the approved design and in both modes.
- Panning and zooming work with a mouse and with a touchpad, and zooming keeps the point under the pointer in place.
- The large sample paints in less than 8 ms per frame in a release build, and it feels smooth.
