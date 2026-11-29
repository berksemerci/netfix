# NetFix

A cross-platform network repair tool for Windows, macOS and Linux, written in Rust. It can:

- flush the DNS cache;
- release and renew the IP address;
- switch to Google DNS or OpenDNS;
- set or clear the system proxy.

It ships two programs:

| Program | Description |
|---|---|
| `netfix-gui` | Modern desktop app (egui). The default program. |
| `netfix` | Command-line tool for scripting. |

The interface is in **English** by default and can be switched to **Turkish** (Türkçe) at any time.

## Download and install

Prebuilt packages are on the [Releases](https://github.com/berksemerci/netfix/releases/latest) page:

| System | File | How to run |
|---|---|---|
| Windows 10/11 (x64) | `netfix-<version>-windows-x86_64.zip` | Extract the zip and double-click `netfix-gui.exe`. A UAC prompt appears. |
| macOS 11+ (Apple Silicon and Intel) | `netfix-<version>-macos-universal.zip` | Extract the zip and double-click `NetFix.app`. You are asked for an administrator password. |
| Linux x64 (glibc 2.35+) | `netfix-<version>-linux-x86_64.tar.gz` | Extract it with `tar xzf` and run `./netfix-gui`. Elevation goes through `pkexec`. |

The builds are not code-signed, so you may see a warning the first time you open them:

- **Windows:** in the SmartScreen dialog, choose "More info" → "Run anyway".
- **macOS:** right-click `NetFix.app` and choose "Open", or run:

  ```sh
  xattr -dr com.apple.quarantine NetFix.app
  ```

## Administrator rights are required

NetFix changes system network settings, so it **always** runs with administrator/root rights.

**Desktop app:** when started without those rights, it relaunches itself elevated:

- Windows shows a UAC prompt.
- macOS asks for an administrator password.
- Linux asks through `pkexec`.

If you decline, NetFix shows an "Administrator rights required" screen with a button to try again.

**Command line:** it exits with an error (exit code 2) when not elevated.

- Windows: open the terminal with "Run as administrator".
- macOS/Linux: use `sudo netfix ...`.

## Desktop app

- **Overview**
  - *Quick Fix*: flushes DNS and renews the IP with one click.
  - Separate buttons for each of those two steps.
  - Live network status: interfaces, IP, gateway, DNS and proxy.
- **DNS Server:** choose Automatic (DHCP), Google DNS or OpenDNS.
- **Proxy**
  - Enter a server, a port and a bypass list.
  - Input is validated before anything is changed.
  - Enable and Remove buttons.
- **Activity Log:** the output of every system command, with a button to copy it to the clipboard.
- **Language:** EN / TR switch in the sidebar. The choice is remembered.
- **Theme:** light and dark themes.

Operations run in the background, so the window never freezes. Native system fonts are used: Segoe UI on Windows, San Francisco on macOS, and the fontconfig defaults on Linux.

## Command line

| Command | Description |
|---|---|
| `netfix flush` | Flush the DNS cache |
| `netfix renew` | Release and renew the IP address |
| `netfix all` | Flush + renew |
| `netfix dns google` / `netfix dns opendns` | Switch the DNS provider |
| `netfix dns-reset` | Set DNS back to automatic (DHCP) |
| `netfix proxy-set <host> <port> [--bypass "localhost,127.0.0.1"]` | Set the system proxy |
| `netfix proxy-clear` | Clear the system proxy |
| `netfix status` | Show the network status |

## Language

English is the default. NetFix chooses the language in this order, first match wins:

1. The `--lang en|tr` option, for example `netfix status --lang tr`.
2. The `NETFIX_LANG=en|tr` environment variable.
3. The choice made with the EN / TR switch in the app. It is saved under `%APPDATA%\netfix` on Windows, `~/Library/Application Support/netfix` on macOS, and `~/.config/netfix` on Linux.
4. English.

## How it works on each platform

| Action | Windows | macOS | Linux |
|---|---|---|---|
| DNS flush | `ipconfig /flushdns` | `dscacheutil` + `mDNSResponder` | `resolvectl` / nscd / dnsmasq |
| IP renew | `ipconfig /release` + `/renew` | `ipconfig set <dev> DHCP` | `nmcli` / `dhclient` / `dhcpcd` / `networkctl` |
| DNS servers | `netsh interface ipv4` | `networksetup -setdnsservers` | `nmcli` / `resolvectl` / `resolv.conf` |
| Proxy | Registry (WinINet) + `netsh winhttp` | `networksetup` web/secure proxy | `gsettings` (for the desktop user) + `/etc/profile.d/netfix-proxy.sh` |

## Building from source

You need [Rust](https://rustup.rs). Build each platform on that platform.

**Linux** (X11/Wayland development packages may be needed):

```sh
cargo build --release
```

**macOS:**

```sh
cargo build --release
```

**Windows:** with the MSVC toolchain, `cargo build --release` is enough. To build with the GNU toolchain instead:

1. Install MinGW:

   ```powershell
   winget install --id BrechtSanders.WinLibs.POSIX.MSVCRT --exact
   ```

2. Build:

   ```powershell
   .\build.ps1
   ```

`build.ps1` puts MinGW's `dlltool`/`as` on the PATH and builds in release mode.

The output is `target/release/netfix-gui(.exe)` and `target/release/netfix(.exe)`.

GitHub Actions ([`.github/workflows/build.yml`](.github/workflows/build.yml)) builds all three platforms on every push. Pushing a `v*` tag publishes the packages as a GitHub release.

### Developer notes

These environment variables only work in **debug** builds; release builds ignore them:

- `NETFIX_DEV_PREVIEW=1` opens the UI without elevating. Operations will fail.
- `NETFIX_DEV_PAGE=dns|proxy|log` opens that page first.

To type-check the other platforms from Windows:

```sh
rustup target add x86_64-unknown-linux-gnu x86_64-apple-darwin
cargo check --all-targets --target x86_64-unknown-linux-gnu
cargo check --all-targets --target x86_64-apple-darwin
```
