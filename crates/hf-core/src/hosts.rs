//! Keeps a managed block of `127.0.0.1 <site>.<tld>` entries in the hosts file.

use anyhow::{bail, Result};

use crate::paths::Paths;
use crate::platform;

const BEGIN: &str = "# >>> DevStation (managed, do not edit)";
const END: &str = "# <<< DevStation";

pub fn render(current: &str, domains: &[String]) -> String {
    let mut out: Vec<&str> = vec![];
    let mut skipping = false;
    for line in current.lines() {
        if line.trim() == BEGIN {
            skipping = true;
            continue;
        }
        if line.trim() == END {
            skipping = false;
            continue;
        }
        if !skipping {
            out.push(line);
        }
    }
    while out.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        out.pop();
    }
    let mut s = out.join("\r\n");
    if !domains.is_empty() {
        s.push_str("\r\n\r\n");
        s.push_str(BEGIN);
        s.push_str("\r\n");
        for d in domains {
            s.push_str(&format!("127.0.0.1 {d}\r\n"));
        }
        s.push_str(END);
    }
    s.push_str("\r\n");
    s
}

/// Syncs the hosts file. Returns `true` when it was changed. Prompts for
/// elevation (UAC) only when a change is needed and direct write fails.
pub fn sync(paths: &Paths, domains: &[String]) -> Result<bool> {
    let hosts = platform::hosts_file();
    let current = std::fs::read_to_string(&hosts).unwrap_or_default();
    let desired = render(&current, domains);
    if normalize(&current) == normalize(&desired) {
        return Ok(false);
    }
    if std::fs::write(&hosts, &desired).is_ok() {
        return Ok(true);
    }
    let tmp = paths.run().join("hosts.new");
    std::fs::write(&tmp, &desired)?;
    let script = format!(
        "Copy-Item -LiteralPath '{}' -Destination '{}' -Force",
        tmp.display().to_string().replace('\'', "''"),
        hosts.display().to_string().replace('\'', "''")
    );
    let (ok, out) = platform::powershell_elevated(&script);
    if !ok {
        bail!("could not update hosts file (elevation denied?): {}", out.trim());
    }
    Ok(true)
}

fn normalize(s: &str) -> String {
    s.replace("\r\n", "\n").trim_end().to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn renders_block() {
        let cur = "127.0.0.1 localhost\r\n";
        let a = super::render(cur, &["a.test".into()]);
        assert!(a.contains("127.0.0.1 a.test"));
        let b = super::render(&a, &["b.test".into()]);
        assert!(!b.contains("a.test") && b.contains("b.test"));
        let c = super::render(&b, &[]);
        assert_eq!(super::normalize(&c), super::normalize(cur));
    }
}
