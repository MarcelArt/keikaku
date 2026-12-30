# Where the colours come from

Every built-in theme except `keikaku.json` takes its colours from the source named here, at the commit in the link. `keikaku.json` was made for this app, and `design/spec.md` describes it. The licences are in [`THIRD-PARTY-NOTICES.md`](../THIRD-PARTY-NOTICES.md).

Monokai Pro is missing on purpose: its licence forbids redistribution.

## How the keys were filled

- `background`, `text` and `muted` are the background of the editor, its normal text and its comments. `panel` is the shade of side bars or floating windows.
- `border` is the colour of lines between areas. If that has less than 1.2:1 on `background`, frames and entities without a colour would have no outline, so it is another colour of the same theme. Each theme says below where its choice needs an explanation.
- `accent` is the colour that people know the theme by, or its colour for functions.
- A hue that a theme lacks is mixed half and half from its neighbours in the same variant: orange from red and yellow, yellow from orange and green, green from yellow and teal, teal from green and blue, blue from teal and purple, purple from blue and pink, pink from red and purple.
- Colours marked as see-through have an opacity in the source. They were laid over the `background` of their variant.

## Mixed colours

| Theme | Key | From | Light | Dark |
|---|---|---|---|---|
| Ayu | `pink` | red + purple | `#ca769f` | `#e18cbc` |
| Dracula | `blue` | teal + purple | `#345ab0` | `#a4befb` |
| Everforest | `pink` | red + purple | `#ec5f86` | `#de8c9b` |
| GitHub | `teal` | green + blue | `#127489` | `#4cb0a8` |
| Gruvbox | `pink` | red + purple | `#96203c` | `#e76868` |
| Iceberg | `yellow` | orange + green | `#96813b` | `#cbb17d` |
| Iceberg | `pink` | red + purple | `#a25597` | `#c186a0` |
| Melange | `orange` | red + yellow | `#b03711` | `#e09c6a` |
| Melange | `purple` | blue + pink | `#6b4e92` | `#b9a2c8` |
| Night Owl | `orange` | red + yellow | `#df761f` | not mixed |
| Night Owl | `pink` | red + purple | not mixed | `#db739d` |
| One | `pink` | red + purple | `#c53e77` | `#d372a9` |
| PaperColor | `yellow` | orange + green | `#6c7300` | not mixed |
| Rosé Pine | `orange` | red + yellow | `#cf8057` | `#f19885` |
| Rosé Pine | `green` | yellow + teal | `#a0996a` | `#c9c8a8` |
| Tomorrow | `pink` | red + purple | `#a94169` | `#bf7d91` |
| Vitesse | `purple` | blue + pink | `#655184` | `#9e84af` |

## Ayu

Licence: MIT.

- [`ayu-theme/vscode-ayu`](https://github.com/ayu-theme/vscode-ayu), commit `605c9c850468`: [`ayu-light.json`](https://github.com/ayu-theme/vscode-ayu/blob/605c9c8504682854d77adc0b630742182a86676b/ayu-light.json)
- [`ayu-theme/vscode-ayu`](https://github.com/ayu-theme/vscode-ayu), commit `605c9c850468`: [`ayu-dark.json`](https://github.com/ayu-theme/vscode-ayu/blob/605c9c8504682854d77adc0b630742182a86676b/ayu-dark.json)

In the dark variant, its borders are too faint for the canvas, so `border` is the colour of its indent lines.

| Key | Light | Dark |
|---|---|---|
| `background` | `editor.background` | `editor.background` |
| `panel` | `sideBar.background` | `sideBar.background` |
| `border` | `editor.border` | `editorIndentGuide.background1` (see-through) |
| `text` | `editor.foreground` (see-through) | `editor.foreground` (see-through) |
| `muted` | `Comment` | `Comment` |
| `accent` | `focusBorder` | `focusBorder` |
| `red` | `terminal.ansiBrightRed` | `terminal.ansiBrightRed` |
| `orange` | `Keyword` | `Keyword` |
| `yellow` | `terminal.ansiBrightYellow` | `terminal.ansiBrightYellow` |
| `green` | `terminal.ansiBrightGreen` | `terminal.ansiBrightGreen` |
| `teal` | `terminal.ansiBrightCyan` | `terminal.ansiBrightCyan` |
| `blue` | `terminal.ansiBrightBlue` | `terminal.ansiBrightBlue` |
| `purple` | `terminal.ansiBrightMagenta` | `terminal.ansiBrightMagenta` |
| `pink` | mixed: red + purple | mixed: red + purple |
| `gray` | `terminal.ansiBrightBlack` | `terminal.ansiBrightBlack` |

## Catppuccin

Light is Latte, dark is Mocha. Licence: MIT.

- [`catppuccin/palette`](https://github.com/catppuccin/palette), commit `07d02aa110ef`: [`palette.json`](https://github.com/catppuccin/palette/blob/07d02aa110ef9eb7e7427afca5c73ba9cf7f8ebd/palette.json)

Its [style guide](https://github.com/catppuccin/catppuccin/blob/d09787dd98ca6fba08af5ef2ae94a7e09f17daca/docs/style-guide.md) gives `overlay2` to comments and `mantle` to secondary panes. It has no colour for lines between areas, so `border` is one of its shades for surfaces.

| Key | Colour in the source |
|---|---|
| `background` | `base` |
| `panel` | `mantle` |
| `border` | `surface1` |
| `text` | `text` |
| `muted` | `overlay2` |
| `accent` | `mauve` |
| `red` | `red` |
| `orange` | `peach` |
| `yellow` | `yellow` |
| `green` | `green` |
| `teal` | `teal` |
| `blue` | `blue` |
| `purple` | `mauve` |
| `pink` | `pink` |
| `gray` | `overlay1` |

## Dracula

Light is Alucard, dark is Dracula. Licence: MIT.

- [`dracula/vim`](https://github.com/dracula/vim), commit `c689958744a9`: [`colors/alucard.vim`](https://github.com/dracula/vim/blob/c689958744a93851b870e17ede7e9cbd28bc7cf8/colors/alucard.vim)
- [`dracula/vim`](https://github.com/dracula/vim), commit `c689958744a9`: [`autoload/dracula.vim`](https://github.com/dracula/vim/blob/c689958744a93851b870e17ede7e9cbd28bc7cf8/autoload/dracula.vim)

| Key | Light | Dark |
|---|---|---|
| `background` | `bg` | `bg` |
| `panel` | `bglighter` | `bgdark` |
| `border` | `comment` | `comment` |
| `text` | `fg` | `fg` |
| `muted` | `comment` | `comment` |
| `accent` | `purple` | `purple` |
| `red` | `red` | `red` |
| `orange` | `orange` | `orange` |
| `yellow` | `yellow` | `yellow` |
| `green` | `green` | `green` |
| `teal` | `cyan` | `cyan` |
| `blue` | mixed: teal + purple | mixed: teal + purple |
| `purple` | `purple` | `purple` |
| `pink` | `pink` | `pink` |
| `gray` | `comment` | `comment` |

## Duskfox

Light is Dawnfox, dark is Duskfox. Licence: MIT.

- [`EdenEast/nightfox.nvim`](https://github.com/EdenEast/nightfox.nvim), commit `4dacd3f0185a`: [`lua/nightfox/palette/dawnfox.lua`](https://github.com/EdenEast/nightfox.nvim/blob/4dacd3f0185a2227bdf3b6c0975a8f0bf87cac9a/lua/nightfox/palette/dawnfox.lua)
- [`EdenEast/nightfox.nvim`](https://github.com/EdenEast/nightfox.nvim), commit `4dacd3f0185a`: [`lua/nightfox/palette/duskfox.lua`](https://github.com/EdenEast/nightfox.nvim/blob/4dacd3f0185a2227bdf3b6c0975a8f0bf87cac9a/lua/nightfox/palette/duskfox.lua)

| Key | Colour in the source |
|---|---|
| `background` | `bg1` |
| `panel` | `bg0` |
| `border` | `bg4` |
| `text` | `fg1` |
| `muted` | `comment` |
| `accent` | `blue` |
| `red` | `red` |
| `orange` | `orange` |
| `yellow` | `yellow` |
| `green` | `green` |
| `teal` | `cyan` |
| `blue` | `blue` |
| `purple` | `magenta` |
| `pink` | `pink` |
| `gray` | `comment` |

## Everforest

Licence: MIT.

- [`sainnhe/everforest`](https://github.com/sainnhe/everforest), commit `755cfac99d73`: [`autoload/everforest.vim`](https://github.com/sainnhe/everforest/blob/755cfac99d7390ca5c23de120a5145267e73f496/autoload/everforest.vim)

| Key | Colour in the source |
|---|---|
| `background` | `bg0` |
| `panel` | `bg2` |
| `border` | `bg4` |
| `text` | `fg` |
| `muted` | `grey1` |
| `accent` | `green` |
| `red` | `red` |
| `orange` | `orange` |
| `yellow` | `yellow` |
| `green` | `green` |
| `teal` | `aqua` |
| `blue` | `blue` |
| `purple` | `purple` |
| `pink` | mixed: red + purple |
| `gray` | `grey1` |

## Flexoki

Licence: MIT.

- [`kepano/flexoki`](https://github.com/kepano/flexoki), commit `8d723bac4a9a`: [`css/flexoki.css`](https://github.com/kepano/flexoki/blob/8d723bac4a9ac46adfdf99d42155286977aac72a/css/flexoki.css)

[Its website](https://stephango.com/flexoki) says which step is for borders, text and comments.

| Key | Light | Dark |
|---|---|---|
| `background` | `paper` | `black` |
| `panel` | `50` | `950` |
| `border` | `100` | `900` |
| `text` | `black` | `200` |
| `muted` | `300` | `700` |
| `accent` | `cyan-600` | `cyan-400` |
| `red` | `red-600` | `red-400` |
| `orange` | `orange-600` | `orange-400` |
| `yellow` | `yellow-600` | `yellow-400` |
| `green` | `green-600` | `green-400` |
| `teal` | `cyan-600` | `cyan-400` |
| `blue` | `blue-600` | `blue-400` |
| `purple` | `purple-600` | `purple-400` |
| `pink` | `magenta-600` | `magenta-400` |
| `gray` | `500` | `500` |

## GitHub

Licence: MIT.

- [`primer/primitives`](https://github.com/primer/primitives), commit `4f2d11ba644b`: [`src/tokens/base/color/light/light.json5`](https://github.com/primer/primitives/blob/4f2d11ba644b004bd463d0f0db61ce404d13d91c/src/tokens/base/color/light/light.json5)
- [`primer/primitives`](https://github.com/primer/primitives), commit `4f2d11ba644b`: [`src/tokens/base/color/dark/dark.json5`](https://github.com/primer/primitives/blob/4f2d11ba644b004bd463d0f0db61ce404d13d91c/src/tokens/base/color/dark/dark.json5)

| Key | Light | Dark |
|---|---|---|
| `background` | `neutral.0` | `neutral.1` |
| `panel` | `neutral.1` | `neutral.2` |
| `border` | `neutral.6` | `neutral.7` |
| `text` | `neutral.13` | `neutral.12` |
| `muted` | `neutral.9` | `neutral.9` |
| `accent` | `blue.5` | `blue.3` |
| `red` | `red.5` | `red.3` |
| `orange` | `orange.5` | `orange.3` |
| `yellow` | `yellow.5` | `yellow.3` |
| `green` | `green.5` | `green.3` |
| `teal` | mixed: green + blue | mixed: green + blue |
| `blue` | `blue.5` | `blue.3` |
| `purple` | `purple.5` | `purple.3` |
| `pink` | `pink.5` | `pink.3` |
| `gray` | `neutral.8` | `neutral.8` |

## Gruvbox

Licence: MIT.

- [`morhetz/gruvbox`](https://github.com/morhetz/gruvbox), commit `ef8864bb42bf`: [`colors/gruvbox.vim`](https://github.com/morhetz/gruvbox/blob/ef8864bb42bf244f0295d1c5a403b27e3d139695/colors/gruvbox.vim)

| Key | Light | Dark |
|---|---|---|
| `background` | `light0` | `dark0` |
| `panel` | `light1` | `dark1` |
| `border` | `light3` | `dark3` |
| `text` | `dark1` | `light1` |
| `muted` | `gray_244` | `gray_245` |
| `accent` | `faded_orange` | `bright_orange` |
| `red` | `faded_red` | `bright_red` |
| `orange` | `faded_orange` | `bright_orange` |
| `yellow` | `faded_yellow` | `bright_yellow` |
| `green` | `faded_green` | `bright_green` |
| `teal` | `faded_aqua` | `bright_aqua` |
| `blue` | `faded_blue` | `bright_blue` |
| `purple` | `faded_purple` | `bright_purple` |
| `pink` | mixed: red + purple | mixed: red + purple |
| `gray` | `gray_244` | `gray_245` |

## Iceberg

Licence: MIT.

- [`cocopon/iceberg.vim`](https://github.com/cocopon/iceberg.vim), commit `23835d5ed696`: [`colors/iceberg.vim`](https://github.com/cocopon/iceberg.vim/blob/23835d5ed696436f716cbfdb56a93a7850fe3b18/colors/iceberg.vim)

`VertSplit` is darker than the canvas in the dark variant and cannot be seen there. `border` is the background of `Pmenu`, which equals `VertSplit` in the light variant.

| Key | Colour in the source |
|---|---|
| `background` | `Normal guibg` |
| `panel` | `ColorColumn guibg` |
| `border` | `Pmenu guibg` |
| `text` | `Normal guifg` |
| `muted` | `Comment guifg` |
| `accent` | `Function guifg` |
| `red` | `Error guifg` |
| `orange` | `Title guifg` |
| `yellow` | mixed: orange + green |
| `green` | `Special guifg` |
| `teal` | `Identifier guifg` |
| `blue` | `Function guifg` |
| `purple` | `Constant guifg` |
| `pink` | mixed: red + purple |
| `gray` | `Comment guifg` |

## Kanagawa

Light is Lotus, dark is Wave. Licence: MIT.

- [`rebelot/kanagawa.nvim`](https://github.com/rebelot/kanagawa.nvim), commit `bb85e4bfc8d8`: [`lua/kanagawa/colors.lua`](https://github.com/rebelot/kanagawa.nvim/blob/bb85e4bfc8d89b0e62c8fa53ccdd13d12e2f77b3/lua/kanagawa/colors.lua)

Its line between windows equals the shade of its floating windows, which is `panel`. `border` is therefore the outline of those windows.

| Key | Light | Dark |
|---|---|---|
| `background` | `lotusWhite3` | `sumiInk3` |
| `panel` | `lotusWhite0` | `sumiInk0` |
| `border` | `lotusGray2` | `sumiInk6` |
| `text` | `lotusInk1` | `fujiWhite` |
| `muted` | `lotusGray3` | `fujiGray` |
| `accent` | `lotusBlue4` | `crystalBlue` |
| `red` | `lotusRed` | `waveRed` |
| `orange` | `lotusOrange` | `surimiOrange` |
| `yellow` | `lotusYellow3` | `carpYellow` |
| `green` | `lotusGreen` | `springGreen` |
| `teal` | `lotusAqua2` | `waveAqua2` |
| `blue` | `lotusBlue4` | `crystalBlue` |
| `purple` | `lotusViolet4` | `oniViolet` |
| `pink` | `lotusPink` | `sakuraPink` |
| `gray` | `lotusGray3` | `fujiGray` |

## Material

Light is Lighter, dark is Ocean. Licence: MIT.

- [`kaicataldo/material.vim`](https://github.com/kaicataldo/material.vim), commit `32f423c825ee`: [`colors/material.vim`](https://github.com/kaicataldo/material.vim/blob/32f423c825ee89a37d66e3d8f00e777c7d8a41ab/colors/material.vim)

In Lighter, `fg` equals the comment colour and has only 2.5:1 on `bg`. `text` is therefore the darker blue-grey that the default style uses for comments.

| Key | Light | Dark |
|---|---|---|
| `background` | `bg` | `bg` |
| `panel` | `selection` | `selection` |
| `border` | `comments` | `comments` |
| `text` | `comments` of the default style | `fg` |
| `muted` | `comments` | `comments` |
| `accent` | `blue` | `blue` |
| `red` | `red` | `red` |
| `orange` | `orange` | `orange` |
| `yellow` | `yellow` | `yellow` |
| `green` | `green` | `green` |
| `teal` | `cyan` | `cyan` |
| `blue` | `blue` | `blue` |
| `purple` | `purple` | `purple` |
| `pink` | `pink` | `pink` |
| `gray` | `comments` | `invisibles` |

## Melange

Licence: MIT.

- [`savq/melange-nvim`](https://github.com/savq/melange-nvim), commit `ce42f6b629be`: [`lua/melange/palettes/light.lua`](https://github.com/savq/melange-nvim/blob/ce42f6b629beeaa00591ba73a77d3eeac4cf28ce/lua/melange/palettes/light.lua)
- [`savq/melange-nvim`](https://github.com/savq/melange-nvim), commit `ce42f6b629be`: [`lua/melange/palettes/dark.lua`](https://github.com/savq/melange-nvim/blob/ce42f6b629beeaa00591ba73a77d3eeac4cf28ce/lua/melange/palettes/dark.lua)

`b.magenta` is closer to pink, so purple is mixed.

| Key | Colour in the source |
|---|---|
| `background` | `a.bg` |
| `panel` | `a.float` |
| `border` | `a.ui` |
| `text` | `a.fg` |
| `muted` | `a.com` |
| `accent` | `b.yellow` |
| `red` | `b.red` |
| `orange` | mixed: red + yellow |
| `yellow` | `b.yellow` |
| `green` | `b.green` |
| `teal` | `b.cyan` |
| `blue` | `b.blue` |
| `purple` | mixed: blue + pink |
| `pink` | `b.magenta` |
| `gray` | `a.com` |

## Modus

Light is Operandi, dark is Vivendi. Licence: GPL-3.0-or-later.

- [`protesilaos/modus-themes`](https://github.com/protesilaos/modus-themes), commit `7cbbc4ed0dd5`: [`modus-themes.el`](https://github.com/protesilaos/modus-themes/blob/7cbbc4ed0dd53a0756dcc069a26d5cbef4796900/modus-themes.el)

| Key | Light | Dark |
|---|---|---|
| `background` | `bg-main` | `bg-main` |
| `panel` | `bg-dim` | `bg-dim` |
| `border` | `border` | `border` |
| `text` | `fg-main` | `fg-main` |
| `muted` | `fg-dim` | `fg-dim` |
| `accent` | `blue` | `blue` |
| `red` | `red` | `red` |
| `orange` | `rust` | `rust` |
| `yellow` | `yellow` | `yellow` |
| `green` | `green` | `green` |
| `teal` | `cyan-cooler` | `cyan` |
| `blue` | `blue` | `blue` |
| `purple` | `magenta-cooler` | `magenta-cooler` |
| `pink` | `pink` | `pink` |
| `gray` | `border-mode-line-active` | `border-mode-line-active` |

## Night Owl

Light is Light Owl, dark is Night Owl. Licence: MIT.

- [`sdras/night-owl-vscode-theme`](https://github.com/sdras/night-owl-vscode-theme), commit `cc291eba7976`: [`themes/Night Owl-Light-color-theme.json`](https://github.com/sdras/night-owl-vscode-theme/blob/cc291eba7976b20d7c66bde6883c27b902196b07/themes/Night%20Owl-Light-color-theme.json)
- [`sdras/night-owl-vscode-theme`](https://github.com/sdras/night-owl-vscode-theme), commit `cc291eba7976`: [`themes/Night Owl-color-theme.json`](https://github.com/sdras/night-owl-vscode-theme/blob/cc291eba7976b20d7c66bde6883c27b902196b07/themes/Night%20Owl-color-theme.json)

| Key | Light | Dark |
|---|---|---|
| `background` | `editor.background` | `editor.background` |
| `panel` | `editorWidget.background` | `editorWidget.background` |
| `border` | `editorWidget.border` | `contrastBorder` |
| `text` | `editor.foreground` | `editor.foreground` |
| `muted` | `Comment` | `Comment` |
| `accent` | `Entity Name Function` | `Entity Name Function` |
| `red` | `terminal.ansiRed` | `terminal.ansiRed` |
| `orange` | mixed: red + yellow | `Number` |
| `yellow` | `terminal.ansiYellow` | `terminal.ansiBrightYellow` |
| `green` | `terminal.ansiGreen` | `terminal.ansiGreen` |
| `teal` | `terminal.ansiCyan` | `terminal.ansiBrightCyan` |
| `blue` | `terminal.ansiBlue` | `terminal.ansiBlue` |
| `purple` | `Keyword` | `Keyword` |
| `pink` | `terminal.ansiMagenta` | mixed: red + purple |
| `gray` | `terminal.ansiWhite` | `tab.inactiveForeground` |

## Nightfox

Light is Dayfox, dark is Nightfox. Licence: MIT.

- [`EdenEast/nightfox.nvim`](https://github.com/EdenEast/nightfox.nvim), commit `4dacd3f0185a`: [`lua/nightfox/palette/dayfox.lua`](https://github.com/EdenEast/nightfox.nvim/blob/4dacd3f0185a2227bdf3b6c0975a8f0bf87cac9a/lua/nightfox/palette/dayfox.lua)
- [`EdenEast/nightfox.nvim`](https://github.com/EdenEast/nightfox.nvim), commit `4dacd3f0185a`: [`lua/nightfox/palette/nightfox.lua`](https://github.com/EdenEast/nightfox.nvim/blob/4dacd3f0185a2227bdf3b6c0975a8f0bf87cac9a/lua/nightfox/palette/nightfox.lua)

| Key | Colour in the source |
|---|---|
| `background` | `bg1` |
| `panel` | `bg0` |
| `border` | `bg4` |
| `text` | `fg1` |
| `muted` | `comment` |
| `accent` | `blue` |
| `red` | `red` |
| `orange` | `orange` |
| `yellow` | `yellow` |
| `green` | `green` |
| `teal` | `cyan` |
| `blue` | `blue` |
| `purple` | `magenta` |
| `pink` | `pink` |
| `gray` | `comment` |

## One

Light is One Light, dark is One Dark. Licence: MIT.

- [`atom/one-light-syntax`](https://github.com/atom/one-light-syntax), commit `d84579027410`: [`styles/colors.less`](https://github.com/atom/one-light-syntax/blob/d84579027410c576086dfca14d934c4bd74b0438/styles/colors.less)
- [`atom/one-dark-syntax`](https://github.com/atom/one-dark-syntax), commit `9c96f4454362`: [`styles/colors.less`](https://github.com/atom/one-dark-syntax/blob/9c96f4454362267ac45322063e193ccf9d2debb1/styles/colors.less)
- [`atom/one-light-ui`](https://github.com/atom/one-light-ui), commit `a27bce35088e`: [`styles/ui-variables-custom.less`](https://github.com/atom/one-light-ui/blob/a27bce35088ecd323e44f5c2510bcf2d4e9efcf8/styles/ui-variables-custom.less)
- [`atom/one-dark-ui`](https://github.com/atom/one-dark-ui), commit `18c2143d41e1`: [`styles/ui-variables-custom.less`](https://github.com/atom/one-dark-ui/blob/18c2143d41e17b337fff6dc7024562c4d999be17/styles/ui-variables-custom.less)

Its colours are given as HSL and were converted. The syntax themes have no colours for side bars and lines, so `panel` and `border` are worked out as in the interface themes that belong to them.

| Key | Colour in the source |
|---|---|
| `background` | `syntax-bg` |
| `panel` | `@level-3-color` of the interface theme |
| `border` | `@ui-border` of the interface theme |
| `text` | `mono-1` |
| `muted` | `mono-3` |
| `accent` | `hue-2` |
| `red` | `hue-5` |
| `orange` | `hue-6` |
| `yellow` | `hue-6-2` |
| `green` | `hue-4` |
| `teal` | `hue-1` |
| `blue` | `hue-2` |
| `purple` | `hue-3` |
| `pink` | mixed: red + purple |
| `gray` | `mono-2` |

## PaperColor

Licence: MIT.

- [`NLKNguyen/papercolor-theme`](https://github.com/NLKNguyen/papercolor-theme), commit `0cfe64ffb24c`: [`colors/PaperColor.vim`](https://github.com/NLKNguyen/papercolor-theme/blob/0cfe64ffb24c21a6101b5f994ca342a74c977aef/colors/PaperColor.vim)

Hues were chosen by eye, because the names in the source mislead.
Its line between areas equals its accent, which would hide the selected diagram, so `border` is `color08`.

| Key | Light | Dark |
|---|---|---|
| `background` | `color00` | `color00` |
| `panel` | `popupmenu_bg` | `popupmenu_bg` |
| `border` | `color08` | `color08` |
| `text` | `color07` | `color07` |
| `muted` | `color05` | `color05` |
| `accent` | `statusline_active_bg` | `statusline_active_bg` |
| `red` | `color01` | `color01` |
| `orange` | `color12` | `color06` |
| `yellow` | mixed: orange + green | `color03` |
| `green` | `color02` | `color02` |
| `teal` | `color04` | `color14` |
| `blue` | `color14` | `color04` |
| `purple` | `color11` | `color11` |
| `pink` | `color10` | `color13` |
| `gray` | `color05` | `color05` |

## Rosé Pine

Light is Dawn, dark is Main. Licence: MIT.

- [`rose-pine/palette`](https://github.com/rose-pine/palette), commit `92af52b465ab`: [`palette.json`](https://github.com/rose-pine/palette/blob/92af52b465ab6e47437aca223c9b8d3009a2023b/palette.json)

The README beside its source says that `muted` is for comments and `highlightHigh` for borders. The latter is only in `dist/css/rose-pine.css` of the same commit.

| Key | Colour in the source |
|---|---|
| `background` | `base` |
| `panel` | `surface` |
| `border` | `highlightHigh` |
| `text` | `text` |
| `muted` | `muted` |
| `accent` | `rose` |
| `red` | `love` |
| `orange` | mixed: red + yellow |
| `yellow` | `gold` |
| `green` | mixed: yellow + teal |
| `teal` | `foam` |
| `blue` | `pine` |
| `purple` | `iris` |
| `pink` | `rose` |
| `gray` | `subtle` |

## Selenized

Licence: MIT.

- [`jan-warchol/selenized`](https://github.com/jan-warchol/selenized), commit `9a753d5c575c`: [`the-values.md`](https://github.com/jan-warchol/selenized/blob/9a753d5c575c48e29eeb2be745d9571b4cec42b3/the-values.md)

It names no colour for lines, so `border` is the strongest shade of its backgrounds.

| Key | Colour in the source |
|---|---|
| `background` | `bg_0` |
| `panel` | `bg_1` |
| `border` | `bg_2` |
| `text` | `fg_0` |
| `muted` | `dim_0` |
| `accent` | `blue` |
| `red` | `red` |
| `orange` | `orange` |
| `yellow` | `yellow` |
| `green` | `green` |
| `teal` | `cyan` |
| `blue` | `blue` |
| `purple` | `violet` |
| `pink` | `magenta` |
| `gray` | `dim_0` |

## Solarized

Licence: MIT.

- [`altercation/solarized`](https://github.com/altercation/solarized), commit `62f656a02f93`: [`README.md`](https://github.com/altercation/solarized/blob/62f656a02f93c5190a8753159e34b385588d5ff3/README.md)

It names no colour for lines, so `border` is the colour of comments.

| Key | Light | Dark |
|---|---|---|
| `background` | `base3` | `base03` |
| `panel` | `base2` | `base02` |
| `border` | `base1` | `base01` |
| `text` | `base00` | `base0` |
| `muted` | `base1` | `base01` |
| `accent` | `blue` | `blue` |
| `red` | `red` | `red` |
| `orange` | `orange` | `orange` |
| `yellow` | `yellow` | `yellow` |
| `green` | `green` | `green` |
| `teal` | `cyan` | `cyan` |
| `blue` | `blue` | `blue` |
| `purple` | `violet` | `violet` |
| `pink` | `magenta` | `magenta` |
| `gray` | `base1` | `base01` |

## Tokyo Night

Light is Day, dark is Night. Licence: Apache-2.0.

- [`folke/tokyonight.nvim`](https://github.com/folke/tokyonight.nvim), commit `590951094a8f`: [`extras/lua/tokyonight_day.lua`](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_day.lua)
- [`folke/tokyonight.nvim`](https://github.com/folke/tokyonight.nvim), commit `590951094a8f`: [`extras/lua/tokyonight_night.lua`](https://github.com/folke/tokyonight.nvim/blob/590951094a8f0b422b17c45788500fd719de86aa/extras/lua/tokyonight_night.lua)

`border` is darker than the canvas in Night and cannot be seen there, so both variants use `fg_gutter`, the colour of its indent lines.

| Key | Colour in the source |
|---|---|
| `background` | `bg` |
| `panel` | `bg_float` |
| `border` | `fg_gutter` |
| `text` | `fg` |
| `muted` | `comment` |
| `accent` | `blue` |
| `red` | `red` |
| `orange` | `orange` |
| `yellow` | `yellow` |
| `green` | `green` |
| `teal` | `teal` |
| `blue` | `blue` |
| `purple` | `purple` |
| `pink` | `magenta2` |
| `gray` | `dark5` |

## Tomorrow

Light is Tomorrow, dark is Tomorrow Night. Licence: MIT.

- [`chriskempson/tomorrow-theme`](https://github.com/chriskempson/tomorrow-theme), commit `ccf6666d8881`: [`vim/colors/Tomorrow.vim`](https://github.com/chriskempson/tomorrow-theme/blob/ccf6666d888198d341b26b3a99d0bc96500ad503/vim/colors/Tomorrow.vim)
- [`chriskempson/tomorrow-theme`](https://github.com/chriskempson/tomorrow-theme), commit `ccf6666d8881`: [`vim/colors/Tomorrow-Night.vim`](https://github.com/chriskempson/tomorrow-theme/blob/ccf6666d888198d341b26b3a99d0bc96500ad503/vim/colors/Tomorrow-Night.vim)

`window`, its line between areas, equals `line` in the light variant, so `border` is `selection` there.

| Key | Light | Dark |
|---|---|---|
| `background` | `background` | `background` |
| `panel` | `line` | `line` |
| `border` | `selection` | `window` |
| `text` | `foreground` | `foreground` |
| `muted` | `comment` | `comment` |
| `accent` | `blue` | `blue` |
| `red` | `red` | `red` |
| `orange` | `orange` | `orange` |
| `yellow` | `yellow` | `yellow` |
| `green` | `green` | `green` |
| `teal` | `aqua` | `aqua` |
| `blue` | `blue` | `blue` |
| `purple` | `purple` | `purple` |
| `pink` | mixed: red + purple | mixed: red + purple |
| `gray` | `comment` | `comment` |

## Vitesse

Licence: MIT.

- [`antfu/vscode-theme-vitesse`](https://github.com/antfu/vscode-theme-vitesse), commit `2862595c3d5d`: [`scripts/colors.ts`](https://github.com/antfu/vscode-theme-vitesse/blob/2862595c3d5d05fabfd5aeb50bcbb79ea2f8d85f/scripts/colors.ts)

`border` can hardly be seen on the canvas, so `border` is `softBorder`.
`magenta` is closer to pink, so purple is mixed.

| Key | Light | Dark |
|---|---|---|
| `background` | `background` | `background` |
| `panel` | `activeBackground` | `activeBackground` |
| `border` | `softBorder` | `softBorder` |
| `text` | `foreground` | `foreground` (see-through) |
| `muted` | `comment` | `comment` (see-through) |
| `accent` | `primary` | `primary` |
| `red` | `red` | `red` |
| `orange` | `orange` | `orange` |
| `yellow` | `yellow` | `yellow` |
| `green` | `green` | `green` |
| `teal` | `cyan` | `cyan` |
| `blue` | `blue` | `blue` |
| `purple` | mixed: blue + pink | mixed: blue + pink |
| `pink` | `magenta` | `magenta` |
| `gray` | `punctuation` | `punctuation` |
