//! Port of Symfony\Bundle\FrameworkBundle\EventListener\ConsoleProfilerListener.php:
//! collects and saves the profile of a command run with `--profile` (its
//! [`CliRequest`] on the request stack), with its sub-commands' profiles
//! as children.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle EventListener/ConsoleProfilerListener.php

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_console::application::SharedCommand;
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_console::event::console_error_event::ConsoleErrorEvent;
use symfony_console::event::console_event::ConsoleEvent;
use symfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use symfony_console::output::output::OutputInterface;
use symfony_console::output::shared_output::SharedOutput;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::console::cli_request::{self, CliRequest};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::Profiler;
use symfony_http_kernel::profiler::profile::ProfileRef;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_stopwatch::Stopwatch;

/// `ConsoleProfilerListener::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\EventListener\\ConsoleProfilerListener";

/// What the listener keeps between events.
#[derive(Default)]
struct State {
    /// `$errors`: by command (PHP: a `\WeakMap`).
    errors: Vec<(SharedCommand, Throwable)>,
    /// `$profiles`, with `$parents`: by request, in order.
    profiles: Vec<(RequestHandle, ProfileRef, Option<RequestHandle>)>,
}

/// What makes the profiler of a lazy `$profiler` (`.lazy_profiler`) when
/// the listener first uses it.
pub type ProfilerFactory = Box<dyn Fn() -> Result<Arc<Mutex<Profiler>>, Throwable> + Send + Sync>;

/// `?UrlGeneratorInterface $urlGenerator`.
pub type UrlGenerator = Arc<dyn UrlGeneratorInterface + Send + Sync>;

/// `ConsoleProfilerListener` (`@final`).
pub struct ConsoleProfilerListener {
    profiler: OnceLock<Arc<Mutex<Profiler>>>,
    profiler_factory: ProfilerFactory,
    request_stack: RequestStack,
    stopwatch: Arc<Stopwatch>,
    cli_mode: bool,
    url_generator: Option<UrlGenerator>,
    state: Mutex<State>,
}

impl std::fmt::Debug for ConsoleProfilerListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConsoleProfilerListener")
            .field("cli_mode", &self.cli_mode)
            .finish_non_exhaustive()
    }
}

impl ConsoleProfilerListener {
    /// `new ConsoleProfilerListener($profiler, $requestStack, $stopwatch,
    /// $cliMode)`; see [`Self::with_url_generator`].
    pub fn new(
        profiler: Arc<Mutex<Profiler>>,
        request_stack: RequestStack,
        stopwatch: Arc<Stopwatch>,
        cli_mode: bool,
    ) -> Self {
        Self {
            profiler: OnceLock::from(Arc::clone(&profiler)),
            profiler_factory: Box::new(move || Ok(Arc::clone(&profiler))),
            request_stack,
            stopwatch,
            cli_mode,
            url_generator: None,
            state: Mutex::new(State::default()),
        }
    }

    /// [`Self::new`] with a lazy `$profiler`: `factory` makes it at the
    /// first use, as PHP's lazy `.lazy_profiler` service does (the profiler
    /// depends on the event dispatcher, which holds this listener).
    pub fn with_lazy_profiler(
        factory: ProfilerFactory,
        request_stack: RequestStack,
        stopwatch: Arc<Stopwatch>,
        cli_mode: bool,
    ) -> Self {
        Self {
            profiler: OnceLock::new(),
            profiler_factory: factory,
            request_stack,
            stopwatch,
            cli_mode,
            url_generator: None,
            state: Mutex::new(State::default()),
        }
    }

    /// The constructor's `$urlGenerator`: a verbose run writes the link to
    /// each saved profile.
    #[must_use]
    pub fn with_url_generator(mut self, url_generator: Option<UrlGenerator>) -> Self {
        self.url_generator = url_generator;
        self
    }

    /// `See profile <href=%s>%s</>`, to the error output of a verbose
    /// `ConsoleOutputInterface`.
    fn write_link(&self, event: &mut ConsoleTerminateEvent, token: &str) -> Result<(), Throwable> {
        let Some(url_generator) = &self.url_generator else {
            return Ok(());
        };
        if !event.output().has_error_output() || !event.output().is_verbose() {
            return Ok(());
        }
        let url = url_generator
            .generate(
                b"_profiler",
                php_array!["token" => token],
                ReferenceType::AbsoluteUrl,
            )
            .map_err(|e| Arc::new(e) as Throwable)?;
        let line = format!("See profile <href={}>{token}</>", url.to_string_lossy());
        let written = if let Some(output) = event.shared_output() {
            SharedOutput::error_output_of(output).with(|output| output.writeln(&line))
        } else if let Some(output) = event.get_output().get_error_output() {
            output.writeln(&line)
        } else {
            return Ok(());
        };
        written.map_err(|e| Arc::new(e) as Throwable)
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                "console.command",
                Subscription::Prioritized("initialize", 4096),
            ),
            ("console.error", Subscription::Prioritized("catch", -2048)),
            (
                "console.terminate",
                Subscription::Prioritized("profile", -4096),
            ),
        ]
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn profiler(&self) -> Result<MutexGuard<'_, Profiler>, Throwable> {
        let profiler = if let Some(profiler) = self.profiler.get() {
            profiler
        } else {
            let profiler = (self.profiler_factory)()?;
            self.profiler.get_or_init(|| profiler)
        };
        Ok(profiler.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The current request when it is the `CliRequest` of the event's
    /// command.
    fn current_cli_request(&self, event: &ConsoleEvent) -> Option<Arc<CliRequest>> {
        let request = self.request_stack.get_current_request()?;
        let cli = cli_request::of(&request)?;
        let command = event.get_command()?;
        cli.command.shared().ptr_eq(command).then_some(cli)
    }

    /// `initialize($event)`.
    ///
    /// # Errors
    ///
    /// What reading the `profile` option throws.
    pub fn initialize(
        &self,
        event: &mut ConsoleCommandEvent,
    ) -> symfony_console::exception::Result<()> {
        if !self.cli_mode {
            return Ok(());
        }

        let input = event.input();
        if !input.has_option("profile") || !input.get_option("profile")?.is_truthy() {
            return Ok(());
        }

        let Some(request) = self.current_cli_request(event) else {
            return Ok(());
        };

        let token = symfony_http_kernel::profiler::profiler::token().map_err(|e| {
            symfony_console::exception::ConsoleError::Thrown(
                symfony_http_kernel::exception::to_thrown(&*e),
            )
        })?;
        request.request().with_mut(|r| {
            r.attributes_mut()
                .set("_stopwatch_token", Value::from(token.as_str()));
        });
        let _ = self.stopwatch.open_section(None);
        Ok(())
    }

    /// `catch($event)`.
    pub fn catch(&self, event: &ConsoleErrorEvent) {
        let Some(command) = event.get_command().filter(|_| self.cli_mode) else {
            return;
        };

        let error: Throwable = Arc::new(event.get_error().clone());
        let errors = &mut self.state().errors;
        errors.retain(|(c, _)| !c.ptr_eq(command));
        errors.push((command.clone(), error));
    }

    /// `profile($event)`.
    ///
    /// # Errors
    ///
    /// What collecting or saving the profile throws.
    pub fn profile(&self, event: &mut ConsoleTerminateEvent) -> Result<(), Throwable> {
        let error = event.get_command().and_then(|command| {
            let errors = &mut self.state().errors;
            let at = errors.iter().position(|(c, _)| c.ptr_eq(command))?;
            Some(errors.swap_remove(at).1)
        });

        if !self.cli_mode {
            return Ok(());
        }

        let input = event.input();
        if !input.has_option("profile")
            || !input
                .get_option("profile")
                .map_err(|e| Arc::new(e) as Throwable)?
                .is_truthy()
        {
            return Ok(());
        }

        let Some(request) = self.current_cli_request(event) else {
            return Ok(());
        };

        if !self.profiler()?.is_enabled() {
            return Ok(());
        }

        let section_id = request.request().with(|r| {
            r.attributes()
                .has("_stopwatch_token")
                .then(|| r.attributes().get("_stopwatch_token", Value::Null))
        });
        if let Some(section_id) = section_id.and_then(|id| id.to_php_string()) {
            // we must close the section before saving the profile to allow late collect
            let _ = self.stopwatch.stop_section(&section_id.to_string_lossy());
        }

        let exit_code = event.get_exit_code();
        let interrupting_signal = event.get_interrupting_signal();
        {
            let mut trace = request.command.trace();
            trace.exit_code = Some(exit_code);
            trace.interrupted_by_signal = interrupting_signal;

            if trace.input.is_none() {
                // the command was stopped before it could run and record what it was given
                let input = event.input();
                trace.input = Some(input.to_php_string());
                trace.arguments = Some(input.get_arguments());
                trace.options = Some(input.get_options());
                trace.output_verbosity = Some(event.get_output().get_verbosity());
            }
        }

        let mut response = request
            .get_response()
            .map_err(|e| Arc::new(e) as Throwable)?;
        let Some(profile) =
            self.profiler()?
                .collect(request.request(), &mut response, error.as_ref())?
        else {
            return Ok(());
        };
        let parent = self.request_stack.get_parent_request();
        let has_parent = parent.is_some();
        self.state()
            .profiles
            .push((request.request().clone(), profile, parent));

        if has_parent {
            // do not save on sub commands
            return Ok(());
        }

        let profiles = std::mem::take(&mut self.state().profiles);
        // attach children to parents
        for (_, profile, parent) in &profiles {
            if let Some(parent) = parent
                && let Some((_, parent_profile, _)) =
                    profiles.iter().find(|(request, _, _)| request.same(parent))
            {
                parent_profile.add_child(profile);
            }
        }

        // save profiles
        for (_, profile, _) in &profiles {
            self.profiler()?.save_profile(profile)?;
            self.write_link(event, &profile.get_token())?;
        }

        Ok(())
    }
}

/// A `TypeError` for an event of the wrong class.
fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    Box::new(symfony_console::exception::ConsoleError::Thrown(
        php2rs_compatibility_tools::value::value::Thrown::new(
            "TypeError",
            format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"),
            0,
        ),
    ))
}

impl Callable for ConsoleProfilerListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "initialize" => {
                let Some(event) = event.downcast_mut::<ConsoleCommandEvent>() else {
                    return Err(type_error(
                        method,
                        "Symfony\\Component\\Console\\Event\\ConsoleCommandEvent",
                    ));
                };
                self.initialize(event).map_err(|e| Box::new(e) as _)
            }
            "catch" => {
                let Some(event) = event.downcast_mut::<ConsoleErrorEvent>() else {
                    return Err(type_error(
                        method,
                        "Symfony\\Component\\Console\\Event\\ConsoleErrorEvent",
                    ));
                };
                self.catch(event);
                Ok(())
            }
            "profile" => {
                let Some(event) = event.downcast_mut::<ConsoleTerminateEvent>() else {
                    return Err(type_error(
                        method,
                        "Symfony\\Component\\Console\\Event\\ConsoleTerminateEvent",
                    ));
                };
                self.profile(event).map_err(|e| {
                    Box::new(symfony_console::exception::ConsoleError::Thrown(
                        symfony_http_kernel::exception::to_thrown(&*e),
                    )) as _
                })
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ConsoleProfilerListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
