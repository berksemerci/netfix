//! Shared helper for running external system commands.

use anyhow::{bail, Context, Result};
use std::process::Command;

/// Creates a `Command` that never shows a window. The GUI has no console, so
/// on Windows every console program (ipconfig, netsh, powershell, reg...)
/// would otherwise flash its own console window.
pub fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Runs `program args...`, returns combined stdout+stderr on success.
/// Fails with the command output if the exit status is non-zero.
pub fn run(program: &str, args: &[&str]) -> Result<String> {
    let output = command(program)
        .args(args)
        .output()
        .with_context(|| t!("Could not run '{program}' (command not found?)", "'{program}' çalıştırılamadı (komut bulunamadı mı?)"))?;

    let mut text = decode(&output.stdout);
    let err = decode(&output.stderr);
    if !err.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&err);
    }

    if !output.status.success() {
        bail!(
            "'{} {}' başarısız oldu ({}):\n{}",
            program,
            args.join(" "),
            output.status,
            text.trim()
        );
    }
    Ok(text.trim().to_string())
}

/// Decodes command output. Valid UTF-8 (PowerShell, Unix tools) is used as is;
/// otherwise on Windows the bytes are decoded from the console's OEM code page
/// (e.g. cp857 on Turkish systems), which ipconfig/netsh/reg write when piped.
/// Bytes that are valid UTF-8 are taken as UTF-8 (OEM text with Turkish letters is not).
fn decode(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    #[cfg(windows)]
    if let Some(s) = oem::decode(bytes) {
        return s;
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(windows)]
mod oem {
    const CP_OEMCP: u32 = 1;

    #[link(name = "kernel32")]
    extern "system" {
        fn MultiByteToWideChar(
            code_page: u32,
            flags: u32,
            src: *const u8,
            src_len: i32,
            dst: *mut u16,
            dst_len: i32,
        ) -> i32;
    }

    pub fn decode(bytes: &[u8]) -> Option<String> {
        if bytes.is_empty() || bytes.len() > i32::MAX as usize {
            return None;
        }
        // ipconfig/netsh write in the system OEM code page when piped, even if the
        // console itself is set to UTF-8 (65001).
        let cp = CP_OEMCP;
        let len = bytes.len() as i32;
        // SAFETY: pointers/lengths come from valid slices; first call only sizes.
        let needed = unsafe { MultiByteToWideChar(cp, 0, bytes.as_ptr(), len, std::ptr::null_mut(), 0) };
        if needed <= 0 {
            return None;
        }
        let mut buf = vec![0u16; needed as usize];
        let written = unsafe { MultiByteToWideChar(cp, 0, bytes.as_ptr(), len, buf.as_mut_ptr(), needed) };
        if written <= 0 {
            return None;
        }
        buf.truncate(written as usize);
        Some(String::from_utf16_lossy(&buf))
    }
}

/// Like `run`, but never fails: returns Ok(output) or the error text. Useful for
/// best-effort steps (e.g. restarting a cache service that may not exist).
pub fn run_lenient(program: &str, args: &[&str]) -> String {
    match run(program, args) {
        Ok(s) => s,
        Err(e) => t!("(warning) {e}", "(uyarı) {e}"),
    }
}

/// True if `text` is a warning produced by [`run_lenient`] (in any language).
pub fn is_lenient_warning(text: &str) -> bool {
    text.starts_with("(warning)") || text.starts_with("(uyarı)")
}

/// True if `program` can be found on PATH.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn exists(program: &str) -> bool {
    let finder = if cfg!(windows) { "where" } else { "which" };
    command(finder)
        .arg(program)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
