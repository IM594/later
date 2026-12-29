use std::hash::{DefaultHasher, Hash, Hasher};

// Another version of the reader may understand conversations differently, so what is kept of them is tied to these files.
fn main() {
    let mut files: Vec<_> = std::fs::read_dir("src/agents").unwrap().map(|entry| entry.unwrap().path()).collect();
    files.extend(["src/conversations.rs".into(), "src/text.rs".into()]);
    files.sort();
    let mut hash = DefaultHasher::new();
    for file in &files {
        println!("cargo:rerun-if-changed={}", file.display());
        std::fs::read_to_string(file).unwrap().replace('\r', "").hash(&mut hash);
    }
    println!("cargo:rerun-if-changed=src/agents");
    println!("cargo:rustc-env=LATER_READER={}", hash.finish() & 0x7fff_ffff);
}
