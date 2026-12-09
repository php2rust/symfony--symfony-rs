//! Port of Compressor/GzipCompressorTest.php.
//!
//! The writable root is a temporary directory per test. The test also
//! reads the `.gz` file back (upstream only checks that it exists).
//!
//! Upstream: symfony/asset-mapper Tests/Compressor/GzipCompressorTest.php

use std::io::Read;
use std::sync::Arc;

use psr_log::LogLevel;
use symfony_asset_mapper::compressor::{
    CompressorInterface, GzipCompressor, SupportedCompressorInterface, ZopfliCompressor,
};
use symfony_filesystem::Filesystem;

use crate::common::{RecordingLogger, ScratchDir, TestResult, exists};

fn gzdecode(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut decoded = Vec::new();
    flate2::read::GzDecoder::new(data).read_to_end(&mut decoded)?;
    Ok(decoded)
}

#[test]
fn testCompress() -> TestResult {
    let root = ScratchDir::new("gzip-compress");
    let filesystem = Filesystem::new();
    filesystem.dump_file(&root.path("/foo/bar.js"), b"foobar")?;

    GzipCompressor::default().compress(&root.path("/foo/bar.js"))?;

    assert!(exists(&root.path("/foo/bar.js.gz")));
    assert_eq!(
        gzdecode(&filesystem.read_file(&root.path("/foo/bar.js.gz"))?)?,
        b"foobar"
    );
    Ok(())
}

#[test]
fn testCompressFallsBackWhenZopfliIsUnsupported() -> TestResult {
    let zopfli = Arc::new(ZopfliCompressor::default());
    let Some(reason) = zopfli.get_unsupported_reason() else {
        // markTestSkipped: Zopfli is available; cannot exercise the fallback path.
        return Ok(());
    };
    assert_eq!(
        reason,
        "zopfli compression is unsupported. Install the \"zopfli\" command."
    );

    let root = ScratchDir::new("gzip-fallback");
    Filesystem::new().dump_file(&root.path("/foo/bar.js"), b"foobar")?;

    let logger = Arc::new(RecordingLogger::default());
    GzipCompressor::new(zopfli, None, Some(Arc::clone(&logger) as _))
        .compress(&root.path("/foo/bar.js"))?;

    assert_eq!(logger.records(), [(LogLevel::Warning, reason)]);
    assert!(exists(&root.path("/foo/bar.js.gz")));
    Ok(())
}

/// Not upstream: a failed command is a `ProcessFailedException` with
/// symfony/process's message.
#[test]
fn failed_command_is_a_process_failed_exception() -> TestResult {
    let root = ScratchDir::new("gzip-process-failed");
    let path = root.path("/bar.js");
    Filesystem::new().dump_file(&path, b"foobar")?;

    let Err(error) = ZopfliCompressor::new(Some(b"/bin/false")).compress(&path) else {
        panic!("/bin/false succeeded");
    };

    assert_eq!(
        error.class().name(),
        "Symfony\\Component\\Process\\Exception\\ProcessFailedException"
    );
    let cwd = std::env::current_dir()?;
    let expected = format!(
        "The command \"'/bin/false' '--' '{}'\" failed.\n\nExit Code: 1(General error)\n\nWorking \
         directory: {}\n\nOutput:\n================\n\n\nError Output:\n================\n",
        String::from_utf8_lossy(&path),
        cwd.display()
    );
    assert_eq!(String::from_utf8_lossy(error.message()), expected);
    Ok(())
}
