//! Port of Command/ImportMapUpdateCommandTest.php.
//!
//! `$_SERVER` is the test thread's (`symfony_console::env`).
//!
//! Upstream: symfony/asset-mapper Tests/Command/ImportMapUpdateCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_asset_mapper::command::ImportMapUpdateCommand;
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapEntries, ImportMapEntry, ImportMapPackageManager, PackageRequireOptions,
    PackageVersionProblem, VersionChecker,
};
use rstest::rstest;
use symfony_console::env::set_server;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::common::{TestResult, s, tests_dir};

/// `createStub(ImportMapManager::class)`: every method returns `[]`.
struct StubManager;

impl ImportMapPackageManager for StubManager {
    fn require(
        &self,
        _packages: Vec<PackageRequireOptions>,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ImportMapEntry>> {
        Ok(Vec::new())
    }

    fn require_packages(
        &self,
        _packages_to_require: Vec<PackageRequireOptions>,
        _import_map_entries: &mut ImportMapEntries,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ImportMapEntry>> {
        Ok(Vec::new())
    }

    fn update(
        &self,
        _packages: &[&[u8]],
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ImportMapEntry>> {
        Ok(Vec::new())
    }
}

/// `createStub(ImportMapVersionChecker::class)`: one missing dependency.
struct MissingDependency;

impl VersionChecker for MissingDependency {
    fn check_versions(&self) -> php2rs_rustfony_asset_mapper::Result<Vec<PackageVersionProblem>> {
        Ok(vec![PackageVersionProblem {
            package_name: b"bootstrap".to_vec(),
            dependency_package_name: b"@popperjs/core".to_vec(),
            required_version_constraint: b"^2.0".to_vec(),
            installed_version: None,
        }])
    }
}

#[rstest]
#[case(false)]
#[cfg_attr(
    windows,
    ignore = "Windows paths cannot contain formatter tags, as upstream says"
)]
#[case(true)]
fn testMissingDependencySuggestsTheRequireCommand(#[case] formatter_tags: bool) -> TestResult {
    let launcher = if formatter_tags {
        "symfony<info>"
    } else {
        "symfony"
    };
    let file = format!("{}/import_map_update_command_test.rs", s(&tests_dir()));
    set_server("SCRIPT_FILENAME", Some(&file));
    set_server(
        "SYMFONY_CLI_CONSOLE_COMMAND",
        Some(&serde_json::to_string(&[launcher, "console"])?),
    );
    set_server("SYMFONY_CLI_CONSOLE_SCRIPT", Some(&file));

    let command =
        ImportMapUpdateCommand::command(Arc::new(StubManager), Arc::new(MissingDependency))?;
    let mut tester = CommandTester::new(command);
    tester.execute(PhpArray::new(), ExecuteOptions::default())?;

    assert_eq!(0, tester.get_status_code()?);
    let expected = format!(
        r#"You may need to run "{} console importmap:require @popperjs/core"."#,
        if formatter_tags {
            "'symfony<info>'"
        } else {
            "symfony"
        }
    );
    let display = tester.get_display(false)?;
    assert!(display.contains(&expected), "{display}");
    Ok(())
}
