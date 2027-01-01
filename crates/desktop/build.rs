use std::{env, error::Error, fs, path::PathBuf, process::Command};

fn main() -> Result<(), Box<dyn Error>> {
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("missing build directory")?);
    println!("cargo:rerun-if-changed=../../Cargo.lock");
    println!("cargo:rerun-if-changed=../../locales");
    println!("cargo:rerun-if-changed=../../scripts/locales.py");
    let languages = Command::new("python3")
        .args(["-I", "../../scripts/locales.py", "gtk"])
        .output()?;
    if !languages.status.success() {
        return Err(String::from_utf8_lossy(&languages.stderr)
            .into_owned()
            .into());
    }
    fs::write(out.join("languages.rs"), languages.stdout)?;
    let lock = fs::read_to_string("../../Cargo.lock")?;
    let mut versions = Vec::new();
    for name in ["relm4", "gtk4", "libadwaita", "glib", "gio"] {
        let prefix = format!("name = \"{name}\"\nversion = \"");
        let version = lock
            .split_once(&prefix)
            .and_then(|(_, rest)| rest.split_once('"'))
            .ok_or_else(|| format!("Missing {name} version"))?
            .0;
        versions.push((name, version));
    }
    fs::write(out.join("packages.rs"), format!("&{versions:?}"))?;
    let rust = Command::new(env::var_os("RUSTC").ok_or("missing compiler")?)
        .arg("--version")
        .output()?;
    if !rust.status.success() {
        return Err("Cannot identify Rust compiler".into());
    }
    println!(
        "cargo:rustc-env=RUST_VERSION={}",
        String::from_utf8(rust.stdout)?.trim()
    );

    // Deliberately small Markdown subset. All content becomes plain GTK text.
    for file in ["terms", "privacy"] {
        let path = format!("../../docs/legal/{file}.md");
        println!("cargo:rerun-if-changed={path}");
        let source = fs::read_to_string(path)?;
        let mut blocks = Vec::new();
        for line in source.lines().map(str::trim).filter(|s| !s.is_empty()) {
            let block = if let Some(title) = line.strip_prefix("# ") {
                ("headline", title.to_owned())
            } else if let Some(title) = line.strip_prefix("## ") {
                ("section", title.to_owned())
            } else if let Some(item) = line.strip_prefix("- ") {
                ("copy", format!("•  {item}"))
            } else {
                ("copy", line.to_owned())
            };
            blocks.push(block);
        }
        fs::write(out.join(format!("{file}.rs")), format!("&{blocks:?}"))?;
    }
    Ok(())
}
