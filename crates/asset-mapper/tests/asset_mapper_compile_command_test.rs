//! Port of Command/AssetMapperCompileCommandTest.php, on the test kernel of
//! `kernel.rs`.
//!
//! Upstream: symfony/asset-mapper Tests/Command/AssetMapperCompileCommandTest.php

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_asset_mapper::event::PreAssetsCompileEvent;
use php2rs_rustfony_asset_mapper::import_map::ENTRIES_REACHABLE;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_event_dispatcher::{EventDispatcherInterface as _, Listener};

use crate::common::{TestResult, s};
use crate::kernel::{AssetMapperTestAppKernel, lock, project_dir};

/// `setUp()` and `tearDown()`: `public/` exists during the test, and
/// `public/` and `var/` are removed after it.
struct PublicDir {
    project_dir: PathBuf,
}

impl PublicDir {
    fn new() -> std::io::Result<Self> {
        let project_dir = PathBuf::from(s(&project_dir()));
        std::fs::create_dir_all(project_dir.join("public"))?;
        Ok(Self { project_dir })
    }
}

impl Drop for PublicDir {
    fn drop(&mut self) {
        for dir in ["public", "var"] {
            let _ = std::fs::remove_dir_all(self.project_dir.join(dir));
        }
    }
}

fn dump_file(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, content)
}

/// The files under `dir`, as `Finder::files()` finds them.
fn count_files(dir: &Path) -> std::io::Result<usize> {
    let mut count = 0;
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        count += if path.is_dir() {
            count_files(&path)?
        } else {
            1
        };
    }
    Ok(count)
}

fn keys(json: &serde_json::Value) -> Vec<&str> {
    json.as_object()
        .map_or_default(|object| object.keys().map(String::as_str).collect())
}

#[test]
fn testAssetsAreCompiled() -> TestResult {
    let _lock = lock();
    let public = PublicDir::new()?;
    let kernel = AssetMapperTestAppKernel::boot();
    let mut application = kernel.application();

    let target_build_dir = public.project_dir.join("public/assets");
    if target_build_dir.is_dir() {
        std::fs::remove_dir_all(&target_build_dir)?;
    }
    // put old "built" versions to make sure the system skips using these
    dump_file(&target_build_dir.join("manifest.json"), "{}")?;
    dump_file(&target_build_dir.join("importmap.json"), "{}")?;
    dump_file(&target_build_dir.join("entrypoint.file6.json"), "[]")?;

    let command = application.find("asset-map:compile")?;
    let mut tester = CommandTester::new(command);
    let exit_code = tester.execute(PhpArray::new(), ExecuteOptions::default())?;
    assert_eq!(0, exit_code);
    // match Compiling \d+ assets
    let display = tester.get_display(false)?;
    let compiled = display.split("Compiled ").skip(1).any(|rest| {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && rest[digits..].starts_with(" assets")
    });
    assert!(compiled, "{display}");

    let file5 = target_build_dir.join("subdir/file5-9P3Dc3X.js");
    assert!(file5.is_file());
    assert_eq!(
        "import '../file4.js';\nconsole.log('file5.js');\n",
        std::fs::read_to_string(&file5)?
    );

    // 10 files + manifest.json & importmap.json + entrypoint.file6.json
    assert_eq!(13, count_files(&target_build_dir)?);
    assert!(target_build_dir.join("manifest.json").is_file());

    let manifest: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(
        target_build_dir.join("manifest.json"),
    )?)?;
    assert_eq!(
        vec![
            "already-abcdefVWXYZ0123456789.digested.css",
            "file1.css",
            "file2.js",
            "file3.css",
            "file4.js",
            "subdir/file5.js",
            "subdir/file6.js",
            "vendor/@hotwired/stimulus/stimulus.index.js",
            "vendor/lodash/lodash.index.js",
            "voilà.css",
        ],
        keys(&manifest)
    );

    assert!(target_build_dir.join("importmap.json").is_file());
    let actual_import_map: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(
        target_build_dir.join("importmap.json"),
    )?)?;
    assert_eq!(
        vec![
            "@hotwired/stimulus",      // in importmap
            "lodash",                  // in importmap
            "file6",                   // in importmap
            "/assets/subdir/file5.js", // imported by file6
            "/assets/file4.js",        // imported by file5
            "file2",                   // in importmap
            "/assets/file1.css",       // imported by file2.js
            "file3.css",               // in importmap
                                       // imported by file3.css: CSS imported by CSS does not need to be in the importmap
                                       // 'already-abcdefVWXYZ0123456789.digested.css',
        ],
        keys(&actual_import_map)
    );
    assert_eq!(
        Some("js"),
        actual_import_map["@hotwired/stimulus"]["type"].as_str()
    );

    assert!(target_build_dir.join("entrypoint.file6.json").is_file());
    let entrypoint_data: Vec<String> = serde_json::from_str(&std::fs::read_to_string(
        target_build_dir.join("entrypoint.file6.json"),
    )?)?;
    assert_eq!(
        vec!["/assets/subdir/file5.js", "/assets/file4.js"],
        entrypoint_data
    );

    assert!(
        !target_build_dir
            .join("entrypoint.reachable.file6.json")
            .exists()
    );
    Ok(())
}

#[test]
fn testReachableEntrypointMetadataIsCompiledWhenTheImportMapIsLimitedToIt() -> TestResult {
    let _lock = lock();
    let public = PublicDir::new()?;
    let kernel = AssetMapperTestAppKernel::boot_with_entries(ENTRIES_REACHABLE);
    let mut application = kernel.application();

    let target_build_dir = public.project_dir.join("public/assets");
    if target_build_dir.is_dir() {
        std::fs::remove_dir_all(&target_build_dir)?;
    }

    let mut tester = CommandTester::new(application.find("asset-map:compile")?);
    assert_eq!(
        0,
        tester.execute(PhpArray::new(), ExecuteOptions::default())?
    );

    let file = target_build_dir.join("entrypoint.reachable.file6.json");
    assert!(file.is_file());
    let imports: Vec<String> = serde_json::from_str(&std::fs::read_to_string(file)?)?;
    assert_eq!(vec!["/assets/subdir/file5.js", "/assets/file4.js"], imports);
    Ok(())
}

#[test]
fn testEventIsDispatched() -> TestResult {
    let _lock = lock();
    let _public = PublicDir::new()?;
    let kernel = AssetMapperTestAppKernel::boot();
    let mut application = kernel.application();
    let dispatcher = &kernel.event_dispatcher;

    let listener_called = Arc::new(AtomicBool::new(false));
    let called = Arc::clone(&listener_called);
    dispatcher.add_listener(
        PreAssetsCompileEvent::CLASS,
        Listener::closure(move |event, _, _| {
            called.store(true, Ordering::SeqCst);
            // `assertInstanceOf(OutputInterface::class, $event->getOutput())`:
            // the type says so.
            assert!(event.downcast_mut::<PreAssetsCompileEvent>().is_some());
            Ok(())
        }),
        0,
    )?;

    let command = application.find("asset-map:compile")?;
    let mut tester = CommandTester::new(command);
    tester.execute(PhpArray::new(), ExecuteOptions::default())?;
    assert!(listener_called.load(Ordering::SeqCst));
    Ok(())
}
