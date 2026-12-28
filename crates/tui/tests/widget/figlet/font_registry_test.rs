//! Upstream: symfony/tui Tests/Widget/Figlet/FontRegistryTest.php

use std::path::{Path, PathBuf};

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::widget::figlet::FontRegistry;

use crate::support::assert_contains;

fn fonts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/widget/figlet/fonts")
}

#[test]
fn testGetBundledFont() {
    let registry = FontRegistry::new();

    let font = registry.get("big").unwrap();

    assert_eq!(8, font.get_height());
}

#[test]
fn testRegisterCustomFont() {
    let registry = FontRegistry::new();
    let fonts_dir = fonts_dir();

    registry.register("my-font", fonts_dir.join("small.flf"));

    assert!(registry.has("my-font"));
    let font = registry.get("my-font").unwrap();
    assert_eq!(5, font.get_height()); // small font is 5 tall
}

#[test]
fn testRegisterOverridesBundled() {
    let registry = FontRegistry::new();
    let fonts_dir = fonts_dir();

    // Override 'big' with 'small' font file
    registry.register("big", fonts_dir.join("small.flf"));

    let font = registry.get("big").unwrap();
    assert_eq!(5, font.get_height()); // small font height, not big's 8
}

#[test]
fn testReRegisterInvalidatesCache() {
    let registry = FontRegistry::new();
    let fonts_dir = fonts_dir();

    // Load big font (cached)
    let big = registry.get("big").unwrap();
    assert_eq!(8, big.get_height());

    // Re-register with small font file
    registry.register("big", fonts_dir.join("small.flf"));

    // Should load the new file, not return cached
    let small = registry.get("big").unwrap();
    assert_eq!(5, small.get_height());
}

#[test]
fn testGetUnregisteredFontThrows() {
    let registry = FontRegistry::new();

    let error = registry.get("unknown").unwrap_err();

    assert!(matches!(error, Exception::InvalidArgument(_)));
    assert_contains("Font \"unknown\" is not registered", error.message());
}

#[test]
fn testGetUnregisteredFontExceptionListsAvailable() {
    let registry = FontRegistry::new();

    let error = registry.get("unknown").unwrap_err();

    assert!(matches!(error, Exception::InvalidArgument(_)));
    assert_contains(
        "\"big\", \"small\", \"slant\", \"standard\", \"mini\"",
        error.message(),
    );
}

#[test]
fn testInvalidPathThrowsOnGet() {
    let registry = FontRegistry::new();
    registry.register("broken", "/nonexistent/path.flf");

    // Registration succeeds (lazy loading)
    assert!(registry.has("broken"));

    // Loading fails
    let error = registry.get("broken").unwrap_err();
    assert!(matches!(error, Exception::InvalidArgument(_)));
}
