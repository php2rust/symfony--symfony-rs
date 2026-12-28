//! Port of Symfony\Bundle\SecurityBundle\Command\DebugRolesCommand.php:
//! `debug:roles`,
//! the role hierarchy, the effective roles of some roles, or the hierarchy
//! as a Mermaid flowchart.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Command/DebugRolesCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::value::Thrown;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::exception::ConsoleError;
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, OPTIONAL, REQUIRED};
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_NORMAL, OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_security_core::dumper::mermaid_dumper::{MermaidDirection, MermaidDumper};
use symfony_security_core::role::RoleHierarchyInterface;

use crate::debug::debug_role_hierarchy::{DebugRoleHierarchy, RoleTree};

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// `DebugRolesCommand::class`.
pub const DEBUG_ROLES_COMMAND: &str = "Symfony\\Bundle\\SecurityBundle\\Command\\DebugRolesCommand";

/// `DebugRolesCommand::FORMATS`.
const FORMATS: [&str; 2] = ["txt", "mermaid"];

/// The role hierarchy that the command reads.
#[derive(Clone)]
pub enum DebuggedRoles {
    /// The built-in hierarchy (`$roleHierarchy instanceof
    /// DebugRoleHierarchy`).
    BuiltIn(Arc<DebugRoleHierarchy>),
    /// Any other `RoleHierarchyInterface`.
    Custom(Arc<dyn RoleHierarchyInterface>),
}

impl DebuggedRoles {
    fn as_interface(&self) -> &dyn RoleHierarchyInterface {
        match self {
            Self::BuiltIn(hierarchy) => &**hierarchy,
            Self::Custom(hierarchy) => &**hierarchy,
        }
    }
}

/// `array_column(MermaidDirection::cases(), 'value')`.
fn directions() -> Vec<&'static str> {
    MermaidDirection::CASES
        .iter()
        .map(|direction| direction.value())
        .collect()
}

/// A string option.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|value| value.to_string_lossy().into_owned())
}

/// A role as the output shows it: a placeholder has a style.
fn styled(hierarchy: &DebugRoleHierarchy, role: &str) -> String {
    if hierarchy.is_placeholder(role) {
        format!("<info>{role}</info>")
    } else {
        role.to_owned()
    }
}

/// `final class DebugRolesCommand extends Command`.
pub struct DebugRolesCommand {
    role_hierarchy: DebuggedRoles,
}

impl DebugRolesCommand {
    /// `new DebugRolesCommand($roleHierarchy)`, before it becomes a
    /// [`Command`] with [`Self::command`].
    pub fn new(role_hierarchy: DebuggedRoles) -> Self {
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

    /// `isBuiltInRoleHierarchy()`.
    fn is_built_in_role_hierarchy(&self) -> bool {
        matches!(self.role_hierarchy, DebuggedRoles::BuiltIn(_))
    }

    /// `getBuiltInDebugHierarchy()`.
    fn get_built_in_debug_hierarchy(&self) -> Result<&DebugRoleHierarchy> {
        match &self.role_hierarchy {
            DebuggedRoles::BuiltIn(hierarchy) => Ok(hierarchy),
            DebuggedRoles::Custom(_) => Err(ConsoleError::Thrown(Thrown::new(
                "LogicException",
                "Cannot use the built-in debug hierarchy with a custom implementation.",
                0,
            ))),
        }
    }

    /// `outputMap($output, $map)`.
    fn output_map(hierarchy: &DebugRoleHierarchy, io: &mut SymfonyStyle<'_>) -> Result<()> {
        for (main, roles) in hierarchy.get_map() {
            let mut lines = vec![format!("{}:", styled(hierarchy, main))];
            lines.extend(roles.iter().map(|role| format!("  - {role}")));
            lines.push(String::new());
            io.writeln_all(&lines, OUTPUT_NORMAL)?;
        }
        Ok(())
    }

    /// `outputTree($output, $tree)`.
    fn output_tree(
        hierarchy: &DebugRoleHierarchy,
        io: &mut SymfonyStyle<'_>,
        tree: &RoleTree,
    ) -> Result<()> {
        for (role, children) in &tree.0 {
            // the root node as it is
            let mut lines = vec![styled(hierarchy, role)];
            generate_tree(hierarchy, children, "", &mut lines);
            lines.push(String::new());
            io.writeln_all(&lines, OUTPUT_NORMAL)?;
        }
        Ok(())
    }

    /// `execute()` with the `mermaid` format.
    fn dump_mermaid(
        &self,
        roles: &[String],
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let direction = MermaidDirection::try_from_value(&string(&input.get_option("direction")?));
        let error = if roles.is_empty() {
            direction.is_none().then(|| {
                format!(
                    "Invalid direction, available options are \"{}\".",
                    directions().join("\", \"")
                )
            })
        } else {
            Some(
                "The \"mermaid\" format dumps the whole role hierarchy, it does not take role names."
                    .to_owned(),
            )
        };
        let (None, Some(direction)) = (&error, direction) else {
            SymfonyStyle::new(input, output)?
                .get_error_style()?
                .error(&[error.unwrap_or_default().as_str()])?;

            return Ok(FAILURE);
        };

        let dumped = MermaidDumper::new().dump(self.role_hierarchy.as_interface(), direction);
        for line in dumped.split('\n') {
            output.write_messages(&[line], true, OUTPUT_RAW)?;
        }

        Ok(SUCCESS)
    }
}

/// `generateTree()` below the root node: the tree, line by line, in the
/// style of the unix `tree` command.
///
/// ```text
/// ROLE_C
/// ├── ROLE_A
/// │   └── ROLE_B
/// └── ROLE_D
/// ```
fn generate_tree(
    hierarchy: &DebugRoleHierarchy,
    tree: &RoleTree,
    indent: &str,
    lines: &mut Vec<String>,
) {
    let count = tree.0.len();
    for (index, (role, children)) in tree.0.iter().enumerate() {
        let last = index + 1 == count;
        lines.push(format!(
            "{indent}{}\u{2500}\u{2500} {}",
            if last { '\u{2514}' } else { '\u{251c}' },
            styled(hierarchy, role)
        ));
        let nested = format!("{indent}{}   ", if last { ' ' } else { '\u{2502}' });
        generate_tree(hierarchy, children, &nested, lines);
    }
}

/// The `roles` argument.
fn roles(input: &Input) -> Result<Vec<String>> {
    Ok(input
        .get_argument("roles")?
        .as_array()
        .map_or_default(|roles| roles.values().map(string).collect()))
}

impl CommandHandler for DebugRolesCommand {
    fn class(&self) -> &'static str {
        DEBUG_ROLES_COMMAND
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:roles",
            Some("Display the role hierarchy"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let mode = if self
            .role_hierarchy
            .as_interface()
            .as_role_hierarchy()
            .is_some()
        {
            OPTIONAL
        } else {
            REQUIRED
        };
        let directions = directions();
        command
            .set_help(
                "The <info>%command.name%</info> command displays the current role hierarchy:

    <info>%command.invocation%</info>

You can pass one or multiple role names to display the effective roles:

    <info>%command.invocation% ROLE_USER</info>

To get a tree view of the inheritance, use the <info>tree</info> option:

    <info>%command.invocation% --tree</info>
    <info>%command.invocation% ROLE_USER --tree</info>

To dump the hierarchy as a Mermaid flowchart, use the <info>mermaid</info> format:

    <info>%command.invocation% --format=mermaid > roles.mmd</info>
    <info>%command.invocation% --format=mermaid --direction=BT > roles.mmd</info>

<comment>Note:</comment> With a custom implementation for <info>security.role_hierarchy</info>, the <info>--tree</info> option is ignored and the <info>roles</info> argument is required; the <info>mermaid</info> format is available only if it extends <info>RoleHierarchy</info>.
",
            )
            .add_argument(
                "roles",
                Some(mode | IS_ARRAY),
                "The role(s) to resolve",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "tree",
                Shortcut::One("t"),
                Some(VALUE_NONE),
                "Show the hierarchy in a tree view",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!("The output format (\"{}\")", FORMATS.join("\", \"")),
                Value::from("txt"),
                SuggestedValues::list(FORMATS.to_vec()),
            )?
            .add_option(
                "direction",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!(
                    "The direction of the Mermaid flowchart (\"{}\")",
                    directions.join("\", \"")
                ),
                Value::from(MermaidDirection::TopToBottom.value()),
                SuggestedValues::list(directions),
            )?;
        Ok(())
    }

    fn initialize(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        let format = string(&input.get_option("format")?);
        if !FORMATS.contains(&format.as_str()) {
            return Err(ConsoleError::InvalidOption(format!(
                "Supported formats are \"{}\".",
                FORMATS.join("\", \"")
            )));
        }

        // the dumper reads the map of any RoleHierarchy, subclasses included
        if format == "mermaid"
            && self
                .role_hierarchy
                .as_interface()
                .as_role_hierarchy()
                .is_none()
        {
            return Err(ConsoleError::InvalidOption(
                "The \"mermaid\" format requires the role hierarchy to extend \"Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy\"."
                    .to_owned(),
            ));
        }

        if !self.is_built_in_role_hierarchy() && input.get_option("tree")?.is_truthy() {
            SymfonyStyle::new(input, output)?.warning(&[
                "Ignoring option \"--tree\" because of a custom role hierarchy implementation.",
            ])?;
            input.set_option("tree", Value::Null)?;
        }
        Ok(())
    }

    fn interact(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        if self.is_built_in_role_hierarchy()
            || !roles(input)?.is_empty()
            || string(&input.get_option("format")?) == "mermaid"
        {
            return Ok(());
        }

        let trimmed = |answer: &Value| {
            let answer = answer.to_php_string().unwrap_or_default();
            Value::string(php2rs_compatibility_tools::value::string::trim(
                answer.as_bytes(),
            ))
        };
        let mut io = SymfonyStyle::new(input, output)?;
        let mut names = vec![io.ask(
            "Enter a role to debug",
            None,
            Some(Arc::new(move |role| {
                let role = trimmed(&role);
                if role == Value::from("") {
                    return Err(ConsoleError::Thrown(Thrown::new(
                        "RuntimeException",
                        "You must enter a non empty role name.",
                        0,
                    )));
                }
                Ok(role)
            })),
        )?];
        loop {
            let role = trimmed(&io.ask("Add another role? (press enter to skip)", None, None)?);
            if role == Value::from("") {
                break;
            }
            names.push(role);
        }
        drop(io);

        input.set_argument(
            "roles",
            Value::Array(php2rs_compatibility_tools::value::PhpArray::list(names)),
        )
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let roles = roles(input)?;

        if string(&input.get_option("format")?) == "mermaid" {
            return self.dump_mermaid(&roles, input, output);
        }

        if roles.is_empty() && !self.is_built_in_role_hierarchy() {
            return Err(ConsoleError::Runtime(
                "Not enough arguments (missing: \"roles\").".to_owned(),
            ));
        }

        let tree = input.get_option("tree")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;
        if roles.is_empty() {
            // Full configuration output
            io.title("Current role hierarchy configuration:")?;

            let hierarchy = self.get_built_in_debug_hierarchy()?;
            if tree {
                Self::output_tree(hierarchy, &mut io, &hierarchy.get_hierarchy(&[]))?;
            } else {
                Self::output_map(hierarchy, &mut io)?;
            }

            io.comment(&[format!(
                "To show reachable roles for a given role, re-run this command with role names. (e.g. <comment>{} ROLE_USER</comment>)",
                format_escaped(Invoked::Command(command), None)
            )
            .as_str()])?;

            return Ok(SUCCESS);
        }

        // Matching roles output
        let names: Vec<String> = roles.iter().map(|v| format!("<info>{v}</info>")).collect();
        io.title(&format!("Effective roles for {}:", names.join(", ")))?;

        if tree {
            let hierarchy = self.get_built_in_debug_hierarchy()?;
            Self::output_tree(hierarchy, &mut io, &hierarchy.get_hierarchy(&roles))?;
        } else {
            let reachable = self
                .role_hierarchy
                .as_interface()
                .get_reachable_role_names(&roles);
            let reachable: Vec<&str> = reachable.iter().map(String::as_str).collect();
            io.listing(&reachable)?;
        }

        Ok(SUCCESS)
    }
}
