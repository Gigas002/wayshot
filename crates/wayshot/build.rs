//! Compiles and compresses scdoc man pages from `./docs/*.scd` when `scdoc` is installed.

use std::{
    fs::{File, OpenOptions, read_dir},
    io::{self, BufReader, ErrorKind, copy},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use flate2::{Compression, write::GzEncoder};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-env-changed=CARGO_PUBLISH");
    if std::env::var("CARGO_PUBLISH").is_ok() {
        return Ok(());
    }

    let docs_dir = Path::new("./docs");
    if !docs_dir.is_dir() {
        return Ok(());
    }
    println!("cargo:rerun-if-changed=docs");

    let mut scd_files = find_scd_files(docs_dir)?;
    scd_files.sort();
    for src in &scd_files {
        println!("cargo:rerun-if-changed={}", src.display());
    }

    if !scdoc_available() {
        return Ok(());
    }

    for src in scd_files {
        let out_path = src.with_extension("out");
        let gz_path = src.with_extension("gz");

        let out_file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&out_path)?;
        let status = Command::new("scdoc")
            .stdin(Stdio::from(File::open(&src)?))
            .stdout(out_file)
            .status()?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "scdoc failed on {} with status {status}",
                src.display()
            )));
        }

        let mut input = BufReader::new(File::open(&out_path)?);
        let gz_file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&gz_path)?;
        let mut encoder = GzEncoder::new(gz_file, Compression::default());
        copy(&mut input, &mut encoder)?;
        encoder.finish()?;
    }

    Ok(())
}

fn scdoc_available() -> bool {
    match Command::new("scdoc")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(_) => true,
        Err(e) if e.kind() == ErrorKind::NotFound => false,
        Err(_) => false,
    }
}

fn find_scd_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("scd") {
            files.push(path);
        }
    }
    Ok(files)
}
