//! Port of Symfony\Component\Cache\Command\CachePoolInvalidateTagsCommand.php:
//! `cache:pool:invalidate-tags`, which invalidates cache tags on all or
//! some taggable pools.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Command/CachePoolInvalidateTagsCommand.php

use std::sync::Arc;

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
use symfony_console::input::input_argument::{IS_ARRAY, REQUIRED};
use symfony_console::input::input_option::{Shortcut, VALUE_IS_ARRAY, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_kernel::services::arc_of;

use super::{argument, call_method, constructor_error, di_error, instance_of, strings};

/// `CachePoolInvalidateTagsCommand::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Command\\CachePoolInvalidateTagsCommand";

/// `Symfony\Contracts\Cache\TagAwareCacheInterface`.
const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";

/// `ServiceNotFoundException`, which the locator throws for an unknown
/// pool.
const SERVICE_NOT_FOUND: &str =
    "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException";

/// `final class CachePoolInvalidateTagsCommand extends Command`.
pub struct CachePoolInvalidateTagsCommand {
    pools: Arc<ServiceLocator>,
    pool_names: Vec<String>,
}

impl CachePoolInvalidateTagsCommand {
    /// `new CachePoolInvalidateTagsCommand($pools)`: the pool names are
    /// `array_keys($pools->getProvidedServices())`.
    pub fn command(pools: Arc<ServiceLocator>) -> Result<Command> {
        let pool_names = pools
            .get_provided_services()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        Command::with_handler(Self { pools, pool_names }, None)
    }
}

impl CommandHandler for CachePoolInvalidateTagsCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "cache:pool:invalidate-tags",
            Some("Invalidate cache tags for all or a specific pool"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_argument(
            "tags",
            Some(IS_ARRAY | REQUIRED),
            "The tags to invalidate",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.add_option(
            "pool",
            Shortcut::One("p"),
            Some(VALUE_REQUIRED | VALUE_IS_ARRAY),
            "The pools to invalidate on",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command invalidates tags from taggable pools. By default, all pools\n",
            "have the passed tags invalidated. Pass <info>--pool=my_pool</info> to invalidate tags on a specific pool.\n",
            "\n",
            "  %command.invocation% tag1 tag2\n",
            "  %command.invocation% tag1 tag2 --pool=cache2 --pool=cache1",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut io = SymfonyStyle::new(input, output)?;
        let pool_option = input.get_option("pool")?;
        let pools = if pool_option.is_truthy() {
            strings(&pool_option)
        } else {
            self.pool_names.clone()
        };
        let tags = input.get_argument("tags")?;
        let tag_list = strings(&tags).join(", ");
        let mut errors = false;

        for name in &pools {
            io.comment(&[&format!(
                "Invalidating tag(s): <info>{tag_list}</info> from pool <comment>{name}</comment>."
            )])?;

            let pool = match self.pools.get(name) {
                Ok(pool) => pool,
                Err(e) if e.class() == SERVICE_NOT_FOUND => {
                    io.error(&[&format!("Pool \"{name}\" not found.")])?;
                    errors = true;

                    continue;
                }
                Err(e) => return Err(di_error(&e)),
            };

            if !instance_of(&pool, TAG_AWARE_CACHE_INTERFACE) {
                io.error(&[&format!("Pool \"{name}\" is not taggable.")])?;
                errors = true;

                continue;
            }

            if !call_method(&pool, "invalidateTags", std::slice::from_ref(&tags))?.is_truthy() {
                io.error(&[&format!(
                    "Cache tag(s) \"{tag_list}\" could not be invalidated for pool \"{name}\"."
                )])?;
                errors = true;
            }
        }

        if errors {
            io.error(&["Done but with errors."])?;

            return Ok(1);
        }

        io.success(&["Successfully invalidated cache tags."])?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("pool") {
            let values: Vec<Value> = self
                .pool_names
                .iter()
                .map(|n| Value::from(n.as_str()))
                .collect();
            suggestions.suggest_values(&values);
        }
        Ok(())
    }
}

/// The constructor of `CachePoolInvalidateTagsCommand` for a container's
/// class registry: `new CachePoolInvalidateTagsCommand($pools)` over a
/// service locator, the command as a PHP object. The metadata the
/// registry already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let pools = argument(arguments, 0, "pools").unwrap_or_default();
            let command = match arc_of::<ServiceLocator>(&pools) {
                Some(locator) => CachePoolInvalidateTagsCommand::command(locator),
                None => Err(ConsoleError::Thrown(Thrown::new(
                    "TypeError",
                    format!(
                        "{CLASS}::__construct(): Argument #1 ($pools) must be of type Symfony\\Contracts\\Service\\ServiceProviderInterface, {} given",
                        pools.value_name()
                    ),
                    0,
                ))),
            }
            .map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
