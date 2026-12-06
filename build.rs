// Stamps each build with a fresh id, so a newly installed build starts with no
// remembered note selection (see `selected` in src/lib.rs).
fn main() {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    println!("cargo:rustc-env=NOTES_BUILD_ID={nanos:x}");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=plugin.json");
}
