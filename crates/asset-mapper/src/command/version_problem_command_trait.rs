//! Port of Symfony\Component\AssetMapper\Command\VersionProblemCommandTrait.php:
//! the version problems of the importmap, as warnings.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/VersionProblemCommandTrait.php

use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::output::output::OutputInterface;

use super::{Result, console_error, text};
use crate::import_map::VersionChecker;

/// `renderVersionProblems($importMapVersionChecker, $output)`.
pub(crate) fn render_version_problems(
    import_map_version_checker: &dyn VersionChecker,
    output: &mut dyn OutputInterface,
) -> Result<()> {
    let problems = import_map_version_checker
        .check_versions()
        .map_err(console_error)?;
    for problem in problems {
        let Some(installed_version) = &problem.installed_version else {
            output.writeln(&format!(
                "[warning] <info>{}</info> requires <info>{}</info> but it is not in the importmap.php. You may need to run \"{} {}\".",
                text(&problem.package_name),
                text(&problem.dependency_package_name),
                format_escaped(Invoked::Name("importmap:require"), None),
                text(&problem.dependency_package_name)
            ))?;

            continue;
        };

        output.writeln(&format!(
            "[warning] <info>{}</info> requires <info>{}</info>@<comment>{}</comment> but version <comment>{}</comment> is installed.",
            text(&problem.package_name),
            text(&problem.dependency_package_name),
            text(&problem.required_version_constraint),
            text(installed_version)
        ))?;
    }
    Ok(())
}
