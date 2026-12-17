//! `ManagerRegistryTest`'s containers, compiled to Rust at build time by
//! `symfony-di-emitter` (`build.rs`): the Rust counterpart of the
//! container classes `PhpDumper` writes and the tests `eval()`.
//!
//! Upstream: none

pub mod classes;
pub mod scenarios;

/// One module per scenario of [`scenarios::SCENARIOS`], with the
/// emitter's `container(registry)`.
macro_rules! compiled {
    ($($name:ident),* $(,)?) => {
        $(
            #[allow(
                clippy::all,
                clippy::pedantic,
                unreachable_code,
                unused_variables,
                reason = "generated code: its lints are the emitter's"
            )]
            pub mod $name {
                include!(concat!(env!("OUT_DIR"), "/", stringify!($name), ".rs"));
            }
        )*
    };
}

compiled!(lazy_service, non_lazy_service, native_lazy_service);
