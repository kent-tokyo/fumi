//! Writes `manga.cbr` and `manga.cb7` next to the test fixture `manga.cbz`,
//! for the browser tests: `cargo run -p fumi-archive --example fixtures -- DIR`.

use std::io::Cursor;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("fixtures directory"));
    let cbz = std::fs::read(dir.join("manga.cbz")).expect("manga.cbz");
    let zip = fumi_core::zip::ZipArchive::new(cbz.as_slice()).expect("zip");
    let files: Vec<(String, Vec<u8>)> = zip
        .entries()
        .iter()
        .filter(|e| !e.is_dir())
        .map(|e| (e.name.clone(), zip.read_entry(e).expect("entry").to_vec()))
        .collect();

    let mut rar = rars::Builder::new(rars::ArchiveVersion::Rar50);
    for (name, data) in &files {
        rar.add_bytes(name.as_bytes().to_vec(), data.clone(), None, None)
            .expect("rar entry");
    }
    std::fs::write(dir.join("manga.cbr"), rar.to_bytes().expect("rar")).expect("write cbr");

    let mut sz = sevenz_rust2::ArchiveWriter::new(Cursor::new(Vec::new())).expect("7z");
    for (name, data) in &files {
        sz.push_archive_entry(
            sevenz_rust2::ArchiveEntry::new_file(name),
            Some(data.as_slice()),
        )
        .expect("7z entry");
    }
    let bytes = sz.finish().expect("7z").into_inner();
    std::fs::write(dir.join("manga.cb7"), bytes).expect("write cb7");
    println!("manga.cbr and manga.cb7 written to {}", dir.display());
}
