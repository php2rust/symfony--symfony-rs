//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\AssetsInstallCommandTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Command/AssetsInstallCommandTest.php

use php2rs_rustfony_framework_bundle::command::assets_install_command::AssetsInstallCommand;
use symfony_console::completion::suggestion::PathSuggestion;
use symfony_filesystem::Filesystem;

use crate::command_mocks::path_suggestion;

#[test]
fn testCompleteTarget() {
    let mut command =
        AssetsInstallCommand::command(Filesystem, env!("CARGO_MANIFEST_DIR")).unwrap();

    assert_eq!(
        Some(PathSuggestion::Directories),
        path_suggestion(&mut command, &["assets:install"], 1)
    );
}
