//! Windows implementation: ipconfig, netsh, reg and PowerShell.

use crate::cmd::{exists, run, run_lenient};
use crate::ts;
use anyhow::{bail, Result};
use std::process::Stdio;

const INET_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";

/// `net session` only succeeds in an elevated (administrator) process.
pub fn is_elevated() -> bool {
    let ok = |prog: &str, args: &[&str]| {
        crate::cmd::command(prog)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    };
    ok("net", &["session"]) || ok("fltmc", &[])
}

pub fn flush_dns() -> Result<String> {
    let mut log = String::from(ts(
        "→ Flushing the DNS cache (ipconfig /flushdns)...\n",
        "→ DNS önbelleği temizleniyor (ipconfig /flushdns)...\n",
    ));
    log.push_str(&run("ipconfig", &["/flushdns"])?);
    log.push_str(ts(
        "\n→ Re-registering DNS records (ipconfig /registerdns, optional)...\n",
        "\n→ DNS kayıtları yenileniyor (ipconfig /registerdns, isteğe bağlı)...\n",
    ));
    log.push_str(&run_lenient("ipconfig", &["/registerdns"]));
    Ok(log)
}

pub fn renew_ip() -> Result<String> {
    let mut log = String::from(ts(
        "→ Releasing the IP address (ipconfig /release)...\n",
        "→ IP adresi bırakılıyor (ipconfig /release)...\n",
    ));
    // Release may fail on adapters without DHCP or disconnected ones: non-fatal.
    log.push_str(&run_lenient("ipconfig", &["/release"]));
    log.push_str(ts(
        "\n→ Obtaining a new IP address (ipconfig /renew)...\n",
        "\n→ Yeni IP adresi alınıyor (ipconfig /renew)...\n",
    ));
    match run("ipconfig", &["/renew"]) {
        Ok(out) => log.push_str(&out),
        Err(e) => {
            // ipconfig returns an error if *any* adapter fails (e.g. a disconnected
            // one), even when the active adapter renewed fine. Surface, don't abort.
            log.push_str(&t!(
                "(warning) Some adapters could not be renewed (normal for disconnected adapters):\n{e:#}",
                "(uyarı) Bazı bağdaştırıcılar yenilenemedi (bağlı olmayan bağdaştırıcılar için normaldir):\n{e:#}"
            ));
        }
    }
    Ok(log)
}

pub fn set_dns(servers: &[&str]) -> Result<String> {
    let Some((primary, rest)) = servers.split_first() else {
        bail!("{}", ts("No DNS server specified", "DNS sunucusu belirtilmedi"));
    };
    let ifaces = active_interfaces()?;
    let mut log = String::new();
    for iface in &ifaces {
        let name = format!("name={iface}");
        log.push_str(&t!(
            "→ '{iface}': primary DNS {primary}\n",
            "→ '{iface}': birincil DNS {primary}\n"
        ));
        let out = run(
            "netsh",
            &["interface", "ipv4", "set", "dnsservers", &name, "static", *primary, "primary", "validate=no"],
        )?;
        push_nonempty(&mut log, &out);
        for (i, srv) in rest.iter().enumerate() {
            let index = format!("index={}", i + 2);
            log.push_str(&t!(
                "→ '{iface}': secondary DNS {srv}\n",
                "→ '{iface}': ikincil DNS {srv}\n"
            ));
            let out = run(
                "netsh",
                &["interface", "ipv4", "add", "dnsservers", &name, *srv, &index, "validate=no"],
            )?;
            push_nonempty(&mut log, &out);
        }
    }
    log.push_str(&flush_dns()?);
    Ok(log)
}

pub fn reset_dns() -> Result<String> {
    let ifaces = active_interfaces()?;
    let mut log = String::new();
    for iface in &ifaces {
        let name = format!("name={iface}");
        log.push_str(&t!(
            "→ '{iface}': setting DNS to automatic (DHCP)\n",
            "→ '{iface}': DNS otomatik (DHCP) yapılıyor\n"
        ));
        let out = run("netsh", &["interface", "ipv4", "set", "dnsservers", &name, "source=dhcp"])?;
        push_nonempty(&mut log, &out);
    }
    log.push_str(&flush_dns()?);
    Ok(log)
}

pub fn set_proxy(p: &crate::ProxyConfig) -> Result<String> {
    let server = format!("{}:{}", p.host, p.port);
    let mut bypass: Vec<String> = p
        .bypass
        .as_deref()
        .unwrap_or("")
        .split([',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    if !bypass.iter().any(|b| b.eq_ignore_ascii_case("<local>")) {
        bypass.push("<local>".to_string());
    }
    let bypass = bypass.join(";");

    let mut log = t!(
        "→ Setting the user proxy (WinINet): {server}\n",
        "→ Kullanıcı proxy'si ayarlanıyor (WinINet): {server}\n"
    );
    reg_set("ProxyEnable", "REG_DWORD", "1")?;
    reg_set("ProxyServer", "REG_SZ", &server)?;
    reg_set("ProxyOverride", "REG_SZ", &bypass)?;
    log.push_str(&format!("  ProxyEnable=1, ProxyServer={server}, ProxyOverride={bypass}\n"));

    log.push_str(ts(
        "→ Setting the WinHTTP proxy (requires administrator, optional)...\n",
        "→ WinHTTP proxy'si ayarlanıyor (yönetici gerekir, isteğe bağlı)...\n",
    ));
    let ps = format!("proxy-server={server}");
    let bl = format!("bypass-list={bypass}");
    log.push_str(&run_lenient("netsh", &["winhttp", "set", "proxy", &ps, &bl]));
    log.push_str(ts(
        "\nℹ️  Open apps (browsers, etc.) pick up the new proxy setting when restarted.",
        "\nℹ️  Açık uygulamalar (tarayıcılar vb.) yeni proxy ayarını yeniden başlatıldıklarında alır.",
    ));
    Ok(log)
}

pub fn clear_proxy() -> Result<String> {
    let mut log = String::from(ts(
        "→ Disabling the user proxy (WinINet)...\n",
        "→ Kullanıcı proxy'si kapatılıyor (WinINet)...\n",
    ));
    reg_set("ProxyEnable", "REG_DWORD", "0")?;
    for v in ["ProxyServer", "ProxyOverride"] {
        let out = run_lenient("reg", &["delete", INET_KEY, "/v", v, "/f"]);
        log.push_str(&t!("  Deleting {v}: {out}\n", "  {v} siliniyor: {out}\n"));
    }
    log.push_str(ts(
        "→ Resetting the WinHTTP proxy (optional)...\n",
        "→ WinHTTP proxy'si sıfırlanıyor (isteğe bağlı)...\n",
    ));
    log.push_str(&run_lenient("netsh", &["winhttp", "reset", "proxy"]));
    log.push_str(ts(
        "\nℹ️  Open apps pick up the change when restarted.",
        "\nℹ️  Açık uygulamalar değişikliği yeniden başlatıldıklarında alır.",
    ));
    Ok(log)
}

pub fn status() -> Result<String> {
    let mut log = String::from(ts("=== Network configuration ===\n", "=== Ağ yapılandırması ===\n"));
    if exists("powershell") {
        log.push_str(&run_lenient(
            "powershell",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                ts(
                    "Get-NetIPConfiguration | ForEach-Object { \
                       'Interface : ' + $_.InterfaceAlias; \
                       'IPv4      : ' + ($_.IPv4Address.IPAddress -join ', '); \
                       'Gateway   : ' + ($_.IPv4DefaultGateway.NextHop -join ', '); \
                       'DNS       : ' + (($_.DNSServer | Where-Object AddressFamily -eq 2).ServerAddresses -join ', '); \
                       '' }",
                    "Get-NetIPConfiguration | ForEach-Object { \
                       'Arayüz    : ' + $_.InterfaceAlias; \
                       'IPv4      : ' + ($_.IPv4Address.IPAddress -join ', '); \
                       'Ağ geçidi : ' + ($_.IPv4DefaultGateway.NextHop -join ', '); \
                       'DNS       : ' + (($_.DNSServer | Where-Object AddressFamily -eq 2).ServerAddresses -join ', '); \
                       '' }",
                ),
            ],
        ));
    } else {
        log.push_str(&run_lenient("netsh", &["interface", "ipv4", "show", "config"]));
    }
    log.push_str(ts(
        "\n\n=== User proxy (WinINet) ===\n",
        "\n\n=== Kullanıcı proxy'si (WinINet) ===\n",
    ));
    for v in ["ProxyEnable", "ProxyServer", "ProxyOverride"] {
        match run("reg", &["query", INET_KEY, "/v", v]) {
            Ok(out) => {
                let line = out.lines().find(|l| l.trim_start().starts_with(v)).unwrap_or("");
                log.push_str(&format!("{}\n", line.trim()));
            }
            Err(_) => log.push_str(&t!("{v}: (not set)\n", "{v}: (ayarlı değil)\n")),
        }
    }
    log.push_str(ts("\n=== WinHTTP proxy ===\n", "\n=== WinHTTP proxy'si ===\n"));
    log.push_str(&run_lenient("netsh", &["winhttp", "show", "proxy"]));
    Ok(log)
}

// ---------- helpers ----------

fn reg_set(value: &str, kind: &str, data: &str) -> Result<()> {
    run("reg", &["add", INET_KEY, "/v", value, "/t", kind, "/d", data, "/f"])?;
    Ok(())
}

fn push_nonempty(log: &mut String, out: &str) {
    if !out.trim().is_empty() {
        log.push_str("  ");
        log.push_str(out.trim());
        log.push('\n');
    }
}

/// Names of connected (Up) network adapters. PowerShell first (locale
/// independent), then falls back to parsing `netsh interface ipv4 show interfaces`.
fn active_interfaces() -> Result<Vec<String>> {
    let ps = run(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-NetAdapter | Where-Object Status -eq 'Up' | Select-Object -ExpandProperty Name",
        ],
    );
    let mut names: Vec<String> = match ps {
        Ok(out) => out
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect(),
        Err(_) => Vec::new(),
    };
    if names.is_empty() {
        names = netsh_interfaces()?;
    }
    if names.is_empty() {
        bail!(
            "{}",
            ts("No connected (active) network adapter found", "Bağlı (etkin) ağ bağdaştırıcısı bulunamadı")
        );
    }
    Ok(names)
}

/// Parses rows like: `  12  25  1500  connected  Wi-Fi`.
fn netsh_interfaces() -> Result<Vec<String>> {
    let out = run("netsh", &["interface", "ipv4", "show", "interfaces"])?;
    let mut names = Vec::new();
    for line in out.lines() {
        let tok: Vec<&str> = line.split_whitespace().collect();
        if tok.len() < 5 || !tok[..3].iter().all(|t| t.parse::<u64>().is_ok()) {
            continue;
        }
        let state = tok[3].to_lowercase();
        // "connected" (EN) or "bağlı" (TR; may be garbled by the OEM codepage).
        let connected = state == "connected" || (state.starts_with("ba") && state.chars().count() <= 5);
        let name = tok[4..].join(" ");
        if connected && !name.to_lowercase().contains("loopback") {
            names.push(name);
        }
    }
    Ok(names)
}

// ------------------------------------------------------------------ Wi-Fi

/// Scans nearby Wi-Fi networks through the native WLAN API (wlanapi.dll), so
/// nothing depends on localized `netsh` output. `Ok(None)` = no Wi-Fi
/// adapter or the WLAN service is not running.
pub fn wifi_scan() -> Result<Option<crate::wifi::WifiScan>> {
    wlan::scan()
}

/// Minimal FFI bindings for wlanapi.dll plus the scan logic.
mod wlan {
    use crate::wifi::{band_from_freq_mhz, channel_from_freq_mhz, WifiNetwork, WifiScan};
    use anyhow::{anyhow, Result};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::ptr;

    type Handle = *mut c_void;

    const ERROR_SUCCESS: u32 = 0;
    const ERROR_ACCESS_DENIED: u32 = 5;
    const ERROR_NOT_READY: u32 = 21;
    const ERROR_NOT_SUPPORTED: u32 = 50;
    const ERROR_SERVICE_NOT_ACTIVE: u32 = 1062;
    const ERROR_SERVICE_DOES_NOT_EXIST: u32 = 1060;
    const ERROR_SERVICE_DISABLED: u32 = 1058;
    const ERROR_NDIS_DOT11_POWER_STATE_INVALID: u32 = 0x8034_2002;

    const DOT11_BSS_TYPE_ANY: u32 = 3;
    const WLAN_INTF_OPCODE_RADIO_STATE: u32 = 4;
    const WLAN_INTF_OPCODE_CURRENT_CONNECTION: u32 = 7;
    const WLAN_INTERFACE_STATE_NOT_READY: u32 = 0;
    const WLAN_INTERFACE_STATE_CONNECTED: u32 = 1;
    const DOT11_RADIO_STATE_OFF: u32 = 2;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    /// DOT11_SSID (36 bytes).
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Dot11Ssid {
        len: u32,
        ssid: [u8; 32],
    }

    /// WLAN_INTERFACE_INFO (532 bytes).
    #[repr(C)]
    struct InterfaceInfo {
        guid: Guid,
        description: [u16; 256],
        state: u32,
    }

    /// WLAN_INTERFACE_INFO_LIST; `items` is a variable-length array.
    #[repr(C)]
    struct InterfaceInfoList {
        count: u32,
        index: u32,
        items: [InterfaceInfo; 1],
    }

    /// WLAN_RATE_SET (256 bytes).
    #[repr(C)]
    struct RateSet {
        len: u32,
        rates: [u16; 126],
    }

    /// WLAN_BSS_ENTRY (360 bytes, 8-byte aligned).
    #[repr(C)]
    struct BssEntry {
        ssid: Dot11Ssid,
        phy_id: u32,
        bssid: [u8; 6],
        bss_type: u32,
        phy_type: u32,
        rssi: i32,
        link_quality: u32,
        in_reg_domain: u8,
        beacon_period: u16,
        timestamp: u64,
        host_timestamp: u64,
        capability: u16,
        ch_center_frequency_khz: u32,
        rate_set: RateSet,
        ie_offset: u32,
        ie_size: u32,
    }

    /// WLAN_BSS_LIST; `items` is a variable-length array.
    #[repr(C)]
    struct BssList {
        total_size: u32,
        count: u32,
        items: [BssEntry; 1],
    }

    /// WLAN_ASSOCIATION_ATTRIBUTES (68 bytes).
    #[repr(C)]
    struct AssociationAttributes {
        ssid: Dot11Ssid,
        bss_type: u32,
        bssid: [u8; 6],
        phy_type: u32,
        phy_index: u32,
        signal_quality: u32,
        rx_rate: u32,
        tx_rate: u32,
    }

    /// WLAN_SECURITY_ATTRIBUTES (16 bytes).
    #[repr(C)]
    struct SecurityAttributes {
        security_enabled: i32,
        one_x_enabled: i32,
        auth_algorithm: u32,
        cipher_algorithm: u32,
    }

    /// WLAN_CONNECTION_ATTRIBUTES (604 bytes).
    #[repr(C)]
    struct ConnectionAttributes {
        state: u32,
        mode: u32,
        profile_name: [u16; 256],
        association: AssociationAttributes,
        security: SecurityAttributes,
    }

    /// WLAN_PHY_RADIO_STATE.
    #[repr(C)]
    struct PhyRadioState {
        phy_index: u32,
        software: u32,
        hardware: u32,
    }

    /// WLAN_RADIO_STATE.
    #[repr(C)]
    struct RadioState {
        count: u32,
        phys: [PhyRadioState; 64],
    }

    /// WLAN_AVAILABLE_NETWORK (628 bytes).
    #[repr(C)]
    struct AvailableNetwork {
        profile_name: [u16; 256],
        ssid: Dot11Ssid,
        bss_type: u32,
        bssid_count: u32,
        connectable: i32,
        not_connectable_reason: u32,
        phy_type_count: u32,
        phy_types: [u32; 8],
        more_phy_types: i32,
        signal_quality: u32,
        security_enabled: i32,
        auth_algorithm: u32,
        cipher_algorithm: u32,
        flags: u32,
        reserved: u32,
    }

    /// WLAN_AVAILABLE_NETWORK_LIST; `items` is a variable-length array.
    #[repr(C)]
    struct AvailableNetworkList {
        count: u32,
        index: u32,
        items: [AvailableNetwork; 1],
    }

    const _: () = {
        assert!(std::mem::size_of::<Guid>() == 16);
        assert!(std::mem::size_of::<Dot11Ssid>() == 36);
        assert!(std::mem::size_of::<InterfaceInfo>() == 532);
        assert!(std::mem::size_of::<BssEntry>() == 360);
        assert!(std::mem::offset_of!(BssList, items) == 8);
        assert!(std::mem::size_of::<ConnectionAttributes>() == 604);
        assert!(std::mem::size_of::<AvailableNetwork>() == 628);
    };

    #[link(name = "wlanapi")]
    extern "system" {
        fn WlanOpenHandle(client_version: u32, reserved: *mut c_void, negotiated: *mut u32, handle: *mut Handle) -> u32;
        fn WlanCloseHandle(handle: Handle, reserved: *mut c_void) -> u32;
        fn WlanEnumInterfaces(handle: Handle, reserved: *mut c_void, list: *mut *mut InterfaceInfoList) -> u32;
        fn WlanScan(
            handle: Handle,
            guid: *const Guid,
            ssid: *const Dot11Ssid,
            ie_data: *const c_void,
            reserved: *mut c_void,
        ) -> u32;
        fn WlanGetNetworkBssList(
            handle: Handle,
            guid: *const Guid,
            ssid: *const Dot11Ssid,
            bss_type: u32,
            security_enabled: i32,
            reserved: *mut c_void,
            list: *mut *mut BssList,
        ) -> u32;
        fn WlanQueryInterface(
            handle: Handle,
            guid: *const Guid,
            opcode: u32,
            reserved: *mut c_void,
            data_size: *mut u32,
            data: *mut *mut c_void,
            value_type: *mut u32,
        ) -> u32;
        fn WlanGetAvailableNetworkList(
            handle: Handle,
            guid: *const Guid,
            flags: u32,
            reserved: *mut c_void,
            list: *mut *mut AvailableNetworkList,
        ) -> u32;
        fn WlanFreeMemory(memory: *mut c_void);
    }

    /// Closes the client handle on drop.
    struct Client(Handle);

    impl Drop for Client {
        fn drop(&mut self) {
            // SAFETY: the handle came from a successful WlanOpenHandle and is
            // closed exactly once.
            unsafe { WlanCloseHandle(self.0, ptr::null_mut()) };
        }
    }

    /// Frees a WLAN-API-allocated buffer on drop.
    struct WlanBuf<T>(*mut T);

    impl<T> WlanBuf<T> {
        fn null() -> Self {
            WlanBuf(ptr::null_mut())
        }
    }

    impl<T> Drop for WlanBuf<T> {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: the pointer was returned by a WLAN API call and is
                // freed exactly once.
                unsafe { WlanFreeMemory(self.0.cast()) };
            }
        }
    }

    /// Variable-length array that follows a list header.
    ///
    /// SAFETY (caller): `first` points at the first of `count` valid,
    /// initialized elements living as long as `'a`.
    unsafe fn items<'a, T>(first: *const T, count: u32) -> &'a [T] {
        if count == 0 {
            &[]
        } else {
            std::slice::from_raw_parts(first, count as usize)
        }
    }

    fn utf16(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    fn ssid_string(s: &Dot11Ssid) -> String {
        let len = (s.len as usize).min(s.ssid.len());
        String::from_utf8_lossy(&s.ssid[..len]).into_owned()
    }

    fn mac(b: &[u8; 6]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(":")
    }

    /// Short name for DOT11_AUTH_ALGORITHM / DOT11_CIPHER_ALGORITHM.
    fn security_name(auth: u32, cipher: u32) -> Option<&'static str> {
        const CIPHER_WEP40: u32 = 0x01;
        const CIPHER_WEP104: u32 = 0x05;
        const CIPHER_WEP: u32 = 0x101;
        Some(match auth {
            1 if matches!(cipher, CIPHER_WEP40 | CIPHER_WEP104 | CIPHER_WEP) => "WEP",
            1 => "Open",
            2 => "WEP",
            3 => "WPA-Enterprise",
            4 => "WPA-Personal",
            6 => "WPA2-Enterprise",
            7 => "WPA2-Personal",
            8 | 11 => "WPA3-Enterprise",
            9 => "WPA3-Personal",
            10 => "OWE",
            _ => return None,
        })
    }

    fn location_denied() -> anyhow::Error {
        anyhow!(crate::ts(
            "Windows blocks Wi-Fi scanning while Location is off. Turn on Settings › Privacy & security › Location, including \"Let desktop apps access your location\", then scan again.",
            "Konum kapalıyken Windows Wi-Fi taramasını engelliyor. Ayarlar › Gizlilik ve güvenlik › Konum'u ve \"Masaüstü uygulamalarının konumunuza erişmesine izin ver\" seçeneğini açıp tekrar tarayın."
        ))
    }

    fn radio_off() -> anyhow::Error {
        anyhow!(crate::ts(
            "Wi-Fi is turned off. Turn it on (quick settings, the Wi-Fi key, or disable Airplane mode), then scan again.",
            "Wi-Fi kapalı. Hızlı ayarlardan, Wi-Fi tuşundan veya Uçak modunu kapatarak açın, sonra tekrar tarayın."
        ))
    }

    fn api_error(what: &str, code: u32) -> anyhow::Error {
        match code {
            ERROR_ACCESS_DENIED => location_denied(),
            ERROR_NOT_READY | ERROR_NDIS_DOT11_POWER_STATE_INVALID => radio_off(),
            _ => anyhow!(t!(
                "Wi-Fi scan failed ({what}, Windows error {code}).",
                "Wi-Fi taraması başarısız oldu ({what}, Windows hata kodu {code})."
            )),
        }
    }

    /// True when every radio of the interface is switched off (software or
    /// hardware). Unknown state counts as on.
    fn radio_is_off(client: &Client, guid: &Guid) -> bool {
        let mut size = 0u32;
        let mut data = WlanBuf::<RadioState>::null();
        // SAFETY: valid handle/GUID; out-pointers are valid locals. The
        // returned buffer is owned by `data` and freed on drop.
        let rc = unsafe {
            WlanQueryInterface(
                client.0,
                guid,
                WLAN_INTF_OPCODE_RADIO_STATE,
                ptr::null_mut(),
                &mut size,
                ptr::addr_of_mut!(data.0).cast(),
                ptr::null_mut(),
            )
        };
        if rc != ERROR_SUCCESS || data.0.is_null() || (size as usize) < std::mem::size_of::<u32>() {
            return false;
        }
        // SAFETY: the API returned a WLAN_RADIO_STATE; `count` is clamped
        // to the fixed array length.
        let state = unsafe { &*data.0 };
        let phys = &state.phys[..(state.count as usize).min(state.phys.len())];
        !phys.is_empty()
            && phys.iter().all(|p| p.software == DOT11_RADIO_STATE_OFF || p.hardware == DOT11_RADIO_STATE_OFF)
    }

    /// BSSID of the current connection, if connected.
    fn connected_bssid(client: &Client, guid: &Guid) -> Option<[u8; 6]> {
        let mut size = 0u32;
        let mut data = WlanBuf::<ConnectionAttributes>::null();
        // SAFETY: as in `radio_is_off`.
        let rc = unsafe {
            WlanQueryInterface(
                client.0,
                guid,
                WLAN_INTF_OPCODE_CURRENT_CONNECTION,
                ptr::null_mut(),
                &mut size,
                ptr::addr_of_mut!(data.0).cast(),
                ptr::null_mut(),
            )
        };
        if rc != ERROR_SUCCESS || data.0.is_null() || (size as usize) < std::mem::size_of::<ConnectionAttributes>() {
            return None;
        }
        // SAFETY: the API returned a full WLAN_CONNECTION_ATTRIBUTES.
        let attrs = unsafe { &*data.0 };
        (attrs.state == WLAN_INTERFACE_STATE_CONNECTED).then_some(attrs.association.bssid)
    }

    /// Security name per SSID from the available-network list (best effort).
    fn security_by_ssid(client: &Client, guid: &Guid) -> HashMap<Vec<u8>, &'static str> {
        let mut map = HashMap::new();
        let mut list = WlanBuf::<AvailableNetworkList>::null();
        // SAFETY: valid handle/GUID; the returned buffer is owned by `list`.
        let rc = unsafe { WlanGetAvailableNetworkList(client.0, guid, 0, ptr::null_mut(), &mut list.0) };
        if rc != ERROR_SUCCESS || list.0.is_null() {
            return map;
        }
        // SAFETY: the API returned a list whose `count` elements follow the
        // header; it lives until `list` is dropped at the end of this fn.
        let nets = unsafe { items(ptr::addr_of!((*list.0).items).cast::<AvailableNetwork>(), (*list.0).count) };
        for n in nets {
            if let Some(name) = security_name(n.auth_algorithm, n.cipher_algorithm) {
                let len = (n.ssid.len as usize).min(32);
                map.entry(n.ssid.ssid[..len].to_vec()).or_insert(name);
            }
        }
        map
    }

    pub fn scan() -> Result<Option<WifiScan>> {
        let mut negotiated = 0u32;
        let mut handle: Handle = ptr::null_mut();
        // SAFETY: out-pointers are valid locals.
        let rc = unsafe { WlanOpenHandle(2, ptr::null_mut(), &mut negotiated, &mut handle) };
        match rc {
            ERROR_SUCCESS => {}
            ERROR_SERVICE_NOT_ACTIVE | ERROR_SERVICE_DOES_NOT_EXIST | ERROR_SERVICE_DISABLED | ERROR_NOT_SUPPORTED => {
                return Ok(None)
            }
            code => return Err(api_error("WlanOpenHandle", code)),
        }
        let client = Client(handle);

        let mut ifaces = WlanBuf::<InterfaceInfoList>::null();
        // SAFETY: valid handle; the returned buffer is owned by `ifaces`.
        let rc = unsafe { WlanEnumInterfaces(client.0, ptr::null_mut(), &mut ifaces.0) };
        if rc != ERROR_SUCCESS {
            return Err(api_error("WlanEnumInterfaces", rc));
        }
        if ifaces.0.is_null() {
            return Ok(None);
        }
        // SAFETY: the API returned a list whose `count` elements follow the
        // header; it lives as long as `ifaces`.
        let list = unsafe { items(ptr::addr_of!((*ifaces.0).items).cast::<InterfaceInfo>(), (*ifaces.0).count) };
        let Some(iface) = list.iter().find(|i| i.state == WLAN_INTERFACE_STATE_CONNECTED).or(list.first()) else {
            return Ok(None);
        };
        let guid = iface.guid;
        let description = utf16(&iface.description);

        if iface.state == WLAN_INTERFACE_STATE_NOT_READY || radio_is_off(&client, &guid) {
            return Err(radio_off());
        }

        // SAFETY: valid handle/GUID; no SSID or IE data.
        let rc = unsafe { WlanScan(client.0, &guid, ptr::null(), ptr::null(), ptr::null_mut()) };
        match rc {
            ERROR_SUCCESS => std::thread::sleep(std::time::Duration::from_millis(3500)),
            ERROR_ACCESS_DENIED => return Err(location_denied()),
            // A scan may already be running or be refused while connecting;
            // the cached BSS list is still useful.
            _ => {}
        }

        let mut bss = WlanBuf::<BssList>::null();
        // SAFETY: valid handle/GUID; the returned buffer is owned by `bss`.
        let rc = unsafe {
            WlanGetNetworkBssList(client.0, &guid, ptr::null(), DOT11_BSS_TYPE_ANY, 0, ptr::null_mut(), &mut bss.0)
        };
        if rc != ERROR_SUCCESS {
            return Err(api_error("WlanGetNetworkBssList", rc));
        }

        let current = connected_bssid(&client, &guid);
        let security = security_by_ssid(&client, &guid);

        let mut networks = Vec::new();
        if !bss.0.is_null() {
            // SAFETY: as for the interface list; lives as long as `bss`.
            let entries = unsafe { items(ptr::addr_of!((*bss.0).items).cast::<BssEntry>(), (*bss.0).count) };
            for e in entries {
                let mhz = e.ch_center_frequency_khz / 1000;
                let (Some(band), Some(channel)) = (band_from_freq_mhz(mhz), channel_from_freq_mhz(mhz)) else {
                    continue;
                };
                let len = (e.ssid.len as usize).min(32);
                networks.push(WifiNetwork {
                    ssid: ssid_string(&e.ssid),
                    bssid: Some(mac(&e.bssid)),
                    channel,
                    band,
                    signal_dbm: e.rssi,
                    security: security.get(&e.ssid.ssid[..len]).map(|s| s.to_string()),
                    connected: current == Some(e.bssid),
                });
            }
        }

        Ok(Some(WifiScan { interface: Some(description), networks }))
    }
}

// --------------------------------------------------------------- open URL

/// Opens `url` through Explorer, which passes it to the already running,
/// non-elevated shell, so the browser does not inherit administrator rights.
pub fn open_url(url: &str) -> Result<()> {
    crate::cmd::command("explorer.exe")
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!(t!("Could not open the browser: {e}", "Tarayıcı açılamadı: {e}")))
}
