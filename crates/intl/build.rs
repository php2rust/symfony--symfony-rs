//! Compiles the crate again when a file of `Resources/data` changes:
//! `include_dir!` reads the files, but does not tell Cargo about them.
//!
//! Upstream: none

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Resources/data");
}
