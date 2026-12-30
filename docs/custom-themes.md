# Custom themes

A theme colours the whole app, including your diagrams. Besides the built-in themes, Keikaku offers every theme that you put into its themes folder. A theme is one small text file, and the app changes as soon as you save it.

## Make your own

1. Choose a theme that is close to what you want, in the Theme menu at the top right.
2. Choose **Duplicate this theme** in the same menu. Keikaku makes a copy, goes over to it, and opens its file in the program that your system uses for `.json` files.
3. Change a colour and save the file. The app follows within a second.

You can also write a file yourself, or put one there that someone gave you. **Open themes folder** in the Theme menu shows where:

| System | Folder |
|---|---|
| Linux | `~/.config/keikaku/themes`, or `keikaku/themes` in `$XDG_CONFIG_HOME` if that is set |
| Windows | `%APPDATA%\keikaku\themes` |
| macOS | `~/Library/Application Support/keikaku/themes` |

Every file there whose name ends in `.json` is a theme, except hidden ones. Folders inside it are not searched.

## The file

This is a complete theme. To try it, save it as `harbour.json` in the themes folder and choose Harbour in the Theme menu.

```json
{
  "name": "Harbour",
  "author": "Your name",
  "light": {
    "background": "#f3f6f7",
    "panel": "#ffffff",
    "border": "#c9d5d9",
    "text": "#17323b",
    "muted": "#54707a",
    "accent": "#0f6c81",
    "red": "#c8423b",
    "orange": "#c96a1c",
    "yellow": "#c79a12",
    "green": "#3d8b4f",
    "teal": "#15867f",
    "blue": "#2a72c4",
    "purple": "#7d59b8",
    "pink": "#b94c86",
    "gray": "#6c7c82"
  },
  "dark": {
    "background": "#0d1d23",
    "panel": "#152a32",
    "border": "#2c4954",
    "text": "#dce8ec",
    "muted": "#8fa9b3",
    "accent": "#5cc3d9",
    "red": "#ef7a70",
    "orange": "#eb9a56",
    "yellow": "#e3c25a",
    "green": "#79c585",
    "teal": "#58c9bd",
    "blue": "#74b2f2",
    "purple": "#b79bea",
    "pink": "#e58cb9",
    "gray": "#93a4aa"
  }
}
```

- `name` is what the Theme menu shows. No other theme may have it, including the built-in ones. The name of the file does not matter.
- `author` can be left out.
- `light` and `dark` are the two variants. The Mode menu decides which one is in use. **One is enough:** leave out the other, and the app uses the one that is there in every mode.
- A variant needs all fifteen colours. Each is a code such as `"#1e66f5"`, or the short form `"#fff"`.

## The fifteen colours

| Key | What it colours |
|---|---|
| `background` | The canvas |
| `panel` | Everything that lies on the canvas: the code, menus and other panels, and entities without a colour |
| `border` | The outlines of panels, of the frames around diagrams, and of entities without a colour |
| `text` | Names, the code and most other text |
| `muted` | Text that matters less, such as attribute types in the code, line numbers and the names of diagrams that are not selected. Relationships without a colour are a mix of it and `text` |
| `accent` | The one current thing: the open file, the selected diagram, the selected entity, and the main button of a question |
| `red` | Entities and relationships with `color: red`, and mistakes |
| `orange`, `yellow`, `green`, `teal`, `blue`, `purple`, `pink`, `gray` | Entities and relationships with that colour in the code, such as `color: teal` |

Keikaku works out all other shades from these. An entity with a colour is filled with a little of it on `panel`, for example, and its name is moved towards `text` until it is easy to read. So choose clear named colours, and leave the soft shades to the app.

To keep everything readable, `text` and `muted` need enough contrast with both `background` and `panel`. A ratio of 4.5:1 or more is a good aim, and any contrast checker on the web shows it.

## When something is wrong

If a file has a mistake, such as a missing comma or a misspelled key, the app keeps the last version that worked. The theme gets a red mark in the Theme menu. Rest the pointer on it to read what is wrong and in which line. If you are using that theme, a message at the bottom right says so too. Once you have repaired and saved the file, the mark disappears.

A theme that has not worked since the app started appears under the name of its file, and cannot be chosen until it is repaired.

| Message | What to do |
|---|---|
| `There is already a theme called "Gruvbox".` | Give your theme another `name`. If two of your own files share one, the first in the alphabet keeps it |
| ``unknown field `mutde` `` | Correct the key. The message lists all that exist |
| ``missing field `gray` `` | Add the colour to the variant that ends in the line named |
| `"#fcfcf" is not a colour.` | Write `#` and six digits, from `0` to `9` and `a` to `f` |
| ``The theme needs `light`, `dark` or both.`` | Add at least one variant |

If you delete or move the file of the theme you are using, the app goes back to its default theme.

A file in the themes folder can also be a link to a file elsewhere. The app then notices changes only when it starts, or when something in the themes folder itself changes.

## Share a theme

A theme is a single file, so sending it is all it takes. Whoever gets it puts it into their themes folder, and it appears in their Theme menu at once. Put your name into `author`. If you started from a built-in theme, its colours belong to the project they come from, so keep its `author` and see `THIRD-PARTY-NOTICES.md` for the licence.
