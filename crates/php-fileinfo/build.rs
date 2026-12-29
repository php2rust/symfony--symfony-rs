//! The rules of `rules/magdir` are read by a macro: Cargo does not
//! know that the crate depends on them.
//!
//! Upstream: none

fn main() {
    println!("cargo::rerun-if-changed=rules/magdir");
}
