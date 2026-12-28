//! Port of Symfony\Component\Yaml\Command\LintCommand.php: `lint:yaml`.
//!
//! Behind the `console` feature. The parser is built on an `Environment`:
//! the constants `!php/const` may name, which PHP finds among the loaded
//! classes and a converter states at build time.
//!
//! Upstream turns a deprecation raised while parsing into a `ParseException`
//! with an error handler. The Yaml port raises none (symfony/yaml 8 itself
//! triggers no deprecation), so there is no handler here.
//!
//! The schema validator is [`SchemaValidator`], which needs the
//! `json-schema` feature; without it the command only checks the syntax,
//! as upstream does when opis/json-schema is not installed.
//!
//! A directory is walked as PHP's `RecursiveDirectoryIterator` with
//! `SKIP_DOTS | FOLLOW_SYMLINKS` walks it, in the order the system lists
//! entries, and a file name is its bytes; `is_readable()` is whether the file or directory can be
//! opened for reading.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/yaml Command/LintCommand.php

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{JsonFlags, encode_string};
use php2rs_compatibility_tools::value::path::{basename, from_path, realpath, to_path};
use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::ci::github_action_reporter::GithubActionReporter;
use symfony_console::ci::gitlab_ci_reporter::GitlabCiReporter;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::IS_ARRAY;
use symfony_console::input::input_option::{
    Shortcut, VALUE_IS_ARRAY, VALUE_NEGATABLE, VALUE_REQUIRED,
};
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;

use crate::exception::SchemaError;
use crate::schema::file_header_schema_resolver::getcwd;
use crate::schema::{
    FileHeaderSchemaResolver, NONE, SchemaResolverInterface, SchemaValidator,
    SchemaValidatorInterface, embedded, file_uri, is_remote,
};
use crate::{Environment, Flags, Inline, Parser};

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// The default directory walk, passed to a directory provider.
pub type DirectoryWalk = dyn Fn(&PhpString) -> Result<Vec<PhpString>>;
/// `$directoryIteratorProvider`: the files of a directory, given the
/// default walk.
pub type DirectoryIteratorProvider =
    Box<dyn Fn(&PhpString, &DirectoryWalk) -> Result<Vec<PhpString>> + Send>;
/// `$isReadableProvider`: whether a path is readable, given the default.
pub type IsReadableProvider = Box<dyn Fn(&PhpString, &dyn Fn(&PhpString) -> bool) -> bool + Send>;

const FORMATS: [&str; 4] = ["txt", "json", "github", "gitlab"];

const HELP: &str = r#"The <info>%command.name%</info> command lints a YAML file and outputs to STDOUT
the first encountered syntax error.

You can validates YAML contents passed from STDIN:

  <info>cat filename | %command.invocation% -</info>

You can also validate the syntax of a file:

  <info>%command.invocation% filename</info>

Or of a whole directory:

  <info>%command.invocation% dirname</info>

The <info>--format</info> option specifies the format of the command output:

  <info>%command.invocation% dirname --format=json</info>

You can also exclude one or more specific files:

  <info>%command.invocation% dirname --exclude="dirname/foo.yaml" --exclude="dirname/bar.yaml"</info>

{schemaHelp}

  <info># yaml-language-server: $schema=schema.json</info>
  <info># $schema: schema.json</info>

Use <info>none</info> as the location to skip this validation for the file.

The <info>--check-schema</info> option makes this validation mandatory: it fails
when a schema cannot be loaded.
The <info>--no-check-schema</info> option only checks the syntax:

  <info>%command.invocation% dirname --no-check-schema</info>

The <info>--schema</info> option validates all files against the given schema file:

  <info>%command.invocation% filename --schema=schema.json</info>
"#;

/// `$schemaHelp` when the validator is supported.
const SCHEMA_HELP: &str =
    "The content of each file is also validated against its JSON Schema, if it has
one and the schema is a local file. A schema can be declared inside the file
itself with a header, resolved relative to the file location:";

/// `$schemaHelp` when it is not.
const UNSUPPORTED_SCHEMA_HELP: &str =
    "Install the \"opis/json-schema\" package to also validate the content of each
file against its JSON Schema, if it has one and the schema is a local file. A
schema can be declared inside the file itself with a header, resolved relative
to the file location:";

const PHP_EOL: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// One file's result: `validate()`'s array.
#[derive(Debug, Clone, PartialEq)]
struct FileInfo {
    /// With U+FFFD for what is not UTF-8.
    file: Option<String>,
    /// `line` and `message` when the file is not valid.
    error: Option<(i64, String)>,
    schema: SchemaInfo,
}

/// The `schema` and `unavailableSchema` entries of `validate()`'s array.
#[derive(Debug, Clone, PartialEq)]
enum SchemaInfo {
    /// No entry: the schema was not looked for.
    Unchecked,
    /// `'schema' => null`.
    Missing,
    /// `'schema' => null, 'unavailableSchema' => $schema`.
    Unavailable(PhpString),
    /// `'schema' => $schema`.
    Used(PhpString),
}

/// `LintCommand`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's independent properties"
)]
pub struct LintCommand {
    environment: Arc<Environment>,
    parser: Option<Parser>,
    format: Option<String>,
    display_correct_files: bool,
    directory_iterator_provider: Option<DirectoryIteratorProvider>,
    is_readable_provider: Option<IsReadableProvider>,
    schema: Option<PhpString>,
    check_schema: bool,
    require_schema: bool,
    schema_resolver: Box<dyn SchemaResolverInterface + Send>,
    schema_validator: Box<dyn SchemaValidatorInterface + Send>,
    base_dir: PhpString,
}

impl LintCommand {
    /// `new LintCommand($name, $directoryIteratorProvider, $isReadableProvider)`,
    /// parsing with `environment`'s constants.
    pub fn command(
        name: Option<&str>,
        environment: Arc<Environment>,
        directory_iterator_provider: Option<DirectoryIteratorProvider>,
        is_readable_provider: Option<IsReadableProvider>,
    ) -> Result<Command> {
        Command::with_handler(
            Self::new(
                environment,
                directory_iterator_provider,
                is_readable_provider,
            ),
            name,
        )
    }

    /// The handler of [`Self::command`], for a subclass's handler that
    /// delegates to it (`FrameworkBundle`'s `YamlLintCommand`).
    #[must_use]
    pub fn new(
        environment: Arc<Environment>,
        directory_iterator_provider: Option<DirectoryIteratorProvider>,
        is_readable_provider: Option<IsReadableProvider>,
    ) -> Self {
        Self {
            environment,
            parser: None,
            format: None,
            display_correct_files: false,
            directory_iterator_provider,
            is_readable_provider,
            schema: None,
            check_schema: false,
            require_schema: false,
            schema_resolver: Box::new(FileHeaderSchemaResolver),
            schema_validator: Box::new(SchemaValidator::new()),
            base_dir: PhpString::from(getcwd()),
        }
    }

    /// `$schemaResolver`: resolves the schema of the files that do not
    /// force one. The default is [`FileHeaderSchemaResolver`].
    #[must_use]
    pub fn with_schema_resolver(
        mut self,
        schema_resolver: impl SchemaResolverInterface + Send + 'static,
    ) -> Self {
        self.schema_resolver = Box::new(schema_resolver);
        self
    }

    /// `$schemaValidator`: checks the content against its JSON Schema. The
    /// default is [`SchemaValidator`].
    #[must_use]
    pub fn with_schema_validator(
        mut self,
        schema_validator: impl SchemaValidatorInterface + Send + 'static,
    ) -> Self {
        self.schema_validator = Box::new(schema_validator);
        self
    }

    /// `$baseDir`: the directory schema paths are displayed relative to.
    /// The default is the working directory.
    #[must_use]
    pub fn with_base_dir(mut self, base_dir: impl Into<PhpString>) -> Self {
        self.base_dir = base_dir.into();
        self
    }

    /// `getParser()->parse($content, $flags)`, or the line and the message
    /// of the `ParseException`.
    fn parse(&mut self, content: &[u8], flags: Flags) -> Result<Value, (i64, String)> {
        let environment = &self.environment;
        self.parser
            .get_or_insert_with(|| Parser::with_environment(Arc::clone(environment)))
            .parse(content, flags)
            .map_err(|e| {
                (
                    e.get_parsed_line(),
                    e.get_message().to_string_lossy().into_owned(),
                )
            })
    }

    /// `validate($content, $flags, $file)`.
    ///
    /// # Errors
    ///
    /// The `LogicException` of a validator that cannot run.
    fn validate(
        &mut self,
        content: &[u8],
        flags: Flags,
        file: Option<&PhpString>,
    ) -> Result<FileInfo> {
        let (error, schema) = self.validate_content(content, flags, file)?;
        Ok(FileInfo {
            file: file.map(|file| file.to_string_lossy().into_owned()),
            error,
            schema,
        })
    }

    fn validate_content(
        &mut self,
        content: &[u8],
        flags: Flags,
        file: Option<&PhpString>,
    ) -> Result<(Option<(i64, String)>, SchemaInfo)> {
        let mut flags = Flags::PARSE_CONSTANT | flags;
        if self.check_schema {
            // Mappings are parsed as objects for the schema, so that an empty one is not mistaken for an empty sequence.
            flags |= Flags::PARSE_OBJECT_FOR_MAP;
        }
        let data = match self.parse(content, flags) {
            Ok(data) => data,
            Err(error) => return Ok((Some(error), SchemaInfo::Unchecked)),
        };

        if !self.check_schema {
            return Ok((None, SchemaInfo::Unchecked));
        }

        let schema = self
            .schema
            .clone()
            .or_else(|| self.schema_resolver.resolve(content, file));
        // A document without content, such as a file with only comments, has nothing to validate.
        // A document can opt out with "$schema: none", unless the --schema option forces a schema for all files.
        let Some(schema) = schema.filter(|schema| {
            truthy(schema)
                && !data.is_null()
                && (self.schema.is_some() || schema.as_bytes() != NONE.as_bytes())
        }) else {
            return Ok((None, SchemaInfo::Missing));
        };

        // Unless the validation is required, a schema that is not a local file is skipped, for example a generated one that does not exist yet.
        if !self.require_schema && !is_local_file(&schema) {
            return Ok((None, SchemaInfo::Unavailable(schema)));
        }

        // Unquoted dates are validated as strings, as JSON Schema tools such as yaml-language-server read them.
        // The parse above still reports an invalid date, such as 2024-50-50, as a syntax error.
        let data = match self.parse(content, flags | Inline::PARSE_DATETIME_AS_STRING) {
            Ok(data) => data,
            // Keys that only differ as a date and a string, such as 2026-06-15 and "2026-06-15", become duplicates.
            Err(error) => return Ok((Some(error), SchemaInfo::Unchecked)),
        };

        let error = match self
            .schema_validator
            .validate(&data, &schema, Some(content))
        {
            // An unresolvable or invalid schema fails this file only, not the whole run.
            Err(SchemaError::Runtime(message)) => Some((0, message)),
            Err(e @ SchemaError::Logic(_)) => {
                return Err(ConsoleError::Other {
                    class: e.class().to_owned(),
                    message: e.message().to_owned(),
                });
            }
            Ok(errors) => errors.first().map(|first| {
                let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
                (first.line, messages.join(PHP_EOL))
            }),
        };
        Ok((error, SchemaInfo::Used(schema)))
    }

    /// `schemaComment($info)`.
    fn schema_comment(&self, info: &FileInfo) -> String {
        if !self.display_correct_files {
            return String::new();
        }

        let shown = |schema| OutputFormatter::escape(&self.relativize_schema(schema));
        match &info.schema {
            SchemaInfo::Unchecked => String::new(),
            SchemaInfo::Used(schema) => format!(" (validated against {})", shown(schema)),
            SchemaInfo::Unavailable(schema) => {
                format!(" (schema {} not available)", shown(schema))
            }
            SchemaInfo::Missing => " (no schema)".to_owned(),
        }
    }

    /// `relativizeSchema($schema)`: the schema path relative to the base
    /// directory when possible.
    fn relativize_schema(&self, schema: &PhpString) -> String {
        let slashes = |path: &PhpString| crate::escaper::str_replace(path, b"\\", b"/");
        let base_dir = slashes(&self.base_dir);
        let is_inside = truthy(&base_dir)
            && slashes(schema)
                .strip_prefix(base_dir.as_slice())
                .is_some_and(|rest| rest.starts_with(b"/"));
        let shown = if is_inside {
            &schema[base_dir.len() + 1..]
        } else {
            schema
        };
        String::from_utf8_lossy(shown).into_owned()
    }

    /// `display($io, $files)`.
    fn display(&self, io: &mut SymfonyStyle<'_>, files: &[FileInfo]) -> Result<i64> {
        match self.format.as_deref() {
            Some("txt") => self.display_txt(io, files, false),
            Some("json") => display_json(io, files),
            Some("github") => self.display_txt(io, files, true),
            Some("gitlab") => display_gitlab(io, files),
            _ => Err(ConsoleError::InvalidArgument(format!(
                "Supported formats are \"{}\".",
                FORMATS.join("\", \"")
            ))),
        }
    }

    /// `displayTxt($io, $filesInfo, $errorAsGithubAnnotations)`.
    fn display_txt(
        &self,
        io: &mut SymfonyStyle<'_>,
        files_info: &[FileInfo],
        error_as_github_annotations: bool,
    ) -> Result<i64> {
        let count_files = files_info.len();
        let mut errored_files = 0;
        let mut suggest_tag_option = false;

        for info in files_info {
            let in_file = match info.file.as_deref() {
                Some(file) if !file.is_empty() && file != "0" => {
                    format!(" in {}", OutputFormatter::escape(file))
                }
                _ => String::new(),
            };
            match &info.error {
                None if self.display_correct_files => {
                    let schema = self.schema_comment(info);
                    io.comment(&[&format!("<info>OK</info>{in_file}{schema}")])?;
                }
                None => {}
                Some((line, message)) => {
                    errored_files += 1;
                    let schema = self.schema_comment(info);
                    io.text(&[&format!("<error> ERROR </error>{in_file}{schema}")])?;
                    io.text(&[&format!(
                        "<error> >> {}</error>",
                        OutputFormatter::escape(message)
                    )])?;

                    if message.contains("PARSE_CUSTOM_TAGS") {
                        suggest_tag_option = true;
                    }

                    if error_as_github_annotations {
                        let file = info.file.as_deref().unwrap_or("php://stdin");
                        GithubActionReporter::new(io).error(
                            message,
                            Some(file),
                            Some(*line),
                            None,
                        )?;
                    }
                }
            }
        }

        if errored_files == 0 {
            let conform = if files_info
                .iter()
                .any(|info| matches!(&info.schema, SchemaInfo::Used(schema) if truthy(schema)))
            {
                " and conform to the schema"
            } else {
                ""
            };
            io.success(&[&format!(
                "All {count_files} YAML files contain valid syntax{conform}."
            )])?;
        } else {
            io.warning(&[&format!(
                "{} YAML files have valid syntax and {errored_files} contain errors.{}",
                count_files - errored_files,
                if suggest_tag_option {
                    " Use the --parse-tags option if you want parse custom tags."
                } else {
                    ""
                }
            )])?;
        }

        Ok(i64::from(errored_files > 0))
    }

    /// `getFiles($fileOrDirectory)`.
    fn get_files(&self, file_or_directory: &PhpString) -> Result<Vec<PhpString>> {
        if local(file_or_directory).is_file() {
            return Ok(vec![file_or_directory.clone()]);
        }
        let files = match &self.directory_iterator_provider {
            Some(provider) => provider(file_or_directory, &walk)?,
            None => walk(file_or_directory)?,
        };
        Ok(files
            .into_iter()
            .filter(|file| matches!(extension(file.as_bytes()), b"yml" | b"yaml"))
            .collect())
    }

    /// `isReadable($fileOrDirectory)`.
    fn is_readable(&self, file_or_directory: &PhpString) -> bool {
        match &self.is_readable_provider {
            Some(provider) => provider(file_or_directory, &is_readable),
            None => is_readable(file_or_directory),
        }
    }
}

impl CommandHandler for LintCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Yaml\\Command\\LintCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "lint:yaml",
            Some("Lint a YAML file and outputs encountered errors"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_argument(
            "filename",
            Some(IS_ARRAY),
            "A file, a directory or \"-\" for reading from STDIN",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "format",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            &format!("The output format (\"{}\")", FORMATS.join("\", \"")),
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "exclude",
            Shortcut::None,
            Some(VALUE_REQUIRED | VALUE_IS_ARRAY),
            "Path(s) to exclude",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "parse-tags",
            Shortcut::None,
            Some(VALUE_NEGATABLE),
            "Parse custom tags",
            Value::Null,
            SuggestedValues::None,
        )?;
        let is_supported = self.schema_validator.is_supported();
        command.add_option(
            "check-schema",
            Shortcut::None,
            Some(VALUE_NEGATABLE),
            "Validate the content against its JSON Schema",
            Value::Bool(is_supported),
            SuggestedValues::None,
        )?;
        command.add_option(
            "schema",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "The JSON Schema file to validate all files against",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(&HELP.replace(
            "{schemaHelp}",
            if is_supported {
                SCHEMA_HELP
            } else {
                UNSUPPORTED_SCHEMA_HELP
            },
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        // (array) $input->getArgument('filename')
        let filenames: Vec<PhpString> = match input.get_argument("filename")? {
            Value::Null => Vec::new(),
            Value::Array(array) => array.values().map(string).collect(),
            other => vec![string(&other)],
        };
        let excludes: Vec<PhpString> = match input.get_option("exclude")? {
            Value::Array(array) => array.values().map(string).collect(),
            Value::Null => Vec::new(),
            other => vec![string(&other)],
        };
        self.format = match input.get_option("format")? {
            Value::Null => None,
            other => Some(string(&other).to_string_lossy().into_owned()),
        };
        let parse_tags = matches!(input.get_option("parse-tags")?, Value::Bool(true));

        self.check_schema = truthy_value(&input.get_option("check-schema")?);
        self.schema = match input.get_option("schema")? {
            Value::Null => None,
            other => Some(string(&other)),
        };
        // Unlike the default, an explicit --check-schema or --schema fails when the validation cannot run
        self.require_schema = self.schema.is_some()
            || (self.check_schema && input.has_parameter_option(&["--check-schema"], true));

        if self.require_schema && !self.schema_validator.is_supported() {
            return Err(ConsoleError::Logic(
                "Validating against a JSON Schema requires the \"opis/json-schema\" package. Try running \"composer require opis/json-schema\".".to_owned(),
            ));
        }

        if self.schema.is_some() && !self.check_schema {
            return Err(ConsoleError::InvalidArgument(
                "The \"--schema\" option cannot be used with \"--no-check-schema\".".to_owned(),
            ));
        }

        if self.format.is_none() {
            // Autodetect format according to CI environment
            self.format = Some(
                if GithubActionReporter::is_github_action_environment() {
                    "github"
                } else {
                    "txt"
                }
                .to_owned(),
            );
        }

        let flags = if parse_tags {
            Flags::PARSE_CUSTOM_TAGS
        } else {
            Flags::NONE
        };

        self.display_correct_files = output.is_verbose();

        if matches!(filenames.as_slice(), [one] if one.as_bytes() == b"-") {
            let mut content = Vec::new();
            std::io::stdin()
                .read_to_end(&mut content)
                .map_err(|e| ConsoleError::Runtime(format!("php://stdin: {e}")))?;
            let info = self.validate(&content, flags, None)?;
            let mut io = SymfonyStyle::new(input, output)?;
            return self.display(&mut io, &[info]);
        }

        if filenames.is_empty() {
            return Err(ConsoleError::Runtime(
                "Please provide a filename or pipe file content to STDIN.".to_owned(),
            ));
        }

        let mut files_info = Vec::new();
        for filename in &filenames {
            if !self.is_readable(filename) {
                return Err(ConsoleError::Runtime(format!(
                    "File or directory \"{filename}\" is not readable."
                )));
            }

            for file in self.get_files(filename)? {
                if !excludes.contains(&file) {
                    let content = std::fs::read(local(&file)).map_err(|e| ConsoleError::Other {
                        class: "ErrorException".to_owned(),
                        message: format!("file_get_contents({file}): Failed to open stream: {e}"),
                    })?;
                    files_info.push(self.validate(&content, flags, Some(&file))?);
                }
            }
        }

        let mut io = SymfonyStyle::new(input, output)?;
        self.display(&mut io, &files_info)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("format") {
            suggestions.suggest_values(&FORMATS.map(Value::string));
        } else if input.must_suggest_argument_values_for("filename")
            || input.must_suggest_option_values_for("exclude")
            || input.must_suggest_option_values_for("schema")
        {
            suggestions.suggest_paths();
        }
        Ok(())
    }
}

/// A value as a string (`(string)` of a scalar).
fn string(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// PHP truthiness of a string: not `""` and not `"0"`.
fn truthy(text: &[u8]) -> bool {
    !text.is_empty() && text != b"0"
}

/// `(bool)` of an option's value.
fn truthy_value(value: &Value) -> bool {
    match value {
        Value::Bool(value) => *value,
        Value::Null => false,
        other => other.to_php_string().is_none_or(|text| truthy(&text)),
    }
}

/// `isLocalFile($schema)`: whether the schema location, a path or a URI as
/// [`SchemaResolverInterface::resolve`] gives it, is a local file.
fn is_local_file(schema: &PhpString) -> bool {
    if is_remote(schema) {
        return false;
    }
    let path = if schema.starts_with(b"file:") {
        file_uri::to_path(schema)
    } else {
        Some(schema.clone())
    };

    path.filter(|path| !path.contains(&0)).is_some_and(|path| {
        embedded::contents(&path).is_some()
            || realpath(&path)
                .and_then(|path| to_path(&path))
                .is_some_and(|path| path.is_file())
    })
}

/// `displayGitlab($io, $filesInfo)`.
fn display_gitlab(io: &mut SymfonyStyle<'_>, files_info: &[FileInfo]) -> Result<i64> {
    let mut reporter = GitlabCiReporter::with_check_name(io, "yaml-lint");
    let mut errored = false;

    for info in files_info {
        if let Some((line, message)) = &info.error {
            errored = true;
            let file = info.file.as_deref().unwrap_or("php://stdin");
            reporter.error(message.as_bytes(), Some(file.as_bytes()), Some(*line));
        }
    }

    reporter.write()?;

    Ok(i64::from(errored))
}

/// A path as the system names it. What it cannot name is no file: the
/// empty path.
#[must_use]
pub fn local(path: &PhpString) -> PathBuf {
    to_path(path.as_bytes()).unwrap_or_default()
}

/// `displayJson($io, $filesInfo)`: `json_encode($filesInfo,
/// JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES |
/// JSON_INVALID_UTF8_SUBSTITUTE)`, written as it is. The strings are UTF-8
/// here: what was not has U+FFFD already.
fn display_json(io: &mut SymfonyStyle<'_>, files_info: &[FileInfo]) -> Result<i64> {
    let flags = JsonFlags {
        unescaped_slashes: true,
        unescaped_unicode: false,
    };
    let mut errors = 0;
    let mut objects = Vec::with_capacity(files_info.len());
    for info in files_info {
        let string = |s: &str| encode_string(s.as_bytes(), flags).unwrap_or_default();
        let file = string(info.file.as_deref().unwrap_or_default());
        let mut entries = vec![format!("\"file\": {file}")];
        match &info.error {
            None => entries.push("\"valid\": true".to_owned()),
            Some((line, message)) => {
                errors += 1;
                let mut message = message.clone();
                if message.contains("PARSE_CUSTOM_TAGS") {
                    message.push_str(" Use the --parse-tags option if you want parse custom tags.");
                }
                entries.push(format!("\"line\": {line}"));
                entries.push("\"valid\": false".to_owned());
                entries.push(format!("\"message\": {}", string(&message)));
            }
        }
        match &info.schema {
            SchemaInfo::Unchecked => {}
            SchemaInfo::Missing | SchemaInfo::Unavailable(_) => {
                entries.push("\"schema\": null".to_owned());
            }
            SchemaInfo::Used(schema) => {
                entries.push(format!("\"schema\": {}", string(&schema.to_string_lossy())));
            }
        }
        let object = format!("    {{\n        {}\n    }}", entries.join(",\n        "));
        objects.push(object);
    }
    let json = if objects.is_empty() {
        "[]".to_owned()
    } else {
        format!("[\n{}\n]", objects.join(",\n"))
    };
    io.write_messages(&[&json], true, OUTPUT_RAW)?;
    Ok(errors.min(1))
}

/// `SplFileInfo::getExtension()`.
#[must_use]
pub fn extension(path: &[u8]) -> &[u8] {
    let name = basename(path);
    match name.iter().rposition(|&byte| byte == b'.') {
        Some(i) => &name[i + 1..],
        None => b"",
    }
}

/// `is_readable($path)`.
#[must_use]
pub fn is_readable(path: &PhpString) -> bool {
    let path = local(path);
    if path.is_dir() {
        std::fs::read_dir(&path).is_ok()
    } else {
        std::fs::File::open(path).is_ok()
    }
}

/// `new RecursiveIteratorIterator(new RecursiveDirectoryIterator($directory,
/// SKIP_DOTS | FOLLOW_SYMLINKS), LEAVES_ONLY)`: the files under a
/// directory, depth first, in the order the system lists them. A trailing
/// slash of the directory is dropped, as PHP drops it.
pub fn walk(directory: &PhpString) -> Result<Vec<PhpString>> {
    let bytes = directory.as_bytes();
    let end = bytes.iter().rposition(|&byte| byte != b'/');
    let base = match end {
        Some(end) => &bytes[..=end],
        None if bytes.is_empty() => bytes,
        None => b"/",
    };
    let mut files = Vec::new();
    walk_into(base, &mut files)?;
    Ok(files)
}

fn walk_into(directory: &[u8], files: &mut Vec<PhpString>) -> Result<()> {
    let failed = |message: String| ConsoleError::Other {
        class: "UnexpectedValueException".to_owned(),
        message,
    };
    let shown = String::from_utf8_lossy(directory);
    let entries = std::fs::read_dir(to_path(directory).unwrap_or_default()).map_err(|e| {
        failed(format!(
            "RecursiveDirectoryIterator::__construct({shown}): Failed to open directory: {e}"
        ))
    })?;
    for entry in entries {
        let entry = entry.map_err(|e| failed(format!("{shown}: {e}")))?;
        let name = from_path(Path::new(&entry.file_name()));
        let parent = directory.strip_suffix(b"/").unwrap_or(directory);
        let path = [parent, b"/", &name].concat();
        // FOLLOW_SYMLINKS: a link to a directory is descended into
        if entry.path().is_dir() {
            walk_into(&path, files)?;
        } else {
            files.push(PhpString::from(path));
        }
    }
    Ok(())
}
