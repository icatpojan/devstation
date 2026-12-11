//! Platform specific helpers. Windows is the first-class target; other
//! platforms compile but report unsupported operations.

use std::path::PathBuf;
use std::process::Command;

pub const EXE: &str = std::env::consts::EXE_SUFFIX;

/// Key used in the download catalog for the current platform.
pub fn platform_key() -> &'static str {
    if cfg!(all(windows, target_arch = "x86_64")) {
        "windows-x64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "macos-arm64"
    } else if cfg!(target_os = "macos") {
        "macos-x64"
    } else {
        "linux-x64"
    }
}

pub fn exe(name: &str) -> String {
    if name.ends_with(EXE) {
        name.to_string()
    } else {
        format!("{name}{EXE}")
    }
}

/// A `std::process::Command` that never pops up a console window on Windows.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

pub fn hosts_file() -> PathBuf {
    if cfg!(windows) {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        PathBuf::from(root).join("System32\\drivers\\etc\\hosts")
    } else {
        PathBuf::from("/etc/hosts")
    }
}

/// Runs a PowerShell script and returns (success, stdout+stderr).
pub fn powershell(script: &str) -> (bool, String) {
    match command("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output()
    {
        Ok(o) => {
            let mut s = String::from_utf8_lossy(&o.stdout).to_string();
            s.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.success(), s)
        }
        Err(e) => (false, e.to_string()),
    }
}

/// Runs a PowerShell script elevated (UAC prompt) and waits for it.
pub fn powershell_elevated(script: &str) -> (bool, String) {
    use base64::Engine;
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    let outer = format!(
        "try {{ $p = Start-Process -FilePath powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden \
         -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-EncodedCommand','{encoded}'; exit $p.ExitCode }} \
         catch {{ Write-Error $_; exit 1 }}"
    );
    powershell(&outer)
}

/// Opens a file, folder or URL with the OS default handler.
pub fn open(target: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        Command::new("explorer.exe").arg(target).spawn().map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(target).spawn().map(|_| ())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(target).spawn().map(|_| ())
    }
}

/// Opens a new terminal window in `dir`, optionally running `cmdline`.
/// `path_prefix` is prepended to PATH so HerdForMe shims win.
pub fn open_terminal(dir: &str, cmdline: Option<&str>, path_prefix: &str) -> std::io::Result<()> {
    let path = format!("{};{}", path_prefix, std::env::var("PATH").unwrap_or_default());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let inner = match cmdline {
            Some(c) => format!("/K \"cd /d \"{dir}\" && {c}\""),
            None => format!("/K \"cd /d \"{dir}\"\""),
        };
        Command::new("cmd.exe")
            .raw_arg(format!("/C start \"DevStation\" cmd.exe {inner}"))
            .env("PATH", path)
            .current_dir(dir)
            .spawn()
            .map(|_| ())
    }
    #[cfg(not(windows))]
    {
        let _ = (cmdline, path);
        Command::new("x-terminal-emulator").current_dir(dir).spawn().map(|_| ())
    }
}

/// Is a TCP port on 127.0.0.1 free to bind?
pub fn port_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

/// Kills a process and all of its children.
pub fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        let _ = command("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .output();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
    }
}
