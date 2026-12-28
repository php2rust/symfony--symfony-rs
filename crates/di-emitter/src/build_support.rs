//! What a `build.rs` needs around the emitter: the files a compiled
//! container depends on, for `cargo::rerun-if-changed`.
//!
//! Symfony's `ConfigCache` keeps the container's resources and rebuilds
//! the container when one is no longer fresh. Here Cargo does that: each
//! resource the `ContainerBuilder` tracked becomes a path Cargo watches,
//! and a change reruns the build script, which compiles the container
//! again.
//!
//! Upstream: none

use std::path::PathBuf;

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::container_builder::Resource;

/// The paths Cargo should watch for the tracked resources: a file
/// (`FileResource`), a directory (`DirectoryResource`, which Cargo scans
/// recursively), a path that may appear (`FileExistenceResource`), the
/// directory a glob starts from (`GlobResource`). Resources that are not
/// files (`ClassExistenceResource`, `ReflectionClassResource`) are Rust
/// code here, which Cargo already tracks. Each path is given once, in
/// the order of the resources.
pub fn watched_paths(resources: &[Resource]) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for resource in resources {
        let Ok(properties) = resource.serialize() else {
            continue;
        };
        let path =
            ["resource", "prefix"]
                .iter()
                .find_map(|key| match properties.get(&(*key).into()) {
                    Some(Value::String(s)) if !s.as_bytes().is_empty() => {
                        Some(s.as_bytes().to_vec())
                    }
                    _ => None,
                });
        if let Some(path) = path.and_then(|p| php2rs_compatibility_tools::value::path::to_path(&p))
            && !paths.contains(&path)
        {
            paths.push(path);
        }
    }
    paths
}
