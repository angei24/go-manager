use crate::{Action, run, sdk};
use anyhow::{Context, Result, ensure};
use std::{fs, path::Path, process::Command};

fn rewrite(text: &str, v: &str) -> String {
    let sep = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines = Vec::new();
    let mut found = false;
    let mut insert = 0;
    let mut block = false;
    for line in text.lines() {
        let code = line.split("//").next().unwrap().trim();
        let mut fields = code.split_whitespace();
        let directive = fields.next();
        let mut output = line.to_owned();
        if !block {
            match directive {
                Some("module") => insert = lines.len() + 1,
                Some(kind @ ("go" | "toolchain")) => {
                    found |= kind == "go";
                    let value = if kind == "go" {
                        v.to_owned()
                    } else {
                        format!("go{v}")
                    };
                    if let Some(old) = fields.next() {
                        let start = line.len() - line.trim_start().len() + kind.len();
                        output = format!(
                            "{}{}",
                            &line[..start],
                            line[start..].replacen(old, &value, 1)
                        );
                    }
                }
                _ => {}
            }
        }
        if code.ends_with('(') {
            block = true;
        }
        if code == ")" {
            block = false;
        }
        lines.push(output);
    }
    if !found {
        lines.insert(insert, format!("go {v}"));
    }
    lines.join(sep) + sep
}
pub fn pin(dir: &Path, v: &str) -> Result<()> {
    let path = dir.join("go.mod");
    if path.try_exists()? {
        let text = fs::read_to_string(&path)?;
        let updated = rewrite(&text, v);
        if updated != text {
            fs::write(path, updated)?;
        }
    }
    Ok(fs::write(dir.join(".go-version"), format!("{v}\n"))?)
}
fn align(dir: &Path) -> Result<()> {
    let text = fs::read_to_string(dir.join("go.mod"))?;
    let v = text
        .lines()
        .find_map(|line| {
            let mut words = line.split_whitespace();
            if words.next() == Some("go") {
                words.next()
            } else {
                None
            }
        })
        .context("missing go directive in go.mod")?;
    sdk::parse(v)?;
    Ok(fs::write(dir.join(".go-version"), format!("{v}\n"))?)
}

pub fn init(
    dir: &Path,
    module: Option<String>,
    no_git: bool,
    force: bool,
    verbose: bool,
) -> Result<()> {
    fs::create_dir_all(dir)?;
    let dir = std::path::absolute(dir)?;
    if !force {
        for item in fs::read_dir(&dir)? {
            ensure!(
                item?.file_name() == ".git",
                "directory is not empty. Use --force"
            );
        }
    }
    let module = module.unwrap_or_else(|| {
        format!(
            "example.com/{}",
            dir.file_name().and_then(|n| n.to_str()).unwrap_or("app")
        )
    });
    let mut selected = match sdk::resolve(&dir) {
        Ok(Some(sdk)) => Some(sdk),
        _ => sdk::best_available()?,
    };
    if selected.is_none() {
        crate::download::install_latest(verbose)?;
        selected = sdk::best_available()?;
    }
    if !no_git && !dir.join(".git").exists() {
        run(Command::new("git").current_dir(&dir).arg("init"), verbose)?;
    }
    if let Some(sdk) = selected.as_ref() {
        run(
            sdk::command(&dir, Some(sdk))?.args(["mod", "init", &module]),
            verbose,
        )?;
    } else {
        fs::write(dir.join("go.mod"), format!("module {module}\n\ngo 1.21\n"))?;
    }
    for (name, text) in [
        ("main.go", include_str!("../templates/main.go.tmpl")),
        ("README.md", include_str!("../templates/README.md.tmpl")),
    ] {
        fs::write(dir.join(name), text.replace("{{.Module}}", &module))?;
    }
    let ignore = dir.join(".gitignore");
    if !ignore.try_exists()? {
        fs::write(
            ignore,
            "bin/\n*.exe\n*.exe~\n*.dll\n*.so\n*.dylib\n*.test\n*.out\ngo.work.sum\n.idea/\n.vscode/\n*.swp\n",
        )?;
    }
    if selected.is_none() {
        let output = sdk::command(&dir, None)?.arg("version").output()?;
        ensure!(
            output.status.success(),
            "unable to determine system Go version"
        );
        let text = String::from_utf8_lossy(&output.stdout);
        let raw = text
            .split_whitespace()
            .nth(2)
            .context("unable to parse system Go version")?;
        let version = sdk::parse(raw)?;
        pin(&dir, &version.to_string())?;
    } else {
        align(&dir)?;
    }
    println!(
        "Initialized Go project in {} (module {module})",
        dir.display()
    );
    Ok(())
}

pub fn execute(action: Action, dir: &Path, verbose: bool) -> Result<()> {
    ensure!(
        dir.join("go.mod").is_file(),
        "no go.mod in {}. Run gom init",
        dir.display()
    );
    let selected = sdk::resolve(dir)?;
    let command = || sdk::command(dir, selected.as_ref());
    let mut cmd = command()?;
    match action {
        Action::Build { args } => run(cmd.arg("build").args(args), verbose)?,
        Action::Add { upgrade, packages } => {
            cmd.arg("get");
            if upgrade {
                cmd.arg("-u");
            }
            run(cmd.args(packages), verbose)?;
            if let Some(s) = selected {
                pin(dir, &s.version.to_string())?;
            }
        }
        Action::Remove { packages } => {
            cmd.args(["mod", "edit"]);
            for pkg in packages {
                cmd.arg(format!("-droprequire={}", pkg.split('@').next().unwrap()));
            }
            run(&mut cmd, verbose)?;
        }
        Action::Sync { check } => {
            cmd.args(["mod", "tidy"]);
            if check {
                cmd.arg("-diff");
            }
            if let Some(s) = &selected {
                cmd.arg(format!("-go={}", s.version));
            }
            if check {
                return run(&mut cmd, verbose)
                    .context("go mod tidy -diff failed. Check dependencies with gom sync");
            }
            run(&mut cmd, verbose)?;
            run(command()?.args(["mod", "download"]), verbose)?;
            align(dir)?;
            println!("Dependencies synced.");
        }
        _ => unreachable!(),
    }
    Ok(())
}

#[test]
fn update_directives() {
    assert_eq!(
        rewrite(
            "module m\r\ngo 1.20 // note\r\ntoolchain go1.21.2\r\nrequire (\r\n go v1.0.0\r\n)\r\n",
            "1.26.4"
        ),
        "module m\r\ngo 1.26.4 // note\r\ntoolchain go1.26.4\r\nrequire (\r\n go v1.0.0\r\n)\r\n"
    );
    assert_eq!(rewrite("module m\n", "1.26.4"), "module m\ngo 1.26.4\n");
}
