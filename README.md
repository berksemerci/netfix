<div align="center">

<img src="assets/logo.svg" alt="Asbrun logo" width="128" height="128">

# Asbrun

**Your network, understood and fixed.**

A fast, native network management utility for Windows, macOS and Linux:
find out what's wrong with your connection and fix it, switch DNS providers,
manage the system proxy and find the clearest Wi-Fi channel for your router.

*Asbrun was called NetFix before version 0.8.0.*

[![Latest release](https://img.shields.io/github/v/release/berksemerci/netfix?label=release&color=5B8CFF)](https://github.com/berksemerci/netfix/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/berksemerci/netfix/build.yml?branch=main&label=build)](https://github.com/berksemerci/netfix/actions/workflows/build.yml)
[![Downloads](https://img.shields.io/github/downloads/berksemerci/netfix/total?color=3DD68C)](https://github.com/berksemerci/netfix/releases)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-informational)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
![Rust](https://img.shields.io/badge/made%20with-Rust-orange?logo=rust)
![Languages](https://img.shields.io/badge/languages-English%20%7C%20T%C3%BCrk%C3%A7e-lightgrey)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/berksemerci)

[**Download**](https://github.com/berksemerci/netfix/releases/latest) ·
[Features](#features) ·
[Screenshots](#screenshots) ·
[Command line](#command-line) ·
[Build from source](#building-from-source)

</div>

---

## Features

| | |
|---|---|
| 🩺 **Smart repair** | Checks internet access, DNS lookups, websites, the proxy and your DNS settings, then offers the fix for each problem it finds. |
| ⚡ **Quick fix** | Flushes the DNS cache and renews your IP address with one click. This solves most "connected but no internet" problems. |
| 📄 **Network report** | Interfaces, IP addresses, gateway, DNS servers and proxy settings as text, ready to copy into a support ticket. |
| 🌐 **DNS switcher** | Switch between Automatic (DHCP), **Google DNS** (8.8.8.8), **Cloudflare DNS** (1.1.1.1) and **OpenDNS** (208.67.222.222). The DNS cache is flushed after every change. |
| 🛟 **Backup & restore** | Before its first change, Asbrun saves your original DNS and proxy settings. One click under **Configure › Profiles** restores them, even custom company DNS. |
| 🔌 **System proxy** | Set or remove a system-wide HTTP/HTTPS proxy with a bypass list. Input is validated before anything changes. |
| 📶 **Wi-Fi channel advisor** | Scans nearby networks, scores every channel by interference and tells you which channel to set on your router. |
| 🏁 **DNS benchmark** | Times your current DNS server against Google, Cloudflare and OpenDNS from where you are, and offers to switch only when the gain is clear. |
| 🚀 **Speed test** | Download, upload, latency, jitter and latency under load, measured on Cloudflare's network with the method of Cloudflare's open-source speed test, plus ratings for video streaming, online gaming and video calls. With saved history on, a History tab compares Ethernet and Wi-Fi over 30 days and finds the slowest time of day. Runs only when you start it; the results aren't sent anywhere. |
| 🏓 **Ping & traceroute** | Delay, jitter and lost packets to any host (IPv4 or IPv6), and every router on the way there, explained in plain words. |
| 🕵️ **Privacy check** | Spots DNS or IPv6 going around your VPN, and shows who can see your lookups, encrypted DNS and proxy. Checked on this computer; nothing is sent. |
| 🧱 **Firewall** | Whether the firewall is on for the network in use, per profile, and which apps it lets in, merged per app. Turn an app's incoming connections off and back on (Windows, macOS), after a confirmation; the system's own rules are never touched. |
| 🧭 **Apps & connections** | Which apps have connections open, to which address and port (internet or local network), and which apps wait for connections. Read-only, no lookups. |
| 📊 **Usage** | Download and upload per day or hour and per adapter. Off until you turn it on; then saved on this computer only, for 90 days. |
| 🗂️ **History** | Past checks and repairs grouped by day, each with its full report. Saved only when you turn on history. |
| 📈 **Live monitor** | Download and upload speed per adapter, a 60-second graph, peak and total. Kept in memory only, nothing is saved. |
| 🔌 **Ethernet check** | Link speed, duplex and error counters, with a 10-second watch, and plain advice when a cable is likely to blame. |
| 🏠 **Local devices** | The devices your computer has seen on your network, with names from your router and private-MAC hints. No network scan. |
| 📝 **Hosts file** | Add, turn off or remove hosts entries, with an original copy saved first. Comments and unknown lines are kept exactly as they are. |
| 🧩 **Adapters** | Every network adapter with its status, speed, MAC address, MTU, IPv4/IPv6 addresses, gateway, DHCP lease and DNS servers. |
| 📡 **Overview** | DNS, proxy and adapters at a glance, with the quick actions one click away. |
| 📋 **Activity log** | The full output of every system command, ready to copy. |
| 🌍 **English & Türkçe** | English by default. Switch the language under **Settings** and Asbrun remembers your choice. |
| 🖥️ **Native** | A single executable with no runtime to install, drawn on the GPU. Light, dark or system theme, chosen under **Settings**, with your system's fonts. |
| ⌨️ **CLI included** | The `asbrun` command does the same operations for scripts and remote sessions. |
| 🔒 **Private by design** | Everything runs on your computer. There's no account, telemetry or update ping, and Asbrun never contacts a server on its own. |

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/overview.png" alt="Overview page"></td>
    <td width="50%"><img src="docs/screenshots/speed.png" alt="Speed test results"></td>
  </tr>
  <tr>
    <td align="center"><b>Overview</b>: status, smart repair and quick actions</td>
    <td align="center"><b>Speed test</b>: download, upload, latency and ratings</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/wifi.png" alt="Wi-Fi channel advisor"></td>
    <td width="50%"><img src="docs/screenshots/ping.png" alt="Ping results"></td>
  </tr>
  <tr>
    <td align="center"><b>Wi-Fi</b>: channel scores and recommendation</td>
    <td align="center"><b>Ping and traceroute</b>: every reply, explained</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/apps.png" alt="Apps and connections"></td>
    <td width="50%"><img src="docs/screenshots/usage.png" alt="Usage page"></td>
  </tr>
  <tr>
    <td align="center"><b>Apps and connections</b>: who connects where</td>
    <td align="center"><b>Usage</b>: data per day and adapter (opt-in)</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/dns.png" alt="DNS server page"></td>
    <td width="50%"><img src="docs/screenshots/light.png" alt="Privacy check in the light theme, in Turkish"></td>
  </tr>
  <tr>
    <td align="center"><b>DNS</b>: one-click provider switch</td>
    <td align="center"><b>Privacy check</b>, light theme in Turkish</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/settings.png" alt="Settings page"></td>
    <td width="50%"><img src="docs/screenshots/about.png" alt="About and licenses page"></td>
  </tr>
  <tr>
    <td align="center"><b>Settings</b>: theme, language and data</td>
    <td align="center"><b>About</b>: version, privacy and open source components</td>
  </tr>
</table>

## Download

Get the latest version from the [**Releases**](https://github.com/berksemerci/netfix/releases/latest) page.

| Platform | Package | Run |
|---|---|---|
| **Windows** 10/11 (x64) | `asbrun-<version>-windows-x86_64.zip` | Extract the zip and double-click `asbrun-gui.exe`. |
| **macOS** 11+ (Apple Silicon & Intel) | `asbrun-<version>-macos-universal.zip` | Extract the zip and open `Asbrun.app`. |
| **Linux** x64 (glibc 2.35+, X11; on Wayland via XWayland) | `asbrun-<version>-linux-x86_64.tar.gz` | Run `tar xzf asbrun-*.tar.gz`, then `./asbrun-gui`. To add it to the app menu, put `asbrun-gui` on your `PATH` and copy `asbrun.desktop` to `~/.local/share/applications/` and `asbrun.png` to `~/.local/share/icons/hicolor/256x256/apps/`. |

Each release also has a `asbrun-<version>-SHA256SUMS.txt` file. Use it to check that your download is intact: `sha256sum -c asbrun-<version>-SHA256SUMS.txt --ignore-missing`, or `Get-FileHash <file>` in PowerShell.

> [!NOTE]
> The builds are not code-signed yet, so you may see a warning the first time you open them.
>
> - **Windows:** in SmartScreen, choose *More info* → *Run anyway*.
> - **macOS:** right-click `Asbrun.app` → *Open*, or run `xattr -dr com.apple.quarantine Asbrun.app`.

## Administrator rights

Asbrun changes system network settings, so it **always runs with administrator/root rights**.

- **Desktop app:** relaunches itself elevated when needed.
  - **Windows:** a UAC prompt.
  - **macOS:** your administrator password.
  - **Linux:** `pkexec`.

  If you decline, Asbrun explains why it needs the rights and offers to try again.
- **Command line:** exits with code `2` when not elevated. Use an administrator terminal on Windows, or `sudo asbrun …` on macOS and Linux.

Links, such as the *Buy me a coffee* button, always open in your normal user's browser, never with administrator rights.

## Wi-Fi channel advisor

Asbrun scans the access points around you and estimates the interference on every channel:

- **Stronger networks count more.** Their weight grows about 10× for every 10 dB.
- **2.4 GHz overlap is modelled.** A network on channel 7 also disturbs channels 3–11. Only the non-overlapping channels **1, 6 and 11** are recommended.
- **5 GHz neighbours** that use wide channels in the same 80 MHz block are taken into account. Non-DFS channels are preferred.
- **Your own router and mesh nodes are ignored.** These are access points that broadcast your network's name.

You get your current channel's load (Clear / Light / Busy / Congested) and a recommended channel. You'll be told to switch only when another channel is clearly better.

> [!TIP]
> Asbrun can't change your router's settings. Open your router's admin page (often `http://192.168.1.1`, or the address printed on its label) and set the channel under **Wireless › Channel**.

**Scanning requirements**

| Platform | Notes |
|---|---|
| Windows | Recent Windows 11 builds only allow Wi-Fi scanning while **Location** is on: *Settings › Privacy & security › Location*, including *Let desktop apps access your location*. |
| macOS | Without Location permission, network names are hidden but channel data is still used. Newer versions may omit the signal of nearby networks. |
| Linux | Uses NetworkManager (`nmcli`), or `iw` when NetworkManager isn't installed. |

## Command line

```console
$ sudo asbrun wifi
→ Scanning Wi-Fi networks...
=== Wi-Fi networks (11, interface: wlan0) ===
  SSID                               Signal    Ch     Band  Security
* HomeNet                       -48 dBm 100%     6  2.4 GHz  WPA2-Personal
  Superonline_A3F2              -58 dBm  84%     6  2.4 GHz  WPA2-Personal
  …
=== Channel advice ===
• "HomeNet" is on channel 6 (2.4 GHz): Congested, 5 other network(s) overlap it.
• Switch your router to channel 1 (Light, 3 overlapping network(s)) for a stronger, more stable connection.
```

Everything the app does is also a command. Commands that change the hosts file, the firewall or History ask before they do; add `--yes` (`-y`) to skip the question in scripts.

| Command | Description |
|---|---|
| `asbrun flush` | Flush the DNS cache |
| `asbrun renew` | Release and renew the IP address |
| `asbrun all` | Flush DNS + renew IP |
| `asbrun dns google` · `asbrun dns cloudflare` · `asbrun dns opendns` | Switch the DNS provider |
| `asbrun dns-reset` | Set DNS back to automatic (DHCP) |
| `asbrun proxy-set <host> <port> [--bypass "localhost,127.0.0.1"]` | Set the system proxy |
| `asbrun proxy-clear` | Remove the system proxy |
| `asbrun status` | Show the network status |
| `asbrun check [--fix]` | Smart repair: check the connection step by step and suggest fixes; `--fix` offers to run them |
| `asbrun wifi` | Scan Wi-Fi and recommend the clearest channel |
| `asbrun ping <host> [-n 20]` | Ping a host: delay, jitter, lost packets (no admin rights needed) |
| `asbrun speed [--history]` | Measure download, upload and latency with Cloudflare's speed test; uses about 20 MB to 1.3 GB of data (no admin rights needed). `--history` shows saved tests |
| `asbrun dns-bench` | Compare your DNS server with Google, Cloudflare and OpenDNS (no admin rights needed) |
| `asbrun trace <host>` | Show the path (hops) to a host (no admin rights needed) |
| `asbrun privacy` | Check what your DNS, VPN, proxy and IPv6 settings reveal, on this computer only |
| `asbrun firewall` | Whether the firewall is on for the network in use, and which incoming connections it allows |
| `asbrun firewall off <app>` · `asbrun firewall on <app>` | Stop or allow incoming connections to one app (Windows, macOS) |
| `asbrun connections [--listening]` | Apps with open connections and where they connect, or apps waiting for connections |
| `asbrun live` | Download and upload speed of the adapter in use, every second (no admin rights needed) |
| `asbrun ethernet [--watch]` | Check the Ethernet cable: speed, duplex, error counters (no admin rights needed) |
| `asbrun devices` | List devices your computer has seen on the local network (no scan, no admin rights needed) |
| `asbrun hosts` | List the hosts file entries |
| `asbrun hosts add <ip> <name>` · `remove <name>` · `off <name>` · `on <name>` · `restore` | Change the hosts file (an original copy is saved first) |
| `asbrun history` · `history on` · `history off` · `history clear` | Show saved checks and repairs, or turn saving on or off (no admin rights needed) |
| `asbrun usage [--days 7]` | Data per day (or per hour with `--days 1`) and per adapter, from saved history |
| `asbrun adapters [--all]` | List network adapters: addresses, MAC, MTU, gateway, DNS (read-only, no admin rights needed) |
| `asbrun backup` | Show the saved backup of your original DNS/proxy settings |
| `asbrun restore` | Restore the DNS/proxy settings you had before Asbrun changed them |
| `asbrun about` | Version, license and project links (no admin rights needed) |
| `asbrun licenses` | Asbrun's license and all third-party notices (no admin rights needed) |

Add `--lang tr` to any command for Turkish output.

## Privacy & open source

- **No data leaves your computer.** Asbrun has no telemetry, analytics or update check, and makes no network requests in the background. Only the Smart repair checks, when you run them, connect to `1.1.1.1`, `8.8.8.8` and `example.com` to test your connection, ping/traceroute send packets only to the host you choose, the DNS benchmark looks up 10 popular sites at the DNS servers it compares, and the speed test downloads and uploads test data to and from `speed.cloudflare.com` (results aren't sent). Wi-Fi scan results stay in memory. Usage and History are saved only if you turn them on, on your computer only. See the [Privacy Policy](PRIVACY.md).
- **Free and open source** under the [MIT License](LICENSE).
- **Third-party licenses:** every package ships the licenses of all bundled third-party software ([THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)). You can read them in three places:
  - in the app under **About › Open source licenses**;
  - in the `THIRD_PARTY_NOTICES.txt` file inside each package and on the release page;
  - with `asbrun licenses`.
- **CI license check:** on every push, pull request and release, CI regenerates the inventory, runs `cargo deny` and checks the linkage and package contents. It fails on an unknown, invalid or copyleft license, on an unreviewed exception or native build step, and when a package is missing its notices. Each release also comes with an SPDX SBOM. These checks are a safeguard, not a legal guarantee; open questions are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md#items-under-manual-review).

## Language

English is the default. Asbrun picks the language in this order:

1. The `--lang en|tr` option.
2. The `ASBRUN_LANG=en|tr` environment variable.
3. The choice saved under **Settings › Language** in the app:
   - **Windows:** `%APPDATA%\asbrun`
   - **macOS:** `~/Library/Application Support/asbrun`
   - **Linux:** `~/.config/asbrun`

   A `netfix` folder from an older version is moved there on first start.
4. English.

## How it works

Asbrun uses each platform's own tools and APIs. It has no background service and collects no telemetry.

| Action | Windows | macOS | Linux |
|---|---|---|---|
| DNS flush | `ipconfig /flushdns` | `dscacheutil` + `mDNSResponder` | `resolvectl` / nscd / dnsmasq |
| IP renew | `ipconfig /release` + `/renew` | `ipconfig set <dev> DHCP` | `nmcli` / `dhclient` / `dhcpcd` / `networkctl` |
| DNS servers | `netsh interface ipv4` | `networksetup -setdnsservers` | `nmcli` / `resolvectl` / `resolv.conf` |
| Proxy | Registry (WinINet) + `netsh winhttp` | `networksetup` web/secure proxy | `gsettings` + `/etc/profile.d/netfix-proxy.sh` |
| Wi-Fi scan | Native WLAN API (`wlanapi.dll`) | `system_profiler` (`airport` on older macOS) | `nmcli` / `iw` |

## Building from source

You need [Rust](https://rustup.rs) (rustup installs the version pinned in `rust-toolchain.toml`) and Python 3. Build each platform on that platform:

```sh
git clone https://github.com/berksemerci/netfix.git
cd netfix
cargo build --release
```

The output is `target/release/asbrun-gui` (desktop app) and `target/release/asbrun` (CLI).

<details>
<summary><b>Platform notes</b></summary>

- **All platforms:** Python 3 must be on `PATH` (or set `PYTHON3`): the Stylo CSS engine runs a Python script while it builds.
- **Linux:** you may need the X11 development packages, e.g. on Debian/Ubuntu:
  `sudo apt install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libx11-dev libgl1-mesa-dev`.
  Asbrun uses X11 only (Wayland sessions run it through XWayland); see [vendor/README.md](vendor/README.md).
- **Windows (MSVC):** `cargo build --release` is enough.
- **Windows (GNU toolchain):** install MinGW with
  `winget install --id BrechtSanders.WinLibs.POSIX.MSVCRT --exact`, then run `.\build.ps1`.

</details>

<details>
<summary><b>Developer notes</b></summary>

- **Tests:** `cargo test` runs the Wi-Fi scoring and the platform output parsers on any OS.
- **Type-check other platforms from one machine:**

  ```sh
  rustup target add x86_64-unknown-linux-gnu x86_64-apple-darwin
  cargo check --all-targets --target x86_64-unknown-linux-gnu
  cargo check --all-targets --target x86_64-apple-darwin
  ```

- **Debug-only environment variables** (release builds ignore them):
  - `ASBRUN_DEV_PREVIEW=1`: open the UI without elevating. Operations will fail.
  - `ASBRUN_DEV_PAGE=overview|smart|report|wifi|dns|proxy|profiles|activity|settings|about|…`: open that page first.
  - `ASBRUN_DEV_THEME=system|light|dark`: override the saved theme.
  - `ASBRUN_DEV_WIFI_DEMO=1`: use sample Wi-Fi data instead of a real scan.
  - `ASBRUN_DEV_SCREENSHOT=1`: show sample data everywhere, used for the screenshots above.
- **Third-party inventory:** `python scripts/third_party.py` regenerates `third_party/notices.json` from `cargo metadata`. It is embedded in the app and shown under About. Use `--check` to verify it is up to date and passes the license policy (CI runs this). Use `--text <windows|macos|linux> <file>` to write the plain-text notices for one platform, and `--sbom <platform> <file>` to write an SPDX 2.3 SBOM. The Rust toolchain is pinned in `rust-toolchain.toml`, because the notices for the Rust standard library depend on its version.
- **App icon:** `python scripts/make_icons.py` (needs Pillow and NumPy) renders `assets/logo.svg` into `assets/icon/`. `build.rs` embeds the `.ico` file and version info into the Windows executables without any extra dependency; CI builds the macOS `.icns` file.
- **CI:** [GitHub Actions](.github/workflows/build.yml) builds all three platforms on every push. A `v*` tag publishes a release.

</details>

## Support

If Asbrun saved you some time, consider buying me a coffee:

<a href="https://buymeacoffee.com/berksemerci"><img src="https://img.shields.io/badge/Buy%20me%20a%20coffee-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee"></a>

You'll also find a *Buy me a coffee* button on the app's **About** page.

Bug reports and feature requests are welcome in [Issues](https://github.com/berksemerci/netfix/issues). Please report security problems privately, as described in [SECURITY.md](SECURITY.md).

## License

Asbrun is free and open-source software, released under the [MIT License](LICENSE). You can use, modify and share it, including commercially, as long as the copyright notice is kept.

The packages also contain third-party Rust crates and parts of the Rust standard library, each under its own license, and they ship those licenses' full texts. All are permissive, except the Mozilla Public License 2.0 of the Stylo CSS engine and Blitz's default style sheet, which are used unmodified. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for details and trademarks.
