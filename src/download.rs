use crate::{VERSION, config, sdk};
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env::consts,
    fs,
    io::{self, Seek},
    path::Path,
    time::Duration,
};
use ureq::tls::{RootCerts, TlsConfig};

#[derive(Deserialize)]
struct Release {
    version: String,
    stable: bool,
    #[serde(default)]
    files: Vec<Artifact>,
}
#[derive(Deserialize)]
pub struct Artifact {
    filename: String,
    os: String,
    arch: String,
    kind: String,
    sha256: String,
}
type Catalog = BTreeMap<Version, Vec<Artifact>>;

fn get(url: &str, seconds: u64) -> Result<impl io::Read> {
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let mut builder = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(seconds)));
    if url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:") {
        builder = builder.proxy(None);
    }
    let response = builder
        .build()
        .new_agent()
        .get(url)
        .header("User-Agent", concat!("gom/", env!("CARGO_PKG_VERSION")))
        .call()
        .with_context(|| format!("GET {url}"))?;
    ensure!(response.status() == 200, "{} for {url}", response.status());
    Ok(response.into_body().into_reader())
}

fn supported(releases: Vec<Release>) -> Result<Catalog> {
    let mut all = Catalog::new();
    for r in releases {
        if r.stable
            && let Ok(v) = sdk::parse(&r.version)
        {
            all.insert(v, r.files);
        }
    }
    let mut minors = BTreeSet::new();
    let mut keep = BTreeSet::new();
    for v in all.keys().rev() {
        if minors.insert((v.major, v.minor)) && minors.len() > 2 {
            break;
        }
        keep.insert(v.clone());
    }
    ensure!(!keep.is_empty(), "no stable Go releases");
    all.retain(|v, _| keep.contains(v));
    Ok(all)
}
pub fn releases() -> Result<Catalog> {
    let url =
        config::var("GOM_GO_DOWNLOAD_API").unwrap_or_else(|| "https://go.dev/dl/?mode=json".into());
    supported(serde_json::from_reader(io::BufReader::new(get(&url, 60)?))?)
}
fn platform() -> (&'static str, &'static str) {
    let os = match consts::OS {
        "macos" => "darwin",
        s => s,
    };
    let arch = match consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "x86" => "386",
        "arm" => "armv6l",
        s => s,
    };
    (os, arch)
}
fn extract(mut file: fs::File, zip: bool, dir: &Path) -> Result<()> {
    file.rewind()?;
    if zip {
        let mut archive = zip::ZipArchive::new(file)?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.enclosed_name().context("unsafe ZIP entry")?;
            ensure!(!entry.is_symlink(), "unexpected ZIP link");
            let path = dir.join(name);
            if entry.is_dir() {
                fs::create_dir_all(path)?;
                continue;
            }
            fs::create_dir_all(path.parent().context("invalid ZIP filename")?)?;
            let mut out = fs::File::create_new(path)?;
            io::copy(&mut entry, &mut out)?;
            #[cfg(unix)]
            if let Some(mode) = entry.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                out.set_permissions(fs::Permissions::from_mode(mode & 0o777))?;
            }
        }
    } else {
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
        for entry in archive.entries()? {
            let mut entry = entry?;
            let kind = entry.header().entry_type();
            ensure!(
                (kind.is_dir() || kind.is_file()) && entry.unpack_in(dir)?,
                "unsafe tar entry"
            );
        }
    }
    Ok(())
}
fn fetch(url: &str, sha: Option<&str>, dir: &Path, verbose: bool) -> Result<()> {
    if verbose {
        eprintln!("Downloading {url}");
    }
    let mut file = tempfile::tempfile()?;
    let size = io::copy(&mut get(url, 1800)?, &mut file)?;
    if verbose {
        eprintln!("Downloaded {size} bytes");
    }
    if let Some(expected) = sha {
        file.rewind()?;
        let mut hash = Sha256::new();
        io::copy(&mut file, &mut hash)?;
        ensure!(
            format!("{:x}", hash.finalize()).eq_ignore_ascii_case(expected),
            "checksum mismatch for {url}"
        );
    }
    extract(file, url.ends_with(".zip"), dir)
}
pub fn install(inputs: &[String], verbose: bool) -> Result<()> {
    let catalog = releases()?;
    let (os, arch) = platform();
    let base = config::var("GOM_GO_DOWNLOAD_BASE").unwrap_or_else(|| "https://go.dev/dl".into());
    let dir = sdk::versions()?;
    fs::create_dir_all(&dir)?;
    for input in inputs {
        let v = sdk::select(input, catalog.keys())?
            .with_context(|| format!("no supported release for {input}. Run gom go list"))?;
        let dest = dir.join(format!("go{v}"));
        if sdk::binary(&dest).is_file() {
            println!("go{v} already installed");
            continue;
        }
        let artifact = catalog[&v]
            .iter()
            .find(|a| {
                a.os == os
                    && a.arch == arch
                    && a.kind == "archive"
                    && (a.filename.ends_with(".tar.gz") || a.filename.ends_with(".zip"))
            })
            .with_context(|| format!("no archive for {os}/{arch}"))?;
        let url = format!("{}/{}", base.trim_end_matches('/'), artifact.filename);
        let stage = tempfile::tempdir_in(&dir)?;
        fetch(&url, Some(&artifact.sha256), stage.path(), verbose)?;
        let go = stage.path().join("go");
        let root = if go.is_dir() {
            go.as_path()
        } else {
            stage.path()
        };
        ensure!(sdk::binary(root).is_file(), "archive missing Go binary");
        fs::rename(root, &dest).with_context(|| format!("install to {}", dest.display()))?;
        sdk::index()?;
        println!("Installed go{v} to {}", dest.display());
    }
    Ok(())
}

pub fn install_latest(verbose: bool) -> Result<()> {
    let latest = releases()?
        .keys()
        .next_back()
        .cloned()
        .context("no stable Go release available")?;
    install(&[latest.to_string()], verbose)
}

#[derive(Deserialize)]
struct Github {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    digest: Option<String>,
}
pub fn update(verbose: bool) -> Result<()> {
    let release: Github = serde_json::from_reader(io::BufReader::new(get(
        "https://api.github.com/repos/angei24/go-manager/releases/latest",
        30,
    )?))?;
    let tag = release.tag_name;
    let latest = Version::parse(tag.strip_prefix('v').unwrap_or(&tag))?;
    if latest <= Version::parse(VERSION)? {
        println!("gom is up to date ({VERSION})");
        return Ok(());
    }
    let (os, arch) = platform();
    let ext = if cfg!(windows) { "zip" } else { "tar.gz" };
    let name = format!("gom_{tag}_{os}_{arch}.{ext}");
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == name)
        .with_context(|| format!("missing release asset {name}"))?;
    let sha = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"));
    let url = format!(
        "{}/releases/download/{tag}/{name}",
        env!("CARGO_PKG_REPOSITORY")
    );
    let stage = tempfile::tempdir()?;
    fetch(&url, sha, stage.path(), verbose)?;
    let exe = stage.path().join(format!("gom{}", consts::EXE_SUFFIX));
    ensure!(exe.is_file(), "release missing gom executable");
    self_replace::self_replace(exe)?;
    println!("Updated gom to {latest}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_minor_policy() {
        let releases = [
            "1.25.0", "1.26.0", "1.26.9", "1.26.10", "1.24.5", "1.27.0", "bad",
        ]
        .into_iter()
        .map(|s| Release {
            version: format!("go{s}"),
            stable: s != "1.27.0",
            files: vec![],
        })
        .collect();
        let all = supported(releases).unwrap();
        assert_eq!(all.len(), 4);
        assert_eq!(
            sdk::select("go1.26", all.keys()).unwrap(),
            Some(Version::new(1, 26, 10))
        );
        assert_eq!(
            sdk::select("1.26.0", all.keys()).unwrap(),
            Some(Version::new(1, 26, 0))
        );
        assert!(sdk::parse("../go1.26.0").is_err());
    }
}
