#!/bin/sh
# Install the privileged TUN helper and its polkit action. Run as root.
#
#   ./scripts/install-helper.sh [path/to/rumurule-helper]
#
# Packages install the same two files; this script is for development builds.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
binary=${1:-"$root/target/release/rumurule-helper"}

if [ ! -x "$binary" ]; then
    echo "missing $binary" >&2
    echo "build it first: cargo build --release -p rumurule-helper" >&2
    exit 1
fi

install -Dm755 "$binary" /usr/lib/rumurule/rumurule-helper
install -Dm644 \
    "$root/packaging/slop.rumurule.tunnel.policy" \
    /usr/share/polkit-1/actions/slop.rumurule.tunnel.policy

# TUN executes Xray as root and the helper only accepts a root-owned core.
if [ ! -x /usr/lib/rumurule/xray ]; then
    if [ -n "${RUMURULE_XRAY:-}" ]; then
        xray_source=$RUMURULE_XRAY
    else
        user_home=${HOME:-/root}
        if [ -n "${SUDO_USER:-}" ]; then
            user_home=$(getent passwd "$SUDO_USER" | cut -d: -f6)
        fi
        xray_source="${XDG_DATA_HOME:-$user_home/.local/share}/slop.rumurule/bin/xray"
    fi
    if [ -x "$xray_source" ]; then
        install -Dm755 "$xray_source" /usr/lib/rumurule/xray
        for asset in geosite.dat geoip.dat; do
            source_asset="$(dirname "$xray_source")/$asset"
            if [ -f "$source_asset" ]; then
                install -Dm644 "$source_asset" "/usr/lib/rumurule/$asset"
            fi
        done
        echo "installed /usr/lib/rumurule/xray"
    else
        echo "note: no root-owned Xray core installed; TUN needs one at /usr/lib/rumurule/xray" >&2
    fi
fi

echo "installed /usr/lib/rumurule/rumurule-helper"
echo "installed /usr/share/polkit-1/actions/slop.rumurule.tunnel.policy"
echo "remove the files to undo; TUN mode also works through pkexec without them"
