//! Compiles each scenario of `src/scenarios.rs` to Rust in
//! `OUT_DIR/<name>.rs`, as `PhpDumper::dump(['class' => ...])` writes
//! the container class of each `PhpDumperTest` test.
//!
//! Upstream: none

#[path = "src/classes.rs"]
#[expect(
    dead_code,
    reason = "the test helpers of the classes are for the tests"
)]
mod classes;
#[path = "../../crates/dependency-injection/tests/support/containers.rs"]
mod containers;
#[path = "src/scenarios.rs"]
mod scenarios;

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

use symfony_di_emitter::{DumperParameters, Graph, RuntimeConfig, compile_container};

fn main() -> ExitCode {
    println!("cargo::rerun-if-changed=src");
    let Some(out_dir) = env::var_os("OUT_DIR") else {
        println!("cargo::error=OUT_DIR is not set");
        return ExitCode::FAILURE;
    };
    for scenario in scenarios::SCENARIOS {
        let builder = match (scenario.build)() {
            Ok(builder) => builder,
            Err(e) => {
                println!(
                    "cargo::error={}: the container does not compile: {e}",
                    scenario.name
                );
                return ExitCode::FAILURE;
            }
        };
        let config = RuntimeConfig {
            class: scenario.class.to_owned(),
            removed_ids: builder
                .get_removed_ids()
                .iter()
                .map(|(id, _)| id.to_string())
                .collect(),
            lazy_proxies: !scenarios::WITHOUT_LAZY_PROXIES.contains(&scenario.name),
        };
        let output = match Graph::from_container_builder(
            &builder,
            &DumperParameters::from_seed(scenario.name.as_bytes()),
        )
        .and_then(|graph| compile_container(&graph, &config))
        {
            Ok(output) => output,
            Err(e) => {
                println!("cargo::error={}: {e}", scenario.name);
                return ExitCode::FAILURE;
            }
        };
        let file = Path::new(&out_dir).join(format!("{}.rs", scenario.name));
        if let Err(e) = fs::write(file, &output.code) {
            println!("cargo::error=cannot write {}: {e}", scenario.name);
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
