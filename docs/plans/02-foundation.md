# 02 · Foundation

**Status:** ✅ Done on 2026-12-30

[Back to the index](00-README.md) · Needs: nothing · Used by: every later step

## Result

The app builds on Rust 1.101 and opens its window on Linux. Two UI tests and clippy pass. Windows and macOS are unchecked until the repo is pushed to GitHub and CI runs.

## Goal

The project builds, opens a window with an empty canvas and an empty code panel floating on it, and has a UI test and a check on all three systems. This step ends before anything is drawn or themed.

## Starting point

`src/main.rs` prints "Hello, world!". `Cargo.toml` depends on `gpui-kit` 1.2.0. The repo has no commits. Two things are broken:

- **The project does not compile on Rust 1.97.1**, the version installed on the owner's machine. `gpui-macros` 0.3.0 uses `str::trim_prefix`, which that version does not have yet: `error[E0658]: use of unstable library feature trim_prefix_suffix`.
- **The speed settings name crates that are not there.** `[profile.dev.package]` lists `gpui-pre`, `gpui-pre-platform` and `rustybuzz`, but gpui-kit 1.2.0 uses `gpui`, `gpui_platform` and `harfrust`.

| File | Change |
|---|---|
| `Cargo.toml` | Modify: minimum Rust version, dependencies, speed settings |
| `src/main.rs` | Modify: open the window |
| `src/ui/mod.rs` **(new)** | `Shell`, the view that fills the window |
| `src/ui/tests.rs` **(new)** | UI tests, and the helper that opens a window for them |
| `.github/workflows/ci.yml` **(new)** | Tests on Linux, Windows and macOS |
| `CLAUDE.md` **(new)** | Commands, architecture and the gpui-kit rules from the [index](00-README.md#working-with-gpui-kit-120) |

## Design

### 1. Rust version

Ask the owner to update Rust, since it changes their machine:

```bash
rustup update stable
```

The kit's own documentation names 1.98.0, and the snippets in this plan were compiled with a 1.102 nightly. Set `rust-version` so that an older compiler gives a clear message.

### 2. `Cargo.toml`

```toml
[package]
name = "keikaku"
version = "0.1.0"
edition = "2024"
rust-version = "1.98"

[dependencies]
gpui-kit = "1.2.0"

[dev-dependencies]
gpui-kit = { version = "1.2.0", features = ["test-support"] }

[profile.dev.package]
gpui = { opt-level = 3 }
gpui_platform = { opt-level = 3 }
gpui-component = { opt-level = 3 }
gpui-kit = { opt-level = 3 }
gpui-kit-assets = { opt-level = 3 }
"harfrust@0.5.2" = { opt-level = 3 }
"harfrust@0.12.0" = { opt-level = 3 }
taffy = { opt-level = 3 }
ttf-parser = { opt-level = 3 }
```

`Cargo.lock` holds two versions of `harfrust`, so each needs an entry of its own.

### 3. The window

`src/main.rs`, *compiled*. `AllAssets` includes all Lucide icons, which step 07 needs for `[icon: ...]`.

```rust
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ui;

use gpui_kit::{AppContext as _, TaskExt as _, TitlebarOptions, WindowOptions, px, size};

/// The app's identity on every platform. The Linux desktop file and the macOS bundle use it too.
pub const APP_ID: &str = "art.bangmarcel.keikaku";

fn main() {
    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(|cx| {
        gpui_kit::init(cx);
        ui::init(cx);
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("Keikaku".into()), ..Default::default() }),
            window_min_size: Some(size(px(800.), px(500.))),
            app_id: Some(APP_ID.into()),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| ui::Shell::new(window, cx)))
            .detach_and_log_err(cx);
    });
}
```

`Shell::render` stacks two layers in a `div().size_full().relative()`. The first is the canvas, an empty `div` with the id `canvas` that fills the window. Above it floats the code panel, an empty `div` with the id `code`: `.absolute().left(px(12.)).top(px(62.)).bottom(px(12.)).w(px(412.)).occlude()`. The look of a floating panel is in [`design/spec.md`](../../design/spec.md#window). Write it once as a function, `floating(div) -> Div`, because every later panel uses it. Until step 03, its colours come from the kit's theme.

### 4. Shortcuts

In `src/ui/mod.rs`, `init` binds shortcuts. This helper gives Ctrl on Linux and Windows and Cmd on macOS. *Compiled.*

```rust
/// `keys!("s")` is `cmd-s` on macOS and `ctrl-s` elsewhere.
macro_rules! keys {
    ($key:literal) => { if cfg!(target_os = "macos") { concat!("cmd-", $key) } else { concat!("ctrl-", $key) } };
}

gpui_kit::actions!(keikaku, [Quit]);

pub fn init(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([KeyBinding::new(keys!("q"), Quit, None)]);
}
```

### 5. Continuous integration

`.github/workflows/ci.yml` runs on every push and pull request, with a matrix of `ubuntu-latest`, `windows-latest` and `macos-latest`. Each job runs `cargo clippy --all-targets --locked -- -D warnings`, then `cargo test --locked`. On Linux, first install `pkg-config libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev libfontconfig1-dev libfreetype-dev libvulkan-dev`. The same list works in Game Planner's release workflow.

## Tests

`src/ui/tests.rs`, declared in `src/ui/mod.rs` as `#[cfg(test)] mod tests;`. Later steps reuse `open`. *Compiled.*

```rust
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Bounds, Entity, Point, TestAppContext, WindowBounds, WindowOptions, px, size};

use super::Shell;

/// Opens the real window, 1200 × 800, on a headless screen.
async fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    cx.update(|cx| { gpui_kit::init(cx); super::init(cx); });
    let bounds = Bounds { origin: Point::default(), size: size(px(1200.), px(800.)) };
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
    cx.update(|cx| gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Shell::new(window, cx))))
        .await
        .expect("the test window opens")
}
```

| Test | Setup and action | Expected |
|---|---|---|
| `shows_editor_and_canvas` | `open`, then `window.render_frame(cx)` | `window.find("code")` and `window.find("canvas")` are visible. The canvas has the window's size, and the code panel lies inside it, 12 px from the left |

An element is found by its id only if its chain ends with `.id("code").test_support()`, which needs `use gpui_kit::TestSupportExt as _;` in the view's file.

Run `cargo test`. By hand, run `cargo run`: a window titled "Keikaku" opens with the code panel on the left, and Ctrl+Q closes it.

## Done when

- `cargo run`, `cargo test` and `cargo clippy --all-targets` work with the stable toolchain, and Cargo prints no warning about profile packages.
- The window opens with the canvas and the code panel.
- `CLAUDE.md` explains the commands, the module layout in the [index](00-README.md#shared-decisions) and the gpui-kit rules.
- Once the owner has pushed to GitHub, all three jobs are green. Until then, say that Windows and macOS are unchecked.
