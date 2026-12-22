use md5::{Digest, Md5};
use std::fs;
use std::path::Path;

fn fingerprint(path: &Path, digest: &mut Md5) {
    if path.is_dir() {
        let mut entries: Vec<_> = fs::read_dir(path)
            .expect("read converter build input directory")
            .map(|entry| entry.expect("read build input entry").path())
            .collect();
        entries.sort();
        for entry in entries {
            fingerprint(&entry, digest);
        }
    } else {
        let name = path.to_str().expect("UTF-8 build input path").replace('\\', "/");
        let content = fs::read(path).expect("read converter build input");
        digest.update((name.len() as u64).to_le_bytes());
        digest.update(name);
        digest.update((content.len() as u64).to_le_bytes());
        digest.update(content);
    }
}

fn main() {
    let mut digest = Md5::new();
    for input in [
        "build.rs",
        "Cargo.toml",
        "Cargo.lock",
        "src",
        "../../Cargo.toml",
        "../../src",
        "../../base",
    ] {
        println!("cargo:rerun-if-changed={input}");
        fingerprint(Path::new(input), &mut digest);
    }
    println!("cargo:rustc-env=MYSUB_BUILD_REVISION={:x}", digest.finalize());
}
