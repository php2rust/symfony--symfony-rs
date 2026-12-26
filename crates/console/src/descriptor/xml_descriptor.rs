//! Port of Symfony\Component\Console\Descriptor\XmlDescriptor.php: the
//! `xml` format, written as `DOMDocument::saveXML()` writes it
//! ([`super::xml_writer`]).
//!
//! `createElement('usage', $usage)` does not escape its value in PHP (an
//! `&` starts an entity reference there); here the usage is text, escaped
//! when written.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Descriptor/XmlDescriptor.php

use php2rs_compatibility_tools::value::Value;

use super::application_description::ApplicationDescription;
use super::descriptor::{
    Current, Describable, DescribeOptions, Descriptor, DescriptorInterface, remove_hidden_options,
    truthy, truthy_opt, with_command, write,
};
use super::xml_writer::{Document, Element};
use crate::application::Application;
use crate::command::command::Command;
use crate::exception::Result;
use crate::input::input_argument::InputArgument;
use crate::input::input_definition::InputDefinition;
use crate::input::input_option::InputOption;
use crate::output::output::OutputInterface;
use crate::php::var_export;

/// `XmlDescriptor`.
#[derive(Debug, Default)]
pub struct XmlDescriptor;

impl DescriptorInterface for XmlDescriptor {
    fn describe(
        &mut self,
        output: &mut dyn OutputInterface,
        object: Describable<'_>,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()> {
        self.describe_object(output, object, options, current)
    }
}

fn flag(value: bool) -> &'static str {
    if value { "1" } else { "0" }
}

/// `appendDocument($parentNode, $importedParent)`: the imported node's
/// children appended to the parent.
fn append_document<'a>(parent: &mut Element, children: impl IntoIterator<Item = &'a Element>) {
    for child in children {
        parent.append(child.clone());
    }
}

/// `writeDocument($dom)`.
fn write_document(output: &mut dyn OutputInterface, dom: &Document) -> Result<()> {
    write(output, &dom.save_xml(), false)
}

/// `(string) $default`.
fn string_value(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// The `<default>` values: an array's values, a bool exported, any other
/// truthy value, or none.
fn defaults(default: &Value) -> Vec<String> {
    match default {
        Value::Array(array) => array.values().map(string_value).collect(),
        Value::Bool(_) => vec![var_export(default)],
        other if other.is_truthy() => vec![string_value(other)],
        _ => Vec::new(),
    }
}

fn defaults_element(default: &Value) -> Element {
    let mut defaults_xml = Element::new("defaults");
    for default in defaults(default) {
        defaults_xml.append(Element::with_text("default", &default));
    }
    defaults_xml
}

impl XmlDescriptor {
    /// `getInputDefinitionDocument($definition, $options)`.
    pub fn get_input_definition_document(
        definition: &InputDefinition,
        options: &DescribeOptions,
    ) -> Document {
        let mut definition_xml = Element::new("definition");

        let mut arguments_xml = Element::new("arguments");
        for argument in definition.get_arguments() {
            append_document(
                &mut arguments_xml,
                &Self::get_input_argument_document(argument).children,
            );
        }
        definition_xml.append(arguments_xml);

        let mut options_xml = Element::new("options");
        for option in remove_hidden_options(definition.get_options(), options) {
            append_document(
                &mut options_xml,
                &Self::get_input_option_document(option).children,
            );
        }
        definition_xml.append(options_xml);

        Document {
            children: vec![definition_xml],
        }
    }

    /// `getCommandDocument($command, $short, $options)`; `short` is one of
    /// the options.
    ///
    /// # Errors
    ///
    /// What merging the application's definition throws.
    pub fn get_command_document(
        command: &mut Command,
        options: &DescribeOptions,
    ) -> Result<Document> {
        let mut command_xml = Element::new("command");

        let name = command.get_name().unwrap_or_default().to_owned();
        command_xml.set_attribute("id", &name);
        command_xml.set_attribute("name", &name);
        command_xml.set_attribute("hidden", flag(command.is_hidden()));

        let mut usages_xml = Element::new("usages");

        let description_xml = Element::with_text(
            "description",
            &command.get_description().replace('\n', "\n "),
        );

        let mut help_and_definition = Vec::new();
        if options.short {
            for usage in command.get_aliases() {
                usages_xml.append(Element::with_text("usage", usage));
            }
        } else {
            command.merge_application_definition(false)?;

            let usages = std::iter::once(command.get_synopsis(false))
                .chain(command.get_aliases().iter().cloned())
                .chain(command.get_usages().iter().cloned());
            for usage in usages {
                usages_xml.append(Element::with_text("usage", &usage));
            }

            help_and_definition.push(Element::with_text(
                "help",
                &command.get_processed_help().replace('\n', "\n "),
            ));

            let definition_xml =
                Self::get_input_definition_document(command.get_definition(), options);
            if let Some(definition) = definition_xml.element_by_tag_name("definition") {
                help_and_definition.extend(definition.child_elements().cloned());
            }
        }

        command_xml.append(usages_xml);
        command_xml.append(description_xml);
        for element in help_and_definition {
            command_xml.append(element);
        }

        Ok(Document {
            children: vec![command_xml],
        })
    }

    /// `getApplicationDocument($application, $namespace, $short, $options)`;
    /// `namespace` and `short` are two of the options.
    ///
    /// # Errors
    ///
    /// What finding the namespace or describing a command throws.
    pub fn get_application_document(
        application: &mut Application,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<Document> {
        let mut root_xml = Element::new("symfony");

        let name = application.get_name();
        if name != "UNKNOWN" {
            root_xml.set_attribute("name", &name);
            let version = application.get_version();
            if version != "UNKNOWN" {
                root_xml.set_attribute("version", &version);
            }
        }

        let mut commands_xml = Element::new("commands");

        let namespace = options.namespace.as_deref();
        let mut description = ApplicationDescription::new(namespace, true);

        let namespace = namespace.filter(|n| truthy(n));
        if let Some(namespace) = namespace {
            commands_xml.set_attribute("namespace", namespace);
        }

        for (_, command) in description.get_commands(application)?.to_vec() {
            let document = with_command(&command, current, |command, _| {
                Self::get_command_document(command, options)
            })?;
            append_document(&mut commands_xml, &document.children);
        }
        root_xml.append(commands_xml);

        if !truthy_opt(namespace) {
            let mut namespaces_xml = Element::new("namespaces");

            for namespace_description in description.get_namespaces(application)? {
                let mut namespace_array_xml = Element::new("namespace");
                namespace_array_xml.set_attribute("id", &namespace_description.id);

                for name in &namespace_description.commands {
                    namespace_array_xml.append(Element::with_text("command", name));
                }
                namespaces_xml.append(namespace_array_xml);
            }
            root_xml.append(namespaces_xml);
        }

        Ok(Document {
            children: vec![root_xml],
        })
    }

    /// `getInputArgumentDocument($argument)`.
    fn get_input_argument_document(argument: &InputArgument) -> Document {
        let mut object_xml = Element::new("argument");
        object_xml.set_attribute("name", argument.get_name());
        object_xml.set_attribute("is_required", flag(argument.is_required()));
        object_xml.set_attribute("is_array", flag(argument.is_array()));
        object_xml.append(Element::with_text(
            "description",
            argument.get_description(),
        ));

        object_xml.append(defaults_element(argument.get_default()));

        Document {
            children: vec![object_xml],
        }
    }

    /// `getInputOptionDocument($option)`: a negatable option's document
    /// has a second top-level element, for `--no-*`.
    fn get_input_option_document(option: &InputOption) -> Document {
        let mut dom = Document::default();

        let mut object_xml = Element::new("option");
        object_xml.set_attribute("name", &format!("--{}", option.get_name()));
        let shortcut = option.get_shortcut();
        if let Some((first, shortcut)) =
            shortcut.and_then(|s| s.split_once('|').map(|(first, _)| (first, s)))
        {
            object_xml.set_attribute("shortcut", &format!("-{first}"));
            object_xml.set_attribute("shortcuts", &format!("-{}", shortcut.replace('|', "|-")));
        } else {
            let shortcut = shortcut.map_or_default(|shortcut| format!("-{shortcut}"));
            object_xml.set_attribute("shortcut", &shortcut);
        }
        object_xml.set_attribute("accept_value", flag(option.accept_value()));
        object_xml.set_attribute("is_value_required", flag(option.is_value_required()));
        object_xml.set_attribute("is_multiple", flag(option.is_array()));
        object_xml.set_attribute("is_deprecated", flag(option.is_deprecated()));
        object_xml.set_attribute("is_hidden", flag(option.is_hidden()));
        object_xml.append(Element::with_text("description", option.get_description()));

        if option.accept_value() {
            object_xml.append(defaults_element(option.get_default()));
        }
        dom.append(object_xml);

        if option.is_negatable() {
            let mut object_xml = Element::new("option");
            object_xml.set_attribute("name", &format!("--no-{}", option.get_name()));
            object_xml.set_attribute("shortcut", "");
            object_xml.set_attribute("accept_value", "0");
            object_xml.set_attribute("is_value_required", "0");
            object_xml.set_attribute("is_multiple", "0");
            object_xml.set_attribute("is_deprecated", flag(option.is_deprecated()));
            object_xml.set_attribute("is_hidden", flag(option.is_hidden()));
            object_xml.append(Element::with_text(
                "description",
                &format!("Negate the \"--{}\" option", option.get_name()),
            ));
            dom.append(object_xml);
        }

        dom
    }
}

impl Descriptor for XmlDescriptor {
    fn describe_input_argument(
        &mut self,
        output: &mut dyn OutputInterface,
        argument: &InputArgument,
        _: &DescribeOptions,
    ) -> Result<()> {
        write_document(output, &Self::get_input_argument_document(argument))
    }

    fn describe_input_option(
        &mut self,
        output: &mut dyn OutputInterface,
        option: &InputOption,
        _: &DescribeOptions,
    ) -> Result<()> {
        write_document(output, &Self::get_input_option_document(option))
    }

    fn describe_input_definition(
        &mut self,
        output: &mut dyn OutputInterface,
        definition: &InputDefinition,
        options: &DescribeOptions,
    ) -> Result<()> {
        write_document(
            output,
            &Self::get_input_definition_document(definition, options),
        )
    }

    fn describe_command(
        &mut self,
        output: &mut dyn OutputInterface,
        command: &mut Command,
        options: &DescribeOptions,
    ) -> Result<()> {
        let document = Self::get_command_document(command, options)?;
        write_document(output, &document)
    }

    fn describe_application(
        &mut self,
        output: &mut dyn OutputInterface,
        application: &mut Application,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()> {
        let document = Self::get_application_document(application, options, current)?;
        write_document(output, &document)
    }
}
