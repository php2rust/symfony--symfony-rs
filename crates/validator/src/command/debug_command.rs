//! Port of Symfony\Component\Validator\Command\DebugCommand.php:
//! `debug:validator`, the constraints of a class or of the classes in a
//! directory.
//!
//! A class exists when the program declared it in symfony-type-info's
//! class table. For a path, the `*.php` files are read as upstream reads
//! them: the first `namespace ...;` and `class ...` found by the same
//! patterns name the class. The options are dumped by symfony-console's
//! `Dumper` with symfony-var-dumper; `get_object_vars()` of a constraint
//! is its PHP object's properties.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Command/DebugCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::dumper::Dumper;
use symfony_console::helper::table::{Row, Table};
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_finder::Finder;
use symfony_type_info::class_table;

use crate::constraint::ConstraintRef;
use crate::exception::Error;
use crate::mapping::class_metadata::SharedClassMetadata;
use crate::mapping::factory::MetadataFactoryInterface;
use crate::mapping::generic_metadata::AutoMappingStrategy;
use crate::mapping::member_metadata::MemberMetadata;
use crate::mapping::{CascadingStrategy, MetadataInterface, TraversalStrategy};
use crate::php::strip_whitespace::php_strip_whitespace;

/// `DebugCommand::class`.
pub const CLASS: &str = "Symfony\\Component\\Validator\\Command\\DebugCommand";

/// `#[AsCommand(name: 'debug:validator', ...)]`.
const NAME: &str = "debug:validator";
const DESCRIPTION: &str = "Display validation constraints for classes";

/// One row's data: `class`, `groups`, `options`.
struct ConstraintData {
    class: String,
    groups: Vec<String>,
    options: PhpArray,
}

/// `class DebugCommand`.
pub struct DebugCommand {
    validator: Arc<dyn MetadataFactoryInterface>,
}

impl std::fmt::Debug for DebugCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebugCommand").finish_non_exhaustive()
    }
}

/// A validator error as the exception the command lets through.
fn console_error(error: &Error) -> ConsoleError {
    ConsoleError::Thrown(error.to_thrown())
}

impl DebugCommand {
    /// `new DebugCommand($validator)`.
    pub fn command(validator: Arc<dyn MetadataFactoryInterface>) -> Result<Command> {
        Command::with_handler(Self { validator }, None)
    }

    /// `dumpValidatorsForClass($input, $output, $class)`.
    fn dump_validators_for_class(
        &self,
        input: &Input,
        output: &mut dyn OutputInterface,
        class: &str,
    ) -> Result<()> {
        let title = format!("<info>{class}</info>");
        let mut rows: Vec<Row> = Vec::new();
        let mut dumper = Dumper::new(&*output);
        let mut dump = |value: Value| OutputFormatter::escape(&dumper.dump(&value));

        let metadata = self
            .validator
            .get_metadata_for(&Value::from(class))
            .map_err(|e| console_error(&e))?;
        let Some(class_metadata) = metadata.downcast_ref::<SharedClassMetadata>() else {
            return Err(ConsoleError::Logic(format!(
                "The metadata of \"{class}\" is not class metadata."
            )));
        };

        for data in Self::get_class_constraints_data(class_metadata) {
            rows.push(Row::cells([
                "-".to_owned(),
                data.class,
                data.groups.join(", "),
                dump(Value::Array(data.options)),
            ]));
        }

        for (property_name, constraints_data) in
            Self::get_constrained_properties_data(class_metadata)
        {
            for data in constraints_data {
                rows.push(Row::cells([
                    property_name.clone(),
                    data.class,
                    data.groups.join(", "),
                    dump(Value::Array(data.options)),
                ]));
            }
        }

        if rows.is_empty() {
            if !input.get_option("show-all")?.is_truthy() {
                return Ok(());
            }

            let mut io = SymfonyStyle::new(input, output)?;
            io.section(&title)?;
            io.text(&["No validators were found for this class."])?;

            return Ok(());
        }

        SymfonyStyle::new(input, output)?.section(&title)?;

        let mut table = Table::new(output);
        table.set_headers(vec![
            Cell::from("Property"),
            Cell::from("Name"),
            Cell::from("Groups"),
            Cell::from("Options"),
        ]);
        table.set_rows(rows);
        table.set_column_max_width(3, 80);
        table.render()
    }

    /// `getClassConstraintsData($classMetadata)`.
    fn get_class_constraints_data(class_metadata: &SharedClassMetadata) -> Vec<ConstraintData> {
        class_metadata
            .get_constraints()
            .iter()
            .map(constraint_data)
            .collect()
    }

    /// `getConstrainedPropertiesData($classMetadata)`.
    fn get_constrained_properties_data(
        class_metadata: &SharedClassMetadata,
    ) -> Vec<(String, Vec<ConstraintData>)> {
        let metadata = class_metadata.read();
        metadata
            .get_constrained_properties()
            .into_iter()
            .map(|property| {
                let data = metadata
                    .get_property_metadata(&property)
                    .into_iter()
                    .flat_map(property_data)
                    .collect();
                (property, data)
            })
            .collect()
    }

    /// `getResourcesByPath($path)`: `Err` for upstream's
    /// `DirectoryNotFoundException`.
    fn get_resources_by_path(path: &[u8]) -> Result<Vec<String>, symfony_finder::Error> {
        let mut finder = Finder::new();
        finder.files().r#in(path)?.name("*.php").sort_by_name(true);
        let namespace_pattern = pattern(br"/namespace ([^;]+);/");
        let class_pattern = pattern(br"/(?<!::)class +([^{ ]+)/");
        let mut classes = Vec::new();

        for file in finder.get_iterator()? {
            let file = file?;
            let Some(file_content) = file.get_real_path().and_then(|real| {
                std::fs::read(php2rs_compatibility_tools::value::path::to_path(&real)?).ok()
            }) else {
                continue;
            };
            // the words "namespace" and "class" can also be used in comments
            let file_content = php_strip_whitespace(&file_content);

            let namespace = first_group(namespace_pattern.as_ref(), &file_content);

            let Some(class_name) = first_group(class_pattern.as_ref(), &file_content) else {
                // no class found
                continue;
            };

            let class_name = String::from_utf8_lossy(trim(&class_name)).into_owned();

            match namespace {
                Some(namespace) => classes.push(format!(
                    "{}\\{class_name}",
                    String::from_utf8_lossy(&namespace)
                )),
                None => classes.push(class_name),
            }
        }

        Ok(classes)
    }
}

/// One of upstream's two patterns (both compile).
fn pattern(source: &[u8]) -> Option<Pcre> {
    Pcre::new(source).ok()
}

/// `preg_match($pattern, $subject, $matches)` and `$matches[1]`.
fn first_group(pattern: Option<&Pcre>, subject: &[u8]) -> Option<Vec<u8>> {
    let groups = pattern?.captures_from(subject, 0).ok()??;
    let (start, end) = groups.get(1).copied().flatten()?;
    Some(subject[start..end].to_vec())
}

/// `trim()`: PHP's default characters.
fn trim(bytes: &[u8]) -> &[u8] {
    let blank = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b);
    let start = bytes.iter().position(|b| !blank(b)).unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !blank(b))
        .map_or(start, |i| i + 1);
    &bytes[start..end]
}

/// One constraint's row data.
fn constraint_data(constraint: &ConstraintRef) -> ConstraintData {
    ConstraintData {
        class: constraint.class().to_owned(),
        groups: constraint.groups(),
        options: get_constraint_options(constraint),
    }
}

/// `getPropertyData()` for one member: its options row, then its
/// constraints.
fn property_data(metadata: &MemberMetadata) -> Vec<ConstraintData> {
    let auto_mapping_strategy = match metadata.get_auto_mapping_strategy() {
        AutoMappingStrategy::Enabled => "Enabled",
        AutoMappingStrategy::Disabled => "Disabled",
        AutoMappingStrategy::None => "None",
    };
    let traversal = metadata.get_traversal_strategy();
    let traversal_strategy = if traversal == TraversalStrategy::IMPLICIT {
        "Implicit"
    } else if traversal == TraversalStrategy::TRAVERSE {
        "Traverse"
    } else {
        "None"
    };

    let mut options = PhpArray::new();
    options.insert(
        "cascadeStrategy",
        Value::from(
            if metadata.get_cascading_strategy() == CascadingStrategy::Cascade {
                "Cascade"
            } else {
                "None"
            },
        ),
    );
    options.insert("autoMappingStrategy", Value::from(auto_mapping_strategy));
    options.insert("traversalStrategy", Value::from(traversal_strategy));

    let mut data = vec![ConstraintData {
        class: "property options".to_owned(),
        groups: Vec::new(),
        options,
    }];
    data.extend(metadata.get_constraints().iter().map(constraint_data));
    data
}

/// `getConstraintOptions($constraint)`: the public properties
/// (`get_object_vars()` from outside the class: no mangled private or
/// protected names) but `groups`, sorted by name.
fn get_constraint_options(constraint: &ConstraintRef) -> PhpArray {
    let mut options: Vec<(Key, Value)> = Vec::new();
    for (name, value) in constraint.properties().iter() {
        if let Key::Str(bytes) = name
            && (bytes.as_bytes().first() == Some(&0) || bytes.as_bytes() == b"groups")
        {
            // Groups are dumped on a specific column.
            continue;
        }
        options.push((name.clone(), value.clone()));
    }

    // ksort()
    options.sort_by(|(a, _), (b, _)| {
        php2rs_compatibility_tools::value::ops::compare(&a.to_value(), &b.to_value())
    });

    let mut array = PhpArray::new();
    for (name, value) in options {
        array.insert(name, value);
    }
    array
}

impl CommandHandler for DebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            NAME,
            Some(DESCRIPTION),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "class",
                Some(REQUIRED),
                "A fully qualified class name or a path",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "show-all",
                Shortcut::None,
                Some(VALUE_NONE),
                "Show all classes even if they have no validation constraints",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.invocation% 'App\\Entity\\Dummy'</info> command dumps the validators for the dummy class.\n",
                "\n",
                "The <info>%command.invocation% src/</info> command dumps the validators for the `src` directory.",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let argument = input.get_argument("class")?;
        let class = argument
            .to_php_string()
            .map_or_default(|class| class.as_bytes().to_vec());
        let class_name = String::from_utf8_lossy(&class).into_owned();

        if class_table::class_exists(&class_name) {
            self.dump_validators_for_class(input, output, &class_name)?;

            return Ok(0);
        }

        match Self::get_resources_by_path(&class) {
            Ok(classes) => {
                for class in classes {
                    self.dump_validators_for_class(input, output, &class)?;
                }
            }
            Err(symfony_finder::Error::DirectoryNotFound(_)) => {
                let mut io = SymfonyStyle::new(input, output)?;
                io.error(&[&format!(
                    "Neither class nor path were found with \"{class_name}\" argument."
                )])?;

                return Ok(1);
            }
            Err(error) => {
                return Err(ConsoleError::Other {
                    class: error.class().to_owned(),
                    message: error.to_string(),
                });
            }
        }

        Ok(0)
    }
}
