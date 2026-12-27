//! The tests of the compiler passes (`Tests/DependencyInjection`).
//!
//! Upstream: none

mod data_collector_translator_pass_test;
mod logging_translator_pass_test;
mod remove_missing_dependencies_pass_test;
mod translation_dumper_pass_test;
mod translation_extractor_pass_test;
mod translation_paths_pass_test;
mod translator_pass_test;
mod translator_test;

/// `createVendorDir()`: a vendor directory with its
/// `composer/installed.json`, declared as the one of the program's
/// Composer autoloader. One for all tests, since the declaration is the
/// program's.
pub fn vendor_dir() -> String {
    static VENDOR_DIR: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let dir = format!("{}/translation-vendor", env!("CARGO_TARGET_TMPDIR"));
        std::fs::create_dir_all(format!("{dir}/composer")).unwrap();
        let dir = std::fs::canonicalize(dir).unwrap();
        let dir = dir.to_string_lossy().into_owned();
        std::fs::write(
            format!("{dir}/composer/installed.json"),
            "{\"packages\": []}",
        )
        .unwrap();
        symfony_config::composer::set_autoloader_vendors([dir.clone().into_bytes()]);
        dir
    });
    VENDOR_DIR.clone()
}
