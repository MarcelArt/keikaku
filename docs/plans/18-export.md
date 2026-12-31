# 18 · Export

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [13](13-diagram-list.md) · Used by: [19](19-packages-and-releases.md), [21](21-menu-bar.md)

## Goal

Save the selected diagram or the whole canvas as SVG or PNG, or copy it as a picture. The result looks like the screen, in the current theme.

## Starting point

Every `OpenDiagram` holds a finished `Scene`, and `src/ui/canvas.rs` paints its shapes. The bundled fonts are in `assets/fonts/`. Saving and error messages work as in step 10.

| File | Change |
|---|---|
| `src/export.rs` **(new)** | Scenes to SVG, and SVG to a picture. No UI |
| `src/ui/export_menu.rs` **(new)** | The menu, the dialog and the clipboard |
| `Cargo.toml` | Add `resvg = "0.49"`, the version that the kit already uses, and `arboard = { version = "3.7", features = ["wayland-data-control"] }` |

## Design

### 1. From shapes to SVG

```rust
pub struct Picture<'a> {
    /// Each scene with its diagram's placement.
    pub scenes: Vec<(Point<f32>, &'a Scene)>,
    /// `None` for a transparent background.
    pub background: Option<Hex>,
}

pub fn svg(picture: &Picture) -> String;
```

- The drawing's size is the union of all `scene.bounds`, moved by their placements, with a margin of 24 units.
- `Shape::Box` becomes `<rect>`, `Line` becomes `<path>` with rounded corners and `Text` becomes `<text>`. Its `at` is the baseline, as in SVG.
- `Shape::Icon` becomes a `<g>` around the content of the Lucide file, moved and scaled from its 24 × 24 grid, with `stroke` set to the colour and `fill="none"`.
- Escape `&`, `<`, `>` and `"` in all text from the code.
- Frames, diagram names and the outline of a selected entity are part of the app, not of the drawing, so they are left out. A diagram of an unsupported kind is left out too, and the menu says so.

### 2. Text as shapes, and PNG

An SVG that names a font looks different on a computer without that font. `usvg` turns the text into outlines, so the file looks the same everywhere. *Compiled:*

```rust
fn tree(svg: &str, fonts: &[&'static [u8]]) -> Result<usvg::Tree, usvg::Error> {
    let mut options = usvg::Options::default();
    let known = options.fontdb_mut();
    known.load_system_fonts(); // for letters that the bundled fonts lack
    for font in fonts { known.load_font_data(font.to_vec()); }
    usvg::Tree::from_str(svg, &options)
}

pub fn outlined_svg(tree: &usvg::Tree) -> String {
    tree.to_string(&usvg::WriteOptions { preserve_text: false, ..Default::default() })
}

/// At twice the size, or less if a side would be longer than 16,384 pixels.
pub fn pixels(tree: &usvg::Tree) -> Option<tiny_skia::Pixmap> {
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = 2f32.min(16_384. / width.max(height));
    let mut pixels = tiny_skia::Pixmap::new((width * scale).ceil() as u32, (height * scale).ceil() as u32)?;
    resvg::render(tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixels.as_mut());
    Some(pixels)
}
```

`Pixmap::encode_png` gives the file's bytes.

### 3. Copying

**Do not use GPUI's clipboard for pictures.** On Linux, `gpui_platform_linux` 0.3.0 only offers text to other programs, so a copied picture would never arrive, without any error. Use `arboard`. *Compiled:*

```rust
fn copy(clipboard: &mut arboard::Clipboard, picture: &tiny_skia::Pixmap) -> Result<(), arboard::Error> {
    // The clipboard wants plain RGBA, while the picture has its transparency multiplied in.
    let bytes = picture.pixels().iter()
        .flat_map(|pixel| { let c = pixel.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] })
        .collect::<Vec<_>>();
    clipboard.set_image(arboard::ImageData {
        width: picture.width() as usize,
        height: picture.height() as usize,
        bytes: bytes.into(),
    })
}
```

On Linux, the program that copied has to hand the picture over when another one pastes. Keep one `arboard::Clipboard` in `Shell` for as long as the app runs.

### 4. The menu

"Export diagram" and "Export canvas" each offer SVG, PNG and "Copy as PNG". A switch, "Transparent background", applies to all of them and is remembered in the settings. Without a selected diagram, "Export diagram" is disabled. `keys!("shift-e")` opens the menu.

The dialog suggests `<diagram>.svg` or `<file>.svg` in the file's folder. Replace characters that a file system refuses (`/ \ : * ? " < > |`) with `-`. Do the work in the background, and finish with a notification that names the file and offers "Show in folder" (`cx.reveal_path`). If the size was reduced, say so. Write with `disk::save`, extended to take bytes.

## Tests

In `src/export.rs`:

| Test | Expected |
|---|---|
| `svg` of the sample ERD | Valid for `usvg`. The size is the scene's plus the margins |
| An entity called `a<b & "c"` | Valid, and the text is escaped |
| `outlined_svg` | Contains `<path` and no `<text` |
| `pixels` for 300 × 80 units | 600 × 160 pixels |
| `pixels` for 20,000 × 100 units | 16,384 × 82 pixels |
| With and without a background, the first pixel | The palette's `background`; fully transparent |
| Two scenes at (0, 0) and (900, 0) | Both are inside, 900 units apart |

In `src/ui/tests.rs`: export a diagram as SVG and as PNG into a temporary folder by answering the dialog, and check both files. Give the clipboard to the menu as a function, so that tests do not touch the real one.

By hand on the owner's desktop (KDE on Wayland): copy a diagram and paste it into an image editor and into a chat window. Open an exported SVG in a browser and in Inkscape, and compare it with the screen.

## Done when

- Exports of the example file match the screen in both modes.
- An SVG looks the same on a computer without the app's fonts.
- Copy and paste works on KDE with Wayland.
- An error is shown if a file cannot be written or the clipboard refuses.
