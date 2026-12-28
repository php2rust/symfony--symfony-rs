//! Port of Symfony\Bundle\FrameworkBundle\Command\RouterDebugCommand.php:
//! `debug:router`, which displays the application's routes.
//!
//! `BuildDebugContainerTrait` is not ported: the command passes no
//! `container` option, so a controller that reflection does not find is
//! not looked up as a service (its text then has no link; see
//! [`crate::console::descriptor::text_descriptor`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/RouterDebugCommand.php

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_error_handler::error_renderer::file_link_formatter::FileLinkFormatter;
use symfony_http_kernel::services::FileLinkFormatterObject;
use symfony_routing::route_collection::{RouteCollection, RouteCollectionObject};

use super::{argument, call_method, constructor_error, text};
use crate::console::descriptor::descriptor::{Describable, DescribeOptions, DescriptorOutput};
use crate::console::helper::descriptor_helper::DescriptorHelper;

/// `RouterDebugCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\RouterDebugCommand";

/// `RouterDebugCommand::SORT_COLUMNS`.
const SORT_COLUMNS: [&str; 5] = ["name", "path", "method", "scheme", "host"];

/// `Symfony\Component\Routing\RouterInterface`.
const ROUTER_INTERFACE: &str = "Symfony\\Component\\Routing\\RouterInterface";

/// `final class RouterDebugCommand extends Command`.
pub struct RouterDebugCommand {
    router: Value,
    file_link_formatter: Option<FileLinkFormatter>,
}

impl RouterDebugCommand {
    /// `new RouterDebugCommand($router, $fileLinkFormatter)`: the router
    /// is a `RouterInterface` object.
    pub fn command(
        router: Value,
        file_link_formatter: Option<FileLinkFormatter>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                router,
                file_link_formatter,
            },
            None,
        )
    }

    /// `$this->router->getRouteCollection()`.
    fn route_collection(&self) -> Result<RouteCollection> {
        let collection = call_method(&self.router, "getRouteCollection", &[])?;
        RouteCollectionObject::of(&collection)
            .map(|collection| collection.lock().clone())
            .ok_or_else(|| {
                ConsoleError::Thrown(Thrown::new(
                    "TypeError",
                    format!(
                        "{ROUTER_INTERFACE}::getRouteCollection(): Return value must be of type Symfony\\Component\\Routing\\RouteCollection, {} returned",
                        collection.value_name()
                    ),
                    0,
                ))
            })
    }

    /// `getAvailableFormatOptions()`.
    fn get_available_format_options() -> Vec<String> {
        DescriptorHelper::new(None).get_formats()
    }
}

/// `findRouteNameContaining($name, $routes, $method)`.
fn find_route_name_containing(name: &str, routes: &RouteCollection, method: &str) -> Vec<String> {
    let needle = name.to_ascii_lowercase();
    routes
        .all()
        .into_iter()
        .filter(|(route_name, route)| {
            // stripos() !== false
            route_name
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains(&needle)
                && (method.is_empty()
                    || method == "0"
                    || route.methods().is_empty()
                    || route.methods().values().any(|m| text(m) == method))
        })
        .map(|(route_name, _)| route_name.to_string_lossy().into_owned())
        .collect()
}

/// `findRouteContaining($name, $routes)`.
fn find_route_containing(name: &str, routes: &RouteCollection) -> RouteCollection {
    let needle = name.to_ascii_lowercase();
    let mut found_routes = RouteCollection::new();
    for (route_name, route) in routes.all() {
        if route_name
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains(&needle)
        {
            found_routes.add(route_name.clone(), route.clone(), 0);
        }
    }
    found_routes
}

/// An option's value as a string, or `None` for null.
fn optional_text(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| text(value))
}

impl CommandHandler for RouterDebugCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:router",
            Some("Display current routes for an application"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let formats = Self::get_available_format_options().join("\", \"");
        command.set_definition_items(vec![
            InputArgument::new(
                "name",
                Some(OPTIONAL),
                "A route name",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "show-controllers",
                Shortcut::None,
                Some(VALUE_NONE),
                "Show assigned controllers in overview",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "show-aliases",
                Shortcut::None,
                Some(VALUE_NONE),
                "Show aliases in overview",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!("The output format (\"{formats}\")"),
                Value::from("txt"),
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "raw",
                Shortcut::None,
                Some(VALUE_NONE),
                "To output raw route(s)",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "sort",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!(
                    "Sort routes by the given column (\"{}\")",
                    SORT_COLUMNS.join("\", \"")
                ),
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "method",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Filter by HTTP method",
                Value::from(""),
                SuggestedValues::list(["GET", "POST", "PUT", "DELETE", "PATCH"]),
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> displays the configured routes:\n",
            "\n",
            "  <info>%command.invocation%</info>\n",
            "\n",
            "The <info>--format</info> option specifies the format of the command output:\n",
            "\n",
            "  <info>%command.invocation% --format=json</info>\n",
            "\n",
            "The <info>--sort</info> option sorts the routes by the given column:\n",
            "\n",
            "  <info>%command.invocation% --sort=path</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let name = input.get_argument("name")?;
        let method = text(&input.get_option("method")?).to_ascii_uppercase();
        let format = text(&input.get_option("format")?);
        let raw_text = input.get_option("raw")?.is_truthy();
        let show_controllers = input.get_option("show-controllers")?.is_truthy();
        let show_aliases = input.get_option("show-aliases")?.is_truthy();
        let sort = optional_text(&input.get_option("sort")?);
        let interactive = input.is_interactive();
        let mut io = SymfonyStyle::new(input, output)?;
        let mut helper = DescriptorHelper::new(self.file_link_formatter.clone());
        let routes = self.route_collection()?;

        let collection_options = DescribeOptions {
            format: &format,
            raw_text,
            show_controllers,
            show_aliases,
            method: &method,
            sort: sort.as_deref(),
            ..DescribeOptions::default()
        };

        // `if ($name)`
        if name.is_truthy() {
            let mut name = text(&name);
            let mut route = routes.get(name.as_bytes()).ok().flatten().cloned();
            let matching_routes = find_route_name_containing(&name, &routes, &method);

            if !interactive && route.is_none() && matching_routes.len() > 1 {
                let found = find_route_containing(&name, &routes);
                helper.describe(
                    &mut DescriptorOutput::Style(&mut io),
                    Describable::RouteCollection(&found),
                    &collection_options,
                )?;

                return Ok(0);
            }

            if route.is_none() && !matching_routes.is_empty() {
                let default = if matching_routes.len() == 1 {
                    Value::from(matching_routes[0].as_str())
                } else {
                    Value::Null
                };
                let choices =
                    PhpArray::list(matching_routes.iter().map(|n| Value::from(n.as_str())));
                name = text(&io.choice(
                    "Select one of the matching routes",
                    choices,
                    default,
                    false,
                )?);
                route = routes.get(name.as_bytes()).ok().flatten().cloned();
            }

            let Some(route) = route else {
                return Err(ConsoleError::InvalidArgument(format!(
                    "The route \"{name}\" does not exist."
                )));
            };

            helper.describe(
                &mut DescriptorOutput::Style(&mut io),
                Describable::Route(&route),
                &DescribeOptions {
                    format: &format,
                    raw_text,
                    name: Some(&name),
                    ..DescribeOptions::default()
                },
            )?;
        } else {
            helper.describe(
                &mut DescriptorOutput::Style(&mut io),
                Describable::RouteCollection(&routes),
                &collection_options,
            )?;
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
            let names: Vec<Value> = self
                .route_collection()?
                .all()
                .into_iter()
                .map(|(name, _)| Value::String(name.clone()))
                .collect();
            suggestions.suggest_values(&names);

            return Ok(());
        }

        if input.must_suggest_option_values_for("format") {
            let formats: Vec<Value> = Self::get_available_format_options()
                .iter()
                .map(|f| Value::from(f.as_str()))
                .collect();
            suggestions.suggest_values(&formats);
        }

        if input.must_suggest_option_values_for("sort") {
            let columns: Vec<Value> = SORT_COLUMNS.iter().map(|c| Value::from(*c)).collect();
            suggestions.suggest_values(&columns);
        }
        Ok(())
    }
}

/// The `?FileLinkFormatter` a constructor argument (#2) of `class` holds,
/// or PHP's `TypeError`.
pub(super) fn file_link_formatter(
    class: &str,
    value: Option<&Value>,
) -> Result<Option<FileLinkFormatter>> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_object()
            .and_then(|o| o.downcast_ref::<FileLinkFormatterObject>())
            .map(|formatter| Some(formatter.0.clone()))
            .ok_or_else(|| {
                ConsoleError::Thrown(Thrown::new(
                    "TypeError",
                    format!(
                        "{class}::__construct(): Argument #2 ($fileLinkFormatter) must be of type ?Symfony\\Component\\ErrorHandler\\ErrorRenderer\\FileLinkFormatter, {} given",
                        value.value_name()
                    ),
                    0,
                ))
            }),
    }
}

/// The constructor of `RouterDebugCommand` for a container's class
/// registry: `new RouterDebugCommand($router, $fileLinkFormatter)`, the
/// command as a PHP object. The metadata the registry already has
/// (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let command = (|| {
                let router = argument(arguments, 0, "router").unwrap_or_default();
                if !router
                    .as_object()
                    .is_some_and(|o| o.instance_of(ROUTER_INTERFACE))
                {
                    return Err(ConsoleError::Thrown(Thrown::new(
                        "TypeError",
                        format!(
                            "{CLASS}::__construct(): Argument #1 ($router) must be of type {ROUTER_INTERFACE}, {} given",
                            router.value_name()
                        ),
                        0,
                    )));
                }
                let formatter =
                    file_link_formatter(CLASS, argument(arguments, 1, "fileLinkFormatter").as_ref())?;
                RouterDebugCommand::command(router, formatter)
            })()
            .map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
