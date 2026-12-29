//! The rules, compiled into the program.
//!
//! Upstream: none

#![expect(
    clippy::large_stack_arrays,
    reason = "the macro writes the database as a constant array"
)]

use magic_embed::magic_embed;

/// `Rules::open()` gives the database of `rules/magdir`.
#[magic_embed(include=["../rules/magdir"])]
pub(super) struct Rules;
