# 16 · Built-in themes

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [11](11-session-and-outside-changes.md) (and through it [03](03-theme-core.md)) · Used by: [17](17-custom-themes.md)

## Result

**Changed in [step 19](19-packages-and-releases.md):** Modus is no longer included, because Keikaku is under the MIT licence and Modus under GPL-3.0-or-later. The menu offers the default theme and 22 others, and the numbers below are those from before.

The Theme menu offers the default theme and 23 others. Monokai Pro is left out until the owner decides. Every theme was photographed in the real app on Linux, in both modes, with all nine named colours in the picture. Selenized, Catppuccin and Night Owl were compared with their projects' own screenshots: the colours that appear in those match, except that Night Owl's pictures show none of its reds, yellows and greens. The mouse does not work in the virtual desktop, so choosing and scrolling are covered by UI tests only.

- `text` has less than 4.5:1 in three variants: Solarized Light (4.13 on `background`, 3.64 on `panel`), Solarized Dark (4.11 on `panel`) and Tokyo Night Day (3.99 on `panel`).
- Material Lighter's own text has only 2.5:1, below the limit of 3.0. Its `text` is a darker blue-grey from the same source file.
- `muted` is the comment colour, as the table below says, and has no limit. It is faint in many themes, and hardest to read in Flexoki Light and Material Ocean, with 1.8:1 on `panel`. Attribute types in the code have this colour.
- A few themes have lines between areas that cannot be seen on the canvas. Their `border` is another colour of the same theme, because frames and entities without a colour need an outline. `themes/SOURCES.md` names it for each.
- PaperColor's dark red is a dark crimson, so the icon for mistakes is faint there.
- Some projects needed a second file for the shades of side bars and lines, such as Atom's interface themes for One. `themes/SOURCES.md` lists all that a colour was copied from.
- Gruvbox and Tokyo Night state no copyright line. `THIRD-PARTY-NOTICES.md` says so and names their authors.
- A theme name that no longer exists is also replaced in the settings, so the notification appears once and not at every start.
- The menu opens with the current theme in view.

## Goal

The theme menu offers the themes from the agreed list next to the default one, each with a light and a dark **Variant** taken from its official source.

## Starting point

`src/theme.rs` reads one theme file, `themes/keikaku.json`, and `Look::set` applies any `Theme`. The menu in `src/ui/theme_menu.rs` only offers the mode.

| File | Change |
|---|---|
| `themes/*.json` **(new)** | One file per theme, in the [format from step 01](01-window-design.md#design) |
| `themes/SOURCES.md` **(new)** | For each theme: source with commit, licence, and which source colour went to which key |
| `THIRD-PARTY-NOTICES.md` **(new)** | Copyright lines and licence texts |
| `src/theme.rs` | Modify: `built_in()` |
| `src/ui/theme_menu.rs` | Modify: the list of themes |

## Design

### 1. Sources

Copy colours from these files. **Never fill in a colour from memory.** `R/` stands for `https://raw.githubusercontent.com/`. Every link worked on 2026-12-30. Record the commit you used, since the links follow the latest version.

| Theme (light / dark) | Licence | Source | Mind this |
|---|---|---|---|
| Catppuccin (Latte / Mocha) | MIT | `R/catppuccin/palette/main/palette.json` | Orange is `peach`, purple is `mauve` |
| Rosé Pine (Dawn / Main) | MIT | `R/rose-pine/palette/main/palette.json` | Has no green and no orange |
| Tokyo Night (Day / Night) | Apache-2.0 | `R/folke/tokyonight.nvim/main/extras/lua/tokyonight_day.lua`, `…/tokyonight_night.lua` | These files hold the final colours |
| Gruvbox (Light / Dark) | MIT | `R/morhetz/gruvbox/master/colors/gruvbox.vim` | Use the default contrast, medium. Light uses `faded_*`, dark uses `bright_*`. No pink |
| Everforest (Light / Dark) | MIT | `R/sainnhe/everforest/master/autoload/everforest.vim` | Use the default contrast, medium. No pink |
| Kanagawa (Lotus / Wave) | MIT | `R/rebelot/kanagawa.nvim/master/lua/kanagawa/colors.lua` | `themes.lua` beside it says what each colour is for |
| Solarized (Light / Dark) | MIT | `R/altercation/solarized/master/README.md` | Both variants share their accents. Pink is `magenta` |
| Dracula (Alucard / Dracula) | MIT | `R/dracula/vim/master/colors/alucard.vim`, `R/dracula/vim/master/autoload/dracula.vim` | Has no blue |
| One (One Light / One Dark) | MIT | `R/atom/one-light-syntax/master/styles/colors.less`, `R/atom/one-dark-syntax/master/styles/colors.less` | Given as HSL, so convert. No pink |
| GitHub (Light / Dark) | MIT | `R/primer/primitives/main/src/tokens/base/color/light/light.json5`, `…/dark/dark.json5` | Scales of ten steps. Has no teal |
| Ayu (Light / Dark) | MIT | `R/ayu-theme/vscode-ayu/master/ayu-light.json`, `…/ayu-dark.json` | |
| Night Owl (Light Owl / Night Owl) | MIT | `R/sdras/night-owl-vscode-theme/main/themes/Night%20Owl-Light-color-theme.json`, `…/Night%20Owl-color-theme.json` | No list of hues. Take them from the terminal and syntax colours |
| Nightfox (Dayfox / Nightfox) | MIT | `R/EdenEast/nightfox.nvim/main/lua/nightfox/palette/dayfox.lua`, `…/nightfox.lua` | Use the base shades |
| Duskfox (Dawnfox / Duskfox) | MIT | `…/palette/dawnfox.lua`, `…/palette/duskfox.lua` in the same folder | |
| Material (Lighter / Ocean) | MIT | `R/kaicataldo/material.vim/main/colors/material.vim` | A port under a clear licence. The original is no longer published openly |
| Flexoki (Light / Dark) | MIT | `R/kepano/flexoki/main/css/flexoki.css` | Light uses the `-600` accents, dark the `-400` ones |
| Iceberg (Light / Dark) | MIT | `R/cocopon/iceberg.vim/master/colors/iceberg.vim` | Light is in lines 23–156, dark in 157–291. No yellow and no pink |
| Vitesse (Light / Dark) | MIT | `R/antfu/vscode-theme-vitesse/main/scripts/colors.ts` | Pairs are `[dark, light]`. Purple and pink share one colour |
| Tomorrow (Tomorrow / Tomorrow Night) | MIT | `R/chriskempson/tomorrow-theme/master/vim/colors/Tomorrow.vim`, `…/Tomorrow-Night.vim` | No pink |
| Selenized (Light / Dark) | MIT | `R/jan-warchol/selenized/master/the-values.md` | Use the sRGB column |
| Melange (Light / Dark) | MIT | `R/savq/melange-nvim/master/lua/melange/palettes/light.lua`, `…/dark.lua` | No orange. Purple and pink share one colour |
| PaperColor (Light / Dark) | MIT | `R/NLKNguyen/papercolor-theme/master/colors/PaperColor.vim` | Light starts at line 36, dark at 128. Names mislead in dark: `color09` is described as red but is green. Choose by eye |
| Modus (Operandi / Vivendi) | GPL-3.0-or-later | `R/protesilaos/modus-themes/main/modus-themes.el` | Operandi starts at line 771, Vivendi at 2078. Removed in [step 19](19-packages-and-releases.md) because of its licence |
| **Monokai Pro** (Light / Dark) | **Proprietary** | – | **Do not add it yet.** <https://monokai.pro/license> says it "may not be sub-licensed, resold, or redistributed". Waits for the owner's [decision](00-README.md#open-decisions) |

### 2. Filling the fifteen keys

| Key | Take |
|---|---|
| `background` | The editor's background |
| `panel` | The shade the theme uses for side bars or floating windows |
| `border` | Its colour for lines between areas |
| `text`, `muted` | The normal text colour, and the comment colour |
| `accent` | The colour that people know the theme by, or its colour for functions |
| The nine named colours | The theme's own hue of that name |

If a theme has no such hue, mix it from its neighbours in the same theme, half and half: orange from red and yellow, yellow from orange and green, green from yellow and teal, teal from green and blue, blue from teal and purple, pink from red and purple. If the neighbour is missing too, use the next one. Where two names share a colour, mix the less fitting one in the same way, so that all nine differ. Note every mixed colour in `themes/SOURCES.md`.

### 3. In the app

`built_in()` returns the default theme first and then the others in alphabetical order. The files are part of the program:

```rust
/// The themes that ship with the app, the default first.
pub fn built_in() -> Vec<Rc<Theme>> {
    [
        include_str!("../themes/keikaku.json"),
        include_str!("../themes/ayu.json"),
        include_str!("../themes/catppuccin.json"),
        // … one line per file, in alphabetical order
    ]
    .into_iter()
    .map(|json| Rc::new(Theme::from_json(json).expect("a test reads every built-in theme")))
    .collect()
}
```

The menu lists each theme with its name and five small colour samples in the current mode: `background`, `text`, `accent`, `red` and `blue`. Choosing one applies it at once, leaves the menu open for comparing, and saves the setting. At startup, a theme name that no longer exists gives the default theme and a notification.

## Tests

In `src/theme.rs`, for every built-in theme:

| Test | Expected |
|---|---|
| Names | Exactly `Keikaku` and the 23 names in the table without Monokai Pro, with no duplicates |
| Variants | Both are present. The light one has a lighter `background` than the dark one |
| Contrast of `text` on `background` and on `panel` | At least 3.0. The limit is lower than for the default theme, because Solarized Light is soft by design. Report every value below 4.5 |
| Named colours | All nine differ |
| Files | `themes/` holds no JSON file that `built_in()` leaves out |

In `src/ui/tests.rs`: choosing a theme changes `cx.theme().background` and the scenes, and is still chosen after loading the settings again.

By hand: go through all themes in both modes with the example file open. Compare three of them with a screenshot from the theme's own website. Show the owner a picture of each theme.

## Done when

- The menu offers 24 themes, and each works in both modes.
- `themes/SOURCES.md` names source, commit and licence for each theme, and lists every mixed colour.
- `THIRD-PARTY-NOTICES.md` has the copyright line and licence text for each one.
