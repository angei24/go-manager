use anyhow::{Context, Result};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

pub fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|s| !s.is_empty())
}
pub fn home() -> Result<PathBuf> {
    env::home_dir().context("cannot determine home directory")
}
pub fn data() -> Result<PathBuf> {
    if let Some(dir) = var("GOM_DATA_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let base = var("XDG_DATA_HOME").or_else(|| {
        if cfg!(windows) {
            var("LOCALAPPDATA")
        } else {
            None
        }
    });
    Ok(match base {
        Some(p) => PathBuf::from(p),
        None => home()?.join(".local/share"),
    }
    .join("gom"))
}
pub fn bin() -> Result<PathBuf> {
    if let Some(dir) = var("GOBIN") {
        return Ok(std::path::absolute(dir)?);
    }
    let path = var("GOPATH").and_then(|s| env::split_paths(&s).next());
    Ok(std::path::absolute(match path {
        Some(p) => p,
        None => home()?.join("go"),
    })?
    .join("bin"))
}
fn config_file() -> Result<PathBuf> {
    Ok(match var("GOM_CONFIG_DIR") {
        Some(p) => PathBuf::from(p),
        None => home()?.join(".config/gom"),
    }
    .join("config.toml"))
}
fn read(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        result => result.with_context(|| format!("read {}", path.display())),
    }
}
fn config() -> Result<toml::Table> {
    toml::from_str(&read(&config_file()?)?).context("parse config.toml")
}
pub fn global() -> Result<Option<String>> {
    let table = config()?;
    table
        .get("default_version")
        .map(|v| {
            v.as_str()
                .context("expected a string for default_version")
                .map(String::from)
        })
        .transpose()
        .map(|s| s.filter(|v| !v.is_empty()))
}
pub fn set_global(version: &str) -> Result<()> {
    let mut table = config()?;
    table.insert("default_version".into(), version.into());
    let path = config_file()?;
    fs::create_dir_all(path.parent().unwrap())?;
    Ok(fs::write(path, toml::to_string(&table)?)?)
}
pub fn resolve(dir: &Path) -> Result<Option<String>> {
    for parent in dir.ancestors() {
        let text = read(&parent.join(".go-version"))?;
        if !text.trim().is_empty() {
            return Ok(Some(text.trim().into()));
        }
    }
    if let Some(v) = var("GOM_GO_VERSION") {
        return Ok(Some(v));
    }
    global()
}
