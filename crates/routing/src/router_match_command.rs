//! Port of Symfony\Component\Routing\Command\RouterMatchCommand.php:
//! `router:match`, which shows which routes match a path and why the
//! others do not.
//!
//! The router is a `RouterInterface` object: its `getContext()` is a
//! request context object, changed in place by the `--method`,
//! `--scheme` and `--host` options as PHP's is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Command/RouterMatchCommand.php

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, REQUIRED};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::bundle_support::service::{add_class, argument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind, to_thrown};
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_object;

use crate::request_context_object::RequestContextObject;
use crate::route_collection::{RouteCollection, RouteCollectionObject};
use crate::traceable_url_matcher::{ROUTE_ALMOST_MATCHES, ROUTE_MATCHES, TraceableUrlMatcher};
use crate::url_matcher::ExpressionLanguageProviderObject;

/// `RouterMatchCommand::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Command\\RouterMatchCommand";

/// `Symfony\Component\Routing\RouterInterface`.
const ROUTER_INTERFACE: &str = "Symfony\\Component\\Routing\\RouterInterface";

/// `final class RouterMatchCommand extends Command`.
pub struct RouterMatchCommand {
    router: Value,
    expression_language_providers: Value,
}

impl RouterMatchCommand {
    /// `new RouterMatchCommand($router, $expressionLanguageProviders = [])`:
    /// the router is a `RouterInterface` object, the providers are an array
    /// or an iterator of a container of
    /// [`ExpressionLanguageProviderObject`]s.
    pub fn command(router: Value, expression_language_providers: Value) -> Result<Command> {
        Command::with_handler(
            Self {
                router,
                expression_language_providers,
            },
            None,
        )
    }

    /// `foreach ($this->expressionLanguageProviders as $provider)`.
    fn providers(&self) -> Result<Vec<Value>> {
        let providers = &self.expression_language_providers;
        if let Some(generator) = downcast::<RewindableGenerator>(providers) {
            return generator
                .get_iterator()
                .map(|entry| {
                    entry
                        .map(|(_, provider)| provider)
                        .map_err(|e| ConsoleError::Thrown(to_thrown(e)))
                })
                .collect();
        }
        Ok(providers
            .as_array()
            .into_iter()
            .flat_map(PhpArray::values)
            .cloned()
            .collect())
    }

    /// `$this->router->getRouteCollection()`.
    fn route_collection(&self) -> Result<RouteCollection> {
        let collection = call_method(&self.router, "getRouteCollection", &[])?;
        RouteCollectionObject::of(&collection)
            .map(|collection| collection.lock().clone())
            .ok_or_else(|| {
                return_type_error(
                    "getRouteCollection",
                    "Symfony\\Component\\Routing\\RouteCollection",
                    &collection,
                )
            })
    }

    /// `$this->router->getContext()`.
    fn context(&self) -> Result<std::sync::Arc<RequestContextObject>> {
        let context = call_method(&self.router, "getContext", &[])?;
        RequestContextObject::of(&context).ok_or_else(|| {
            return_type_error(
                "getContext",
                "Symfony\\Component\\Routing\\RequestContext",
                &context,
            )
        })
    }
}

/// PHP's `\TypeError` for a router method's return value.
fn return_type_error(method: &str, class: &str, value: &Value) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        "TypeError",
        format!(
            "{ROUTER_INTERFACE}::{method}(): Return value must be of type {class}, {} returned",
            value.value_name()
        ),
        0,
    ))
}

/// `lcfirst($string)`.
fn lcfirst(string: &str) -> String {
    let mut chars = string.chars();
    match chars.next() {
        Some(first) if first.is_ascii() => {
            format!("{}{}", first.to_ascii_lowercase(), chars.as_str())
        }
        Some(first) => format!("{first}{}", chars.as_str()),
        None => String::new(),
    }
}

impl CommandHandler for RouterMatchCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "router:match",
            Some("Help debug routes by simulating a path info match"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(vec![
            InputArgument::new(
                "path_info",
                Some(REQUIRED),
                "A path info",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "method",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Set the HTTP method",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "scheme",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Set the URI scheme (usually http or https)",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "host",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Set the URI host",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> shows which routes match a given request and which don't and for what reason:\n",
            "\n",
            "  <info>%command.invocation% /foo</info>\n",
            "\n",
            "or\n",
            "\n",
            "  <info>%command.invocation% /foo --method POST --scheme https --host symfony.com --verbose</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let context = self.context()?;
        let method = input.get_option("method")?;
        let scheme = input.get_option("scheme")?;
        let host = input.get_option("host")?;
        context.with_mut(|context| {
            if !method.is_null() {
                context.set_method(text(&method));
            }
            if !scheme.is_null() {
                context.set_scheme(text(&scheme));
            }
            if !host.is_null() {
                context.set_host(text(&host));
            }
        });

        let mut matcher = TraceableUrlMatcher::new(self.route_collection()?, context.get());
        for provider in self.providers()? {
            let provider = ExpressionLanguageProviderObject::of(&provider).ok_or_else(|| {
                ConsoleError::Thrown(Thrown::new(
                    "TypeError",
                    format!(
                        "Symfony\\Component\\Routing\\Matcher\\UrlMatcher::addExpressionLanguageProvider(): Argument #1 ($provider) must be of type Symfony\\Component\\ExpressionLanguage\\ExpressionFunctionProviderInterface, {} given",
                        provider.debug_type()
                    ),
                    0,
                ))
            })?;
            matcher.add_expression_language_provider(provider);
        }

        let path_info = text(&input.get_argument("path_info")?);
        let traces = matcher.get_traces(path_info.as_bytes()).map_err(|e| {
            ConsoleError::Thrown(Thrown::new(e.class().name(), e.message().clone(), 0))
        })?;
        let verbose = input.get_option("verbose")?.is_truthy();

        SymfonyStyle::new(input, output)?.new_line(1)?;

        let mut found = false;
        for trace in traces {
            let name = trace
                .name
                .as_ref()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            if trace.level == ROUTE_ALMOST_MATCHES {
                SymfonyStyle::new(input, output)?.text(&[&format!(
                    "Route <info>\"{name}\"</> almost matches but {}",
                    lcfirst(&trace.log)
                )])?;
            } else if trace.level == ROUTE_MATCHES {
                SymfonyStyle::new(input, output)?
                    .success(&[&format!("Route \"{name}\" matches")])?;

                let application = command.get_application().cloned().ok_or_else(|| {
                    ConsoleError::Thrown(Thrown::new(
                        "Error",
                        "Call to a member function find() on null",
                        0,
                    ))
                })?;
                let router_debug_command = application.application().find("debug:router")?;
                let mut arguments = PhpArray::new();
                arguments.insert("name", Value::from(name.as_str()));
                let mut debug_input = Input::array(arguments, None)?;
                router_debug_command.lock().run(&mut debug_input, output)?;

                found = true;
            } else if verbose {
                SymfonyStyle::new(input, output)?
                    .text(&[&format!("Route \"{name}\" does not match: {}", trace.log)])?;
            }
        }

        if !found {
            SymfonyStyle::new(input, output)?.error(&[&format!(
                "None of the routes match the path \"{path_info}\""
            )])?;

            return Ok(1);
        }

        Ok(0)
    }
}

/// `$value->$method()`.
fn call_method(value: &Value, method: &str, arguments: &[Value]) -> Result<Value> {
    service_object::call_method(value, method, arguments)
        .map_err(|e| ConsoleError::Thrown(to_thrown(e)))
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// The constructor of the command for a container's class registry.
pub(crate) fn register_classes(registry: &mut ClassRegistry) {
    add_class(registry, CLASS, &[], |arguments| {
        let command = RouterMatchCommand::command(
            argument(arguments, 0, "router"),
            argument(arguments, 1, "expressionLanguageProviders"),
        )
        .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
        Ok(SharedCommand::new(command).to_value())
    });
}
