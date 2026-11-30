//! Link the qedsvm Lean runtime into this binary.
//!
//! Cargo does not propagate link arguments from a dependency's build script, so a
//! downstream binary must emit them itself. The adapter is laid out as
//! `<qedsvm-root>/solean-adapter`, so the root containing `.lake/` is the parent
//! of this manifest.

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("adapter must live one level below the qedsvm root");
    qedsvm_buildscript::emit_link_args(root).expect("emit qedsvm link args");
    println!("cargo:rerun-if-changed=build.rs");
}
