//! Administrator / root elevation. asbrun requires elevated rights for every
//! operation; the GUI relaunches itself elevated when started without them.

use anyhow::Result;

/// Argument added to the elevated relaunch, so a failed elevation can't loop.
pub const ELEVATED_FLAG: &str = "--elevated";

pub fn is_elevated() -> bool {
    crate::platform::is_elevated()
}

/// Arguments passed to the elevated instance: the loop guard and the
/// current language (the elevated user may not share our saved settings).
fn relaunch_args() -> Vec<String> {
    vec![
        ELEVATED_FLAG.to_string(),
        crate::i18n::LANG_FLAG.to_string(),
        crate::i18n::lang().code().to_string(),
    ]
}

/// True if this process was started by [`relaunch_elevated`].
pub fn was_relaunched() -> bool {
    std::env::args().any(|a| a == ELEVATED_FLAG)
}

/// Starts this executable again with administrator/root rights.
///
/// `Ok(())` means the elevated instance was started (on Linux: has run and
/// exited), so the current, unprivileged process should exit. `Err` means the
/// user cancelled or elevation is not possible.
pub fn relaunch_elevated() -> Result<()> {
    imp::relaunch()
}

/// Hint shown to the user on how to run with elevated rights.
pub fn how_to_elevate() -> &'static str {
    if cfg!(windows) {
        crate::ts(
            "Right-click the app and choose \"Run as administrator\", or open the terminal as administrator.",
            "Uygulamaya sağ tıklayıp \"Yönetici olarak çalıştır\" seçin veya terminali yönetici olarak açın.",
        )
    } else {
        crate::ts(
            "Run the command with sudo, e.g. `sudo asbrun flush`.",
            "Komutu sudo ile çalıştırın, ör. `sudo asbrun flush`.",
        )
    }
}

#[cfg(windows)]
mod imp {
    use anyhow::{bail, Result};
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;

    const SW_SHOWNORMAL: i32 = 1;

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_cmd: i32,
        ) -> isize;
    }

    fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain(Some(0)).collect()
    }

    pub fn relaunch() -> Result<()> {
        let exe = std::env::current_exe()?;
        let verb = wide("runas");
        let file = wide(&exe);
        let params = wide(super::relaunch_args().join(" "));
        // SAFETY: all strings are NUL-terminated UTF-16 buffers that outlive the call.
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                params.as_ptr(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecute returns a value > 32 on success. The UAC prompt being
        // declined yields SE_ERR_ACCESSDENIED (5).
        match code {
            c if c > 32 => Ok(()),
            5 => bail!("{}", t!("Administrator permission was not granted (UAC prompt declined).", "Yönetici izni verilmedi (UAC penceresi reddedildi).")),
            c => bail!("{}", t!("Could not restart as administrator (ShellExecute error code {c}).", "Yönetici olarak yeniden başlatılamadı (ShellExecute hata kodu {c}).")),
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use anyhow::{bail, Result};

    pub fn relaunch() -> Result<()> {
        let exe = std::env::current_exe()?;
        let exe = exe.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
        // Runs in the background so osascript returns as soon as the password
        // dialog is accepted; the GUI keeps running as root.
        let script = format!(
            "do shell script quoted form of \"{exe}\" & \" {} > /dev/null 2>&1 &\" with administrator privileges",
            super::relaunch_args().join(" ")
        );
        match crate::cmd::run("osascript", &["-e", &script]) {
            Ok(_) => Ok(()),
            Err(e) if e.to_string().contains("-128") => bail!("{}", t!("Administrator permission was not granted (password prompt cancelled).", "Yönetici izni verilmedi (parola penceresi iptal edildi).")),
            Err(e) => Err(e.context(t!("Could not restart as administrator", "Yönetici olarak yeniden başlatılamadı"))),
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use anyhow::{bail, Context, Result};
    use std::process::Command;

    pub fn relaunch() -> Result<()> {
        if !crate::cmd::exists("pkexec") {
            bail!("{}", t!("pkexec not found. Start the app with `sudo -E asbrun-gui`.", "pkexec bulunamadı. Uygulamayı `sudo -E asbrun-gui` ile başlatın."));
        }
        let exe = std::env::current_exe()?;
        let mut cmd = Command::new("pkexec");
        // pkexec clears the environment; pass what a GUI needs to reach the
        // user's display server and session bus.
        cmd.arg("/usr/bin/env");
        for var in ["DISPLAY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS", "LANG"] {
            if let Ok(v) = std::env::var(var) {
                cmd.arg(format!("{var}={v}"));
            }
        }
        match std::env::var("XAUTHORITY") {
            Ok(v) => {
                cmd.arg(format!("XAUTHORITY={v}"));
            }
            Err(_) => {
                if let Ok(home) = std::env::var("HOME") {
                    let xa = format!("{home}/.Xauthority");
                    if std::path::Path::new(&xa).exists() {
                        cmd.arg(format!("XAUTHORITY={xa}"));
                    }
                }
            }
        }
        cmd.arg(exe).args(super::relaunch_args());
        // pkexec waits for the elevated GUI to exit; this process has no
        // window yet, so waiting is invisible to the user.
        let status = cmd.status().with_context(|| t!("Could not run pkexec", "pkexec çalıştırılamadı"))?;
        match status.code() {
            Some(126) | Some(127) => bail!("{}", t!("Administrator permission was not granted (authentication cancelled or denied).", "Yönetici izni verilmedi (kimlik doğrulama iptal edildi veya reddedildi).")),
            _ => Ok(()),
        }
    }
}
