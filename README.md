<img src="examples/icon.png" width="96" alt="RumuRule">

# RumuRule

[Русский](README_ru.md) | **English**

> Desktop client for Linux that runs Xray either as a local SOCKS5/HTTP proxy or as a system-wide TUN interface.

## Install

Download the package for your distribution from [Releases](https://github.com/Sho1don/rumurule/releases/latest).

The package installs the GUI, the helper, the polkit action and a pinned Xray core under `/usr`.

## Requirements

- Rust 1.99+
- WebKitGTK 4.1, GTK 3, libappindicator
- Xray-core 26.11 or newer (the TUN inbound is built in)
- polkit with `pkexec` for TUN mode
- systemd-resolved with `resolvectl` if the tunnel should own system DNS

## Running

```sh
./scripts/fetch-xray.sh                          # pinned core, or: sudo pacman -S xray
cargo run --manifest-path src-tauri/Cargo.toml
```

Packages install the same layout into `/usr/bin`, `/usr/lib/rumurule` and `/usr/share`; see [`packaging/README.md`](packaging/README.md). Update the GUI and helper as one package. When running a development build from `target/release`, the GUI still calls the installed system helper; rebuild and run `sudo ./scripts/install-helper.sh` after changing the helper.

## Servers

- Paste a `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://` or `hy2://` link, or a subscription URL. Subscriptions may return a link list (plain or base64) or a JSON array of ready-made Xray configs; both are imported and normalized to the client's fixed loopback ports.
- A panel's `profile-title` header becomes the group name. Links that are not part of a subscription stay under **Saved servers**.
- Each subscription header collapses its list, shows the server count and has its own latency and refresh buttons. Its `⋯` menu offers test, refresh, rename and remove; a server's menu offers test, rename, pin and remove.
- **Settings -> Server health -> Check all** probes every server through the tunnel behind a dimmed overlay and lands on Servers, then marks each row: ✓ works, ? slow or answered on the second try, ✗ dead. Hover a mark for the reason. The probe ignores split rules so a bypassed test destination cannot make a dead server look alive.
- Each row shows a latency probe. **Settings -> Ping** picks the method: an HTTP GET through the server, a direct TCP handshake, or system ICMP. The proxy probe starts a throwaway Xray instance and supports `default`, `double` and `keep-alive` modes plus a custom test URL. Hysteria is UDP-based, so TCP and proxy probes show `udp`; ICMP still works.
- Subscription requests carry a stable device id (HWID) by default, because some panels bind a subscription to one device. Toggle it or press **Reset** in **About**.
- Saved servers live in `~/.config/slop.rumurule/profiles.json`, settings in `settings.json`.

## Status tab

![Status tab](examples/status.png)

The first tab is the connection itself: the current server, a live session timer and one Connect/Disconnect button for the server picked in **Servers**. Clicking a row only selects it; a running session moves to the chosen server right away.

![Connecting](examples/session.gif)

A higher quality clip of the same session is in [`examples/session.mp4`](examples/session.mp4).

## System proxy

**System proxy** is on by default. While a server is connected, the app writes the local endpoints to the desktop settings and restores the previous values on disconnect: `[Proxy Settings]` in `~/.config/kioslaverc` for KDE, and `org.gnome.system.proxy` through `gsettings` for GNOME/GTK.

The old configuration is saved in `~/.config/slop.rumurule/proxy/` before the first change, and put back on the next start if the app was killed while connected. Apps pick the change up on the next request; restart a browser that keeps its own proxy settings.

## TUN mode

**Settings -> Tunnel -> TUN** routes every application through the server. Xray creates the `rumurule0` interface, installs the default routes and points system DNS at the tunnel. The local SOCKS5/HTTP endpoints stay available next to it, so the TUN, the system proxy, or both can be used at once.

TUN needs `CAP_NET_ADMIN`, which the GUI does not have. The **rumurule-helper** binary does the privileged part and is started through `pkexec`; polkit shows one prompt for the `slop.rumurule.tunnel` action.

Development install:

```sh
./scripts/fetch-xray.sh
cargo build --release -p rumurule-helper
sudo ./scripts/install-helper.sh
```

The script installs the helper and polkit action and, when no system core is present, copies the fetched Xray core to `/usr/lib/rumurule/xray`. TUN only runs a root-owned core, so a user-local copy under `~/.local/share` is used in proxy mode only.

How the helper owns the tunnel, resolves outbound domains and handles FakeDNS, MTU and shutdown is described in [`docs/tun.md`](docs/tun.md).

## Split tunneling

**Settings -> Split tunneling** takes a list of domains, IP addresses and CIDR subnets, one per line, and applies it to the next connection:

- **Bypass** sends the listed destinations around the tunnel, for example a bank, a local printer or `192.168.0.0/16`.
- **Only** does the inverse: the listed destinations use the tunnel and everything else leaves through the physical link.

The list becomes Xray routing rules, so it works in both proxy and TUN mode. Private ranges and loopback already skip the tunnel; a TUN session also keeps port 53 on the tunnel resolver. `full:`, `domain:`, `regexp:`, `geosite:` and `geoip:` prefixes are native matchers, and the package installs `geosite.dat` and `geoip.dat` next to the core, so `geosite:category-ru`, `geoip:ru` and `geoip:private` work out of the box. The **Russia direct** and **Private networks** buttons fill those in for you.

## Privacy

The status tab and the server list hide IP endpoints by default: they show the label, protocol and transport only. **Settings -> Show server addresses** reveals the `server:port` details everywhere.

![Show server addresses](examples/privacy.png)

## Architecture

RumuRule is a Rust workspace in four parts: `crates/core` holds link parsing, Xray config building, subscriptions and storage, with no Tauri dependency, so it can be tested on its own and shared with the Android client in [Sho1don/rumurule-mobile](https://github.com/Sho1don/rumurule-mobile); `src-tauri` is the thin bridge to the interface: commands, the Xray process, the system proxy, TUN and the tray; `ui` is plain ES modules over the DOM, with no framework; `helper` is the small root process for TUN.

The desktop TUN path runs `helper` through `pkexec`, so the window never runs as root. The helper only accepts a root-owned Xray core, one fixed interface and the exact config shape generated by the app; the Android VPN client lives in its own repository.

## Data

Servers, subscriptions and settings live under `$XDG_CONFIG_HOME/slop.rumurule`: `profiles.json`, `settings.json` and the generated `xray.json` / `xray-tun.json`. The directory is kept at `0700` and files carrying credentials at `0600`.

The store and settings are JSON on purpose: the data is small, every change writes a temporary file and renames it, so a crash cannot leave a half-written file, and a subscription can be copied or restored by hand. A database enters when history does - pings, health checks, logs - and that is a later step, not a reason to add one now.

## API and external services

A subscription request carries HWID headers (`x-hwid`, `x-device-os`, `x-device-model`, `x-ver-app`) because some panels bind a subscription to one device; the id can be switched off or reset in **About**.

The panel may answer with a plain or base64 link list, a JSON array of ready-made Xray configs, or an error message repeated for every server, and all three are handled. Headers such as `profile-title`, `subscription-userinfo` and `sub-info-*` provide the group name, traffic, expiry and the provider's block.

The desktop update check reads the GitHub Releases API of [Sho1don/rumurule](https://github.com/Sho1don/rumurule) and offers only stable releases as updates; a pre-release build still sees the next stable release when it is published. The Android client checks its own repository, [Sho1don/rumurule-mobile](https://github.com/Sho1don/rumurule-mobile).

## Home network

A commercial VPN server cannot open your home LAN: it has no route there. To reach a server at home, run Xray on the home router or a small machine, give that host a route into the local network, and add it as a normal server in RumuRule.

Then pick **Only** under **Split tunneling** and apply the **Private networks** preset: only `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16` and the other private ranges go through the tunnel, everything else keeps the normal route. That is the whole setup - one server entry and one preset.

If the home server has a public address instead, the opposite works too: add the home subnet to **Bypass**, so traffic to it skips the tunnel while everything else uses the VPN.

## Xray lookup order

Proxy mode looks for Xray in this order:

1. `RUMURULE_XRAY` environment variable
2. `$XDG_DATA_HOME/slop.rumurule/bin/xray`
3. `/usr/lib/rumurule/xray`
4. `xray` from `PATH`

TUN runs Xray as root and only accepts a root-owned, non-writable binary: `RUMURULE_XRAY` if it passes that check, then `/usr/lib/rumurule/xray`, then a root-owned `xray` from `PATH`. The user-local copy installed by `scripts/fetch-xray.sh` is for proxy mode; packages provide the root-owned core for TUN.

## Debugging

```sh
cargo run -p rumurule-core --example dump_config -- 'vless://...'   # generated config
cargo run -p rumurule-core --example fetch_sub -- https://example.com/sub
```

## Layout

- `crates/core/` – protocol, config and storage logic, no Tauri dependency, unit tested.
- `src-tauri/` – thin Tauri bridge: commands, system proxy, Xray sidecar, TUN session, KDE theme.
- `ui/` – frontend: ES modules in `js/`, styles in `css/`.
- `helper/` – the small root process that owns Xray in TUN mode.
- `packaging/` – PKGBUILD, Debian build script, `.desktop`, polkit action, icons and the bundled Xray license.
- `scripts/` – `fetch-xray.sh`, `install-helper.sh`, `tun-test.sh`.

## License

GNU Affero General Public License v3.0 only. See [LICENSE](LICENSE) and [NOTICE](NOTICE). Packages also ship the Xray core license text (`Xray-MPL-2.0.txt`). If you run a modified version as a network service, section 13 requires you to offer its source code to the users of that service.
