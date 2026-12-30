#!/usr/bin/env bash
# Uploads dist/*.pkg.tar.zst and dist/*.deb to Forgejo. Safe to run again for the same version.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${FORGEJO_OWNER:?}" "${FORGEJO_TOKEN:?}"
packages="https://repos.bangmarcel.art/api/packages/$FORGEJO_OWNER"

upload() { # file, address
    local status
    # The token goes in through a config on standard input, so that it is not in the process list.
    status=$(printf 'user = "%s:%s"\n' "$FORGEJO_OWNER" "$FORGEJO_TOKEN" |
        curl --config - --silent --show-error --output /dev/stderr --write-out '%{http_code}' --upload-file "$1" "$2")
    echo >&2 # Forgejo's answer ends without a line break.
    case $status in
        201) echo "Published $1" ;;
        409) echo "$1 is already published" ;;
        *) echo "Uploading $1 failed with status $status" >&2; exit 1 ;;
    esac
}

upload dist/*.pkg.tar.zst "$packages/arch/apps"
upload dist/*.deb "$packages/debian/pool/stable/main/upload"
