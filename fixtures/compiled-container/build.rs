//! Compiles the fixture's container (`config/services.yaml`) to Rust in
//! `OUT_DIR/container.rs`, and tells Cargo to run again when a file the
//! container was built from changes.
//!
//! Upstream: none

#[path = "src/classes.rs"]
mod classes;
#[path = "src/setup.rs"]
mod setup;

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use symfony_di_emitter::build_support::watched_paths;
use symfony_di_emitter::{DumperParameters, Graph, RuntimeConfig, compile_container};

fn main() -> ExitCode {
    let Some(manifest_dir) = env::var_os("CARGO_MANIFEST_DIR") else {
        println!("cargo::error=CARGO_MANIFEST_DIR is not set");
        return ExitCode::FAILURE;
    };
    let config_dir = Path::new(&manifest_dir).join("config");
    println!("cargo::rerun-if-changed={}", config_dir.display());

    let builder = match setup::container_builder(&config_dir) {
        Ok(builder) => builder,
        Err(e) => {
            println!("cargo::error=the container does not compile: {e}");
            return ExitCode::FAILURE;
        }
    };
    for path in watched_paths(&builder.get_resources()) {
        println!("cargo::rerun-if-changed={}", path.display());
    }

    let config = RuntimeConfig {
        removed_ids: builder
            .get_removed_ids()
            .iter()
            .map(|(id, _)| id.to_string())
            .collect(),
        ..RuntimeConfig::default()
    };
    let output = match Graph::from_container_builder(
        &builder,
        &DumperParameters::from_seed(b"compiled-container-fixture"),
    )
    .and_then(|graph| compile_container(&graph, &config))
    {
        Ok(output) => output,
        Err(e) => {
            println!("cargo::error=config/services.yaml: {e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(out_dir) = env::var_os("OUT_DIR") else {
        println!("cargo::error=OUT_DIR is not set");
        return ExitCode::FAILURE;
    };
    if let Err(e) = fs::write(Path::new(&out_dir).join("container.rs"), &output.code) {
        println!("cargo::error=cannot write the container: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
