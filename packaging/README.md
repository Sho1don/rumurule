# Packaging

Files here are installed by the `rumurule` package; the development flow uses
`scripts/` instead.

## Installed layout

| Path | What it is |
| --- | --- |
| `/usr/bin/rumurule` | The Tauri app. The UI is embedded at compile time. |
| `/usr/lib/rumurule/rumurule-helper` | Privileged helper, started through polkit. |
| `/usr/lib/rumurule/xray` | Pinned Xray core. |
| `/usr/share/polkit-1/actions/slop.rumurule.tunnel.policy` | The one action the helper may run under. |
| `/usr/share/applications/slop.rumurule.desktop` | Menu entry, `StartupWMClass=slop.rumurule`. |
| `/usr/share/icons/hicolor/*/apps/slop.rumurule.png` | Icon set, generated from `src-tauri/icons/icon.png`. |
| `/usr/share/licenses/rumurule/` | `LICENSE`, `NOTICE` and the bundled Xray `Xray-MPL-2.0.txt`. |

User data stays in `$XDG_CONFIG_HOME/slop.rumurule` (`profiles.json`,
`settings.json`) and `$XDG_DATA_HOME/slop.rumurule` (a core downloaded by
`scripts/fetch-xray.sh`). Packaging never touches either, so installing or
updating the package keeps servers, subscriptions and the device id.

## Core resolution

Proxy mode looks for Xray in this order:

1. `RUMURULE_XRAY` if set;
2. `$XDG_DATA_HOME/slop.rumurule/bin/xray` (what `scripts/fetch-xray.sh` installs);
3. `/usr/lib/rumurule/xray` (what the package installs);
4. `xray` on `PATH`.

TUN runs the core as root through the helper, so it only accepts a root-owned,
non-writable binary: `RUMURULE_XRAY` if it passes that check, then
`/usr/lib/rumurule/xray`, then a root-owned `xray` on `PATH`. A user-local copy
downloaded by `scripts/fetch-xray.sh` works in proxy mode; the package core is
used for TUN.

## Building the Arch package

```sh
cd packaging
makepkg -si
```

The PKGBUILD clones the release tag in `_tag` (matching `pkgver`; for the
`1.0.1-pre` pre-release the tag is `v1.0.1-pre` and `pkgver` is `1.0.1pre`,
because Arch `pkgver` cannot contain a hyphen) and downloads the pinned Xray
archive, whose checksum it verifies. To package a local commit before it is
tagged, build from a checkout with `cargo build --release` or use
`packaging/build-deb.sh`.

The package opts out of makepkg's LTO for a reason noted in `PKGBUILD`; do not
turn it back on without checking that the link still succeeds. `.SRCINFO` is
tracked for the AUR upload; regenerate it after recipe changes with
`makepkg --printsrcinfo > .SRCINFO`.

## Building the Debian package

`packaging/build-deb.sh` builds `rumurule_<version>-<rel>_<arch>.deb` from the
current checkout and the same pinned Xray archive, with the Xray license under
`/usr/share/doc/rumurule/Xray-MPL-2.0.txt`. A Cargo pre-release version such as
`1.0.1-pre` keeps that filename (`rumurule_1.0.1-pre-1_amd64.deb`) while the
package metadata uses Debian's `~` marker (`1.0.1~pre-1`), so the final
`1.0.1-1` package upgrades over it. Build on Debian 12+ or Ubuntu 23.10+, or in
a matching container, so the binary links against a glibc that is available on
the oldest supported release:

```sh
cd /path/to/RumuRule
packaging/build-deb.sh
```

The script needs `cargo`, `dpkg-deb`, `unzip` and either `packaging/Xray.zip`
(verified against the pinned checksum) or `curl` to download it. Set
`OUT=/path/file.deb` to choose the output path.

Both the Arch and Debian packages install the GUI, helper and polkit action as
one unit, so a package update replaces them together. When running a
development build from `target/release`, the GUI is still talking to the
installed `/usr/lib/rumurule/rumurule-helper`; run
`sudo ./scripts/install-helper.sh` after rebuilding the helper. The two sides
also accept each other's stop-file and config shapes, so a package upgrade
while an old process is running cannot leave the tunnel impossible to stop.

## Notes

- `slop.rumurule` is a two-part application id. AppStream wants a reverse-DNS
  id of at least three parts, so no `metainfo.xml` ships yet; a software-center
  listing would need the id to change, and `sho1don.slop.RumuRule` is the
  intended replacement when that happens. Changing it moves the config
  directories, so it waits for a release that needs it (Flatpak or a distro
  repository) and comes with a migration of `~/.config/slop.rumurule`.
- The helper's own "set up without password" step writes
  `/etc/polkit-1/rules.d/50-rumurule.rules` for the current uid. It rewrites the
  helper and policy that the package already installed with identical content,
  so a package update never fights with it.
