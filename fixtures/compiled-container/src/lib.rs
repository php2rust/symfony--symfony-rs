//! Option C's proof: the fixture application's container, compiled to
//! Rust at build time by `symfony-di-emitter` (`build.rs`), creates the
//! services `ContainerBuilder::get()` creates from the same
//! configuration (tests/equivalence.rs).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::{Container, Result};

pub mod classes;
pub mod setup;

/// The container `build.rs` compiled.
#[allow(
    clippy::all,
    clippy::pedantic,
    reason = "generated code: its lints are the emitter's"
)]
pub mod compiled {
    include!(concat!(env!("OUT_DIR"), "/container.rs"));
}

/// A new compiled container of the fixture's services.
pub fn container() -> Result<Arc<Container>> {
    compiled::container(setup::registry())
}
