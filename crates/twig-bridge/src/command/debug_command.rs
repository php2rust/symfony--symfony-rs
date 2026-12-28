//! Port of Symfony\Bridge\Twig\Command\DebugCommand.php: `debug:twig`,
//! which lists the Twig functions, filters, tests and globals, or the
//! files and paths a template name matches.
//!
//! The command reads the `twig` service ([`EnvironmentObject`]): its
//! loader (a [`FilesystemLoaderObject`], or a [`ChainLoaderObject`] of
//! them) and the environment a thread builds from it. The parameters of
//! a function or filter are those twig-rs knows for its PHP callable
//! (`ReflectionMethod::getParameters()` in PHP); a callable it has none
//! for is "unknown".
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Command/DebugCommand.php

use std::cmp::Ordering;
use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{
    JSON_INVALID_UTF8_SUBSTITUTE, JSON_PRETTY_PRINT, encode,
};
use php2rs_compatibility_tools::value::string::{levenshtein, strnatcasecmp};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_finder::Finder;
use twig::util::callable_arguments::Parameter;
use twig::{Attr, TwigCallable};

use crate::service::{ChainLoaderObject, EnvironmentObject, FilesystemLoaderObject};

type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// `DebugCommand::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Command\\DebugCommand";

/// `FilesystemLoader::MAIN_NAMESPACE`.
const MAIN_NAMESPACE: &str = "__main__";

/// `getAvailableFormatOptions()`.
const FORMATS: [&str; 2] = ["txt", "json"];

/// `['functions', 'filters', 'tests', 'globals']`.
const TYPES: [&str; 4] = ["functions", "filters", "tests", "globals"];

/// The paths of each namespace, in order (`getLoaderPaths()`).
type LoaderPaths = Vec<(String, Vec<String>)>;

/// `DebugCommand`.
pub struct DebugCommand {
    twig: Arc<EnvironmentObject>,
    project_dir: Option<String>,
    /// The bundle names and paths (`$bundlesMetadata`), in order.
    bundles_metadata: Vec<(String, String)>,
    twig_default_path: Option<String>,
    file_link_formatter: Option<FileLinkFormatter>,
    /// `$loaders`: the loaders to look in, or the environment's loader.
    loaders: Option<Vec<Value>>,
    filesystem_loaders: Option<Vec<Arc<FilesystemLoaderObject>>>,
}

impl DebugCommand {
    /// `new DebugCommand($twig, $projectDir, $bundlesMetadata,
    /// $twigDefaultPath, $fileLinkFormatter)` as a console command.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(name: Option<&str>, debug_command: Self) -> Result<Command> {
        Command::with_handler(debug_command, name)
    }

    /// `new DebugCommand($twig, $projectDir, $bundlesMetadata,
    /// $twigDefaultPath, $fileLinkFormatter)`.
    #[must_use]
    pub const fn new(
        twig: Arc<EnvironmentObject>,
        project_dir: Option<String>,
        bundles_metadata: Vec<(String, String)>,
        twig_default_path: Option<String>,
        file_link_formatter: Option<FileLinkFormatter>,
    ) -> Self {
        Self {
            twig,
            project_dir,
            bundles_metadata,
            twig_default_path,
            file_link_formatter,
            loaders: None,
            filesystem_loaders: None,
        }
    }

    /// The `$loaders` argument: the loader services to look in, in place
    /// of the environment's loader (which may be decorated).
    #[must_use]
    pub fn with_loaders(mut self, loaders: Vec<Value>) -> Self {
        self.loaders = Some(loaders);
        self
    }

    /// `displayPathsText($io, $name)`.
    fn display_paths_text(&mut self, io: &mut SymfonyStyle<'_>, name: &str) -> Result<()> {
        let files = self.find_template_files(name)?;
        let paths = self.get_loader_paths(Some(name))?;

        io.section("Matched File")?;
        if let Some(((file, current), overridden)) =
            files.split_first().map(|(f, o)| (f.clone(), o))
        {
            match self.get_file_link(&file) {
                Some(file_link) => io.block(
                    &[&current],
                    Some("OK"),
                    Some(&format!("fg=black;bg=green;href={file_link}")),
                    " ",
                    true,
                    true,
                )?,
                None => io.success(&[&current])?,
            }

            if !overridden.is_empty() {
                io.section("Overridden Files")?;
                for (file, current) in overridden {
                    let current = OutputFormatter::escape(current);
                    match self.get_file_link(file) {
                        Some(file_link) => {
                            io.text(&[&format!("* <href={file_link}>{current}</>")])?;
                        }
                        None => io.text(&[&format!("* {current}")])?,
                    }
                }
            }
        } else {
            let mut alternatives = Vec::new();

            if let Some((_, first_paths)) = paths.first() {
                let mut dirs = Vec::new();
                for path in first_paths {
                    dirs.push(if is_absolute_path(path) {
                        path.clone()
                    } else {
                        format!("{}/{path}", self.project_dir.as_deref().unwrap_or_default())
                    });
                }
                let mut finder = Finder::create();
                finder
                    .files()
                    .follow_links()
                    .r#in(symfony_finder::Args(
                        dirs.into_iter().map(String::into_bytes).collect(),
                    ))
                    .map_err(|e| finder_error(&e))?;
                let mut shortnames = Vec::new();
                for file in finder.get_iterator().map_err(|e| finder_error(&e))? {
                    let file = file.map_err(|e| finder_error(&e))?;
                    shortnames.push(
                        String::from_utf8_lossy(file.get_relative_pathname()).replace('\\', "/"),
                    );
                }

                let (namespace, shortname) = parse_template_name(name)?;
                alternatives = find_alternatives(&shortname, &shortnames);
                if namespace != MAIN_NAMESPACE {
                    alternatives = alternatives
                        .into_iter()
                        .map(|shortname| format!("@{namespace}/{shortname}"))
                        .collect();
                }
            }

            error(
                io,
                &format!("Template name \"{name}\" not found"),
                &alternatives,
            )?;
        }

        io.section("Configured Paths")?;
        if paths.is_empty() {
            let mut alternatives = Vec::new();
            let namespace = parse_template_name(name)?.0;

            let message = if namespace == MAIN_NAMESPACE {
                "No template paths configured for your application".to_owned()
            } else {
                for loader in self.get_filesystem_loaders() {
                    let namespaces: Vec<String> =
                        loader.paths().into_iter().map(|(n, _)| n).collect();
                    for namespace in find_alternatives(&namespace, &namespaces) {
                        alternatives.push(format!("@{namespace}"));
                    }
                }
                format!("No template paths configured for \"@{namespace}\" namespace")
            };

            error(io, &message, &alternatives)?;

            if alternatives.is_empty() {
                let paths = self.get_loader_paths(None)?;
                if !paths.is_empty() {
                    io.table(headers(), build_table_rows(&paths))?;
                }
            }
        } else {
            io.table(headers(), build_table_rows(&paths))?;
        }

        Ok(())
    }

    /// `displayPathsJson($io, $name)`.
    fn display_paths_json(&mut self, io: &mut SymfonyStyle<'_>, name: &str) -> Result<()> {
        let files = self.find_template_files(name)?;
        let paths = self.get_loader_paths(Some(name))?;

        let mut data = PhpArray::new();
        let mut files = files
            .into_iter()
            .map(|(_, relative)| Value::string(relative));
        match files.next() {
            Some(matched) => {
                data.insert("matched_file", matched);
                let overridden: Vec<Value> = files.collect();
                if !overridden.is_empty() {
                    data.insert("overridden_files", Value::Array(PhpArray::list(overridden)));
                }
            }
            None => {
                data.insert(
                    "matched_file",
                    Value::string(format!("Template name \"{name}\" not found")),
                );
            }
        }
        data.insert("loader_paths", paths_value(&paths));

        io.writeln_all(
            &[json(&Value::Array(data), JSON_INVALID_UTF8_SUBSTITUTE)],
            OUTPUT_RAW,
        )
    }

    /// `displayGeneralText($io, $filter)`.
    fn display_general_text(
        &mut self,
        io: &mut SymfonyStyle<'_>,
        filter: Option<&str>,
    ) -> Result<()> {
        for kind in TYPES {
            let mut items: Vec<(Vec<u8>, String)> = Vec::new();
            for (name, entity) in self.entities(kind)? {
                if matches_filter(&name, filter) {
                    let item = format!(
                        "{}{}",
                        String::from_utf8_lossy(&name),
                        get_pretty_metadata(kind, &entity)
                    );
                    items.push((name, item));
                }
            }

            if items.is_empty() {
                continue;
            }

            io.section(&ucfirst(kind))?;

            items.sort_by(|(a, _), (b, _)| a.cmp(b));
            let items: Vec<&str> = items.iter().map(|(_, item)| item.as_str()).collect();
            io.listing(&items)?;
        }

        if filter.is_none_or(str::is_empty) {
            let paths = self.get_loader_paths(None)?;
            if !paths.is_empty() {
                io.section("Loader Paths")?;
                io.table(headers(), build_table_rows(&paths))?;
            }
        }

        let wrong_bundles = self.find_wrong_bundle_overrides();
        if !wrong_bundles.is_empty() {
            for message in build_warning_messages(&wrong_bundles) {
                io.warning(&[&message])?;
            }
        }

        Ok(())
    }

    /// `displayGeneralJson($io, $filter)`.
    fn display_general_json(
        &mut self,
        io: &mut SymfonyStyle<'_>,
        filter: Option<&str>,
    ) -> Result<()> {
        let mut data = PhpArray::new();
        for kind in TYPES {
            let mut items = PhpArray::new();
            for (name, entity) in self.entities(kind)? {
                if matches_filter(&name, filter) {
                    items.insert(PhpString::from(name), get_metadata(kind, &entity));
                }
            }
            if !items.is_empty() {
                data.insert(kind, Value::Array(items));
            }
        }
        if let Some(Value::Array(tests)) = data.get(&Key::from("tests")).cloned() {
            data.insert(
                "tests",
                Value::Array(PhpArray::list(tests.keys().map(Key::to_value))),
            );
        }

        if filter.is_none_or(str::is_empty) {
            let paths = self.get_loader_paths(None)?;
            if !paths.is_empty() {
                data.insert("loader_paths", paths_value(&paths));
            }
        }

        let wrong_bundles = self.find_wrong_bundle_overrides();
        if !wrong_bundles.is_empty() {
            data.insert(
                "warnings",
                Value::Array(PhpArray::list(
                    build_warning_messages(&wrong_bundles)
                        .into_iter()
                        .map(Value::string),
                )),
            );
        }

        io.writeln_all(
            &[json(
                &Value::Array(data),
                JSON_PRETTY_PRINT | JSON_INVALID_UTF8_SUBSTITUTE,
            )],
            OUTPUT_RAW,
        )
    }

    /// The functions, filters, tests or globals of the environment
    /// (`$this->twig->getFunctions()`, ...), by name.
    fn entities(&self, kind: &str) -> Result<Vec<(Vec<u8>, Entity)>> {
        self.twig
            .with_environment(|environment| {
                let names = match kind {
                    "functions" => environment.function_names(),
                    "filters" => environment.filter_names(),
                    "tests" => environment.test_names(),
                    _ => {
                        return Ok(environment
                            .globals()
                            .iter()
                            .map(|(key, value)| {
                                let name = key.to_value().to_php_string().unwrap_or_default();
                                (name.as_bytes().to_vec(), Entity::Global(value.clone()))
                            })
                            .collect());
                    }
                };
                let mut entities = Vec::new();
                for name in names {
                    let callable = match kind {
                        "functions" => environment.function(&name)?,
                        "filters" => environment.filter(&name)?,
                        _ => environment.test(&name)?,
                    };
                    if let Some(callable) = callable {
                        entities.push((name, Entity::callable(&callable)));
                    }
                }
                Ok(entities)
            })
            .map_err(|e| twig_error(&e))
    }

    /// `getLoaderPaths($name)`: the paths of each namespace (of the
    /// template's namespace only, with a name), relative to the project
    /// directory.
    fn get_loader_paths(&mut self, name: Option<&str>) -> Result<LoaderPaths> {
        let namespace = name.map(parse_template_name).transpose()?.map(|(n, _)| n);
        let mut loader_paths: LoaderPaths = Vec::new();
        for loader in self.get_filesystem_loaders() {
            for (loader_namespace, paths) in loader.paths() {
                if namespace.as_ref().is_some_and(|n| *n != loader_namespace) {
                    continue;
                }
                let paths: Vec<String> = paths.iter().map(|p| self.get_relative_path(p)).collect();

                let namespace = if loader_namespace == MAIN_NAMESPACE {
                    "(None)".to_owned()
                } else {
                    format!("@{loader_namespace}")
                };

                match loader_paths.iter_mut().find(|(n, _)| *n == namespace) {
                    Some((_, existing)) => existing.extend(paths),
                    None => loader_paths.push((namespace, paths)),
                }
            }
        }

        Ok(loader_paths)
    }

    /// `findWrongBundleOverrides()`: the paths of the `bundles/*`
    /// directories of the default path that no bundle has, with the
    /// bundles they may mean.
    fn find_wrong_bundle_overrides(&self) -> Vec<(String, Vec<String>)> {
        let mut bundle_names: Vec<(String, String)> = Vec::new();

        if let (Some(default_path), Some(project_dir)) =
            (&self.twig_default_path, &self.project_dir)
            && !default_path.is_empty()
            && !project_dir.is_empty()
        {
            let bundles = format!("{default_path}/bundles/");
            let relative_path = bundles
                .get(project_dir.len()..)
                .unwrap_or_default()
                .trim_start_matches('/')
                .to_owned();
            // glob($twigDefaultPath.'/bundles/*', GLOB_ONLYDIR), sorted
            let mut folders: Vec<String> = std::fs::read_dir(&bundles).map_or_else(
                |_| Vec::new(),
                |entries| {
                    entries
                        .filter_map(std::result::Result::ok)
                        .filter(|entry| entry.path().is_dir())
                        .map(|entry| format!("{bundles}{}", entry.file_name().to_string_lossy()))
                        .collect()
                },
            );
            folders.sort();
            for absolute_path in folders {
                if absolute_path.starts_with(project_dir.as_str()) {
                    let name = absolute_path
                        .rsplit('/')
                        .next()
                        .unwrap_or_default()
                        .to_owned();
                    let path = format!("{relative_path}{name}")
                        .trim_start_matches('/')
                        .to_owned();
                    bundle_names.push((name, path));
                }
            }
        }

        let bundles: Vec<String> = self
            .bundles_metadata
            .iter()
            .map(|(n, _)| n.clone())
            .collect();
        bundle_names
            .into_iter()
            .filter(|(name, _)| !bundles.contains(name))
            .map(|(name, path)| (path, find_alternatives(&name, &bundles)))
            .collect()
    }

    /// `findTemplateFiles($name)`: the files the name means in each path
    /// of its namespace, as real path and relative path.
    fn find_template_files(&mut self, name: &str) -> Result<Vec<(String, String)>> {
        let (namespace, shortname) = parse_template_name(name)?;

        let mut files: Vec<(String, String)> = Vec::new();
        for loader in self.get_filesystem_loaders() {
            let paths = loader
                .paths()
                .into_iter()
                .find(|(n, _)| *n == namespace)
                .map_or_default(|(_, paths)| paths);
            for path in paths {
                let path = if is_absolute_path(&path) {
                    path
                } else {
                    format!("{}/{path}", self.project_dir.as_deref().unwrap_or_default())
                };
                let filename = format!("{path}/{shortname}");

                if std::path::Path::new(&filename).is_file() {
                    let file =
                        php2rs_compatibility_tools::value::path::realpath(filename.as_bytes())
                            .map_or_else(
                                || filename.clone(),
                                |p| String::from_utf8_lossy(&p).into_owned(),
                            );
                    let relative = self.get_relative_path(&file);
                    match files.iter_mut().find(|(f, _)| *f == file) {
                        Some((_, existing)) => *existing = relative,
                        None => files.push((file, relative)),
                    }
                }
            }
        }

        Ok(files)
    }

    /// `getRelativePath($path)`. On Windows `realpath()` gives `/`, and
    /// the project directory can be written with `\\`.
    fn get_relative_path(&self, path: &str) -> String {
        let project_dir = self.project_dir.as_ref().map(|dir| {
            if cfg!(windows) {
                dir.replace('\\', "/")
            } else {
                dir.clone()
            }
        });
        match project_dir {
            Some(project_dir) if path.starts_with(&project_dir) => {
                path[project_dir.len()..].trim_start_matches('/').to_owned()
            }
            _ => path.to_owned(),
        }
    }

    /// `getFilesystemLoaders()`: the filesystem loaders of the given
    /// loaders (or of the environment's loader), and of the chain loaders
    /// among them.
    fn get_filesystem_loaders(&mut self) -> Vec<Arc<FilesystemLoaderObject>> {
        if let Some(loaders) = &self.filesystem_loaders {
            return loaders.clone();
        }

        let loaders: Vec<Arc<FilesystemLoaderObject>> = self
            .loaders
            .clone()
            .unwrap_or_else(|| vec![self.twig.loader()])
            .into_iter()
            .flat_map(|loader| match ChainLoaderObject::of(&loader) {
                Some(chain) => chain.loaders(),
                None => vec![loader],
            })
            .filter_map(|loader| FilesystemLoaderObject::of(&loader))
            .collect();

        self.filesystem_loaders = Some(loaders.clone());
        loaders
    }

    /// `getFileLink($absolutePath)`: empty without a formatter.
    fn get_file_link(&mut self, absolute_path: &str) -> Option<String> {
        self.file_link_formatter
            .as_mut()
            .and_then(|formatter| formatter.format(absolute_path.as_bytes(), 1))
            .map(|link| link.to_string_lossy().into_owned())
            .filter(|link| !link.is_empty())
    }
}

impl CommandHandler for DebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:twig",
            Some("Show a list of twig functions, filters, globals and tests"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_argument(
            "name",
            Some(OPTIONAL),
            "The template name",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "filter",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "Show details for all entries matching this filter",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "format",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            &format!("The output format (\"{}\")", FORMATS.join("\", \"")),
            Value::string("txt"),
            SuggestedValues::None,
        )?;
        command.set_help(include_str!("debug_command_help.txt"));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let name = optional_string(&input.get_argument("name")?);
        let filter = optional_string(&input.get_option("filter")?);
        let format = optional_string(&input.get_option("format")?);

        if name.is_some() && self.get_filesystem_loaders().is_empty() {
            return Err(ConsoleError::InvalidArgument(format!(
                "Argument \"name\" not supported, it requires the Twig loader \"{}\".",
                crate::service::FILESYSTEM_LOADER
            )));
        }

        let mut io = SymfonyStyle::new(input, output)?;
        let name = name.filter(|name| !name.is_empty() && name != "0");
        match (format.as_deref(), name) {
            (Some("txt"), Some(name)) => self.display_paths_text(&mut io, &name)?,
            (Some("txt"), None) => self.display_general_text(&mut io, filter.as_deref())?,
            (Some("json"), Some(name)) => self.display_paths_json(&mut io, &name)?,
            (Some("json"), None) => self.display_general_json(&mut io, filter.as_deref())?,
            _ => {
                return Err(ConsoleError::InvalidArgument(format!(
                    "Supported formats are \"{}\".",
                    FORMATS.join("\", \"")
                )));
            }
        }

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("name") {
            let paths = self.get_loader_paths(None)?;
            let names: Vec<Value> = paths.into_iter().map(|(n, _)| Value::string(n)).collect();
            suggestions.suggest_values(&names);
        }

        if input.must_suggest_option_values_for("format") {
            suggestions.suggest_values(&FORMATS.map(Value::string));
        }
        Ok(())
    }
}

/// A function, filter or test (its parameters as PHP reflection shows
/// them, if known), or a global's value.
#[derive(Debug, Clone)]
enum Entity {
    Callable {
        parameters: Option<Vec<Parameter>>,
        needs_environment: bool,
        needs_context: bool,
    },
    Global(Value),
}

impl Entity {
    /// The parameters of the callable's PHP callable: those of its Rust
    /// function, or of the core callable twig-rs compiles it to.
    fn callable(callable: &TwigCallable) -> Self {
        let parameters = callable
            .callable()
            .and_then(|php| match callable.rust_callable() {
                Some(rust) => Some(rust.parameters.clone()),
                None => twig::compiler::core_callable(php).map(|(_, parameters)| parameters),
            });
        Self::Callable {
            parameters,
            needs_environment: callable.get_needs_environment(),
            needs_context: callable.get_needs_context(),
        }
    }
}

/// `getMetadata($type, $entity)`: a global's value; the parameters of a
/// function or filter (without the environment, the context and a
/// filter's value), with `= <json default>`; null for a test or an
/// unknown callable.
fn get_metadata(kind: &str, entity: &Entity) -> Value {
    let Entity::Callable {
        parameters,
        needs_environment,
        needs_context,
    } = entity
    else {
        let Entity::Global(value) = entity else {
            return Value::Null;
        };
        return value.clone();
    };
    if kind == "tests" {
        return Value::Null;
    }
    let Some(parameters) = parameters else {
        return Value::Null;
    };

    let skip = usize::from(*needs_environment)
        + usize::from(*needs_context)
        + usize::from(kind == "filters");
    let args = parameters.get(skip..).unwrap_or_default();

    Value::Array(PhpArray::list(args.iter().map(|parameter| {
        Value::string(match default_value(parameter) {
            Some(default) => format!("{} = {}", parameter.name, json(&default, 0)),
            None => parameter.name.clone(),
        })
    })))
}

/// `isDefaultValueAvailable()` and `getDefaultValue()`.
fn default_value(parameter: &Parameter) -> Option<Value> {
    if parameter.variadic || parameter.optional_without_default {
        return None;
    }
    if parameter.array_default_empty {
        return Some(Value::Array(PhpArray::new()));
    }
    parameter.default.as_ref().map(attr_value)
}

/// A default value as a PHP value.
fn attr_value(attr: &Attr) -> Value {
    match attr {
        Attr::Bool(b) => Value::Bool(*b),
        Attr::Int(i) => Value::Int(*i),
        Attr::Float(f) => Value::Float(*f),
        Attr::Str(s) => Value::String(PhpString::from(s.clone())),
        Attr::Array(items) => {
            let mut array = PhpArray::new();
            for (key, value) in items {
                let key = match key {
                    twig::Key::Int(i) => Key::Int(*i),
                    twig::Key::Str(s) => Key::from(PhpString::from(s.clone())),
                };
                array.insert(key, attr_value(value));
            }
            Value::Array(array)
        }
        _ => Value::Null,
    }
}

/// `getPrettyMetadata($type, $entity)`.
fn get_pretty_metadata(kind: &str, entity: &Entity) -> String {
    if kind == "tests" {
        return String::new();
    }

    let meta = get_metadata(kind, entity);
    if meta.is_null() {
        return "(unknown?)".to_owned();
    }

    if kind == "globals" {
        if let Value::Object(object) = &meta {
            return format!(" = object({})", object.class());
        }

        let description: String = json(&meta, 0).chars().take(50).collect();

        return format!(" = {}", OutputFormatter::escape(&description));
    }

    let Value::Array(meta) = meta else {
        return String::new();
    };
    let meta: Vec<String> = meta.values().map(value_string).collect();
    if kind == "functions" || (kind == "filters" && !meta.is_empty()) {
        return format!("({})", OutputFormatter::escape(&meta.join(", ")));
    }

    String::new()
}

/// `buildWarningMessages($wrongBundles)`.
fn build_warning_messages(wrong_bundles: &[(String, Vec<String>)]) -> Vec<String> {
    let mut messages = Vec::new();
    for (path, alternatives) in wrong_bundles {
        let mut message = format!("Path \"{path}\" not matching any bundle found");
        if let [alternative] = alternatives.as_slice() {
            let _ = writeln!(message, ", did you mean \"{alternative}\"?");
        } else if !alternatives.is_empty() {
            message.push_str(", did you mean one of these:\n");
            for bundle in alternatives {
                let _ = writeln!(message, "  - {bundle}");
            }
        }
        messages.push(message.trim().to_owned());
    }

    messages
}

/// `error($io, $message, $alternatives)`.
fn error(io: &mut SymfonyStyle<'_>, message: &str, alternatives: &[String]) -> Result<()> {
    let mut message = message.to_owned();
    if !alternatives.is_empty() {
        if alternatives.len() == 1 {
            message.push_str("\n\nDid you mean this?\n    ");
        } else {
            message.push_str("\n\nDid you mean one of these?\n    ");
        }
        message.push_str(&alternatives.join("\n    "));
    }

    io.block(&[&message], None, Some("fg=white;bg=red"), " ", true, true)
}

/// `parseTemplateName($name)`: the namespace and the short name.
fn parse_template_name(name: &str) -> Result<(String, String)> {
    if let Some(rest) = name.strip_prefix('@') {
        let Some(pos) = rest.find('/').filter(|pos| pos + 1 < rest.len()) else {
            return Err(ConsoleError::InvalidArgument(format!(
                "Malformed namespaced template name \"{name}\" (expecting \"@namespace/template_name\")."
            )));
        };

        return Ok((rest[..pos].to_owned(), rest[pos + 1..].to_owned()));
    }

    Ok((MAIN_NAMESPACE.to_owned(), name.to_owned()))
}

/// `buildTableRows($loaderPaths)`: a row for each path, with a blank row
/// around a namespace of several paths.
fn build_table_rows(loader_paths: &LoaderPaths) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut first_namespace = true;
    let mut prev_has_separator = false;

    for (namespace, paths) in loader_paths {
        if !first_namespace && !prev_has_separator && paths.len() > 1 {
            rows.push(Row::cells(["", ""]));
        }
        first_namespace = false;
        let mut namespace = OutputFormatter::escape(namespace);
        for path in paths {
            rows.push(Row::cells([
                namespace.clone(),
                OutputFormatter::escape(&format!("{path}/")),
            ]));
            namespace = String::new();
        }
        if paths.len() > 1 {
            rows.push(Row::cells(["", ""]));
            prev_has_separator = true;
        } else {
            prev_has_separator = false;
        }
    }
    if prev_has_separator {
        rows.pop();
    }

    rows
}

/// `findAlternatives($name, $collection)`: the items close to the name
/// (Levenshtein distance up to a third of its length) or containing it,
/// in natural, case-insensitive order.
fn find_alternatives(name: &str, collection: &[String]) -> Vec<String> {
    let mut alternatives: Vec<(String, f64)> = Vec::new();
    for item in collection {
        let lev = levenshtein(name.as_bytes(), item.as_bytes());
        #[expect(clippy::cast_precision_loss, reason = "PHP compares int and float")]
        let close = lev as f64 <= name.len() as f64 / 3.0;
        if close || item.contains(name) {
            #[expect(clippy::cast_precision_loss, reason = "PHP's int arithmetic")]
            let lev = lev as f64;
            match alternatives.iter_mut().find(|(i, _)| i == item) {
                Some((_, existing)) => *existing -= lev,
                None => alternatives.push((item.clone(), lev)),
            }
        }
    }

    let threshold = 1e3;
    alternatives.retain(|(_, lev)| *lev < 2.0 * threshold);
    alternatives
        .sort_by(|(a, _), (b, _)| strnatcasecmp(a.as_bytes(), b.as_bytes()).then(Ordering::Equal));

    alternatives.into_iter().map(|(item, _)| item).collect()
}

/// `isAbsolutePath($file)`.
fn is_absolute_path(file: &str) -> bool {
    let bytes = file.as_bytes();
    matches!(bytes.first(), Some(b'/' | b'\\'))
        || (bytes.len() > 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'/' | b'\\'))
        || has_url_scheme(file)
}

/// `parse_url($file, PHP_URL_SCHEME)` is set: a scheme followed by `:`
/// and something that is not a port number.
fn has_url_scheme(file: &str) -> bool {
    let Some((scheme, rest)) = file.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !(rest.chars().take_while(char::is_ascii_digit).count() > 0
            && rest.chars().all(|c| c.is_ascii_digit() || c == '/'))
}

/// `['Namespace', 'Paths']`.
fn headers() -> Vec<Cell> {
    vec![Cell::from("Namespace"), Cell::from("Paths")]
}

/// The loader paths as a PHP array (`json_encode()` of them).
fn paths_value(paths: &LoaderPaths) -> Value {
    let mut array = PhpArray::new();
    for (namespace, paths) in paths {
        array.insert(
            namespace.as_str(),
            Value::Array(PhpArray::list(
                paths.iter().map(|p| Value::string(p.as_str())),
            )),
        );
    }
    Value::Array(array)
}

/// `json_encode($value, $flags)`: empty when it fails.
fn json(value: &Value, flags: i64) -> String {
    encode(value, flags, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// `!$filter || str_contains($name, $filter)`.
fn matches_filter(name: &[u8], filter: Option<&str>) -> bool {
    match filter {
        None | Some("" | "0") => true,
        Some(filter) => name.windows(filter.len()).any(|w| w == filter.as_bytes()),
    }
}

/// `ucfirst($type)`.
fn ucfirst(kind: &str) -> String {
    let mut chars = kind.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + chars.as_str()
    })
}

/// A string argument or option; `None` for null.
fn optional_string(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| value_string(value))
}

/// `(string) $value`.
fn value_string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// A Finder error as the exception it is in PHP.
fn finder_error(e: &symfony_finder::Error) -> ConsoleError {
    ConsoleError::Other {
        class: e.class().to_owned(),
        message: e.to_string(),
    }
}

/// A Twig error as the exception it is in PHP.
fn twig_error(e: &twig::Error) -> ConsoleError {
    ConsoleError::Other {
        class: e.class().to_owned(),
        message: String::from_utf8_lossy(e.message()).into_owned(),
    }
}
