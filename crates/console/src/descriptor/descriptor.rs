//! Port of Symfony\Component\Console\Descriptor\Descriptor.php and
//! DescriptorInterface.php: what describes arguments, options,
//! definitions, commands and applications in one format.
//!
//! PHP's `object $object` is a [`Describable`]; its `$options` array is
//! [`DescribeOptions`]. A command that describes its own application
//! (`list`) or itself (`help help`) is running, so the application holds
//! its lock: the describing code reaches it through `current`, the
//! command as the running code holds it ([`with_command`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Descriptor/Descriptor.php Descriptor/DescriptorInterface.php

use crate::application::{Application, SharedCommand};
use crate::command::command::Command;
use crate::exception::{ConsoleError, Result};
use crate::input::input_argument::InputArgument;
use crate::input::input_definition::InputDefinition;
use crate::input::input_option::InputOption;
use crate::output::output::{OUTPUT_NORMAL, OUTPUT_RAW, OutputInterface};

/// What `describe()` describes: PHP's `object $object`.
pub enum Describable<'a> {
    InputArgument(&'a InputArgument),
    InputOption(&'a InputOption),
    InputDefinition(&'a InputDefinition),
    Command(&'a mut Command),
    Application(&'a mut Application),
}

/// `describe()`'s `$options`.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's options array, key for key"
)]
pub struct DescribeOptions {
    /// `format`: the output format name (`DescriptorHelper`).
    pub format: Option<String>,
    /// `raw_text`: sets output type as raw.
    pub raw_text: bool,
    /// `raw_output`: unset (`None`), or whether the output is raw.
    pub raw_output: Option<bool>,
    /// `namespace`: the namespace an application description lists.
    pub namespace: Option<String>,
    /// `short`: commands without their definitions.
    pub short: bool,
    /// `show-hidden-options`: hidden options are described too.
    pub show_hidden_options: bool,
    /// `terminal_width`: the width `TextDescriptor` wraps to.
    pub terminal_width: Option<usize>,
    /// `total_width`: the column width `TextDescriptor` computes.
    pub total_width: Option<usize>,
    /// `json_encoding`: `json_encode()` flags.
    pub json_encoding: i64,
}

/// The running command, for a description that reaches it while the
/// application holds its lock.
pub type Current<'a, 'b> = &'a mut Option<&'b mut Command>;

/// Calls `f` with the command `shared` holds; when it is locked, it is the
/// running command, which `current` holds.
///
/// # Errors
///
/// What `f` returns, or a `LogicException` when the command is locked and
/// `current` holds no command.
pub fn with_command<R>(
    shared: &SharedCommand,
    current: Current<'_, '_>,
    f: impl FnOnce(&mut Command, Current<'_, '_>) -> Result<R>,
) -> Result<R> {
    if let Some(mut command) = shared.try_lock() {
        return f(&mut command, current);
    }
    match current.take() {
        Some(command) => {
            let mut none = None;
            let result = f(&mut *command, &mut none);
            *current = Some(command);
            result
        }
        None => Err(ConsoleError::Logic(
            "The command to describe is running and was not given to the descriptor.".to_owned(),
        )),
    }
}

/// `removeHiddenOptions($inputOptions, $options)`.
pub fn remove_hidden_options<'a>(
    input_options: impl IntoIterator<Item = &'a InputOption>,
    options: &DescribeOptions,
) -> Vec<&'a InputOption> {
    input_options
        .into_iter()
        .filter(|option| options.show_hidden_options || !option.is_hidden())
        .collect()
}

/// Whether the definition has something to describe: an argument, or an
/// option that is not left out.
pub(crate) fn describes_something(definition: &InputDefinition, options: &DescribeOptions) -> bool {
    !definition.get_arguments().is_empty()
        || !remove_hidden_options(definition.get_options(), options).is_empty()
}

/// `$value` as a PHP condition: `""` and `"0"` are false.
pub(crate) fn truthy(value: &str) -> bool {
    !value.is_empty() && value != "0"
}

/// [`truthy`] for an optional string (`null` is false).
pub(crate) fn truthy_opt(value: Option<&str>) -> bool {
    value.is_some_and(truthy)
}

/// `DescriptorInterface`.
pub trait DescriptorInterface {
    /// `describe($output, $object, $options)`.
    fn describe(
        &mut self,
        output: &mut dyn OutputInterface,
        object: Describable<'_>,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()>;
}

/// `abstract class Descriptor`: the dispatch on the object's type and
/// `write()`.
pub trait Descriptor {
    /// `describeInputArgument($argument, $options)`.
    fn describe_input_argument(
        &mut self,
        output: &mut dyn OutputInterface,
        argument: &InputArgument,
        options: &DescribeOptions,
    ) -> Result<()>;

    /// `describeInputOption($option, $options)`.
    fn describe_input_option(
        &mut self,
        output: &mut dyn OutputInterface,
        option: &InputOption,
        options: &DescribeOptions,
    ) -> Result<()>;

    /// `describeInputDefinition($definition, $options)`.
    fn describe_input_definition(
        &mut self,
        output: &mut dyn OutputInterface,
        definition: &InputDefinition,
        options: &DescribeOptions,
    ) -> Result<()>;

    /// `describeCommand($command, $options)`.
    fn describe_command(
        &mut self,
        output: &mut dyn OutputInterface,
        command: &mut Command,
        options: &DescribeOptions,
    ) -> Result<()>;

    /// `describeApplication($application, $options)`.
    fn describe_application(
        &mut self,
        output: &mut dyn OutputInterface,
        application: &mut Application,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()>;

    /// `describe($output, $object, $options)`.
    fn describe_object(
        &mut self,
        output: &mut dyn OutputInterface,
        object: Describable<'_>,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()> {
        match object {
            Describable::InputArgument(argument) => {
                self.describe_input_argument(output, argument, options)
            }
            Describable::InputOption(option) => self.describe_input_option(output, option, options),
            Describable::InputDefinition(definition) => {
                self.describe_input_definition(output, definition, options)
            }
            Describable::Command(command) => self.describe_command(output, command, options),
            Describable::Application(application) => {
                self.describe_application(output, application, options, current)
            }
        }
    }
}

/// `write($content, $decorated)`.
pub fn write(output: &mut dyn OutputInterface, content: &str, decorated: bool) -> Result<()> {
    output.write_messages(
        &[content],
        false,
        if decorated { OUTPUT_NORMAL } else { OUTPUT_RAW },
    )
}

/// `preg_replace('/\s*[\r\n]\s*/', $replacement, $text)`: each run of
/// whitespace that holds a line break.
pub fn replace_line_breaks(text: &str, replacement: &str) -> String {
    // \s without /u: space, \t, \n, \v, \f, \r
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r');
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        if run.contains(['\r', '\n']) {
            out.push_str(replacement);
        } else {
            out.push_str(run);
        }
        run.clear();
    };
    for c in text.chars() {
        if is_space(c) {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}
