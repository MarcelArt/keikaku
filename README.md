# Keikaku

A desktop app for drawing diagrams by writing code. You write what your entities are and how they relate, and the diagram draws itself. It runs on your own computer and keeps your work in plain text files.

![Keikaku with the code of a diagram on the left and two diagrams on one canvas](docs/keikaku.png)

- Entity relationship diagrams, with crow's foot or Chen notation. Other kinds of diagrams come later.
- Several diagrams in one file, together on one canvas. Drag entities to where you want them, or leave the layout to the app.
- A cheat sheet beside the code, which shows how to write it by example. Press F1 to open it, and click an example to copy it.
- Shortcuts for whole lines of code: Ctrl+/ (Cmd+/ on macOS) comments them out or back in, Alt+Up and Alt+Down move them, and Alt+Shift+Up and Alt+Shift+Down duplicate them.
- Light and dark themes, and [your own](docs/custom-themes.md) if you like.
- Export as SVG or PNG, and copying as a picture.
- Opens `.eraserdiagram` files from Eraser.

```text
users [icon: user, color: blue] {
    id uuid pk
    email text
}

teams {
    id uuid pk
    owner_id uuid fk
}

teams.owner_id > users.id
```

## Install

### Arch Linux

Add this to the end of `/etc/pacman.conf`:

<!-- The `check` job in .github/workflows/release.yml uses these commands, so change both together. -->

```ini
[MarcelArt.apps.repos.bangmarcel.art]
SigLevel = Required
Server = https://repos.bangmarcel.art/api/packages/MarcelArt/arch/apps/$arch
```

Then trust the key of the repository, and install:

```bash
curl -fsSLo keikaku.gpg https://repos.bangmarcel.art/api/packages/MarcelArt/arch/repository.key
sudo pacman-key --add keikaku.gpg
sudo pacman-key --lsign-key 'MarcelArt@noreply.repos.bangmarcel.art'
sudo pacman -Syu keikaku
```

`pacman -Syu` keeps it up to date from then on.

### Debian and Ubuntu

For Debian 12, Ubuntu 24.04 and anything newer:

```bash
sudo curl -fsSLo /etc/apt/keyrings/keikaku.asc https://repos.bangmarcel.art/api/packages/MarcelArt/debian/repository.key
echo "deb [signed-by=/etc/apt/keyrings/keikaku.asc] https://repos.bangmarcel.art/api/packages/MarcelArt/debian stable main" | sudo tee /etc/apt/sources.list.d/keikaku.list
sudo apt update && sudo apt install keikaku
```

`sudo apt upgrade` keeps it up to date from then on.

### Windows

Download the zip from the [latest release](https://github.com/MarcelArt/keikaku/releases/latest), unpack it and start `keikaku.exe`.

The app is not signed, so Windows warns that it protected your PC. Choose **More info**, then **Run anyway**. You have to do this once for each version.

### macOS

Download the disk image from the [latest release](https://github.com/MarcelArt/keikaku/releases/latest), open it and drag Keikaku into Applications. It works on Apple silicon and Intel.

The app is not signed by a developer that Apple knows, so macOS refuses to open it at first. Try to open it once, then go to **System Settings**, **Privacy & Security**, and choose **Open Anyway** next to the message about Keikaku. On macOS 14 and older, you can also right-click the app and choose **Open**. You have to do this once for each version.

## Build it yourself

You need Rust 1.98 or newer. On Debian and Ubuntu, install these libraries first:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev \
  libwayland-dev libfontconfig1-dev libfreetype-dev libvulkan-dev
```

Then `cargo run --release` builds and opens the app.

## Licence

Keikaku is under the [MIT licence](LICENSE). The built-in themes, the fonts and the icons come from other projects, which [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) names.
