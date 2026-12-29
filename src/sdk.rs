use crate::{config, download};
use anyhow::{Context, Result, ensure};
use semver::Version;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn parse(input: &str) -> Result<Version> {
    let s = input.trim();
    let s = s.strip_prefix("go").unwrap_or(s);
    ensure!(
        s.bytes().all(|b| b.is_ascii_digit() || b == b'.'),
        "invalid Go version {input:?}"
    );
    let v = if s.matches('.').count() == 1 {
        format!("{s}.0")
    } else {
        s.into()
    };
    Version::parse(&v).with_context(|| format!("invalid Go version {input:?}"))
}
pub fn select<'a>(
    input: &str,
    versions: impl Iterator<Item = &'a Version>,
) -> Result<Option<Version>> {
    let want = parse(input)?;
    let partial = input.matches('.').count() == 1;
    Ok(versions
        .filter(|v| **v == want || partial && (v.major, v.minor) == (want.major, want.minor))
        .max()
        .cloned())
}
pub fn binary(root: &Path) -> PathBuf {
    root.join("bin")
        .join(format!("go{}", env::consts::EXE_SUFFIX))
}
pub fn versions() -> Result<PathBuf> {
    Ok(std::path::absolute(config::data()?.join("versions"))?)
}
fn managed() -> Result<BTreeSet<Version>> {
    let mut out = BTreeSet::new();
    let dir = versions()?;
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name();
            if let Ok(v) = parse(&name.to_string_lossy())
                && name == format!("go{v}").as_str()
                && binary(&entry.path()).is_file()
            {
                out.insert(v);
            }
        }
    }
    Ok(out)
}
pub fn index() -> Result<()> {
    let installed: Vec<_> = managed()?.iter().map(|v| format!("go{v}")).collect();
    let data = config::data()?;
    let tmp = tempfile::NamedTempFile::new_in(&data)?;
    serde_json::to_writer_pretty(tmp.as_file(), &serde_json::json!({"installed":installed}))?;
    tmp.persist(data.join("versions.json"))?;
    Ok(())
}
pub fn uninstall(input: &str) -> Result<()> {
    let v = select(input, managed()?.iter())?.context("no matching gom-managed SDK")?;
    let root = versions()?.join(format!("go{v}"));
    ensure!(!root.is_symlink(), "refusing to remove linked SDK");
    fs::remove_dir_all(root)?;
    index()?;
    println!("Uninstalled go{v}");
    Ok(())
}

#[derive(Debug)]
pub struct Sdk {
    pub version: Version,
    root: PathBuf,
    source: &'static str,
}

fn candidates() -> BTreeSet<PathBuf> {
    let mut bins = BTreeSet::new();
    for dir in
        env::split_paths(&env::var_os("PATH").unwrap_or_default()).filter(|p| p.is_absolute())
    {
        bins.insert(dir.join(format!("go{}", env::consts::EXE_SUFFIX)));
    }
    if let Some(root) = config::var("GOROOT") {
        bins.insert(binary(Path::new(&root)));
    }
    if cfg!(windows) {
        if let Some(p) = config::var("ProgramFiles") {
            bins.insert(binary(&PathBuf::from(p).join("Go")));
        }
    } else {
        for root in [
            "/usr/local/go",
            "/usr/lib/go",
            "/opt/homebrew",
            "/usr/local",
        ] {
            bins.insert(binary(Path::new(root)));
        }
        for base in ["/opt/homebrew", "/usr/local"] {
            for suffix in ["Cellar/go*/*", "opt/go*"] {
                for root in glob::glob(&format!("{base}/{suffix}")).unwrap().flatten() {
                    bins.insert(binary(&root));
                    bins.insert(binary(&root.join("libexec")));
                }
            }
        }
    }
    if let Ok(home) = config::home() {
        bins.insert(binary(&home.join("go")));
        if let Ok(entries) = fs::read_dir(home.join("sdk")) {
            for e in entries.flatten() {
                if e.file_name().to_string_lossy().starts_with("go") {
                    bins.insert(binary(&e.path()));
                }
            }
        }
    }
    bins
}

fn inspect(bin: &Path) -> Option<Sdk> {
    let path = fs::canonicalize(bin).ok()?;
    let mut root = path.parent()?.parent()?.to_owned();
    let version = fs::read_to_string(root.join("VERSION"))
        .ok()
        .and_then(|s| parse(s.lines().next()?).ok())
        .or_else(|| {
            let query = |args: &[&str]| {
                let out = Command::new(bin)
                    .args(args)
                    .env_remove("GOROOT")
                    .env("GOTOOLCHAIN", "local")
                    .output()
                    .ok()?;
                out.status
                    .success()
                    .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
            };
            root = PathBuf::from(query(&["env", "GOROOT"])?);
            parse(query(&["version"])?.split_whitespace().nth(2)?).ok()
        })?;
    let name = root.to_string_lossy().to_lowercase();
    let source = if name.contains("homebrew") || name.contains("/cellar/") {
        "homebrew"
    } else if name == "/usr/local/go" || name.ends_with(r"program files\go") {
        "official"
    } else {
        "system"
    };
    Some(Sdk {
        version,
        root,
        source,
    })
}
fn discover() -> Result<BTreeMap<Version, Sdk>> {
    let mut map = BTreeMap::new();
    let rank = |s: &Sdk| match s.source {
        "official" => 2,
        "homebrew" => 1,
        _ => 0,
    };
    for bin in candidates().iter().filter(|p| p.is_file()) {
        if let Some(sdk) = inspect(bin)
            && map
                .get(&sdk.version)
                .is_none_or(|old| rank(old) < rank(&sdk))
        {
            map.insert(sdk.version.clone(), sdk);
        }
    }
    for version in managed()? {
        let root = versions()?.join(format!("go{version}"));
        map.insert(
            version.clone(),
            Sdk {
                version,
                root,
                source: "gom",
            },
        );
    }
    Ok(map)
}
pub fn best_available() -> Result<Option<Sdk>> {
    Ok(discover()?.into_iter().next_back().map(|(_, sdk)| sdk))
}
pub fn find(input: &str) -> Result<Sdk> {
    let version = parse(input)?;
    let root = versions()?.join(format!("go{version}"));
    if input.matches('.').count() == 2 && binary(&root).is_file() {
        return Ok(Sdk {
            version,
            root,
            source: "gom",
        });
    }
    let mut map = discover()?;
    let v = select(input, map.keys())?
        .with_context(|| format!("Go {input} not installed. Run gom go install {input}"))?;
    Ok(map.remove(&v).unwrap())
}
pub fn list(verbose: bool) -> Result<()> {
    let map = discover()?;
    let global = config::global()?
        .map(|v| select(&v, map.keys()))
        .transpose()?
        .flatten();
    println!("Installed:");
    if map.is_empty() {
        println!("  (none)");
    }
    for (v, s) in map.iter().rev() {
        let marker = if global.as_ref() == Some(v) {
            " (global default)"
        } else {
            ""
        };
        let path = if verbose {
            format!(" {}", s.root.display())
        } else {
            String::new()
        };
        println!("  go{v}  [{}]{marker}{path}", s.source);
    }
    match download::releases() {
        Err(e) => eprintln!("warning: could not fetch available versions: {e:#}"),
        Ok(all) => {
            println!("\nAvailable (latest stable minor versions):");
            let mut seen = BTreeSet::new();
            for v in all.keys().rev() {
                if seen.insert((v.major, v.minor)) {
                    println!(
                        "  go{v}{}",
                        if map.contains_key(v) {
                            " [installed]"
                        } else {
                            ""
                        }
                    );
                }
            }
            if verbose {
                println!("{} patch releases in supported minors", all.len());
            }
        }
    }
    Ok(())
}

pub fn command(dir: &Path, sdk: Option<&Sdk>) -> Result<Command> {
    let mut cmd = if let Some(s) = sdk {
        let mut cmd = Command::new(binary(&s.root));
        let path = env::var_os("PATH").unwrap_or_default();
        let paths = std::iter::once(s.root.join("bin")).chain(env::split_paths(&path));
        cmd.env("GOROOT", &s.root)
            .env("GOTOOLCHAIN", "local")
            .env("PATH", env::join_paths(paths)?);
        cmd
    } else {
        let path = env::var_os("PATH").unwrap_or_default();
        let bin=env::split_paths(&path).filter(|p|p.is_absolute()).map(|p|p.join(format!("go{}",env::consts::EXE_SUFFIX))).find(|p|p.is_file()).context("Go not found in PATH. Run gom go list, gom go install <version> and gom go use <version> --global")?;
        Command::new(bin)
    };
    cmd.current_dir(dir);
    Ok(cmd)
}
pub fn resolve(dir: &Path) -> Result<Option<Sdk>> {
    config::resolve(dir)?.map(|v| find(&v)).transpose()
}
