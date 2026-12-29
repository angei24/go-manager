use crate::{config, run, sdk};
use anyhow::{Context, Result, ensure};
use std::{env::consts::EXE_SUFFIX, fs, path::Path};

#[derive(clap::Subcommand)]
pub enum Tool {
    /// List executables and their Go build versions
    List,
    /// Install packages, defaulting to @latest
    Install {
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// Remove executables by name
    Uninstall {
        #[arg(required = true)]
        names: Vec<String>,
    },
}
fn executable(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if !path.is_file()
        || name.starts_with('.')
        || [".sum", ".mod", ".txt", ".md"]
            .iter()
            .any(|s| name.ends_with(s))
    {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        name.to_ascii_lowercase().ends_with(".exe")
    }
}
fn list(dir: &Path, bin: &Path) -> Result<()> {
    let mut paths = Vec::new();
    if bin.try_exists()? {
        for entry in fs::read_dir(bin)? {
            let path = entry?.path();
            if executable(&path) {
                paths.push(path);
            }
        }
    }
    if paths.is_empty() {
        println!(
            "No tools in {}\nInstall with: gom tool install <package>",
            bin.display()
        );
        return Ok(());
    }
    paths.sort();
    let selected = sdk::resolve(dir).ok().flatten();
    let output = sdk::command(dir, selected.as_ref())
        .ok()
        .and_then(|mut cmd| cmd.arg("version").args(&paths).output().ok());
    let text = output
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    println!("Tools in {}:", bin.display());
    for path in paths {
        let version = text
            .lines()
            .filter_map(|line| line.rsplit_once(": "))
            .find(|(p, v)| Path::new(p) == path && v.starts_with("go"))
            .map(|(_, v)| v)
            .unwrap_or("");
        println!(
            "  {:12} {version}",
            path.file_name().unwrap().to_string_lossy()
        );
    }
    Ok(())
}
pub fn execute(action: Tool, dir: &Path, verbose: bool) -> Result<()> {
    let bin = config::bin()?;
    match action {
        Tool::List => list(dir, &bin)?,
        Tool::Install { packages } => {
            let selected = sdk::resolve(dir)?;
            fs::create_dir_all(&bin)?;
            for pkg in packages {
                let spec = if pkg.contains('@') {
                    pkg
                } else {
                    format!("{pkg}@latest")
                };
                run(
                    sdk::command(dir, selected.as_ref())?
                        .env("GOBIN", &bin)
                        .args(["install", &spec]),
                    verbose,
                )?;
                println!("Installed {spec} in {}", bin.display());
            }
        }
        Tool::Uninstall { names } => {
            for name in names {
                ensure!(
                    !name.starts_with('.') && !name.contains(['/', '\\', ':']) && !name.is_empty(),
                    "invalid tool name {name:?}"
                );
                let path = if cfg!(windows) && !name.to_lowercase().ends_with(".exe") {
                    bin.join(format!("{name}{EXE_SUFFIX}"))
                } else {
                    bin.join(&name)
                };
                ensure!(
                    executable(&path),
                    "tool {name:?} not found in {}",
                    bin.display()
                );
                fs::remove_file(&path).with_context(|| format!("remove {}", path.display()))?;
                println!("Uninstalled {}", path.display());
            }
        }
    }
    Ok(())
}
