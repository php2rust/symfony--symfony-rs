//! Port of Compressor/GzipCompressorTest.php.
//!
//! The writable root is a temporary directory per test. The test also
//! reads the `.gz` file back (upstream only checks that it exists).
//!
//! Upstream: symfony/asset-mapper Tests/Compressor/GzipCompressorTest.php

use std::io::Read;
use std::sync::Arc;

use php2rs_rustfony_asset_mapper::compressor::{
    CompressorInterface, GzipCompressor, SupportedCompressorInterface, ZopfliCompressor,
};
use psr_log::LogLevel;
use symfony_filesystem::Filesystem;
use symfony_process::process::escape_windows_argument;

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

    let executable = if cfg!(windows) {
        let executable = String::from_utf8(root.path("/false.bat"))?.replace('/', "\\");
        Filesystem::new().dump_file(executable.as_bytes(), b"@exit /b 1\r\n")?;
        executable
    } else {
        "/bin/false".to_owned()
    };

    let Err(error) = ZopfliCompressor::new(Some(executable.as_bytes())).compress(&path) else {
        panic!("{executable} succeeded");
    };

    assert_eq!(
        error.class().name(),
        "Symfony\\Component\\Process\\Exception\\ProcessFailedException"
    );
    let cwd = std::env::current_dir()?;
    let path = String::from_utf8(path)?;
    let command = if cfg!(windows) {
        [executable.as_str(), "--", &path]
            .map(escape_windows_argument)
            .join(" ")
    } else {
        format!("'{executable}' '--' '{path}'")
    };
    let expected = format!(
        "The command \"{command}\" failed.\n\nExit Code: 1(General error)\n\nWorking \
         directory: {}\n\nOutput:\n================\n\n\nError Output:\n================\n",
        cwd.display()
    );
    assert_eq!(String::from_utf8_lossy(error.message()), expected);
    Ok(())
}
