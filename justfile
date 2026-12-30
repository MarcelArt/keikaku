build:
    @cargo build --release

# Makes icon.png and the Windows icon from packaging/icon.svg. Needs rsvg-convert and ImageMagick.
icons:
    #!/usr/bin/env bash
    set -euo pipefail
    folder=$(mktemp -d)
    trap 'rm -r "$folder"' EXIT
    pictures=()
    for size in 256 128 64 48 32 24 16; do
        rsvg-convert -w "$size" -h "$size" packaging/icon.svg -o "$folder/$size.png"
        pictures+=("$folder/$size.png")
    done
    magick "${pictures[@]}" assets/windows/keikaku.ico
    rsvg-convert -w 1024 -h 1024 packaging/icon.svg -o packaging/icon.png

# Releases a version, e.g. `just release 0.2.0`: sets it in Cargo.toml, commits, tags and pushes.
# The pushed tag starts the release workflow, which builds and publishes every platform.
release version:
    #!/usr/bin/env bash
    set -euo pipefail
    [[ "{{version}}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "The version must look like 1.2.3."; exit 1; }
    [[ -z "$(git status --porcelain)" ]] || { echo "Commit or stash your changes first."; exit 1; }
    [[ "$(git branch --show-current)" == master ]] || { echo "Releases are made from master."; exit 1; }
    git rev-parse -q --verify "refs/tags/v{{version}}" > /dev/null && { echo "v{{version}} already exists."; exit 1; }
    cargo test
    sed -i '0,/^version = ".*"/s//version = "{{version}}"/' Cargo.toml
    cargo check --quiet
    # The first release has the version that Cargo.toml already names.
    git diff --quiet || git commit --quiet -am "chore: release {{version}}"
    git tag -a "v{{version}}" -m "Keikaku {{version}}"
    git push --atomic origin master "v{{version}}"
    echo "Released v{{version}}. The builds appear under Releases on GitHub when the workflow finishes."
