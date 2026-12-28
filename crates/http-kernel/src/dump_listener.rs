//! Port of Symfony\Component\HttpKernel\EventListener\DumpListener.php:
//! configures the `dump()` handler of symfony/var-dumper.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/DumpListener.php
//!
//! The `Connection` argument (var-dumper's dump server) is not ported:
//! var-dumper has no `Server\Connection`, so the dumper always dumps.
//! `getSubscribedEvents()`'s `class_exists(ConsoleEvents::class)` is
//! true: symfony/console is a dependency of this crate.

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface;
use symfony_var_dumper::dumper::abstract_dumper::DataDumperInterface;
use symfony_var_dumper::var_dumper;

/// `Symfony\Component\HttpKernel\EventListener\DumpListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\DumpListener";

/// A shared `ClonerInterface`.
pub type SharedCloner = Arc<Mutex<dyn ClonerInterface + Send>>;

/// A shared `DataDumperInterface`.
pub type SharedDumper = Arc<Mutex<dyn DataDumperInterface + Send>>;

/// `DumpListener`.
#[derive(Clone)]
pub struct DumpListener {
    cloner: SharedCloner,
    dumper: SharedDumper,
    profiler_dumper: Option<SharedDumper>,
}

impl std::fmt::Debug for DumpListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DumpListener")
            .field("profiler_dumper", &self.profiler_dumper.is_some())
            .finish_non_exhaustive()
    }
}

impl DumpListener {
    /// `new DumpListener($cloner, $dumper, null, $profilerDumper)`: the
    /// profiler dumper is used when CLI profiling is on (`--profile`).
    pub fn new(
        cloner: SharedCloner,
        dumper: SharedDumper,
        profiler_dumper: Option<SharedDumper>,
    ) -> Self {
        Self {
            cloner,
            dumper,
            profiler_dumper,
        }
    }

    /// `configure($event)`: sets the `dump()` handler.
    pub fn configure(&self, event: Option<&mut ConsoleCommandEvent>) {
        let profile = event.is_some_and(|event| {
            let input = event.get_input();
            input.has_option("profile")
                && input
                    .get_option("profile")
                    .is_ok_and(|value| value.is_truthy())
        });

        let cloner = Arc::clone(&self.cloner);
        let dumper = match (&self.profiler_dumper, profile) {
            (Some(profiler_dumper), true) => Arc::clone(profiler_dumper),
            _ => Arc::clone(&self.dumper),
        };

        var_dumper::set_handler(Some(Arc::new(move |var, label| {
            let mut data = cloner
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone_var(var);
            if let Some(label) = label {
                let mut context = PhpArray::new();
                context.insert("label", Value::from(label));
                data = data.with_context(context);
            }
            dumper
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .dump(&data, false)?;
            Ok(Value::Null)
        })));
    }

    /// `getSubscribedEvents()`: early, to have a working `dump()` as soon
    /// as possible.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            symfony_console::console_events::COMMAND,
            Subscription::Prioritized("configure", 1024),
        )]
    }
}

impl Callable for DumpListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "configure" => match event.downcast_mut::<ConsoleCommandEvent>() {
                Some(event) => {
                    self.configure(Some(event));
                    Ok(())
                }
                None => Err(Box::new(
                    crate::exception::PhpException::new(
                        crate::exception::PhpClass::TypeError,
                        format!(
                            "{CLASS}::configure(): Argument #1 ($event) must be of type ?{}",
                            ConsoleCommandEvent::CLASS
                        ),
                    )
                    .throwable(),
                )),
            },
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for DumpListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
