# RumuRule - project status

Last updated: 2026-12-19. Scope: Linux-first Xray desktop client (proxy and TUN
modes). macOS and Windows are out of scope; the Android client lives in
[Sho1don/rumurule-mobile](https://github.com/Sho1don/rumurule-mobile).

> Snapshot of what works today and what is still missing. Percentages are
> rough estimates, not a substitute for the milestone list below.

## Overall

| Scope | Done | Meaning |
| --- | ---: | --- |
| Linux client (proxy + TUN) | **~99%** | Daily-usable and packaged: import, connect, system proxy, ping, UI, tray, system-wide TUN with a validated root helper |
| Packaging | **~95%** | Arch PKGBUILD and tracked Debian build script, pinned Xray core and MPL-2.0 license text; AUR upload pending |
| Full roadmap | **~75%** | Adds the AUR upload, zapret and the Windows port |

## Modules

| Area | Status | Notes |
| --- | --- | --- |
| Core architecture and build | Complete | Rust workspace with four members: `crates/core`, `src-tauri`, `helper`, plus the UI in `ui/` |
| Share-link import | Complete | `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://`/`hy2://` (QUIC, salamander, cert pin) |
| Subscriptions and HWID | Complete | Link lists (plain/base64), JSON configs normalized to fixed loopback inbounds, `profile-title` groups, panel errors, stable device id |
| Storage and server list | Complete | Atomic `profiles.json`, groups, collapse, rename, pin, refresh; `0700` config directory and `0600` credential files |
| Xray sidecar and connection | Complete | Config validation, `xray run -test`, lifecycle, log streaming, orphan cleanup, proxy and TUN modes; reconnect restores the previous system proxy on failure |
| System proxy | Complete | KDE + GNOME, snapshot validation, restore after crash or failed reconnect |
| Latency probes | Complete | Proxy GET, TCP, ICMP; Hysteria skips TCP/proxy probes and shows `udp`, ICMP still works; `default` / `double` / `keep-alive`; custom test URL |
| Server health check | Complete | One probe per server through the tunnel, ignoring split rules so bypassed destinations cannot mask dead servers; overlay, ✓ / ? / ✗ marks with reasons, results persist across webview rebuilds |
| Status tab | Complete | Connect/Disconnect, current server, live session timer |
| Settings UI | Complete | HWID, tunnel mode and TUN status, system proxy, split tunneling, ping options, core version |
| Split tunneling | Mostly | Domains, IPs, CIDR and `geosite:`/`geoip:` matchers in Bypass or Only mode, applied to the next connection; Only mode owns the routing table so existing catch-all rules cannot tunnel unlisted traffic; per-app rules still missing |
| Tray icon | Complete | Session state, Open/Disconnect/Quit; closing the window frees the webview, tray rebuilds it with remembered state |
| Material You / KDE theme | Complete | Accent-derived palette, live light/dark switch from `kdeglobals` |
| Adaptive layout | Mostly | Down to 360×480; desktop window only |
| Motion and animations | Partial | Low-FPS fallback works; rare one-frame flicker in menu/slide still open |
| TUN mode and privileged helper | Complete | `rumurule-helper` + polkit action; accepts only a root-owned Xray core, fixed `rumurule0` interface, fixed inbounds/settings and safe config sections; stop file derived from uid; watchdog, session fuse; helper ships in the package |
| Zapret tab and system tunneling | Not started | Deliberate backlog, separate tab |
| Packaging | Mostly | Arch PKGBUILD with per-architecture Rust flags, Debian build script, desktop entry, icons, polkit action, pinned Xray core and license; AUR upload pending |
| Windows support | Not started | Linux code paths only |
| Documentation and licensing | Complete | README with Russian translation, `docs/tun.md`, screenshots/recording, AGPL-3.0-only `LICENSE`, `NOTICE`, bundled Xray MPL-2.0 text |
| Automated tests | Mostly | 102 tests: 75 core (74 unit + 1 integration), 18 app and 9 helper; no UI or live TUN integration tests; no CI |

## What is already proven live

- Real subscription imported and grouped by title.
- Traffic passes through Xray with the local SOCKS5/HTTP endpoints.
- KDE and GNOME system proxy applied and restored, including after a kill.
- TCP, ICMP and proxy latency measured on real servers.
- TUN mode: `rumurule0` up, default IPv4/IPv6 routes, `resolvectl` pointed at
  the tunnel, traffic egressing from the server address, clean teardown.
- TUN and local SOCKS/HTTP endpoints at the same time; system proxy can stay on.
- Session fuse: a dead TUN session removes the interface and reports itself;
  the GUI supervisor restores the system proxy and shows a notice.
- A local Hysteria 2 server reached through Xray 26.11.9 over QUIC; a real
  Hysteria node held a full TUN session with a clean teardown.
- Status-area icon via libayatana-appindicator, registered by KDE.
- Arch package installed on a clean host with `pacman -U`; Debian package
  layout built and installed from the release asset.
- Release `v1.0.0` and pre-release `v1.0.1-pre` published on GitHub for desktop;
  `v1.0.1` published for mobile.

## Known issues and gaps

1. **No hard kill switch.** When the tunnel dies the session stops and the
   machine falls back to the physical link instead of blocking plain traffic.
2. **Animation flicker.** The menu/slide animation briefly disappears and
   replays for one frame; low-FPS fallback is in place, root cause not fixed.
3. **AUR is not published.** `PKGBUILD` and its `.SRCINFO` are tracked and the
   recipe builds, but the AUR upload is still pending.
4. **No CI.** Builds and tests are run manually.
5. **No TUN settings UI.** MTU, gateway, IPv6 and DNS takeover are fixed in
   `config::tun_config`.
6. **Per-app split tunneling** is still missing on desktop.
7. **Debian package compatibility.** `packaging/build-deb.sh` must run on
   Debian 12+ / Ubuntu 23.10+ or a matching container so the binary links
   against an older glibc.
8. **Windows is not started.** Porting system proxy and TUN integration is a
   separate milestone.

## Next milestones

| Order | Milestone | Adds |
| ---: | --- | --- |
| 1 | Per-app split tunneling (cgroup v2 + nftables in the helper) | Rules per process, TUN only |
| 2 | TUN polish (kill switch, MTU/DNS settings, reconnect on network change) | Production-grade TUN |
| 3 | Animation fix | Remove the one-frame flicker |
| 4 | CI workflow | Automated tests and package build checks |
| 5 | Windows port | System proxy + TUN for Windows |
| 6 | Zapret tab | DPI bypass and system tunneling (backlog) |
