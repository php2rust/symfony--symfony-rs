//! Port of Symfony\Bundle\SecurityBundle\Command\SecurityRoleHierarchyDumpCommand.php:
//! `debug:security:role-hierarchy`, the role hierarchy as a Mermaid
//! flowchart.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Command/SecurityRoleHierarchyDumpCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::exception::ConsoleError;
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_NORMAL, OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_security_core::dumper::mermaid_dumper::{MermaidDirection, MermaidDumper};
use symfony_security_core::role::RoleHierarchyInterface;

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// `array_column(MermaidDirection::cases(), 'value')`.
fn directions() -> Vec<&'static str> {
    MermaidDirection::CASES
        .iter()
        .map(|direction| direction.value())
        .collect()
}

/// `class SecurityRoleHierarchyDumpCommand extends Command`. Deprecated since
/// Symfony 8.2: use `debug:roles --format=mermaid`.
pub struct SecurityRoleHierarchyDumpCommand {
    role_hierarchy: Arc<dyn RoleHierarchyInterface>,
}

impl SecurityRoleHierarchyDumpCommand {
    /// `new SecurityRoleHierarchyDumpCommand($roleHierarchy)`, before it
    /// becomes a [`Command`] with [`Self::command`].
    pub fn new(role_hierarchy: Arc<dyn RoleHierarchyInterface>) -> Self {
        Self { role_hierarchy }
    }

    /// The command.
    ///
    /// # Errors
    ///
    /// What `configure()` throws.
    pub fn command(self) -> Result<Command> {
        Command::with_handler(self, None)
    }
}

impl CommandHandler for SecurityRoleHierarchyDumpCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\SecurityBundle\\Command\\SecurityRoleHierarchyDumpCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:security:role-hierarchy",
            Some("Dump the role hierarchy as a Mermaid flowchart"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let directions = directions();
        command
            .add_option(
                "direction",
                Shortcut::One("d"),
                Some(VALUE_REQUIRED),
                &format!(
                    "The direction of the flowchart [{}]",
                    directions.join("|")
                ),
                Value::from(MermaidDirection::TopToBottom.value()),
                SuggestedValues::list(directions),
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command dumps the role hierarchy in Mermaid format.\n",
                "\n",
                "<info>Mermaid</info>: %command.invocation% > roles.mmd\n",
                "<info>Mermaid with direction</info>: %command.invocation% --direction=BT > roles.mmd",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/security-bundle",
            b"8.2",
            b"The \"debug:security:role-hierarchy\" command is deprecated, use \"debug:roles --format=mermaid\" instead.",
        );
        SymfonyStyle::new(input, output)?.get_error_style()?.warning(&[format!(
            "The \"debug:security:role-hierarchy\" command is deprecated, use \"{} --format=mermaid\" instead.",
            format_escaped(Invoked::Name("debug:roles"), None)
        )
        .as_str()])?;

        let direction = input.get_option("direction")?;
        let direction = match &direction {
            Value::String(direction) => {
                MermaidDirection::try_from_value(&direction.to_string_lossy())
            }
            _ => None,
        };

        let Some(direction) = direction else {
            let io = SymfonyStyle::new(input, output)?;
            io.get_error_style()?.writeln_all(
                &[format!(
                    "<error>Invalid direction, available options are \"{}\"</error>",
                    directions().join("\"")
                )],
                OUTPUT_NORMAL,
            )?;

            return Ok(FAILURE);
        };

        let dumper = MermaidDumper::new();

        for line in dumper.dump(&*self.role_hierarchy, direction).split('\n') {
            output.write_messages(&[line], true, OUTPUT_RAW)?;
        }

        Ok(SUCCESS)
    }
}
