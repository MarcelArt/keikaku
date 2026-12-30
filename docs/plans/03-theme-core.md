# 03 · Theme core

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [01](01-window-design.md), [02](02-foundation.md) · Used by: [07](07-scene.md), [14](14-entity-colours.md), [16](16-built-in-themes.md), [17](17-custom-themes.md)

## Result

The window takes its colours and fonts from the default theme, and the Mode menu switches between System, Light and Dark. Checked by eye against the mock-up in both variants on Linux, with an imitated system setting that changed while the app ran.

- The Mode menu is built from the kit's unstyled `base::Popover` and `base::Button`, because the padding and row height of its `PopupMenu` cannot be brought to the spec.
- The menu opens 8 px below its button, as the spec says. The mock-up shows it 8 px below the panel, which is 5 px lower.
- `Theme` and `Export` are left out of the panel until steps 16 and 18.

## Goal

The whole window takes its colours from a **Theme**. The default theme from step 01 is built in, the **Mode** (System, Light or Dark) can be switched, and the choice is remembered. Other themes follow in steps 16 and 17.

## Starting point

`ui::Shell` in `src/ui/mod.rs` shows an empty canvas and an empty code panel in the kit's own colours. `gpui_kit::init` always starts in the kit's light theme, and nothing follows the system. `themes/keikaku.json`, `assets/fonts/` and `design/spec.md` come from step 01.

| File | Change |
|---|---|
| `src/colour.rs` **(new)** | `Hex`, `NamedColour` and `Colour`; mixing and contrast |
| `src/theme.rs` **(new)** | `Palette`, `Theme`, `Mode`, and reading theme files |
| `src/settings.rs` **(new)** | `Settings`, read from and written to `settings.json` |
| `src/ui/look.rs` **(new)** | `Look`, the global that applies a theme to the app |
| `src/ui/theme_menu.rs` **(new)** | The menu for the mode, and later the theme |
| `src/ui/mod.rs`, `src/main.rs` | Modify: load settings, apply the look, add the fonts |
| `Cargo.toml` | Add `serde` (with `derive`), `serde_json`, `dirs` and `anyhow`, and `tempfile` for tests |

## Design

### 1. Colours, in `src/colour.rs`

`Hex` holds `0xRRGGBB`, and reads and writes `"#rrggbb"`. It also reads the short form `"#rgb"`. `NamedColour` has nine values, `ALL`, `name()` and `parse()`, which accepts `grey` for `gray`.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hex(pub u32);

impl Hex {
    pub fn parse(text: &str) -> Option<Hex>;
    /// `amount` of `other` mixed into this colour, from 0 to 1.
    pub fn mix(self, other: Hex, amount: f32) -> Hex;
    /// The WCAG contrast ratio, from 1 to 21.
    pub fn contrast(self, other: Hex) -> f32;
    /// This colour with `share` of `text`, raised in steps of 5% until it has 4.5:1 on `surface`.
    pub fn readable(self, share: f32, text: Hex, surface: Hex) -> Hex;
}

pub enum NamedColour { Red, Orange, Yellow, Green, Teal, Blue, Purple, Pink, Gray }

/// A colour as written in a diagram's code.
pub enum Colour { Named(NamedColour), Hex(Hex) }
```

### 2. Themes, in `src/theme.rs`

`Palette` has the fifteen keys of the [theme file](01-window-design.md#design) as `Hex` fields, plus `named(NamedColour) -> Hex`, `resolve(Colour) -> Hex`, `on(Hex) -> Hex` for text on a filled area, and `is_dark()`, which is true if `background` is darker than `text`. The [spec](../../design/spec.md#colours) defines `on` and `readable`. Unknown keys are refused, so a typing mistake in a custom theme is reported rather than ignored. *Compiled.*

```rust
impl Theme {
    pub fn from_json(json: &str) -> Result<Theme, String> {
        let theme: Theme = serde_json::from_str(json).map_err(|error| error.to_string())?;
        if theme.light.is_none() && theme.dark.is_none() {
            return Err("The theme needs `light`, `dark` or both.".into());
        }
        Ok(theme)
    }

    /// The palette to use, and whether it is the dark one. A theme with one variant always uses it.
    pub fn variant(&self, dark: bool) -> (&Palette, bool) {
        match (&self.light, &self.dark) {
            (_, Some(palette)) if dark => (palette, true),
            (Some(palette), _) => (palette, false),
            (None, Some(palette)) => (palette, true),
            (None, None) => unreachable!("`from_json` refuses a theme without variants"),
        }
    }
}
```

### 3. Applying it, in `src/ui/look.rs`

`Look` is the only place that touches the kit's theme. Views read `cx.global::<Look>().palette` for diagram colours, and the kit's widgets follow by themselves. *Compiled.*

```rust
pub struct Look { pub theme: Rc<Theme>, pub mode: Mode, pub palette: Palette }

impl Look {
    pub fn set(theme: Rc<Theme>, mode: Mode, system: WindowAppearance, cx: &mut App) {
        let dark = match mode {
            Mode::System => ThemeMode::from(system).is_dark(),
            Mode::Light => false,
            Mode::Dark => true,
        };
        let (palette, dark) = theme.variant(dark);
        let palette = palette.clone();
        let config = kit_config(&palette, dark);
        cx.set_global(Look { theme, mode, palette });
        // The kit keeps one theme per mode. Only the one in use matters here.
        KitTheme::update(cx, |kit| if dark { kit.dark_theme = config } else { kit.light_theme = config });
        KitTheme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
        cx.refresh_windows();
    }
}
```

`kit_config(&Palette, dark) -> Rc<ThemeConfig>` builds the kit's theme with `serde_json::json!` and `serde_json::from_value`. The kit's key names are the `rename` attributes of `ThemeConfigColors` in `gpui-component-1.2.0/src/theme/schema.rs`, for example `muted.foreground`, `popover.background` and `selection.background`. Set every colour that `design/spec.md` uses, because a missing key falls back to the kit's own grey. The `highlight.syntax` part sets the code colours that step 09 uses:

| Syntax name | Used for | Palette key | Weight |
|---|---|---|---|
| `type` | Entity names without a colour. Step 09 colours the others | `text` | 600 |
| `property` | Attribute names | `text` | 400 |
| `keyword` | The first line, `title`, `notation` and the like | `text` | 600 |
| `constant` | Attribute types | `muted` | 400 |
| `attribute` | Notes such as `pk`, and settings in brackets | `muted` | 400 |
| `string` | Quoted text | `muted` | 400 |
| `operator` | `>`, `<`, `-` and `<>` | `muted` | 400 |
| `comment` | Comments | `muted` | 400 |

`Shell::new` calls `Look::set` with `window.appearance()`. It also calls `window.observe_window_appearance`, so that Mode System follows the system while the app runs. Keep the returned subscription in a field, or the app stops following.

### 4. Settings, in `src/settings.rs`

`Settings` derives serde's traits with `#[serde(default)]`, so files from older versions keep loading. It holds `theme: String` (`"Keikaku"`) and `mode: Mode` now, and grows in step 11. `Settings::load(folder)` returns the defaults when the file is missing or broken. `save(folder)` creates the folder.

The folder comes from the [index](00-README.md#shared-decisions). `ui::init` takes it as a parameter, so tests pass a temporary one and never touch real settings.

### 5. The menu

`theme_menu.rs` renders the floating panel at the top right with its buttons Theme, Mode and Export. Export does nothing until step 18, and Theme until step 16, so leave both out until then. The Mode menu offers System, Light and Dark, with a check on the current one. Choosing one calls `Look::set` and saves the settings.

## Tests

| File | Test | Expected |
|---|---|---|
| `src/colour.rs` | Parse `#1e66f5`, `#abc`, `#abcd`, `blue` and `grey` | Two colours, an error, and two named colours; `#abc` equals `#aabbcc` |
| `src/colour.rs` | Contrast of black and white; mix them by half | 21 within 0.01; `#808080` |
| `src/colour.rs` | `readable` for all nine colours of the default theme on `panel`, with the shares from the spec | Every result has at least 4.5:1 |
| `src/theme.rs` | A theme with a misspelled key, one with a bad colour, one with no variant | Each error says what is wrong; the bad colour is quoted |
| `src/theme.rs` | `themes/keikaku.json` | Has both variants. `text` and `muted` reach 4.5 on `background` and on `panel` |
| `src/settings.rs` | Save and load; load a missing file; load `{"mode": 3}` | Equal; defaults; defaults |
| `src/ui/tests.rs` | `follows_the_system`: `Look::set` with Mode System and `WindowAppearance::Dark` | `cx.theme().background` is the dark variant's |
| `src/ui/tests.rs` | `one_variant_is_enough`: a theme with only `dark`, in Mode Light | The dark variant is used |
| `src/ui/tests.rs` | `remembers_the_mode`: choose Dark in the menu, then load the settings again | `Mode::Dark` |

Run `cargo test`. By hand, set Mode System and switch the desktop between light and dark: the window follows without a restart.

## Done when

- The window, its text and its menu match the approved design in both variants.
- All three modes work, and the choice survives a restart.
- No colour in `src/ui/` is written as a number; all come from `Look` or the kit's theme.
- The fonts from step 01 are embedded and in use.
