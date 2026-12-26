//! Builds the extension: `cargo xtask` makes `dist/glass-tabs`, ready to load in Brave, and
//! a zip of it.

use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
const WASM: &str = "wasm32-unknown-unknown";

fn main() -> Result {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().ok_or("no project folder")?;
    // Rust writes the folders it built from into the code; shorten them, or everyone who
    // downloads it can read the name of this computer's user
    let home = std::env::home_dir().ok_or("no home folder")?;
    let short = |folder: &Path, name: &str| format!("'--remap-path-prefix={}={name}'", folder.display());
    let built = Command::new(env!("CARGO"))
        .current_dir(root)
        .arg("--config")
        .arg(format!("target.{WASM}.rustflags=[{},{}]", short(&home, "home"), short(root, "glass-tabs")))
        .args(["build", "--release", "--target", WASM, "-p", "glass-tabs-page", "-p", "glass-tabs-app"])
        .status()?;
    if !built.success() {
        return Err("the Rust code did not build".into());
    }

    let out = root.join("dist/glass-tabs");
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    for file in files_in(&root.join("extension"))? {
        let to = out.join(file.strip_prefix(root.join("extension"))?);
        fs::create_dir_all(to.parent().ok_or("no folder")?)?;
        fs::copy(&file, to)?;
    }
    fs::copy(root.join("LICENSE"), out.join("LICENSE.txt"))?;
    for part in ["page", "app"] {
        wasm_bindgen_cli_support::Bindgen::new()
            .input_path(root.join(format!("target/{WASM}/release/glass_tabs_{part}.wasm")))
            .web(true)?
            .typescript(false)
            .remove_name_section(true)
            .remove_producers_section(true)
            .out_name(part)
            .generate(&out)?;
        no_trace(&out.join(format!("{part}_bg.wasm")), &home)?;
    }

    let zip_path = root.join(format!("dist/glass-tabs-{}.zip", env!("CARGO_PKG_VERSION")));
    let mut zip = zip::ZipWriter::new(fs::File::create(&zip_path)?);
    let mut files = files_in(&out)?;
    files.sort();
    for file in &files {
        let name = file.strip_prefix(&out)?.to_string_lossy().replace('\\', "/");
        zip.start_file(format!("glass-tabs/{name}"), zip::write::SimpleFileOptions::default())?;
        zip.write_all(&fs::read(file)?)?;
        println!("{:>9} bytes  {name}", fs::metadata(file)?.len());
    }
    zip.finish()?;
    println!("Ready: {}\n   and {}", out.display(), zip_path.display());
    Ok(())
}

fn files_in(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            files.extend(files_in(&path)?);
        } else {
            files.push(path);
        }
    }
    Ok(files)
}

/// Stops when a finished file still names the home folder.
fn no_trace(file: &Path, home: &Path) -> Result {
    let (bytes, home) = (fs::read(file)?, home.display().to_string());
    if bytes.windows(home.len()).any(|part| part.eq_ignore_ascii_case(home.as_bytes())) {
        return Err(format!("{} still has {home} inside", file.display()).into());
    }
    Ok(())
}
