# NetFix

Windows, macOS ve Linux üzerinde çalışan, Rust ile yazılmış ağ bakım aracı: DNS önbelleği temizleme, IP release/renew, Google DNS / OpenDNS geçişi ve sistem proxy yönetimi.

İki program üretir:

| Program | Açıklama |
|---|---|
| `netfix-gui` | Modern masaüstü arayüzü (egui). Varsayılan program. |
| `netfix` | Komut satırı aracı, betikler için. |

## İndirme ve kurulum

Hazır paketler [Releases](https://github.com/berksemerci/netfix/releases/latest) sayfasındadır:

| Sistem | Dosya | Çalıştırma |
|---|---|---|
| Windows 10/11 (x64) | `netfix-<sürüm>-windows-x86_64.zip` | Zip'i açın, `netfix-gui.exe`'ye çift tıklayın (UAC onayı istenir). |
| macOS 11+ (Apple Silicon ve Intel) | `netfix-<sürüm>-macos-universal.zip` | Zip'i açın, `NetFix.app`'e çift tıklayın (yönetici parolası istenir). |
| Linux x64 (glibc 2.35+) | `netfix-<sürüm>-linux-x86_64.tar.gz` | `tar xzf` ile açın, `./netfix-gui` çalıştırın (`pkexec` ile yetki istenir). |

Uygulama imzalı olmadığı için ilk açılışta uyarı görülebilir:

- **Windows:** SmartScreen uyarısında "Ek bilgi" → "Yine de çalıştır" seçin.
- **macOS:** `NetFix.app` üzerinde sağ tık → "Aç" seçin veya şu komutu çalıştırın:

  ```sh
  xattr -dr com.apple.quarantine NetFix.app
  ```

## Yönetici yetkisi zorunludur

NetFix sistem ağ ayarlarını değiştirdiği için **her zaman** yönetici/root yetkisiyle çalışır:

- **Arayüz:** Yetkisiz başlatılırsa kendini otomatik olarak yetkili şekilde yeniden başlatır.
  - Windows'ta UAC onayı ister.
  - macOS'ta yönetici parolası penceresi açılır.
  - Linux'ta `pkexec` ile yetki ister.
  - İzin verilmezse "Yönetici yetkisi gerekli" ekranı ve "Yönetici olarak yeniden başlat" düğmesi gösterilir.
- **Komut satırı:** Yetkisiz çalıştırılırsa hata verip çıkar (çıkış kodu 2).
  - Windows'ta terminali "Yönetici olarak çalıştır" ile açın.
  - macOS/Linux'ta `sudo netfix ...` kullanın.

## Arayüz

- **Genel Bakış:**
  - Tek tıkla *Hızlı Onarım* (DNS temizle + IP yenile).
  - Ayrı DNS önbelleği temizleme ve IP yenileme düğmeleri.
  - Canlı ağ durumu: arayüzler, IP, ağ geçidi, DNS ve proxy.
- **DNS Sunucusu:** Otomatik (DHCP) / Google DNS / OpenDNS seçimi.
- **Proxy:** Sunucu, port ve hariç tutulan adresler. Giriş doğrulaması yapılır. Etkinleştir ve kaldır düğmeleri vardır.
- **İşlem Günlüğü:** Her işlemin sistem komutu çıktısı. Panoya kopyalanabilir.
- **Tema:** Açık/koyu tema. İşlemler arka planda çalışır, arayüz donmaz.

## Komut satırı

| Komut | Açıklama |
|---|---|
| `netfix flush` | DNS önbelleğini temizler |
| `netfix renew` | IP adresini bırakır ve yeniden alır |
| `netfix all` | Flush + Renew |
| `netfix dns google` / `netfix dns opendns` | DNS sağlayıcısını ayarlar |
| `netfix dns-reset` | DNS'i otomatik (DHCP) yapar |
| `netfix proxy-set <host> <port> [--bypass "localhost,127.0.0.1"]` | Proxy ayarlar |
| `netfix proxy-clear` | Proxy'yi kaldırır |
| `netfix status` | Ağ durumunu gösterir |

## Platform detayları

| İşlem | Windows | macOS | Linux |
|---|---|---|---|
| DNS flush | `ipconfig /flushdns` | `dscacheutil` + `mDNSResponder` | `resolvectl` / nscd / dnsmasq |
| IP renew | `ipconfig /release` + `/renew` | `ipconfig set <dev> DHCP` | `nmcli` / `dhclient` / `dhcpcd` / `networkctl` |
| DNS ayarı | `netsh interface ipv4` | `networksetup -setdnsservers` | `nmcli` / `resolvectl` / `resolv.conf` |
| Proxy | Registry (WinINet) + `netsh winhttp` | `networksetup` web/secure proxy | `gsettings` (masaüstü kullanıcısı adına) + `/etc/profile.d/netfix-proxy.sh` |

## Derleme

[Rust](https://rustup.rs) gerekir. Her platformu kendi üzerinde derleyin.

**Linux** (X11/Wayland geliştirme paketleri gerekebilir):

```sh
cargo build --release
```

**macOS:**

```sh
cargo build --release
```

**Windows:** MSVC araç zinciri kuruluysa `cargo build --release` yeterlidir. GNU araç zinciriyle derlemek için:

1. MinGW'yi kurun:

   ```powershell
   winget install --id BrechtSanders.WinLibs.POSIX.MSVCRT --exact
   ```

2. Derleyin:

   ```powershell
   .\build.ps1
   ```

`build.ps1`, MinGW'nin `dlltool`/`as` araçlarını PATH'e ekleyip release derlemesi yapar.

Çıktılar: `target/release/netfix-gui(.exe)` ve `target/release/netfix(.exe)`.

### Geliştirici notları

Aşağıdaki ortam değişkenleri yalnızca **debug** derlemesinde etkilidir; release derlemesinde yok sayılır:

- `NETFIX_DEV_PREVIEW=1`: Arayüzü yetki yükseltmeden açar. İşlemler başarısız olur.
- `NETFIX_DEV_PAGE=dns|proxy|log`: Arayüzü belirtilen sayfada açar.

Diğer platformların kodunu Windows'tan tip kontrolü için:

```sh
rustup target add x86_64-unknown-linux-gnu x86_64-apple-darwin
cargo check --all-targets --target x86_64-unknown-linux-gnu
cargo check --all-targets --target x86_64-apple-darwin
```
