//! Port of Command/ImportMapRequireCommandTest.php.
//!
//! The data provider is recorded from PHP (tests/data/providers.json).
//! The stubbed and mocked `ImportMapManager` is [`StubManager`] and the
//! stubbed `ImportMapVersionChecker` [`NoProblems`] (a stub's
//! `checkVersions()` returns `[]`).
//!
//! Upstream: symfony/asset-mapper Tests/Command/ImportMapRequireCommandTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_asset_mapper::command::ImportMapRequireCommand;
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapEntries, ImportMapEntry, ImportMapPackageManager, ImportMapType,
    PackageRequireOptions, PackageVersionProblem, VersionChecker,
};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::common::{TestResult, array_values, bytes, opt_bytes, os, provider, recorded_entry};
use crate::kernel::{ImportMapTestAppKernel, lock, project_dir};

/// `createStub(ImportMapManager::class)` / `createMock()`:
/// `requirePackages()` returns the given entries and counts its calls.
struct StubManager {
    entries: Vec<ImportMapEntry>,
    require_packages_calls: Mutex<usize>,
    packages: Mutex<Vec<PackageRequireOptions>>,
}

impl StubManager {
    fn new(entries: Vec<ImportMapEntry>) -> Self {
        Self {
            entries,
            require_packages_calls: Mutex::new(0),
            packages: Mutex::default(),
        }
    }

    /// The packages of the last `requirePackages()` call.
    fn packages(&self) -> Vec<PackageRequireOptions> {
        self.packages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn require_packages_calls(&self) -> usize {
        *self
            .require_packages_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl ImportMapPackageManager for StubManager {
    fn require(
        &self,
        _packages: Vec<PackageRequireOptions>,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ImportMapEntry>> {
        Ok(Vec::new())
    }

    fn require_packages(
        &self,
        packages_to_require: Vec<PackageRequireOptions>,
        _import_map_entries: &mut ImportMapEntries,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ImportMapEntry>> {
        *self.packages.lock().unwrap_or_else(PoisonError::into_inner) = packages_to_require;
        *self
            .require_packages_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner) += 1;
        Ok(self.entries.clone())
    }

    fn update(
        &self,
        _packages: &[&[u8]],
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ImportMapEntry>> {
        Ok(Vec::new())
    }
}

/// `createStub(ImportMapVersionChecker::class)`.
struct NoProblems;

impl VersionChecker for NoProblems {
    fn check_versions(&self) -> php2rs_rustfony_asset_mapper::Result<Vec<PackageVersionProblem>> {
        Ok(Vec::new())
    }
}

/// `trimBeginEndOfEachLine($lines)`.
fn trim_begin_end_of_each_line(lines: &str) -> String {
    lines
        .split('\n')
        .map(|line| line.trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0']))
        .collect::<Vec<_>>()
        .join("\n")
        .trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0'])
        .to_owned()
}

#[test]
fn testDryRunOptionToShowInformationBeforeApplyInstallation() -> TestResult {
    for (name, row) in provider(
        "ImportMapRequireCommandTest",
        "testDryRunOptionToShowInformationBeforeApplyInstallation",
    ) {
        let (verbosity, package_entries, packages_to_install, expected, path) = match row.as_slice()
        {
            [verbosity, entries, packages, expected] => {
                (verbosity, entries, packages, expected, None)
            }
            [verbosity, entries, packages, expected, path] => {
                (verbosity, entries, packages, expected, opt_bytes(path))
            }
            _ => panic!("row {name}: {row:?}"),
        };
        let Value::Int(verbosity) = verbosity else {
            panic!("row {name}: verbosity");
        };
        let entries = array_values(package_entries)
            .iter()
            .map(recorded_entry)
            .collect();

        let command = ImportMapRequireCommand::command(
            Arc::new(StubManager::new(entries)),
            Arc::new(NoProblems),
            b"/path/to/project/dir",
        )?;

        let mut args = PhpArray::new();
        args.insert("packages", packages_to_install.clone());
        args.insert("--dry-run", Value::Bool(true));
        if let Some(path) = path.filter(|path| !path.is_empty() && path != b"0") {
            args.insert(
                "--path",
                Value::from(php2rs_compatibility_tools::value::PhpString::from(path)),
            );
        }

        let mut command_tester = CommandTester::new(command);
        command_tester.execute(
            args,
            ExecuteOptions {
                verbosity: Some(*verbosity),
                ..ExecuteOptions::default()
            },
        )?;

        assert_eq!(0, command_tester.get_status_code()?, "row {name}");

        let output = command_tester.get_display(false)?;
        assert_eq!(
            trim_begin_end_of_each_line(&String::from_utf8_lossy(&bytes(expected))),
            trim_begin_end_of_each_line(&output),
            "row {name}"
        );
    }
    Ok(())
}

/// The files directly in `dir` (`Finder::files()->depth(0)`).
fn count_files(dir: &[u8]) -> std::io::Result<usize> {
    let mut count = 0;
    for entry in std::fs::read_dir(os(dir))? {
        if entry?.file_type()?.is_file() {
            count += 1;
        }
    }
    Ok(count)
}

#[test]
fn testNothingChangedOnFilesystemAfterUsingDryRunOption() -> TestResult {
    let _lock = lock();
    let mut kernel = ImportMapTestAppKernel::boot();
    let project_dir = String::from_utf8(project_dir())?;
    let path = |suffix: &str| format!("{project_dir}{suffix}");

    std::fs::create_dir_all(path("/public/assets"))?;
    std::fs::write(path("/public/assets/manifest.json"), "{}")?;
    std::fs::write(path("/public/assets/importmap.json"), "{}")?;

    let import_map_manager = Arc::new(StubManager::new(vec![ImportMapEntry::create_remote(
        b"bootstrap".to_vec(),
        ImportMapType::Js,
        b"assets/vendor/bootstrap/bootstrap.index.js".to_vec(),
        b"5.3.3".to_vec(),
        b"bootstrap".to_vec(),
        false,
    )]));
    kernel.set_import_map_manager(import_map_manager.clone());

    let mut application = kernel.application();
    let command = application.find("importmap:require")?;

    let import_map_content_before = std::fs::read(path("/importmap.php"))?;
    let installed_vendor_before = std::fs::read(path("/assets/vendor/installed.php"))?;

    let mut tester = CommandTester::new(command);
    let mut args = PhpArray::new();
    args.insert(
        "packages",
        Value::Array(PhpArray::list([Value::from("bootstrap")])),
    );
    args.insert("--dry-run", Value::Bool(true));
    tester.execute(args, ExecuteOptions::default())?;

    assert_eq!(0, tester.get_status_code()?);

    assert_eq!(
        import_map_content_before,
        std::fs::read(path("/importmap.php"))?
    );
    assert_eq!(
        installed_vendor_before,
        std::fs::read(path("/assets/vendor/installed.php"))?
    );

    assert_eq!(
        "{}",
        std::fs::read_to_string(path("/public/assets/manifest.json"))?
    );
    assert_eq!(
        "{}",
        std::fs::read_to_string(path("/public/assets/importmap.json"))?
    );

    // manifest.json + importmap.json
    assert_eq!(2, count_files(path("/public/assets").as_bytes())?);

    std::fs::remove_dir_all(path("/public"))?;

    // $this->once()
    assert_eq!(1, import_map_manager.require_packages_calls());
    Ok(())
}

/// The options of a command call with one package.
fn arguments(package: &str, options: &[(&str, Value)]) -> PhpArray {
    let mut args = PhpArray::new();
    args.insert(
        "packages",
        Value::Array(PhpArray::list([Value::from(package)])),
    );
    for (name, value) in options {
        args.insert(*name, value.clone());
    }
    args
}

#[test]
fn testNoEsmOptionRequiresRawPackage() -> TestResult {
    let manager = Arc::new(StubManager::new(vec![ImportMapEntry::create_remote(
        "fullcalendar",
        ImportMapType::Js,
        "assets/vendor/fullcalendar/fullcalendar.js",
        "7.0.0",
        "fullcalendar",
        false,
    )]));
    let command = ImportMapRequireCommand::command(
        manager.clone(),
        Arc::new(NoProblems),
        b"/path/to/project/dir",
    )?;

    let mut tester = CommandTester::new(command);
    tester.execute(
        arguments(
            "fullcalendar/index.js=fullcalendar",
            &[
                ("--dry-run", Value::Bool(true)),
                ("--no-esm", Value::Bool(true)),
            ],
        ),
        ExecuteOptions::default(),
    )?;

    assert_eq!(0, tester.get_status_code()?);
    assert_eq!(1, manager.require_packages_calls());
    let packages = manager.packages();
    assert_eq!(1, packages.len());
    assert_eq!(
        b"fullcalendar/index.js".as_slice(),
        packages[0].package_module_specifier
    );
    assert_eq!(b"fullcalendar".as_slice(), packages[0].import_name);
    assert!(!packages[0].use_esm);
    Ok(())
}

#[test]
fn testNoEsmOptionCannotBeUsedWithPath() -> TestResult {
    let manager = Arc::new(StubManager::new(Vec::new()));
    let command = ImportMapRequireCommand::command(
        manager.clone(),
        Arc::new(NoProblems),
        b"/path/to/project/dir",
    )?;

    let mut tester = CommandTester::new(command);
    tester.execute(
        arguments(
            "any_module_name",
            &[
                ("--path", Value::from("./assets/some_file.js")),
                ("--no-esm", Value::Bool(true)),
            ],
        ),
        ExecuteOptions::default(),
    )?;

    assert_eq!(1, tester.get_status_code()?);
    let display = tester.get_display(false)?;
    assert!(
        display.contains(r#"The "--no-esm" option cannot be used with "--path""#),
        "{display}"
    );
    assert_eq!(0, manager.require_packages_calls());
    Ok(())
}
