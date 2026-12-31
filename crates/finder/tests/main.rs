//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod common;

mod comparator;
mod date_comparator;
mod embedded;
mod finder;
mod gitignore;
mod glob;
mod iterator_filters;
mod number_comparator;
mod objects;
mod php;
mod recursive_directory_iterator;
mod sortable_iterator;
mod vcs_ignored_filter_iterator;
