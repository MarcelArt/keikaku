# 19 · Packages and releases

**Status:** Done (2026-12-30)

[Back to the index](00-README.md) · Needs: [18](18-export.md)

## Result

Everything that builds, packs and publishes Keikaku is there, and the Linux part was tried on this machine. **Nothing was pushed, tagged or published.** The workflow itself, the Windows zip, the macOS disk image and uploading to the real Forgejo are untested.

What was tried here:

- The Linux program was built once in `debian:12`. It needs a C library of version 2.35 or newer, and runs on Debian 12, Ubuntu 24.04 and Arch, where `ldd` finds every library. It also opens its window here, in a virtual desktop.
- `publish.sh` and the commands from the README ran unchanged against a trial Forgejo 17.0.5, the version of `repos.bangmarcel.art`, in a private network of containers. Version 0.0.9 was installed on all three systems, and `pacman -Syu` and `apt upgrade` moved it to 0.1.0. The second upload changed nothing and succeeded, and a wrong token stopped the script. The commands of the `check` job passed there too.
- Forgejo answers 409 for an Arch package that exists already, as it does for Debian, so the script did not need to change.

What the owner still has to do:

1. Create the repository `MarcelArt/keikaku` on GitHub and push. The CI has never run, so Windows and macOS are unchecked.
2. Save the secret `FORGEJO_TOKEN`, a token of `MarcelArt` that may read and write packages. The variable `FORGEJO_OWNER` is only needed if it is someone else.
3. Start the release workflow by hand once. It builds everything and publishes nothing. Try the zip and the disk image, or call them untested.
4. Install the Arch package from the artifacts, and look at the icon in the application menu and at the file dialogs.
5. Release with `just release 0.1.0`. This is public. The `check` job then installs from the real repositories.

What differs from the design below:

- The app is under the MIT licence, which the owner chose. The Modus theme was removed for this, because it is under GPL-3.0-or-later. It is still in the older commits, together with its licence.
- `THIRD-PARTY-NOTICES.md` now also names the fonts and the icons, because the packages contain them. The zip and the disk image contain both licence files too. The licences of the Rust crates are not collected.
- `Info.plist` names `.kei` files, or Finder would never offer the app for one. On Linux, `.kei` has no file type of its own yet, so a file manager does not offer Keikaku by itself.
- The icon is 計画 (keikaku, "plan") in the colours of the default theme, as the owner asked. It is drawn as lines, so no font's licence applies to it. `just icons` makes the other files from `packaging/icon.svg`.
- `PKGBUILD` names the licence itself instead of reading it from a variable.
- On Windows, `keikaku --version` shows nothing in a terminal, because the release build has no console.

## Goal

A version tag builds Keikaku for all three systems and publishes it: for Arch and Debian through the owner's Forgejo at `repos.bangmarcel.art`, and for Windows and macOS on the GitHub release. [ADR 0002](../adr/0002-linux-packages-on-forgejo-other-builds-on-github.md) gives the reasons.

## Starting point

`.github/workflows/ci.yml` runs the tests on all three systems (step 02). `APP_ID` in `src/main.rs` is `art.bangmarcel.keikaku`. There is no icon and no packaging yet.

Game Planner (`~/Projects/game_planner_again`) already has a working release for Windows and macOS. Take `justfile`, `build.rs`, `packaging/macos/` and the matching jobs in `.github/workflows/release.yml` from there and change the names.

| File | Purpose |
|---|---|
| `packaging/icon.svg`, `icon.png`, `assets/windows/keikaku.ico` **(new)** | The icon, made from the approved design |
| `packaging/linux/art.bangmarcel.keikaku.desktop` **(new)** | Desktop entry, with `Exec=keikaku %F` and `Categories=Graphics;`. Linux only |
| `packaging/linux/PKGBUILD` **(new)** | The Arch package |
| `packaging/linux/publish.sh` **(new)** | Uploads both Linux packages |
| `packaging/macos/`, `build.rs`, `justfile` **(new)** | As in Game Planner |
| `.github/workflows/release.yml` **(new)** | Builds and publishes |
| `Cargo.toml` | Modify: `description`, `license`, `repository`, `[package.metadata.deb]` and `[profile.release]` with `strip = true` and `lto = "thin"` |
| `LICENSE`, `README.md` **(new)** | The app's licence, and how to install |

## Design

### 1. What the owner does first

Ask for these before you start. Do not create accounts or tokens, and never ask the owner to paste the token into the chat.

1. **Choose the app's licence.** See the [open decisions](00-README.md#open-decisions).
2. **Name the Forgejo owner** of the packages. Save it as the repository variable `FORGEJO_OWNER` on GitHub. Without an answer, use `MarcelArt`.
3. **Create an access token** in Forgejo that may read and write packages, and save it as the GitHub secret `FORGEJO_TOKEN`. The user that owns the packages must be public, or nobody else can install them.

### 2. One Linux build, two packages

Build the program once, in a `debian:12` container on `ubuntu-latest`. It then runs on Debian 12, Ubuntu 24.04 and anything newer, including Arch. Install the packages from step 02's list, and also `build-essential`, `curl`, `ca-certificates` and `git`.

**Debian.** `cargo install cargo-deb --locked`, then `cargo deb --no-build`:

```toml
[package.metadata.deb]
maintainer = "MarcelArt"
section = "graphics"
depends = "$auto, libvulkan1, libwayland-client0, libxkbcommon0, libxkbcommon-x11-0, libxcb1"
recommends = "xdg-desktop-portal"
assets = [
  ["target/release/keikaku", "usr/bin/", "755"],
  ["packaging/linux/art.bangmarcel.keikaku.desktop", "usr/share/applications/", "644"],
  ["packaging/icon.svg", "usr/share/icons/hicolor/scalable/apps/art.bangmarcel.keikaku.svg", "644"],
  ["LICENSE", "usr/share/licenses/keikaku/", "644"],
  ["THIRD-PARTY-NOTICES.md", "usr/share/licenses/keikaku/", "644"],
]
```

`$auto` finds linked libraries. The others are named because the app loads some of them only while running. The file dialogs from step 10 need `xdg-desktop-portal`.

**Arch.** In an `archlinux:base-devel` container, `makepkg` packs the same program. It refuses to run as root, so create a user for it first.

```bash
# packaging/linux/PKGBUILD. Packs the program that the release workflow has already built.
pkgname=keikaku
pkgver=${KEIKAKU_VERSION:?}
pkgrel=1
pkgdesc="Draw diagrams by writing code"
arch=(x86_64)
url="https://github.com/MarcelArt/keikaku"
license=("${KEIKAKU_LICENSE:?}")
depends=(gcc-libs glibc fontconfig freetype2 libxcb libxkbcommon libxkbcommon-x11 vulkan-icd-loader wayland)
optdepends=("xdg-desktop-portal-impl: dialogs for opening and saving")
options=(!strip !debug)

package() {
    cd "$startdir/../.."
    install -Dm755 target/release/keikaku "$pkgdir/usr/bin/keikaku"
    install -Dm644 packaging/linux/art.bangmarcel.keikaku.desktop -t "$pkgdir/usr/share/applications/"
    install -Dm644 packaging/icon.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/art.bangmarcel.keikaku.svg"
    install -Dm644 LICENSE THIRD-PARTY-NOTICES.md -t "$pkgdir/usr/share/licenses/$pkgname/"
}
```

### 3. Uploading, in `packaging/linux/publish.sh`

Both addresses are from Forgejo's documentation for [Arch](https://forgejo.org/docs/latest/user/packages/arch/) and [Debian](https://forgejo.org/docs/latest/user/packages/debian/). Forgejo signs both repositories itself.

```bash
#!/usr/bin/env bash
# Uploads dist/*.pkg.tar.zst and dist/*.deb to Forgejo. Safe to run again for the same version.
set -euo pipefail
: "${FORGEJO_OWNER:?}" "${FORGEJO_TOKEN:?}"
packages="https://repos.bangmarcel.art/api/packages/$FORGEJO_OWNER"

upload() { # file, address
    local status
    # The token goes in through a config on standard input, so that it is not in the process list.
    status=$(printf 'user = "%s:%s"\n' "$FORGEJO_OWNER" "$FORGEJO_TOKEN" |
        curl --config - --silent --show-error --output /dev/stderr --write-out '%{http_code}' --upload-file "$1" "$2")
    case $status in
        201) echo "Published $1" ;;
        409) echo "$1 is already published" ;;
        *) echo "Uploading $1 failed with status $status" >&2; exit 1 ;;
    esac
}

upload dist/*.pkg.tar.zst "$packages/arch/apps"
upload dist/*.deb "$packages/debian/pool/stable/main/upload"
```

The user name in the login must be the one that the token belongs to. If an organisation owns the packages, add a second variable for that user.

Forgejo documents status 409 for a Debian package that exists already. It does not say what happens with an Arch package. Upload one twice to find out, and adjust the script.

### 4. The workflow

| Job | Runs on | Does |
|---|---|---|
| `version` | `ubuntu-latest` | Checks that the tag equals the version in `Cargo.toml` |
| `linux` | `debian:12` container | Builds the program and the `.deb` |
| `arch` | `archlinux:base-devel` container, after `linux` | Packs the `.pkg.tar.zst` |
| `windows`, `macos` | As in Game Planner | A zip, and a universal disk image without a developer signature |
| `publish` | After all of these, only for a tag | Runs `publish.sh`, then `gh release create` with the zip and the disk image |
| `check` | After `publish`, once in `debian:12` and once in `archlinux` | Installs from the repository exactly as the README says, then runs `keikaku --version` |

Uploading comes before the GitHub release, so a failed upload leaves no half-announced version. Started by hand, the workflow only builds. Add the `--version` argument to `src/main.rs`: it prints the version and exits without opening a window.

### 5. `README.md`

What Keikaku is, a picture, and how to install. Replace `OWNER`:

```ini
# At the end of /etc/pacman.conf
[OWNER.apps.repos.bangmarcel.art]
SigLevel = Required
Server = https://repos.bangmarcel.art/api/packages/OWNER/arch/apps/$arch
```

```bash
curl -fsSLo keikaku.gpg https://repos.bangmarcel.art/api/packages/OWNER/arch/repository.key
sudo pacman-key --add keikaku.gpg
sudo pacman-key --lsign-key 'OWNER@noreply.repos.bangmarcel.art'
sudo pacman -Syu keikaku
```

```bash
sudo curl -fsSLo /etc/apt/keyrings/keikaku.asc https://repos.bangmarcel.art/api/packages/OWNER/debian/repository.key
echo "deb [signed-by=/etc/apt/keyrings/keikaku.asc] https://repos.bangmarcel.art/api/packages/OWNER/debian stable main" | sudo tee /etc/apt/sources.list.d/keikaku.list
sudo apt update && sudo apt install keikaku
```

Say that Windows and macOS warn at the first start because the builds are not signed, and how to open the app anyway.

## Tests

| Check | Expected |
|---|---|
| `desktop-file-validate packaging/linux/*.desktop` | No output |
| `keikaku --version` | `keikaku 0.1.0`, and no window |
| Start the workflow by hand | The two Linux packages, the zip and the disk image as artifacts, and nothing published |
| Install both Linux packages from the artifacts in fresh containers | `keikaku --version` works, and `ldd /usr/bin/keikaku` finds every library |
| Install the Arch package on the owner's computer | It appears in the application menu with its icon, opens files, and shows the file dialogs |
| Run `publish.sh` twice for a trial version, then delete that version in Forgejo | The second run changes nothing and succeeds |

The first upload and the first tag are public. Ask the owner before each of them.

## Done when

- One tag gives four working ways to install, and the `check` job proves two of them.
- `pacman -Syu` and `apt upgrade` move an installed older version to a new one.
- The owner has started the Windows and macOS builds once. If they cannot, say that these are untested.
