//! symfony/twig-bundle. So far: its service files (`Resources/config/*.php`,
//! in [`resources::config`]).
//!
//! The bundle wires Twig into the container by class name: it runs no
//! template, so it needs no Twig port, only symfony-dependency-injection.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod resources;
