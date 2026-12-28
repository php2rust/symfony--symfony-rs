//! Port of Symfony\Component\EventDispatcher\DependencyInjection\AddEventAliasesPass.php:
//! lets bundles extend the list of event aliases, hot-path events and
//! no-preload events.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/event-dispatcher DependencyInjection/AddEventAliasesPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::{array_merge, array_unique_values, as_array_argument};

/// `AddEventAliasesPass`.
#[derive(Debug, Clone, Default)]
pub struct AddEventAliasesPass {
    event_aliases: PhpArray,
    hot_path_events: PhpArray,
    no_preload_events: PhpArray,
}

impl AddEventAliasesPass {
    /// `AddEventAliasesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\EventDispatcher\\DependencyInjection\\AddEventAliasesPass";

    /// `new AddEventAliasesPass($eventAliases, $hotPathEvents,
    /// $noPreloadEvents)`: event classes to their names, and two lists
    /// of event names.
    pub fn new(
        event_aliases: PhpArray,
        hot_path_events: PhpArray,
        no_preload_events: PhpArray,
    ) -> Self {
        Self {
            event_aliases,
            hot_path_events,
            no_preload_events,
        }
    }

    /// Merges `parameter` with `own` the way `process()` does for the
    /// two event lists.
    fn merge_list(container: &mut ContainerBuilder, parameter: &str, own: &PhpArray) -> Result<()> {
        if own.is_empty() {
            return Ok(());
        }
        let events = if container.has_parameter(parameter) {
            container.get_parameter(parameter)?
        } else {
            Value::Array(PhpArray::new())
        };
        let events = as_array_argument(&events, "array_merge", 1)?;
        let merged = array_unique_values(&array_merge(&events, own))?;
        container.set_parameter(parameter, Value::Array(merged))
    }
}

impl CompilerPassInterface for AddEventAliasesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !self.event_aliases.is_empty() {
            let aliases = if container.has_parameter("event_dispatcher.event_aliases") {
                container.get_parameter("event_dispatcher.event_aliases")?
            } else {
                Value::Array(PhpArray::new())
            };
            let aliases = as_array_argument(&aliases, "array_merge", 1)?;
            container.set_parameter(
                "event_dispatcher.event_aliases",
                Value::Array(array_merge(&aliases, &self.event_aliases)),
            )?;
        }

        Self::merge_list(
            container,
            "event_dispatcher.hot_path_events",
            &self.hot_path_events,
        )?;
        Self::merge_list(
            container,
            "event_dispatcher.no_preload_events",
            &self.no_preload_events,
        )
    }
}
