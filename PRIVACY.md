# Privacy Policy

_Last updated: 12 December 2026 · applies to Asbrun 0.8.0 and later (named NetFix before 0.8.0)_

Asbrun is a desktop and command-line tool that works entirely on your own computer. This policy
explains what it does, and doesn't do, with your data.

## What Asbrun does on your computer

- It runs your operating system's own network tools and APIs: `ipconfig`, `netsh`, the WLAN API,
  `networksetup`, `nmcli`, `iw` and others. With them it reads your network status and, **when you
  click a button or run a command**, changes it: flushes the DNS cache, renews the IP address, sets
  DNS servers or the system proxy.
- **Apps & connections:** reads the list of open connections and listening ports the system keeps,
  with the app that owns each one. Addresses are not looked up, and nothing is saved.
- **Privacy check:** reads your adapters, DNS servers, proxy and encrypted-DNS settings, and asks
  the system which adapter would carry traffic to a public address (a route lookup; nothing is
  sent). Nothing is saved.
- **Firewall:** reads the firewall's state and its rules for incoming connections. It changes a
  rule only when you confirm it, for one app at a time, and never the system's own rules: on
  Windows the app's rules for incoming connections are turned off (not deleted), on macOS the app
  is blocked or allowed. On Linux it changes nothing.
- **Wi-Fi scan:** lists the networks around you, including names, signal and channels, so it can
  recommend a channel. The results are kept in memory, shown to you, and discarded when the app
  closes.
- **Administrator rights:** Asbrun needs administrator/root rights to change network settings. It
  uses them only for the actions listed above.

## What Asbrun does not do

- No account or sign-up.
- No analytics, tracking, advertising or telemetry.
- No crash reports or usage statistics are sent anywhere.
- No update checks or other background network requests. Asbrun never contacts a server on its own.

## Network access

Asbrun makes **no network requests in the background**. Seven things you start can involve the network:

| What | When | Notes |
|---|---|---|
| Your network settings | Only when you use them | A new DNS provider (Google Public DNS, Cloudflare DNS or OpenDNS) or proxy that you choose will handle your computer's traffic from then on, under that provider's own privacy policy. Renewing the IP address talks to your router's DHCP server. |
| Smart repair checks | Only when you run them | To test your connection, Asbrun opens a connection to `1.1.1.1` and `8.8.8.8` (port 443, Cloudflare and Google), closes it without sending data, and looks up `example.com` through your DNS server, then connects to it the same way. The results stay in memory. |
| Ping and traceroute | Only when you start them | Asbrun sends small ICMP echo packets (ping) to the one host you type or pick, and for traceroute the same packets with increasing hop limits, so each router on the way answers. A host name is first looked up through your DNS server. On macOS and Linux the system `ping` and `traceroute` (or `tracepath`) tools do this. Results stay in memory and in the Activity log of the current session. |
| DNS benchmark | Only when you run it | Asbrun asks your current DNS server, Google Public DNS (`8.8.8.8`), Cloudflare DNS (`1.1.1.1`) and OpenDNS (`208.67.222.222`) for the addresses of 10 popular sites (google.com, youtube.com, wikipedia.org, microsoft.com, apple.com, amazon.com, github.com, cloudflare.com, instagram.com, netflix.com), three times each, over UDP port 53. Nothing else is sent; those providers handle the lookups under their own privacy policies. Results stay in memory and in the Activity log of the current session. |
| Speed test | Only when you start it | Asbrun runs the system `curl` to download test data from and upload test data to Cloudflare's speed test service (`speed.cloudflare.com/__down` and `/__up`), over HTTPS. Depending on your connection speed this is about 20 MB to 1.3 GB. Cloudflare sees your IP address and this traffic, under its own privacy policy. From the replies Asbrun reads only the timings and the server location code (for example `FRA`). Unlike Cloudflare's own speed test page, Asbrun doesn't send the results to Cloudflare. Results stay in memory and in the Activity log of the current session (and, if you turned on saved history, in History and the speed test's History tab). |
| Local devices | When you open the page or refresh it | Asbrun reads your computer's neighbor (ARP) table, which the system keeps anyway; it doesn't scan the network. To show names, it asks your router (reverse DNS, UDP port 53) for the name of each address in the list, so these lookups stay on your local network. The list stays in memory. |
| Links | Only when you click them | *Buy me a coffee*, *Source code*, *Privacy policy* and *Report an issue* open in your web browser and are subject to those websites' privacy policies. |

## Data stored on your computer

Asbrun stores two preferences from its **Settings** page, your **language** (`en`/`tr`) and
**theme** (`system`/`light`/`dark`), as small files (`language`, `theme`) in:

- **Windows:** `%APPDATA%\asbrun`
- **macOS:** `~/Library/Application Support/asbrun`
- **Linux:** `~/.config/asbrun`

Before its first DNS or proxy change, Asbrun also saves your **original DNS and proxy settings**
to `network-backup.json` in the same folder, so you can restore them. It contains only those
settings (interface names, DNS server addresses, proxy server and bypass list). It is deleted
when you restore it or choose *Forget backup*.

When you turn off an app in the firewall on Windows, Asbrun writes the app's file name and the ids
of the rules it turned off to `firewall-off.json` in the same folder, so it can turn exactly those
back on. An entry is removed when you turn the app back on.

Before its first change to the **hosts file**, Asbrun copies it to `hosts.asbrun-original` next to
it (`C:\Windows\System32\drivers\etc` on Windows, `/etc` on macOS and Linux), so you can restore it
from the Hosts file page. Delete that file to remove it; Asbrun never sends it anywhere.

**Usage and history (off unless you turn it on).** On the *Usage* or *History* page you can turn on
saved history. Asbrun then keeps `history.json` in the same folder, with:

- download and upload byte totals per hour for each network adapter, counted from the adapters'
  own counters once a minute, and only while Asbrun is open. No apps, websites or addresses;
- the reports of the checks and repairs you run, the same text as the Activity log. These can
  contain your local IP addresses, DNS servers and host names you pinged. Wi-Fi scans are not saved,
  because they list other people's networks;
- the results of the speed tests you run: time, download, upload, latency, jitter, the Cloudflare
  location code and the connection type (Ethernet, Wi-Fi or other). Not the network name (SSID) or
  any address.

Entries older than 90 days are removed. *Delete history* empties the file; *Turn off* stops saving
and deletes it. It never leaves your computer. The command-line tool saves to the same file
(`asbrun history on|off|clear`). If the file can't be read, it is kept as `history.json.bad` and a
fresh one is started; Asbrun tells you once, and remembers that you dismissed the notice in a small
`history-bad-seen` file.

Versions before 0.8.0 used a `netfix` folder in the same place; Asbrun moves it to the new folder on first start.

Delete that folder to remove all of this. Asbrun writes no log files. The activity log in the app is kept
in memory only, unless you turned on saved history (above).

The proxy feature, by design, writes the settings you choose into your system's configuration:

- **Windows:** the registry and WinHTTP.
- **macOS:** network services.
- **Linux:** GNOME settings and `/etc/profile.d/netfix-proxy.sh`.

*Remove Proxy* clears them again.

## Children

Asbrun collects no personal data from anyone, including children.

## Changes

Changes to this policy are published in this file in the
[project repository](https://github.com/berksemerci/netfix) together with a new release.

## Contact

Questions or concerns: open an issue at <https://github.com/berksemerci/netfix/issues>.

---

## Gizlilik Politikası (Türkçe özet)

- Asbrun tamamen bilgisayarınızda çalışır. Ağ ayarlarınızı yalnızca siz bir düğmeye bastığınızda
  ya da komut çalıştırdığınızda değiştirir: DNS temizleme, IP yenileme, DNS sunucusu veya proxy.
- Wi-Fi taraması çevredeki ağların adlarını, sinyal ve kanal bilgilerini yalnızca kanal önerisi
  için okur. Sonuçlar bellekte tutulur ve uygulama kapanınca silinir.
- Hesap, analiz, reklam, takip, telemetri ve güncelleme denetimi yoktur. Asbrun hiçbir sunucuya
  kendiliğinden bağlanmaz. Akıllı onarım kontrollerini siz başlattığınızda `1.1.1.1` ve `8.8.8.8`
  adreslerine bağlanmayı dener ve `example.com` adını çözer; veri gönderilmez.
- Ping ve traceroute'u siz başlattığınızda, yalnızca yazdığınız ya da seçtiğiniz sunucuya küçük
  ICMP paketleri gönderilir. Sonuçlar bellekte ve o oturumun Etkinlik kaydında tutulur.
- DNS karşılaştırmasını siz başlattığınızda, mevcut DNS sunucunuza ve Google, Cloudflare ve OpenDNS'e
  10 yaygın sitenin adresi üçer kez sorulur (UDP 53). Başka bir şey gönderilmez.
- Hız testini siz başlattığınızda, sistemdeki `curl` ile Cloudflare'ın hız testi hizmetinden
  (`speed.cloudflare.com`) HTTPS üzerinden test verisi indirilir ve oraya test verisi yüklenir; bağlantı
  hızınıza göre yaklaşık 20 MB ile 1,3 GB arası. Cloudflare IP adresinizi ve bu trafiği kendi gizlilik
  politikasına göre görür. Yanıtlardan yalnızca süreler ve sunucu konum kodu (örn. `FRA`) okunur.
  Sonuçlar Cloudflare'a gönderilmez; bellekte, o oturumun Etkinlik kaydında ve (açtıysanız) Geçmiş'te tutulur.
- Yerel cihazlar sayfası bilgisayarın zaten tuttuğu komşu (ARP) tablosunu okur, ağı taramaz. Cihaz adları
  için yalnızca modeminize ad sorgusu gönderilir; bu sorgular yerel ağda kalır.
- Seçtiğiniz DNS sağlayıcısı veya proxy, o andan itibaren trafiğinizi kendi gizlilik politikasına
  göre işler. Bağlantılar (Bana bir kahve ısmarla, kaynak kod vb.) yalnızca tıkladığınızda
  tarayıcınızda açılır.
- Yalnızca Ayarlar sayfasındaki dil ve tema tercihleri ile, ilk DNS/proxy değişikliğinden önce
  alınan orijinal ayar yedeği (`network-backup.json`) saklanır (yukarıdaki klasörler).
- Hosts dosyasında ilk değişiklikten önce dosyanın bir kopyası yanına `hosts.asbrun-original` adıyla
  kaydedilir; Hosts dosyası sayfasından geri yüklenebilir.
- Kullanım ve Geçmiş kaydı siz açmadıkça kapalıdır. Açarsanız aynı klasördeki `history.json` dosyasında
  bağdaştırıcı başına saatlik indirme/yükleme toplamları (yalnızca Asbrun açıkken, dakikada bir) ve
  çalıştırdığınız kontrol ve onarımların raporları ile hız testi sonuçları (saat, hızlar, gecikme,
  Cloudflare konum kodu ve bağlantı türü: Ethernet, Wi-Fi veya diğer; ağ adı ve adres değil) tutulur. Raporlarda yerel IP adresleri, DNS
  sunucuları ve ping attığınız adresler bulunabilir. Uygulama ve site bilgisi tutulmaz; Wi-Fi
  taramaları kaydedilmez. 90 günden eski kayıtlar silinir. *Kapat* kaydı durdurur ve dosyayı siler.
- Uygulamalar ve bağlantılar sayfası sistemin listelediği bağlantıları yalnızca okur; adresler için
  sorgu yapılmaz, hiçbir şey kaydedilmez.
- Gizlilik kontrolü yalnızca bu bilgisayarın bağdaştırıcı, DNS, proxy ve şifreli DNS ayarlarını okur ve
  trafiği hangi bağdaştırıcının taşıyacağını sisteme sorar; hiçbir şey gönderilmez, kaydedilmez.
- Güvenlik duvarı sayfası güvenlik duvarının durumunu ve gelen bağlantı kurallarını okur. Bir kuralı
  yalnızca siz onaylayınca, tek uygulama için değiştirir; sistemin kendi kurallarına dokunmaz.
  Windows'ta uygulamanın kuralları silinmez, devre dışı bırakılır ve yeniden açabilmek için kural
  kimlikleri `firewall-off.json` dosyasına yazılır. macOS'te uygulama engellenir ya da izin verilir.
  Linux'ta hiçbir şey değiştirilmez.
- Bunun dışında günlük dosyası yazılmaz.
- Sorular için: <https://github.com/berksemerci/netfix/issues>
