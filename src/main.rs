use serde::Deserialize;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

const BASE: &str = "http://10.11.99.1";

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "Type")]
    kind: String,
    #[serde(rename = "VisibleName")]
    name: String,
}

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | '\0' | ':') { '_' } else { c })
        .collect();
    let s = s.trim().to_string();
    if s.is_empty() || s == "." || s == ".." { "_".into() } else { s }
}

fn list(id: &str) -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
    let url = format!("{BASE}/documents/{id}");
    Ok(ureq::get(&url).call()?.into_json()?)
}

fn download(url: &str, dest: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let tmp = dest.with_extension("part");
    let resp = ureq::get(url).call()?;
    let mut file = File::create(&tmp)?;
    io::copy(&mut resp.into_reader(), &mut file)?;
    fs::rename(&tmp, dest)?;
    Ok(())
}

// Walks the tablet; downloads documents (all, or only those named `only`).
// Existing files are skipped unless `overwrite` is set. Returns documents matched.
fn sync(
    id: &str,
    dir: &Path,
    only: Option<&str>,
    overwrite: bool,
    failures: &mut u32,
) -> Result<u32, Box<dyn std::error::Error>> {
    let mut matched = 0;
    for e in list(id)? {
        let name = sanitize(&e.name);
        if e.kind == "CollectionType" {
            matched += sync(&e.id, &dir.join(&name), only, overwrite, failures)?;
            continue;
        }
        if only.is_some_and(|n| n != e.name) {
            continue;
        }
        matched += 1;
        fs::create_dir_all(dir)?;
        for (ext, endpoint) in [("pdf", "placeholder"), ("rmdoc", "rmdoc")] {
            let dest: PathBuf = dir.join(format!("{name}.{ext}"));
            if !overwrite && dest.exists() {
                println!("skip     {}", dest.display());
                continue;
            }
            let url = format!("{BASE}/download/{}/{endpoint}", e.id);
            match download(&url, &dest) {
                Ok(()) => println!("download {}", dest.display()),
                Err(err) => {
                    eprintln!("failed   {}: {err}", dest.display());
                    let _ = fs::remove_file(dest.with_extension("part"));
                    *failures += 1;
                }
            }
        }
    }
    Ok(matched)
}

fn list_all(id: &str, prefix: &str) -> Result<(), Box<dyn std::error::Error>> {
    for e in list(id)? {
        if e.kind == "CollectionType" {
            list_all(&e.id, &format!("{prefix}{}/", e.name))?;
        } else {
            println!("{prefix}{}", e.name);
        }
    }
    Ok(())
}

fn send(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("invalid file name")?
        .replace('"', "_");
    let mime = match path.extension().and_then(|e| e.to_str()) {
        Some("pdf") => "application/pdf",
        Some("epub") => "application/epub+zip",
        Some("rmdoc") => "application/zip",
        _ => return Err("unsupported file type (use .pdf, .epub or .rmdoc)".into()),
    };
    let data = fs::read(path)?;
    let boundary = "----remarksyncboundary7f3a9c";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: {mime}\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(&data);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    ureq::post(&format!("{BASE}/upload"))
        .set("Origin", BASE)
        .set("Referer", &format!("{BASE}/"))
        .set("Content-Type", &format!("multipart/form-data; boundary={boundary}"))
        .send_bytes(&body)?;
    Ok(())
}

fn usage() -> ! {
    eprintln!("usage: remarksync [--list | --fetch <document name> | --send <file>]");
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut failures = 0;
    let result = match args.as_slice() {
        [] => sync("", Path::new("."), None, false, &mut failures),
        [flag] if flag == "--list" => list_all("", "").map(|()| 0),
        [flag, name] if flag == "--fetch" => {
            sync("", Path::new("."), Some(name), true, &mut failures).and_then(|n| {
                if n == 0 { Err(format!("document not found: {name}").into()) } else { Ok(n) }
            })
        }
        [flag, path] if flag == "--send" => send(Path::new(path)).map(|()| {
            println!("sent {path}");
            0
        }),
        _ => usage(),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
    if failures > 0 {
        eprintln!("{failures} download(s) failed");
        std::process::exit(1);
    }
}
