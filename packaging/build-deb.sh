#!/bin/sh
# Build a Debian package from this checkout. Run on Debian 12+ / Ubuntu 23.10+
# (or inside a matching container) so the binary works on older glibc releases.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [ -z "$version" ]; then
    echo "cannot read the workspace version from Cargo.toml" >&2
    exit 1
fi
# Debian sorts a hyphen as a package revision, so a Cargo pre-release version
# like 1.0.1-pre uses upstream 1.0.1~pre in the package metadata. The file
# name keeps the Cargo version, which is safe for release uploads.
deb_version=$(printf '%s' "$version" | sed 's/-/~/; s/-/./g')
pkgrel=${PKGREL:-1}

case "$(uname -m)" in
    x86_64)
        arch=amd64
        xray_asset=Xray-linux-64.zip
        xray_sha=b651f7e1d9966ee2c1b1ee1bf8b52c72771824d3065dce96bbc8bcc19ed95f82
        ;;
    aarch64|arm64)
        arch=arm64
        xray_asset=Xray-linux-arm64-v8a.zip
        xray_sha=64ed6858982a7f5eb85d88b811089063bd4f17561f4c8f44e0f1dc8e6f6430be
        ;;
    *)
        echo "unsupported architecture: $(uname -m)" >&2
        exit 1
        ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM

xray_zip=${RUMURULE_XRAY_ZIP:-"$root/packaging/Xray.zip"}
if [ -f "$xray_zip" ]; then
    cp "$xray_zip" "$work/xray.zip"
else
    curl -fsSL -o "$work/xray.zip" \
        "https://github.com/XTLS/Xray-core/releases/download/v26.11.9/${xray_asset}"
fi
actual=$(sha256sum "$work/xray.zip" | cut -d' ' -f1)
if [ "$actual" != "$xray_sha" ]; then
    echo "xray checksum mismatch: expected ${xray_sha}, got ${actual}" >&2
    exit 1
fi
unzip -oq "$work/xray.zip" xray geosite.dat geoip.dat LICENSE -d "$work/xray"

# Generic flags keep the binary runnable on CPUs without AVX-512.
RUSTFLAGS="-C opt-level=3" CFLAGS="-O2" CXXFLAGS="-O2" \
    cargo build --release --locked

pkg="$work/pkg"
mkdir -p \
    "$pkg/DEBIAN" \
    "$pkg/usr/bin" \
    "$pkg/usr/lib/rumurule" \
    "$pkg/usr/share/applications" \
    "$pkg/usr/share/polkit-1/actions" \
    "$pkg/usr/share/doc/rumurule"

install -m755 target/release/rumurule "$pkg/usr/bin/rumurule"
install -m755 target/release/rumurule-helper "$pkg/usr/lib/rumurule/rumurule-helper"
install -m755 "$work/xray/xray" "$pkg/usr/lib/rumurule/xray"
install -m644 "$work/xray/geosite.dat" "$pkg/usr/lib/rumurule/geosite.dat"
install -m644 "$work/xray/geoip.dat" "$pkg/usr/lib/rumurule/geoip.dat"
install -m644 packaging/slop.rumurule.tunnel.policy \
    "$pkg/usr/share/polkit-1/actions/slop.rumurule.tunnel.policy"
install -m644 packaging/slop.rumurule.desktop \
    "$pkg/usr/share/applications/slop.rumurule.desktop"

for size in 16 24 32 48 64 128 256 512; do
    install -Dm644 "packaging/icons/hicolor/${size}x${size}/apps/slop.rumurule.png" \
        "$pkg/usr/share/icons/hicolor/${size}x${size}/apps/slop.rumurule.png"
done

install -m644 LICENSE "$pkg/usr/share/doc/rumurule/copyright"
install -m644 NOTICE "$pkg/usr/share/doc/rumurule/NOTICE"
install -m644 packaging/licenses/Xray-MPL-2.0.txt \
    "$pkg/usr/share/doc/rumurule/Xray-MPL-2.0.txt"

installed_size=$(du -sk "$pkg" | cut -f1)
cat > "$pkg/DEBIAN/control" <<CONTROL
Package: rumurule
Version: ${deb_version}-${pkgrel}
Section: net
Priority: optional
Architecture: ${arch}
Maintainer: Sholdon <110736138+Sho1don@users.noreply.github.com>
Installed-Size: ${installed_size}
Depends: libgtk-3-0, libwebkit2gtk-4.1-0, libayatana-appindicator3-1, iproute2, pkexec | policykit-1
Homepage: https://github.com/Sho1don/RumuRule
Description: Xray VPN client with TUN and a local SOCKS/HTTP proxy
 RumuRule runs the bundled Xray core as a local SOCKS5/HTTP proxy or as
 a system-wide TUN interface. The window follows the Material You color
 scheme of the desktop.
CONTROL
chmod 644 "$pkg/DEBIAN/control"

(cd "$pkg" && find usr -type f | LC_ALL=C sort | xargs md5sum > DEBIAN/md5sums)
chmod 644 "$pkg/DEBIAN/md5sums"

out=${OUT:-"$root/packaging/rumurule_${version}-${pkgrel}_${arch}.deb"}
mkdir -p "$(dirname -- "$out")"
dpkg-deb --build --root-owner-group "$pkg" "$out"
sha256sum "$out" > "$out.sha256"
echo "built $out"
