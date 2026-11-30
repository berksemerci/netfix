# Privacy Policy

_Last updated: 30 November 2026 · applies to NetFix 0.5.0 and later_

NetFix is a desktop and command-line tool that works entirely on your own computer. This policy
explains what it does, and doesn't do, with your data.

## What NetFix does on your computer

- It runs your operating system's own network tools and APIs: `ipconfig`, `netsh`, the WLAN API,
  `networksetup`, `nmcli`, `iw` and others. With them it reads your network status and, **when you
  click a button or run a command**, changes it: flushes the DNS cache, renews the IP address, sets
  DNS servers or the system proxy.
- **Wi-Fi scan:** lists the networks around you, including names, signal and channels, so it can
  recommend a channel. The results are kept in memory, shown to you, and discarded when the app
  closes.
- **Administrator rights:** NetFix needs administrator/root rights to change network settings. It
  uses them only for the actions listed above.

## What NetFix does not do

- No account or sign-up.
- No analytics, tracking, advertising or telemetry.
- No crash reports or usage statistics are sent anywhere.
- No update checks or other background network requests. NetFix itself never contacts a server.

## Network access

NetFix makes **no network requests of its own**. Two things can still involve the internet:

| What | When | Notes |
|---|---|---|
| Your network settings | Only when you use them | A new DNS provider (Google Public DNS, Cloudflare DNS or OpenDNS) or proxy that you choose will handle your computer's traffic from then on, under that provider's own privacy policy. Renewing the IP address talks to your router's DHCP server. |
| Links | Only when you click them | *Buy me a coffee*, *Source code*, *Privacy policy* and *Report an issue* open in your web browser and are subject to those websites' privacy policies. |

## Data stored on your computer

NetFix stores two preferences from its **Settings** page, your **language** (`en`/`tr`) and
**theme** (`system`/`light`/`dark`), as small files (`language`, `theme`) in:

- **Windows:** `%APPDATA%\netfix`
- **macOS:** `~/Library/Application Support/netfix`
- **Linux:** `~/.config/netfix`

Before its first DNS or proxy change, NetFix also saves your **original DNS and proxy settings**
to `network-backup.json` in the same folder, so you can restore them. It contains only those
settings (interface names, DNS server addresses, proxy server and bypass list). It is deleted
when you restore it or choose *Forget backup*.

Delete that folder to remove all of this. NetFix writes no log files. The activity log in the app is kept
in memory only.

The proxy feature, by design, writes the settings you choose into your system's configuration:

- **Windows:** the registry and WinHTTP.
- **macOS:** network services.
- **Linux:** GNOME settings and `/etc/profile.d/netfix-proxy.sh`.

*Remove Proxy* clears them again.

## Children

NetFix collects no personal data from anyone, including children.

## Changes

Changes to this policy are published in this file in the
[project repository](https://github.com/berksemerci/netfix) together with a new release.

## Contact

Questions or concerns: open an issue at <https://github.com/berksemerci/netfix/issues>.

---

## Gizlilik Politikası (Türkçe özet)

- NetFix tamamen bilgisayarınızda çalışır. Ağ ayarlarınızı yalnızca siz bir düğmeye bastığınızda
  ya da komut çalıştırdığınızda değiştirir: DNS temizleme, IP yenileme, DNS sunucusu veya proxy.
- Wi-Fi taraması çevredeki ağların adlarını, sinyal ve kanal bilgilerini yalnızca kanal önerisi
  için okur. Sonuçlar bellekte tutulur ve uygulama kapanınca silinir.
- Hesap, analiz, reklam, takip, telemetri ve güncelleme denetimi yoktur. NetFix hiçbir sunucuya
  kendiliğinden bağlanmaz.
- Seçtiğiniz DNS sağlayıcısı veya proxy, o andan itibaren trafiğinizi kendi gizlilik politikasına
  göre işler. Bağlantılar (Bana bir kahve ısmarla, kaynak kod vb.) yalnızca tıkladığınızda
  tarayıcınızda açılır.
- Yalnızca Ayarlar sayfasındaki dil ve tema tercihleri ile, ilk DNS/proxy değişikliğinden önce
  alınan orijinal ayar yedeği (`network-backup.json`) saklanır (yukarıdaki klasörler).
  Günlük dosyası yazılmaz.
- Sorular için: <https://github.com/berksemerci/netfix/issues>
