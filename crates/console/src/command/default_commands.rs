//! The commands every Application registers (`getDefaultCommands()`):
//! `help`, `list`, `_complete` and `completion`, with the names,
//! definitions, descriptions and help of HelpCommand.php, ListCommand.php,
//! CompleteCommand.php and DumpCompletionCommand.php, so that `find()`,
//! `all()` and the namespaces see what PHP's do.
//!
//! `help` and `list` run, through `DescriptorHelper`; a command describing
//! itself or its application is running, so it hands itself to the
//! descriptor (`descriptor::descriptor::with_command`). `_complete`
//! runs; its debug log (`SYMFONY_COMPLETION_DEBUG`) writes an error as
//! its class and message (no trace). The scripts `completion` writes are
//! compiled in (`resources/`).
//! `help`'s and `list`'s closures read the application that
//! `setApplication()` gave (`CommandHandler::set_application`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Command/HelpCommand.php Command/ListCommand.php Command/CompleteCommand.php Command/DumpCompletionCommand.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_compatibility_tools::{date as php_date, value as php_value};
use symfony_filesystem::php::sys_get_temp_dir;
use symfony_process::Process;

use super::command::{Command, CommandHandler};
use crate::application::{Application, ApplicationHandle, SharedCommand};
use crate::attribute::as_command::AsCommand;
use crate::completion::completion_input::{CompletionInput, TYPE_OPTION_NAME};
use crate::completion::output::bash_completion_output::BashCompletionOutput;
use crate::completion::output::completion_output_interface::CompletionOutputInterface;
use crate::completion::output::fish_completion_output::FishCompletionOutput;
use crate::completion::output::zsh_completion_output::ZshCompletionOutput;
use crate::completion::suggestion::{CompletionSuggestions, Suggestion};
use crate::descriptor::application_description::ApplicationDescription;
use crate::descriptor::descriptor::{Describable, DescribeOptions, with_command};
use crate::env::server;
use crate::exception::{ConsoleError, Result};
use crate::helper::descriptor_helper::DescriptorHelper;
use crate::helper::process_helper::{process_error, run_with};
use crate::input::SuggestedValues;
use crate::input::input::Input;
use crate::input::input_argument::{self, InputArgument};
use crate::input::input_option::{self, InputOption, Shortcut};
use crate::output::output::OutputInterface;
use crate::php::version_compare;

/// `getDefaultCommands()`.
pub fn all() -> Result<Vec<Command>> {
    Ok(vec![
        Command::with_handler(HelpCommand::default(), None)?,
        Command::with_handler(ListCommand::default(), None)?,
        Command::with_handler(CompleteCommand::default(), None)?,
        Command::with_handler(DumpCompletionCommand, None)?,
    ])
}

fn option(name: &str, mode: i64, description: &str, default: Value) -> Result<InputOption> {
    format_option(name, mode, description, default, SuggestedValues::None)
}

fn format_option(
    name: &str,
    mode: i64,
    description: &str,
    default: Value,
    suggested_values: SuggestedValues,
) -> Result<InputOption> {
    InputOption::new(
        name,
        Shortcut::None,
        Some(mode),
        description,
        default,
        suggested_values,
    )
}

/// `HelpCommand`.
#[derive(Default)]
pub struct HelpCommand {
    command: Option<crate::application::SharedCommand>,
    application: SharedApplication,
}

/// `$this->getApplication()` as the suggestion closures read it.
type SharedApplication = Arc<Mutex<Option<ApplicationHandle>>>;

fn keep_application(shared: &SharedApplication, application: Option<&ApplicationHandle>) {
    *shared.lock().unwrap_or_else(PoisonError::into_inner) = application.cloned();
}

/// `(new ApplicationDescription($this->getApplication()))`'s names, as
/// suggestions: `getCommands()`'s or `getNamespaces()`'s keys.
fn description_suggestions(shared: &SharedApplication, namespaces: bool) -> Value {
    let handle = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let Some(handle) = handle else {
        return Value::Array(php_value::PhpArray::new());
    };
    let mut application = handle.application();
    let mut description = ApplicationDescription::new(None, false);
    let names: Vec<String> = if namespaces {
        description.get_namespaces(&mut application).map_or_else(
            |_| Vec::new(),
            |list| list.iter().map(|n| n.id.clone()).collect(),
        )
    } else {
        description.get_commands(&mut application).map_or_else(
            |_| Vec::new(),
            |list| list.iter().map(|(name, _)| name.clone()).collect(),
        )
    };
    Value::Array(php_value::PhpArray::list(
        names.into_iter().map(Value::from),
    ))
}

/// `static fn () => (new DescriptorHelper())->getFormats()`.
fn format_suggestions() -> SuggestedValues {
    SuggestedValues::Closure(Arc::new(|_| {
        Value::Array(php_value::PhpArray::list(
            DescriptorHelper::new()
                .get_formats()
                .into_iter()
                .map(Value::from),
        ))
    }))
}

impl HelpCommand {
    /// `setCommand($command)`: the command to describe.
    pub fn set_command(&mut self, command: crate::application::SharedCommand) {
        self.command = Some(command);
    }

    /// The command `setCommand()` gave.
    pub fn command(&self) -> Option<&crate::application::SharedCommand> {
        self.command.as_ref()
    }
}

impl CommandHandler for HelpCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Command\\HelpCommand"
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        keep_application(&self.application, application);
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.ignore_validation_errors();
        command.set_name("help")?;
        command.set_definition_items(vec![
            InputArgument::new(
                "command_name",
                Some(input_argument::OPTIONAL),
                "The command name",
                "help".into(),
                SuggestedValues::Closure({
                    let application = self.application.clone();
                    Arc::new(move |_| description_suggestions(&application, false))
                }),
            )?
            .into(),
            format_option(
                "format",
                input_option::VALUE_REQUIRED,
                "The output format (txt, xml, json, or md)",
                "txt".into(),
                format_suggestions(),
            )?
            .into(),
            option(
                "raw",
                input_option::VALUE_NONE,
                "To output raw command help",
                Value::Null,
            )?
            .into(),
        ])?;
        command.set_description("Display help for a command");
        command.set_help(concat!(
            "The <info>%command.name%</info> command displays help for a given command:\n",
            "\n",
            "  <info>%command.full_name% list</info>\n",
            "\n",
            "You can also output the help in other formats by using the <info>--format</info> option:\n",
            "\n",
            "  <info>%command.full_name% --format=xml list</info>\n",
            "\n",
            "To display the list of available commands, please use the <info>list</info> command.",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let target = if let Some(target) = self.command.clone() {
            target
        } else {
            let name = string_value(&input.get_argument("command_name")?);
            application_of(command, "Error", "Call to a member function find() on null")?
                .find(&name)?
        };
        self.command = Some(target.clone());

        let helper = DescriptorHelper::new();
        let options = DescribeOptions {
            format: Some(string_value(&input.get_option("format")?)),
            raw_text: input.get_option("raw")?.is_truthy(),
            ..DescribeOptions::default()
        };
        with_command(&target, &mut Some(command), |target, current| {
            helper.describe(output, Describable::Command(target), &options, current)
        })?;

        self.command = None;

        Ok(0)
    }
}

/// `$this->getApplication()`, or the error PHP throws where it is used
/// as `null`.
fn application_of(command: &Command, class: &str, message: &str) -> Result<Application> {
    command
        .get_application()
        .map(ApplicationHandle::application)
        .ok_or_else(|| ConsoleError::thrown_at(class, message, 0, None, None))
}

/// `(string) $value` for an input argument or option; `null` is `""`.
fn string_value(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `ListCommand`.
#[derive(Default)]
pub struct ListCommand {
    application: SharedApplication,
}

impl CommandHandler for ListCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Command\\ListCommand"
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        keep_application(&self.application, application);
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_name("list")?;
        command.set_definition_items(vec![
            InputArgument::new(
                "namespace",
                Some(input_argument::OPTIONAL),
                "The namespace name",
                Value::Null,
                SuggestedValues::Closure({
                    let application = self.application.clone();
                    Arc::new(move |_| description_suggestions(&application, true))
                }),
            )?
            .into(),
            option(
                "raw",
                input_option::VALUE_NONE,
                "To output raw command list",
                Value::Null,
            )?
            .into(),
            format_option(
                "format",
                input_option::VALUE_REQUIRED,
                "The output format (txt, xml, json, or md)",
                "txt".into(),
                format_suggestions(),
            )?
            .into(),
            option(
                "short",
                input_option::VALUE_NONE,
                "To skip describing commands' arguments",
                Value::Null,
            )?
            .into(),
        ])?;
        command.set_description("List commands");
        command.set_help(concat!(
            "The <info>%command.name%</info> command lists all commands:\n",
            "\n",
            "  <info>%command.full_name%</info>\n",
            "\n",
            "You can also display the commands for a specific namespace:\n",
            "\n",
            "  <info>%command.full_name% test</info>\n",
            "\n",
            "You can also output the information in other formats by using the <info>--format</info> option:\n",
            "\n",
            "  <info>%command.full_name% --format=xml</info>\n",
            "\n",
            "It's also possible to get raw list of commands (useful for embedding command runner):\n",
            "\n",
            "  <info>%command.full_name% --raw</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut application = application_of(
            command,
            "TypeError",
            "Symfony\\Component\\Console\\Descriptor\\Descriptor::describe(): Argument #2 ($object) must be of type object, null given",
        )?;
        let namespace = input.get_argument("namespace")?;
        let helper = DescriptorHelper::new();
        helper.describe(
            output,
            Describable::Application(&mut application),
            &DescribeOptions {
                format: Some(string_value(&input.get_option("format")?)),
                raw_text: input.get_option("raw")?.is_truthy(),
                namespace: (!namespace.is_null()).then(|| string_value(&namespace)),
                short: input.get_option("short")?.is_truthy(),
                ..DescribeOptions::default()
            },
            &mut Some(command),
        )?;

        Ok(0)
    }
}

/// `CompleteCommand::COMPLETION_API_VERSION`.
pub const COMPLETION_API_VERSION: &str = "1";

/// A completion output's class: `new $completionOutput()`.
pub type CompletionOutputFactory = fn() -> Box<dyn CompletionOutputInterface>;

/// `CompleteCommand`: completion outputs by shell name.
pub struct CompleteCommand {
    completion_outputs: Vec<(String, CompletionOutputFactory)>,
    is_debug: bool,
}

impl Default for CompleteCommand {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl CompleteCommand {
    /// `new CompleteCommand($completionOutputs)`: additional completion
    /// outputs, with the shell name first; bash, fish and zsh are added
    /// unless one of them is given.
    pub fn new(completion_outputs: Vec<(String, CompletionOutputFactory)>) -> Self {
        let mut outputs = completion_outputs;
        let defaults: [(&str, CompletionOutputFactory); 3] = [
            ("bash", || Box::new(BashCompletionOutput)),
            ("fish", || Box::new(FishCompletionOutput)),
            ("zsh", || Box::new(ZshCompletionOutput)),
        ];
        for (shell, factory) in defaults {
            if !outputs.iter().any(|(name, _)| name == shell) {
                outputs.push((shell.to_owned(), factory));
            }
        }
        Self {
            completion_outputs: outputs,
            is_debug: false,
        }
    }

    fn shells(&self) -> Vec<&str> {
        self.completion_outputs
            .iter()
            .map(|(name, _)| name.as_str())
            .collect()
    }

    /// `execute()`'s body, inside its `try`.
    fn run_completion(
        &self,
        command: &Command,
        input: &Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        // "symfony" must be kept for compat with the shell scripts generated by Symfony Console 5.4 - 6.1
        let version = if input.get_option("symfony")?.is_truthy() {
            Value::from("1")
        } else {
            input.get_option("api-version")?
        };
        if version.is_truthy() {
            let version = string_of(&version);
            if version_compare(version.as_bytes(), COMPLETION_API_VERSION.as_bytes()) < 0 {
                let message = format!(
                    "Completion script version is not supported (\"{version}\" given, \">={COMPLETION_API_VERSION}\" required)."
                );
                self.log(&[message.as_str()]);

                output.writeln(&format!(
                    "{message} Install the Symfony completion script again by using the \"completion\" command."
                ))?;

                return Ok(126);
            }
        }

        let shell = input.get_option("shell")?;
        if !shell.is_truthy() {
            return Err(runtime_exception("The \"--shell\" option must be set."));
        }
        let shell = string_of(&shell);

        let Some(completion_output) = self
            .completion_outputs
            .iter()
            .find(|(name, _)| *name == shell)
            .map(|(_, factory)| *factory)
        else {
            return Err(runtime_exception(&format!(
                "Shell completion is not supported for your shell: \"{shell}\" (supported: \"{}\").",
                self.shells().join("\", \"")
            )));
        };

        let mut application = command
            .get_application()
            .map(ApplicationHandle::application)
            .ok_or_else(|| ConsoleError::Logic("The command has no application.".to_owned()))?;
        let mut completion_input = create_completion_input(input, &application)?;
        let mut suggestions = CompletionSuggestions::default();

        if self.is_debug {
            let argv = crate::env::server_argv().unwrap_or_default().join(" ");
            let date = php_date::DateTimeImmutable::new("now", None)
                .map_or_else(|_| String::new(), |d| d.format("Y-m-d H:i:s"));
            self.log(&[
                "",
                &format!("<comment>{date}</>"),
                "<info>Input:</> <comment>(\"|\" indicates the cursor position)</>",
                &format!("  {}", completion_input.to_php_string()),
                "<info>Command:</>",
                &format!("  {argv}"),
                "<info>Messages:</>",
            ]);
        }

        self.suggest(&mut completion_input, &mut application, &mut suggestions)?;

        let completion_output = completion_output();

        self.log(&["<info>Suggestions:</>"]);
        let options = suggestions.get_option_suggestions();
        let values = suggestions.get_value_suggestions();
        if !options.is_empty() {
            let names: Vec<&str> = options.iter().map(InputOption::get_name).collect();
            self.log(&[&format!("  --{}", names.join(" --"))]);
        } else if !values.is_empty() {
            let values: Vec<&str> = values.iter().map(Suggestion::get_value).collect();
            self.log(&[&format!("  {}", values.join(" "))]);
        } else {
            self.log(&["  <comment>No suggestions were provided</>"]);
        }

        completion_output.write(&suggestions, output)?;
        Ok(0)
    }

    /// The suggestions of the command found, or of the application.
    fn suggest(
        &self,
        completion_input: &mut CompletionInput,
        application: &mut Application,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        let found = find_command(completion_input, application)?;
        if let Some(found) = &found {
            let mut found = found.lock();
            found.merge_application_definition(true)?;
            completion_input.bind(found.get_definition().clone())?;
        }
        match found {
            None => {
                self.log(&["  No command found, completing using the Application class."]);

                application.complete(completion_input, suggestions)?;
            }
            Some(found) if completion_input.must_suggest_argument_values_for("command") => {
                self.log(&["  Command found, completing command name."]);

                // expand shortcut names ("cache:cl<TAB>") into their full name ("cache:clear")
                let found = found.lock();
                let mut command_names: Vec<String> =
                    std::iter::once(found.get_name().unwrap_or_default().to_owned())
                        .chain(found.get_aliases().iter().cloned())
                        .filter(|name| !name.is_empty() && name != "0")
                        .collect();
                if let Some(name) = command_names
                    .iter()
                    .find(|name| name.starts_with(completion_input.get_completion_value()))
                {
                    command_names = vec![name.clone()];
                }
                let values: Vec<Value> = command_names.into_iter().map(Value::from).collect();
                suggestions.suggest_values(&values);
            }
            Some(found) => {
                let mut found = found.lock();
                if completion_input.get_completion_type() == TYPE_OPTION_NAME {
                    self.log(&[&format!(
                        "  Completing option names for the <comment>{}</> command.",
                        found.class()
                    )]);

                    suggestions.suggest_options(found.get_definition().get_options().to_vec());
                } else {
                    self.log(&[
                        &format!(
                            "  Completing using the <comment>{}</> class.",
                            found.class()
                        ),
                        &format!(
                            "  Completing <comment>{}</> for <comment>{}</>",
                            completion_input.get_completion_type(),
                            completion_input.get_completion_name().unwrap_or_default()
                        ),
                    ]);
                    if completion_input.get_completion_name().is_some() {
                        self.log(&[&format!(
                            "  Current value: <comment>{}</>",
                            completion_input.get_completion_value()
                        )]);
                    }

                    found.complete(completion_input, suggestions)?;
                }
            }
        }
        Ok(())
    }

    /// `log($messages)`: appended to `sf_<script>.log` in the temporary
    /// directory when `SYMFONY_COMPLETION_DEBUG` is on.
    fn log(&self, messages: &[&str]) {
        if !self.is_debug {
            return;
        }

        let file = debug_file(&program_name());
        let Some(path) = php_value::path::to_path(&file) else {
            return;
        };
        let mut text = messages.join("\n");
        text.push('\n');
        // file_put_contents() only warns when it cannot write.
        if let Ok(mut log) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = std::io::Write::write_all(&mut log, text.as_bytes());
        }
    }
}

/// `basename($_SERVER['argv'][0])`.
fn program_name() -> String {
    let argv0 = crate::env::server_argv()
        .unwrap_or_default()
        .into_iter()
        .next()
        .unwrap_or_default();
    basename(&argv0).to_owned()
}

/// `sys_get_temp_dir().'/sf_'.$commandName.'.log'`.
fn debug_file(command_name: &str) -> Vec<u8> {
    let mut file = sys_get_temp_dir();
    file.extend_from_slice(format!("/sf_{command_name}.log").as_bytes());
    file
}

/// `new \RuntimeException($message)`.
fn runtime_exception(message: &str) -> ConsoleError {
    ConsoleError::thrown_at("RuntimeException", message, 0, None, None)
}

/// A string option's value.
fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `createCompletionInput($input)`.
fn create_completion_input(input: &Input, application: &Application) -> Result<CompletionInput> {
    let current_index = input.get_option("current")?;
    let current = string_of(&current_index);
    // !$currentIndex || !ctype_digit($currentIndex)
    let digits = !current.is_empty() && current.bytes().all(|b| b.is_ascii_digit());
    let index = (current_index.is_truthy() && digits && matches!(current_index, Value::String(_)))
        .then(|| current.parse::<usize>().ok())
        .flatten();
    let Some(index) = index else {
        return Err(runtime_exception(
            "The \"--current\" option must be set and it must be an integer.",
        ));
    };

    let tokens: Vec<String> = match input.get_option("input")? {
        Value::Array(tokens) => tokens.values().map(string_of).collect(),
        _ => Vec::new(),
    };
    let mut completion_input = CompletionInput::from_tokens(tokens, index);

    // Console's own exceptions (ExceptionInterface) are ignored.
    match application
        .get_definition()
        .and_then(|definition| completion_input.bind(definition))
    {
        Err(e) if !e.is_console_exception() => return Err(e),
        _ => {}
    }

    Ok(completion_input)
}

/// `findCommand($completionInput)`.
fn find_command(
    completion_input: &CompletionInput,
    application: &mut Application,
) -> Result<Option<SharedCommand>> {
    let Some(input_name) = completion_input.input().get_first_argument()? else {
        return Ok(None);
    };
    match application.find(&string_of(&input_name)) {
        Ok(command) => Ok(Some(command)),
        // NamespaceNotFoundException extends CommandNotFoundException.
        Err(ConsoleError::CommandNotFound(..) | ConsoleError::NamespaceNotFound(..)) => Ok(None),
        Err(e) => Err(e),
    }
}

impl CommandHandler for CompleteCommand {
    /// The completion scripts rely on the options of this command, they win
    /// over the conflicting application ones.
    fn keeps_own_options(&self) -> bool {
        true
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Command\\CompleteCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "|_complete",
            Some("Internal command to provide shell completion suggestions"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let required = Some(input_option::VALUE_REQUIRED);
        command.add_option(
            "shell",
            Shortcut::One("s"),
            required,
            &format!("The shell type (\"{}\")", self.shells().join("\", \"")),
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "input",
            Shortcut::One("i"),
            Some(input_option::VALUE_REQUIRED | input_option::VALUE_IS_ARRAY),
            "An array of input tokens (e.g. COMP_WORDS or argv)",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "current",
            Shortcut::One("c"),
            required,
            "The index of the \"input\" array that the cursor is in (e.g. COMP_CWORD)",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "api-version",
            Shortcut::One("a"),
            required,
            "The API version of the completion script",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "symfony",
            Shortcut::One("S"),
            required,
            "deprecated",
            Value::Null,
            SuggestedValues::None,
        )?;
        Ok(())
    }

    fn initialize(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<()> {
        // filter_var(getenv('SYMFONY_COMPLETION_DEBUG'), \FILTER_VALIDATE_BOOL)
        self.is_debug = crate::env::getenv("SYMFONY_COMPLETION_DEBUG").is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "on" | "yes"
            )
        });
        Ok(())
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        match self.run_completion(command, input, output) {
            Ok(exit_code) => Ok(exit_code),
            Err(e) => {
                self.log(&[
                    "<error>Error!</error>",
                    &format!("{}: {}", e.class(), e.message()),
                ]);

                if output.is_debug() {
                    return Err(e);
                }

                Ok(2)
            }
        }
    }
}

/// `DumpCompletionCommand`. Its shells are the `completion.*` files that
/// symfony/console ships in `Resources/`.
pub struct DumpCompletionCommand;

const SUPPORTED_SHELLS: [&str; 3] = ["bash", "fish", "zsh"];

/// `Resources/completion.$shell`.
fn completion_script(shell: &str) -> Option<&'static str> {
    match shell {
        "bash" => Some(include_str!("resources/completion.bash")),
        "fish" => Some(include_str!("resources/completion.fish")),
        "zsh" => Some(include_str!("resources/completion.zsh")),
        _ => None,
    }
}

/// `guessShell()`.
fn guess_shell() -> String {
    basename(&server("SHELL").unwrap_or_default()).to_owned()
}

/// `tailDebugLog($commandName, $output)`.
fn tail_debug_log(command_name: &str, output: &mut dyn OutputInterface) -> Result<()> {
    let file = debug_file(command_name);
    if let Some(path) = php_value::path::to_path(&file) {
        // touch() only warns when it cannot write.
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path);
    }
    let file = String::from_utf8_lossy(&file).into_owned();
    let process = Process::with(["tail", "-f", file.as_str()], None, None, None, Some(0.0))
        .map_err(|e| process_error(&e))?;
    let mut write = |_: &str, line: &[u8]| output.write(&String::from_utf8_lossy(line));
    run_with(&process, PhpArray::new(), Some(&mut write))?;
    Ok(())
}

use php2rs_compatibility_tools::value::path::basename_str as basename;

impl CommandHandler for DumpCompletionCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Command\\DumpCompletionCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "completion",
            Some("Dump the shell completion script"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let full_command = server("PHP_SELF").unwrap_or_default();
        let command_name = basename(&full_command).to_owned();
        let full_command = php_value::path::realpath(full_command.as_bytes())
            .and_then(|p| String::from_utf8(p).ok())
            .filter(|p| !p.is_empty())
            .unwrap_or(full_command);

        let shell = guess_shell();
        let (rc_file, completion_file) = match shell.as_str() {
            "fish" => (
                "~/.config/fish/config.fish".to_owned(),
                format!("/etc/fish/completions/{command_name}.fish"),
            ),
            "zsh" => ("~/.zshrc".to_owned(), format!("$fpath[1]/_{command_name}")),
            _ => (
                "~/.bashrc".to_owned(),
                format!("/etc/bash_completion.d/{command_name}"),
            ),
        };
        let supported_shells = SUPPORTED_SHELLS.join(", ");

        command.set_help(&format!(
            "The <info>%command.name%</> command dumps the shell completion script required\n\
             to use shell autocompletion (currently, {supported_shells} completion are supported).\n\
             \n\
             <comment>Static installation\n\
             -------------------</>\n\
             \n\
             Dump the script to a global completion file and restart your shell:\n\
             \n\
             \x20   <info>%command.full_name% {shell} | sudo tee {completion_file}</>\n\
             \n\
             Or dump the script to a local file and source it:\n\
             \n\
             \x20   <info>%command.full_name% {shell} > completion.sh</>\n\
             \n\
             \x20   <comment># source the file whenever you use the project</>\n\
             \x20   <info>source completion.sh</>\n\
             \n\
             \x20   <comment># or add this line at the end of your \"{rc_file}\" file:</>\n\
             \x20   <info>source /path/to/completion.sh</>\n\
             \n\
             <comment>Dynamic installation\n\
             --------------------</>\n\
             \n\
             Add this to the end of your shell configuration file (e.g. <info>\"{rc_file}\"</>):\n\
             \n\
             \x20   <info>eval \"$({full_command} completion {shell})\"</>"
        ));
        command.add_argument(
            "shell",
            Some(input_argument::OPTIONAL),
            "The shell type (e.g. \"bash\"), the value of the \"$SHELL\" env var will be used if this is not given",
            Value::Null,
            SuggestedValues::list(SUPPORTED_SHELLS),
        )?;
        command.add_option(
            "debug",
            Shortcut::None,
            Some(input_option::VALUE_NONE),
            "Tail the completion debug log",
            Value::Null,
            SuggestedValues::None,
        )?;
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let command_name = program_name();

        if input.get_option("debug")?.is_truthy() {
            tail_debug_log(&command_name, output)?;

            return Ok(0);
        }

        let shell = match input.get_argument("shell")? {
            Value::Null => guess_shell(),
            shell => string_of(&shell),
        };
        let Some(script) = completion_script(&shell) else {
            let supported_shells = SUPPORTED_SHELLS.join("\", \"");
            let message = if shell.is_empty() || shell == "0" {
                format!(
                    "<error>Shell not detected, Symfony shell completion only supports \"{supported_shells}\").</>"
                )
            } else {
                format!(
                    "<error>Detected shell \"{shell}\", which is not supported by Symfony shell completion (supported shells: \"{supported_shells}\").</>"
                )
            };
            if let Some(error_output) = output.get_error_output() {
                error_output.writeln(&message)?;
            } else {
                output.writeln(&message)?;
            }

            return Ok(2);
        };

        output.write(
            &script
                .replace("{{ COMMAND_NAME }}", &command_name)
                .replace("{{ VERSION }}", COMPLETION_API_VERSION),
        )?;

        Ok(0)
    }
}
