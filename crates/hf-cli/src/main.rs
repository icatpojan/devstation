//! `hf` — DevStation command line.
//!
//! The shims in `~/.devstation/bin` (`php.cmd`, `node.cmd`, …) call
//! `hf exec <tool>`, which resolves the right runtime version for the
//! current directory and forwards all arguments and the exit code.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, bail, Result};
use hf_core::{node, php, resolver, sites, Config, Paths};

const HELP: &str = "DevStation CLI

USAGE:
  hf exec <tool> [args…]     Run php/composer/node/npm/npx/mysql/psql/… with the project's version
  hf which <tool>            Show which binary would be used here
  hf sites                   List sites
  hf park [dir]              Serve every sub-folder of dir as <folder>.<tld>
  hf unpark [dir]            Stop parking a directory
  hf link [name]             Serve the current folder as <name>.<tld>
  hf unlink <name>           Remove a linked site
  hf isolate php <ver>       Pin the current site to a PHP version (e.g. 8.3)
  hf isolate node <ver>      Pin the current site to a Node version (e.g. 22)
  hf use php|node <ver>      Write .php-version / .node-version in the current folder
  hf secure|unsecure [name]  Toggle HTTPS for a site (reload the web server in the app)
  hf php | hf node           List installed versions
  hf version                 Print version

Changes to sites are applied by the DevStation app (Web Server › Reload).";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("hf: {e:#}");
            std::process::exit(1);
        }
    }
}

fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn current_site(paths: &Paths, cfg: &Config, name: Option<&String>) -> Result<String> {
    if let Some(n) = name {
        return Ok(n.clone());
    }
    let here = cwd();
    sites::list(paths, cfg)
        .into_iter()
        .filter(|s| hf_core::util::path_eq_prefix(&here, Path::new(&s.path)))
        .max_by_key(|s| s.path.len())
        .map(|s| s.name)
        .ok_or_else(|| anyhow!("the current folder is not a DevStation site (use `hf link` or `hf park`)"))
}

fn run(args: &[String]) -> Result<i32> {
    let paths = Paths::new();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("help");
    match cmd {
        "exec" => {
            let tool = args.get(1).ok_or_else(|| anyhow!("usage: hf exec <tool> [args…]"))?;
            let cfg = Config::load(&paths);
            let r = resolver::resolve(&paths, &cfg, tool, &cwd())?;
            let sep = if cfg!(windows) { ";" } else { ":" };
            let mut path_parts: Vec<String> = r.path_dirs.iter().map(|d| d.to_string_lossy().to_string()).collect();
            path_parts.push(std::env::var("PATH").unwrap_or_default());
            let status = Command::new(&r.program)
                .args(&r.prefix_args)
                .args(&args[2..])
                .env("PATH", path_parts.join(sep))
                .status()
                .map_err(|e| anyhow!("failed to run {}: {e}", r.program.display()))?;
            Ok(status.code().unwrap_or(1))
        }
        "which" => {
            let tool = args.get(1).ok_or_else(|| anyhow!("usage: hf which <tool>"))?;
            let cfg = Config::load(&paths);
            let r = resolver::resolve(&paths, &cfg, tool, &cwd())?;
            println!("{} {}", r.program.display(), r.prefix_args.join(" "));
            Ok(0)
        }
        "sites" => {
            let cfg = Config::load(&paths);
            for s in sites::list(&paths, &cfg) {
                println!(
                    "{:<32} php {:<5} {:<10} {}",
                    s.url,
                    s.php.unwrap_or_else(|| "-".into()),
                    s.framework.unwrap_or_default(),
                    s.path
                );
            }
            Ok(0)
        }
        "park" | "unpark" => {
            let dir = args.get(1).map(PathBuf::from).unwrap_or_else(cwd);
            let dir = dir.canonicalize().unwrap_or(dir);
            let d = dir.to_string_lossy().trim_start_matches(r"\\?\").to_string();
            let mut cfg = Config::load(&paths);
            if cmd == "park" {
                sites::park(&mut cfg, &d)?;
                println!("Parked {d}");
            } else {
                cfg.parked.retain(|p| !p.eq_ignore_ascii_case(&d));
                println!("Unparked {d}");
            }
            cfg.save(&paths)?;
            Ok(0)
        }
        "link" => {
            let d = cwd().to_string_lossy().to_string();
            let mut cfg = Config::load(&paths);
            let name = sites::link(&mut cfg, &d, args.get(1).map(|s| s.as_str()))?;
            cfg.save(&paths)?;
            println!("Linked {name}.{} -> {d}", cfg.tld);
            Ok(0)
        }
        "unlink" => {
            let name = args.get(1).ok_or_else(|| anyhow!("usage: hf unlink <name>"))?;
            let mut cfg = Config::load(&paths);
            cfg.linked.retain(|l| &l.name != name);
            cfg.save(&paths)?;
            println!("Unlinked {name}");
            Ok(0)
        }
        "isolate" => {
            let (kind, ver) = (args.get(1), args.get(2));
            let (Some(kind), Some(ver)) = (kind, ver) else { bail!("usage: hf isolate php|node <version>") };
            let mut cfg = Config::load(&paths);
            let site = current_site(&paths, &cfg, None)?;
            let entry = cfg.sites.entry(site.clone()).or_default();
            match kind.as_str() {
                "php" => entry.php = Some(hf_core::util::minor_of(ver)),
                "node" => entry.node = Some(ver.clone()),
                _ => bail!("unknown runtime '{kind}'"),
            }
            cfg.save(&paths)?;
            println!("{site} now uses {kind} {ver}");
            Ok(0)
        }
        "use" => {
            let (Some(kind), Some(ver)) = (args.get(1), args.get(2)) else { bail!("usage: hf use php|node <version>") };
            let file = match kind.as_str() {
                "php" => ".php-version",
                "node" => ".node-version",
                _ => bail!("unknown runtime '{kind}'"),
            };
            std::fs::write(cwd().join(file), format!("{ver}\n"))?;
            println!("Wrote {file} ({ver})");
            Ok(0)
        }
        "secure" | "unsecure" => {
            let mut cfg = Config::load(&paths);
            let site = current_site(&paths, &cfg, args.get(1))?;
            cfg.sites.entry(site.clone()).or_default().secured = cmd == "secure";
            cfg.save(&paths)?;
            println!("{site}: HTTPS {}", if cmd == "secure" { "enabled" } else { "disabled" });
            Ok(0)
        }
        "php" => {
            let cfg = Config::load(&paths);
            for p in php::list(&paths, &cfg) {
                println!("{} {:<8} {}", if p.is_default { "*" } else { " " }, p.version, p.path);
            }
            Ok(0)
        }
        "node" => {
            let cfg = Config::load(&paths);
            for n in node::list(&paths, &cfg) {
                println!("{} {:<10} {}", if n.is_default { "*" } else { " " }, n.version, n.path);
            }
            Ok(0)
        }
        "version" | "--version" | "-V" => {
            println!("hf {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        _ => {
            println!("{HELP}");
            Ok(if cmd == "help" || cmd == "--help" || cmd == "-h" { 0 } else { 1 })
        }
    }
}
