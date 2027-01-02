//! Port of Symfony\Component\Serializer\Command\DebugCommand.php:
//! `debug:serializer`, the serializer metadata of a class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Command/DebugCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::dumper::Dumper;
use symfony_console::helper::table::{Arr, Row, Table};
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::REQUIRED;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::mapping::{ClassDiscriminatorMapping, ClassMetadata};
use crate::{ClassOrObject, php};

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// `DebugCommand`.
#[derive(Clone)]
pub struct DebugCommand {
    serializer: Arc<dyn ClassMetadataFactoryInterface>,
}

impl std::fmt::Debug for DebugCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DebugCommand").finish_non_exhaustive()
    }
}

impl DebugCommand {
    /// `new DebugCommand($serializer)`.
    ///
    /// # Errors
    ///
    /// A definition the console refuses.
    pub fn command(serializer: Arc<dyn ClassMetadataFactoryInterface>) -> Result<Command> {
        Command::with_handler(Self { serializer }, None)
    }

    /// `dumpSerializerDataForClass()`.
    fn dump_serializer_data_for_class(
        &self,
        input: &Input,
        output: &mut dyn OutputInterface,
        class: &str,
    ) -> Result<()> {
        let title = format!("<info>{class}</info>");
        let mut rows = Vec::new();
        let mut dump = Dumper::new(output);

        let class_metadata = self
            .serializer
            .get_metadata_for(ClassOrObject::Class(class))
            .map_err(|e| ConsoleError::Runtime(e.message))?;

        for (property_name, data) in attributes_data(&class_metadata) {
            rows.push(Row::Cells(Arr::list(vec![
                Cell::Value(Value::string(property_name.as_str())),
                Cell::Value(Value::string(OutputFormatter::escape(
                    dump.dump(&Value::Array(data)).as_str(),
                ))),
            ])));
        }

        let mut io = SymfonyStyle::new(input, output)?;
        io.section(&title)?;

        if rows.is_empty() {
            io.text(&["No Serializer data were found for this class."])?;
            return Ok(());
        }
        drop(io);

        let mut table = Table::new(output);
        table.set_headers([
            Cell::Value(Value::string("Property")),
            Cell::Value(Value::string("Options")),
        ]);
        table.set_rows(rows);
        table.render()
    }
}

/// A list of strings as a PHP list.
fn list(values: &[String]) -> Value {
    let mut array = PhpArray::new();
    for value in values {
        // An array has fewer than `i64::MAX` elements.
        let _ = array.push(Value::string(value.as_str()));
    }
    Value::Array(array)
}

/// `getAttributesData()`: property name => options.
fn attributes_data(class_metadata: &ClassMetadata) -> Vec<(String, PhpArray)> {
    let mapping = class_metadata.get_class_discriminator_mapping();
    let type_property = mapping.map(ClassDiscriminatorMapping::get_type_property);

    let mut data: Vec<(String, PhpArray)> = Vec::new();
    for attribute_metadata in class_metadata.get_attributes_metadata() {
        let mut options = PhpArray::new();
        options.insert("groups", list(attribute_metadata.get_groups()));
        options.insert(
            "maxDepth",
            attribute_metadata
                .get_max_depth()
                .map_or(Value::Null, Value::Int),
        );
        options.insert(
            "serializedNames",
            Value::Array(
                attribute_metadata
                    .get_serialized_names()
                    .iter()
                    .map(|(group, name)| (Key::from(group.as_str()), Value::string(name.as_str())))
                    .collect(),
            ),
        );
        options.insert(
            "serializedPaths",
            Value::Array(
                attribute_metadata
                    .get_serialized_paths()
                    .iter()
                    .map(|(group, path)| {
                        let path = path.to_string();
                        (Key::from(group.as_str()), Value::string(path.as_str()))
                    })
                    .collect(),
            ),
        );
        options.insert("ignore", Value::Bool(attribute_metadata.is_ignored()));
        options.insert(
            "normalizationContexts",
            Value::Array(attribute_metadata.get_normalization_contexts().clone()),
        );
        options.insert(
            "denormalizationContexts",
            Value::Array(attribute_metadata.get_denormalization_contexts().clone()),
        );

        if let Some(mapping) = mapping
            && type_property == Some(attribute_metadata.get_name())
        {
            let mut types = PhpArray::new();
            for (ty, class) in mapping.get_types_mapping() {
                types.insert(ty.as_str(), Value::string(class.as_str()));
            }
            options.insert("discriminatorMap", Value::Array(types));
        }

        let name = attribute_metadata.get_name().to_owned();
        match data.iter_mut().find(|(n, _)| *n == name) {
            Some(entry) => entry.1 = options,
            None => data.push((name, options)),
        }
    }
    data
}

impl CommandHandler for DebugCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Serializer\\Command\\DebugCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:serializer",
            Some("Display serialization information for classes"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_argument(
            "class",
            Some(REQUIRED),
            "A fully qualified class name",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(
            "The <info>%command.invocation% 'App\\Entity\\Dummy'</info> command dumps the serializer groups for the dummy class.",
        );
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let class = match input.get_argument("class")? {
            Value::String(s) => s.to_string_lossy().into_owned(),
            other => other
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned()),
        };

        if !php::class_exists(&class) {
            let mut io = SymfonyStyle::new(input, output)?;
            io.error(&[&format!("Class \"{class}\" was not found.")])?;
            return Ok(1);
        }

        self.dump_serializer_data_for_class(input, output, &class)?;
        Ok(0)
    }
}
