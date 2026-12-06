// Prints the name SolidCraft registers a plugin SVG under:
// plugin:<plugin id>:<path in package>:<16-hex std DefaultHasher of the file text>
// (crates/ui-egui/src/plugin_images.rs in SolidCraft 0.54.1).
// Build: rustc -O tools/iconhash.rs -o target/iconhash.exe
// Use:   target/iconhash.exe notes-panel icons/plus.svg icons/plus.svg
use std::hash::{Hash, Hasher};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[3]).unwrap();
    let src = std::str::from_utf8(&bytes).unwrap();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    src.hash(&mut h);
    println!("plugin:{}:{}:{:016x}", a[1], a[2], h.finish());
}
