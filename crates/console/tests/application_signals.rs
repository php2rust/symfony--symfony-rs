//! `ApplicationTest`'s tests of signals and alarms, with upstream's names
//! and assertions, on this port's pcntl emulation
//! (`php2rs_rustfony_console::pcntl`).
//!
//! The fixture commands (`BaseSignableCommand` and its subclasses,
//! `TerminatableWithEventCommand`) keep their public properties in a
//! shared [`Props`], which a listener reaches through
//! `$event->getCommand()` (`SharedCommand::properties()`). PHPUnit's
//! `addSubscriber()` of a subscriber is `addListener()` for each of the
//! events it subscribes to. `$application->run(new ArrayInput(...))`
//! writes to a `BufferedOutput` instead of the process's standard output.
//! An assertion a fixture makes while it runs is recorded and asserted
//! after the run. `TerminatableWithEventCommand` writes to its
//! `$this->output` from the signal handlers: the command holds the output
//! while it runs, so it writes their lines once `posix_kill()` returns,
//! which is where PHP runs the handlers.
//!
//! Upstream: symfony/console Tests/ApplicationTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::{Application, CommandFactory, SharedCommand};
use php2rs_rustfony_console::attribute::as_command::AsCommand;
use php2rs_rustfony_console::command::command::{Code, Command, CommandHandler};
use php2rs_rustfony_console::command::invokable_command::Function;
use php2rs_rustfony_console::command::signalable_command_interface::{
    SIGNALABLE_COMMAND_INTERFACE, SignalableCommandInterface,
};
use php2rs_rustfony_console::event::console_alarm_event::ConsoleAlarmEvent;
use php2rs_rustfony_console::event::console_signal_event::ConsoleSignalEvent;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::output::console_output::ConsoleOutput;
use php2rs_rustfony_console::output::output::{BufferedOutput, OutputInterface, VERBOSITY_NORMAL};
use php2rs_rustfony_console::pcntl::{
    self, SIGALRM, SIGINT, SIGQUIT, SIGTERM, SIGUSR1, SIGUSR2, SignalDisposition, posix_getpid,
    posix_kill,
};
use php2rs_rustfony_console::signal_registry::signal_registry::{SignalHandler, SignalRegistry};
use php2rs_rustfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use rstest::rstest;
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface, EventObject, Listener, Throwable,
};

type R = Result<(), ConsoleError>;

const SIGNAL_EVENT_SUBSCRIBER: &str = "Symfony\\Component\\Console\\Tests\\SignalEventSubscriber";
const ALARM_EVENT_SUBSCRIBER: &str = "Symfony\\Component\\Console\\Tests\\AlarmEventSubscriber";
const SIGNABLE_COMMAND: &str = "Symfony\\Component\\Console\\Tests\\SignableCommand";
const ALARMABLE_COMMAND: &str = "Symfony\\Component\\Console\\Tests\\AlarmableCommand";

/// `tearDown()`'s signal part.
struct TearDown;

impl Drop for TearDown {
    fn drop(&mut self) {
        // We cancel any pending alarms
        pcntl::pcntl_alarm(0);

        // We reset all signals to their default value to avoid side effects
        for signal in [SIGINT, SIGQUIT, SIGTERM, SIGUSR1, SIGUSR2, SIGALRM] {
            pcntl::pcntl_signal(signal, SignalDisposition::Default).unwrap();
        }
    }
}

/// The public properties of the fixture commands.
#[derive(Debug)]
struct Props {
    signaled: AtomicBool,
    exit_code: AtomicI64,
    signal_handlers: Mutex<Vec<&'static str>>,
    r#loop: AtomicI64,
}

impl Default for Props {
    fn default() -> Self {
        Self {
            signaled: AtomicBool::new(false),
            exit_code: AtomicI64::new(1),
            signal_handlers: Mutex::new(Vec::new()),
            r#loop: AtomicI64::new(1000),
        }
    }
}

impl Props {
    fn signaled(&self) -> bool {
        self.signaled.load(Ordering::SeqCst)
    }

    fn signal(&self, handler: &'static str) {
        self.signaled.store(true, Ordering::SeqCst);
        self.signal_handlers.lock().unwrap().push(handler);
    }

    fn signal_handlers(&self) -> Vec<&'static str> {
        self.signal_handlers.lock().unwrap().clone()
    }
}

/// Which fixture class.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// `BaseSignableCommand`.
    Base,
    /// `SignableCommand`.
    Signable,
    /// `TerminatableCommand`.
    Terminatable,
    /// `AlarmableCommand($alarmInterval)`.
    Alarmable(i64),
}

/// `BaseSignableCommand` and its subclasses.
struct SignableFixture {
    props: Arc<Props>,
    kind: Kind,
    emits_signal: bool,
    signal: i64,
}

/// The overridden `getSubscribedSignals()` and `handleSignal()`.
struct FixtureSignals {
    props: Arc<Props>,
    kind: Kind,
}

impl SignalableCommandInterface for FixtureSignals {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>, ConsoleError> {
        Ok(match self.kind {
            Kind::Base => Vec::new(),
            Kind::Signable => {
                if SignalRegistry::is_supported() {
                    vec![SIGUSR1]
                } else {
                    Vec::new()
                }
            }
            Kind::Terminatable => {
                if SignalRegistry::is_supported() {
                    vec![SIGINT]
                } else {
                    Vec::new()
                }
            }
            Kind::Alarmable(_) => vec![SIGALRM],
        })
    }

    fn handle_signal(
        &self,
        signal: i64,
        _previous_exit_code: Option<i64>,
    ) -> Result<Option<i64>, ConsoleError> {
        match self.kind {
            Kind::Alarmable(_) => {
                if SIGALRM == signal {
                    self.props.signal(ALARMABLE_COMMAND);
                }
            }
            Kind::Signable => self.props.signal(SIGNABLE_COMMAND),
            Kind::Terminatable => {
                self.props
                    .signal("Symfony\\Component\\Console\\Tests\\TerminatableCommand");
            }
            Kind::Base => {}
        }
        Ok(None)
    }
}

impl CommandHandler for SignableFixture {
    fn class(&self) -> &str {
        match self.kind {
            Kind::Base => "Symfony\\Component\\Console\\Tests\\BaseSignableCommand",
            Kind::Signable => SIGNABLE_COMMAND,
            Kind::Terminatable => "Symfony\\Component\\Console\\Tests\\TerminatableCommand",
            Kind::Alarmable(_) => ALARMABLE_COMMAND,
        }
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::new(match self.kind {
            Kind::Alarmable(_) => "alarm",
            _ => "signal",
        }))
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        (self.kind != Kind::Base).then(|| {
            Arc::new(FixtureSignals {
                props: Arc::clone(&self.props),
                kind: self.kind,
            }) as Arc<dyn SignalableCommandInterface>
        })
    }

    fn properties(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        Some(Arc::clone(&self.props) as Arc<dyn std::any::Any + Send + Sync>)
    }

    fn initialize(
        &mut self,
        command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> R {
        if let Kind::Alarmable(alarm_interval) = self.kind {
            command
                .get_application()
                .expect("an application")
                .set_alarm_interval(Some(alarm_interval))?;
        }
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        if self.emits_signal {
            posix_kill(posix_getpid(), self.signal)?;
        }

        for _ in 0..self.props.r#loop.load(Ordering::SeqCst) {
            pcntl::usleep(100)?;
            if self.props.signaled() {
                return Ok(self.props.exit_code.load(Ordering::SeqCst));
            }
        }

        Ok(0)
    }
}

/// `new $class($emitsSignal, $signal)`: the command and its properties.
fn fixture(kind: Kind, emits_signal: bool, signal: i64) -> (Command, Arc<Props>) {
    let props = Arc::new(Props::default());
    let command = Command::with_handler(
        SignableFixture {
            props: Arc::clone(&props),
            kind,
            emits_signal,
            signal,
        },
        None,
    )
    .unwrap();
    (command, props)
}

/// `new BaseSignableCommand($emitsSignal, $signal)`.
fn base_signable_command(emits_signal: bool, signal: i64) -> (Command, Arc<Props>) {
    fixture(Kind::Base, emits_signal, signal)
}

/// `new SignableCommand($emitsSignal)`.
fn signable_command(emits_signal: bool) -> (Command, Arc<Props>) {
    fixture(Kind::Signable, emits_signal, SIGUSR1)
}

/// `new AlarmableCommand($alarmInterval)`.
fn alarmable_command(alarm_interval: i64) -> (Command, Arc<Props>) {
    fixture(Kind::Alarmable(alarm_interval), false, SIGUSR1)
}

/// `createSignalableApplication($command, $dispatcher)`.
fn create_signalable_application(
    command: Command,
    dispatcher: Option<Arc<EventDispatcher>>,
) -> Application {
    let mut application = Application::default();
    application.set_auto_exit(false);
    if let Some(dispatcher) = dispatcher {
        application.set_dispatcher(dispatcher);
    }
    let name = command.get_name().unwrap().to_owned();
    let command = SharedCommand::new(command);
    let factory: Arc<CommandFactory> = Arc::new(move || Ok(command.clone()));
    application
        .add_command(SharedCommand::lazy(&name, &[], "", false, factory, Some(true)).unwrap())
        .unwrap();
    application
}

/// `$application->run(new ArrayInput([$name]))`.
fn run(application: &mut Application, name: &str) -> i64 {
    let mut input = Input::array(PhpArray::list(vec![Value::from(name)]), None).unwrap();
    let mut output = BufferedOutput::new(None, false, None);
    application.run(&mut input, &mut output).unwrap()
}

fn listener(
    f: impl Fn(&mut dyn EventObject) -> Result<(), Throwable> + Send + Sync + 'static,
) -> Listener {
    Listener::closure(move |event, _, _| f(event))
}

/// The command's properties, from the event's command.
fn props_of(command: Option<&SharedCommand>) -> Arc<Props> {
    command
        .and_then(SharedCommand::properties::<Props>)
        .expect("the fixture's properties")
}

/// `SignalEventSubscriber`, added to `dispatcher`; `extra` runs after
/// its `onSignal()` (a subclass's override).
fn signal_event_subscriber_with(
    dispatcher: &EventDispatcher,
    extra: impl Fn(&mut ConsoleSignalEvent) -> R + Send + Sync + 'static,
) -> Arc<AtomicBool> {
    let signaled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&signaled);
    dispatcher
        .add_listener(
            "console.signal",
            listener(move |event| {
                let event = event.downcast_mut::<ConsoleSignalEvent>().expect("signal");
                flag.store(true, Ordering::SeqCst);
                props_of(event.get_command()).signal(SIGNAL_EVENT_SUBSCRIBER);

                event.abort_exit();
                extra(event).map_err(|e| Box::new(e) as Throwable)
            }),
            0,
        )
        .unwrap();
    signaled
}

/// `new SignalEventSubscriber()`, added to `dispatcher`.
fn signal_event_subscriber(dispatcher: &EventDispatcher) -> Arc<AtomicBool> {
    signal_event_subscriber_with(dispatcher, |_| Ok(()))
}

/// `AlarmEventSubscriber`, added to `dispatcher`; `before` runs before
/// its `onAlarm()` (a subclass's override).
fn alarm_event_subscriber_with(
    dispatcher: &EventDispatcher,
    before: impl Fn(&mut ConsoleAlarmEvent) + Send + Sync + 'static,
) -> Arc<AtomicBool> {
    let signaled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&signaled);
    dispatcher
        .add_listener(
            ConsoleAlarmEvent::CLASS,
            listener(move |event| {
                let event = event.downcast_mut::<ConsoleAlarmEvent>().expect("alarm");
                before(event);
                flag.store(true, Ordering::SeqCst);
                props_of(event.get_command()).signal(ALARM_EVENT_SUBSCRIBER);

                event.abort_exit();
                Ok(())
            }),
            0,
        )
        .unwrap();
    signaled
}

/// `new AlarmEventSubscriber()`, added to `dispatcher`.
fn alarm_event_subscriber(dispatcher: &EventDispatcher) -> Arc<AtomicBool> {
    alarm_event_subscriber_with(dispatcher, |_| {})
}

fn is_set(flag: &AtomicBool) -> bool {
    flag.load(Ordering::SeqCst)
}

/// `$this->getHandlersForSignal($registry, $signal)`.
fn get_handlers_for_signal(registry: &SignalRegistry, signal: i64) -> Vec<SignalHandler> {
    registry.handlers_for_signal(signal)
}

#[test]
fn testSignalListenerNotCalledByDefault() {
    let _tear_down = TearDown;
    let (command, props) = signable_command(false);

    let dispatcher_called = Arc::new(AtomicBool::new(false));
    let dispatcher = EventDispatcher::new();
    let called = Arc::clone(&dispatcher_called);
    dispatcher
        .add_listener(
            "console.signal",
            listener(move |_| {
                called.store(true, Ordering::SeqCst);
                Ok(())
            }),
            0,
        )
        .unwrap();

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));

    assert_eq!(0, run(&mut application, "signal"));
    assert!(!props.signaled());
    assert!(!is_set(&dispatcher_called));
}

#[test]
fn testSignalListener() {
    let _tear_down = TearDown;
    let (command, props) = signable_command(true);

    let dispatcher_called = Arc::new(AtomicBool::new(false));
    let dispatcher = EventDispatcher::new();
    let called = Arc::clone(&dispatcher_called);
    dispatcher
        .add_listener(
            "console.signal",
            listener(move |event| {
                let event = event.downcast_mut::<ConsoleSignalEvent>().expect("signal");
                event.abort_exit();
                called.store(true, Ordering::SeqCst);
                Ok(())
            }),
            0,
        )
        .unwrap();

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));

    assert_eq!(1, run(&mut application, "signal"));
    assert!(is_set(&dispatcher_called));
    assert!(props.signaled());
}

#[test]
fn testSignalSubscriberNotCalledByDefault() {
    let _tear_down = TearDown;
    let (command, _) = base_signable_command(false, SIGUSR1);

    let dispatcher = EventDispatcher::new();
    let subscriber = signal_event_subscriber(&dispatcher);

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));

    assert_eq!(0, run(&mut application, "signal"));
    assert!(!is_set(&subscriber));
}

#[test]
fn testSignalSubscriber() {
    let _tear_down = TearDown;
    let (command, _) = base_signable_command(true, SIGUSR1);

    let dispatcher = EventDispatcher::new();
    let subscriber1 = signal_event_subscriber(&dispatcher);
    let subscriber2 = signal_event_subscriber(&dispatcher);

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));

    assert_eq!(1, run(&mut application, "signal"));
    assert!(is_set(&subscriber1));
    assert!(is_set(&subscriber2));
}

#[test]
fn testSignalDispatchWithoutEventToDispatch() {
    let _tear_down = TearDown;
    let (command, props) = signable_command(true);

    let mut application = create_signalable_application(command, None);
    application.set_signals_to_dispatch_event(&[]);

    assert_eq!(1, run(&mut application, "signal"));
    assert!(props.signaled());
}

#[test]
fn testSignalDispatchWithoutEventDispatcher() {
    let _tear_down = TearDown;
    let (command, props) = signable_command(true);

    let mut application = create_signalable_application(command, None);
    application.set_signals_to_dispatch_event(&[SIGUSR1]);

    assert_eq!(1, run(&mut application, "signal"));
    assert!(props.signaled());
}

#[test]
fn testSetSignalsToDispatchEvent() {
    let _tear_down = TearDown;
    // One command object, run by three applications.
    let props = Arc::new(Props::default());
    let command = SharedCommand::new(
        Command::with_handler(
            SignableFixture {
                props: Arc::clone(&props),
                kind: Kind::Base,
                emits_signal: true,
                signal: SIGUSR1,
            },
            None,
        )
        .unwrap(),
    );
    let application_for = |dispatcher: &Arc<EventDispatcher>| {
        let mut application = Application::default();
        application.set_auto_exit(false);
        application.set_dispatcher(Arc::clone(dispatcher) as _);
        let command = command.clone();
        let factory: Arc<CommandFactory> = Arc::new(move || Ok(command.clone()));
        application
            .add_command(
                SharedCommand::lazy("signal", &[], "", false, factory, Some(true)).unwrap(),
            )
            .unwrap();
        application
    };

    let dispatcher = EventDispatcher::new();
    let subscriber = signal_event_subscriber(&dispatcher);
    let dispatcher = Arc::new(dispatcher);

    // Since there is no signal handler, and by default PHP will stop even
    // on SIGUSR1, we need to register a blank handler to avoid the process
    // being stopped.
    let blank_handler_signaled = Arc::new(AtomicBool::new(false));
    let blank = Arc::clone(&blank_handler_signaled);
    pcntl::pcntl_signal(
        SIGUSR1,
        SignalDisposition::handler(move |_| {
            blank.store(true, Ordering::SeqCst);
            Ok(())
        }),
    )
    .unwrap();

    let mut application = application_for(&dispatcher);
    application.set_signals_to_dispatch_event(&[SIGUSR2]);
    assert_eq!(0, run(&mut application, "signal"));
    assert!(!is_set(&subscriber));
    assert!(is_set(&blank_handler_signaled));

    // We reset the blank handler to false to make sure it is called again
    blank_handler_signaled.store(false, Ordering::SeqCst);

    let mut application = application_for(&dispatcher);
    application.set_signals_to_dispatch_event(&[SIGUSR1]);
    assert_eq!(1, run(&mut application, "signal"));
    assert!(is_set(&subscriber));
    assert!(is_set(&blank_handler_signaled));

    // And now we test without the blank handler
    blank_handler_signaled.store(false, Ordering::SeqCst);
    pcntl::pcntl_signal(SIGUSR1, SignalDisposition::Default).unwrap();

    let mut application = application_for(&dispatcher);
    application.set_signals_to_dispatch_event(&[SIGUSR1]);
    assert_eq!(1, run(&mut application, "signal"));
    assert!(is_set(&subscriber));
    assert!(!is_set(&blank_handler_signaled));
}

#[test]
fn testSignalableCommandInterfaceWithoutSignals() {
    let _tear_down = TearDown;
    let (command, _) = signable_command(false);

    let dispatcher = EventDispatcher::new();
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_dispatcher(Arc::new(dispatcher));
    application.add_command(command).unwrap();
    assert_eq!(0, run(&mut application, "signal"));
}

#[test]
fn testSignalableCommandHandlerCalledAfterEventListener() {
    let _tear_down = TearDown;
    let (command, props) = signable_command(true);

    let dispatcher = EventDispatcher::new();
    signal_event_subscriber(&dispatcher);

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));
    application.set_signals_to_dispatch_event(&[SIGUSR1]);
    assert_eq!(1, run(&mut application, "signal"));
    assert_eq!(
        vec![SIGNAL_EVENT_SUBSCRIBER, SIGNABLE_COMMAND],
        props.signal_handlers()
    );
}

#[test]
fn testSignalableCommandDoesNotInterruptedOnTermSignals() {
    let _tear_down = TearDown;
    let (command, props) = fixture(Kind::Terminatable, true, SIGINT);
    props.exit_code.store(129, Ordering::SeqCst);

    let dispatcher = EventDispatcher::new();
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_dispatcher(Arc::new(dispatcher));
    application.add_command(command).unwrap();

    assert_eq!(129, run(&mut application, "signal"));
}

/// `TerminatableWithEventCommand`'s properties: `$shouldContinue`, and
/// the lines its handlers write to `$this->output`.
#[derive(Default)]
struct TerminatableProps {
    stopped: AtomicBool,
    lines: Mutex<Vec<String>>,
}

impl TerminatableProps {
    fn writeln(&self, line: String) {
        self.lines.lock().unwrap().push(line);
    }
}

/// `TerminatableWithEventCommand`.
struct TerminatableWithEventCommand(Arc<TerminatableProps>);

impl SignalableCommandInterface for TerminatableWithEventCommand {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>, ConsoleError> {
        Ok(vec![SIGINT])
    }

    fn handle_signal(
        &self,
        signal: i64,
        previous_exit_code: Option<i64>,
    ) -> Result<Option<i64>, ConsoleError> {
        self.0.stopped.store(true, Ordering::SeqCst);

        let previous = previous_exit_code.map_or_else(|| "false".to_owned(), |c| c.to_string());
        self.0
            .writeln(format!("[\"exit code\",{signal},{previous}]"));

        Ok(None)
    }
}

impl CommandHandler for TerminatableWithEventCommand {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Symfony\\Component\\Console\\Tests\\TerminatableWithEventCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::new("signal"))
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::new(Self(Arc::clone(&self.0))))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        let mut i = 0;
        while i <= 10 && !self.0.stopped.load(Ordering::SeqCst) {
            output.writeln("Still processing...")?;
            posix_kill(posix_getpid(), SIGINT)?;
            let lines = std::mem::take(&mut *self.0.lines.lock().unwrap());
            for line in lines {
                output.writeln(&line)?;
            }
            i += 1;
        }

        output.writeln("Wrapping up, wait a sec...")?;

        Ok(51)
    }
}

#[test]
fn testSignalableWithEventCommandDoesNotInterruptedOnTermSignals() -> R {
    let _tear_down = TearDown;
    let props = Arc::new(TerminatableProps::default());
    let command = Command::with_handler(TerminatableWithEventCommand(Arc::clone(&props)), None)?;

    let terminate_event_dispatched = Arc::new(AtomicBool::new(false));
    let dispatcher = EventDispatcher::new();
    // $dispatcher->addSubscriber($command)
    let subscriber = Arc::clone(&props);
    dispatcher
        .add_listener(
            "console.signal",
            listener(move |event| {
                let event = event.downcast_mut::<ConsoleSignalEvent>().expect("signal");
                let exit_code = event
                    .get_exit_code()
                    .map_or_else(|| "false".to_owned(), |c| c.to_string());
                subscriber.writeln(format!(
                    "[\"handling event\",{},{exit_code}]",
                    event.get_handling_signal()
                ));

                event
                    .set_exit_code(125)
                    .map_err(|e| Box::new(e) as Throwable)
            }),
            0,
        )
        .unwrap();
    let terminated = Arc::clone(&terminate_event_dispatched);
    dispatcher
        .add_listener(
            "console.terminate",
            listener(move |_| {
                terminated.store(true, Ordering::SeqCst);
                Ok(())
            }),
            0,
        )
        .unwrap();
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_dispatcher(Arc::new(dispatcher));
    application.add_command(command)?;
    let mut tester = ApplicationTester::new(application);
    assert_eq!(51, tester.run(php_array!["signal"], RunOptions::default())?);
    let expected = "Still processing...\n[\"handling event\",2,130]\n[\"exit code\",2,125]\nWrapping up, wait a sec...\n";
    assert_eq!(expected, tester.get_display(true)?);
    assert!(is_set(&terminate_event_dispatched));
    Ok(())
}

/// `SignalExitCodeCommand($subscribedSignal)`: it keeps the exit code
/// that `handleSignal()` gets.
struct SignalExitCodeCommand {
    signal: i64,
    signaled: Arc<AtomicBool>,
    previous_exit_code: Arc<Mutex<Option<i64>>>,
}

/// Its `getSubscribedSignals()` and `handleSignal()`.
struct SignalExitCodeSignals {
    signal: i64,
    signaled: Arc<AtomicBool>,
    previous_exit_code: Arc<Mutex<Option<i64>>>,
}

impl SignalableCommandInterface for SignalExitCodeSignals {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>, ConsoleError> {
        Ok(vec![self.signal])
    }

    fn handle_signal(
        &self,
        _signal: i64,
        previous_exit_code: Option<i64>,
    ) -> Result<Option<i64>, ConsoleError> {
        self.signaled.store(true, Ordering::SeqCst);
        *self.previous_exit_code.lock().unwrap() = previous_exit_code;

        Ok(None)
    }
}

impl CommandHandler for SignalExitCodeCommand {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Symfony\\Component\\Console\\Tests\\SignalExitCodeCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::new("signal"))
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::new(SignalExitCodeSignals {
            signal: self.signal,
            signaled: Arc::clone(&self.signaled),
            previous_exit_code: Arc::clone(&self.previous_exit_code),
        }))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        posix_kill(posix_getpid(), self.signal)?;
        for _ in 0..1000 {
            pcntl::usleep(100)?;
            if self.signaled.load(Ordering::SeqCst) {
                return Ok(1);
            }
        }

        Ok(0)
    }
}

#[rstest]
#[case::sigint(SIGINT)]
#[case::sigquit(SIGQUIT)]
#[case::sigterm(SIGTERM)]
#[case::sigusr1(SIGUSR1)]
#[case::sigusr2(SIGUSR2)]
#[case::sigalrm(SIGALRM)]
fn testSignalableCommandReceivesTheExitCodeOfTheSignal(#[case] signal: i64) -> R {
    let _tear_down = TearDown;
    for dispatcher in [Some(EventDispatcher::new()), None] {
        let previous_exit_code = Arc::new(Mutex::new(None));
        let command = Command::with_handler(
            SignalExitCodeCommand {
                signal,
                signaled: Arc::default(),
                previous_exit_code: Arc::clone(&previous_exit_code),
            },
            None,
        )?;

        let mut application = Application::default();
        application.set_auto_exit(false);
        if let Some(dispatcher) = dispatcher {
            application.set_dispatcher(Arc::new(dispatcher));
        }
        application.add_command(command)?;
        run(&mut application, "signal");

        assert_eq!(Some(128 + signal), *previous_exit_code.lock().unwrap());
    }
    Ok(())
}

/// The variable that makes [`application_signal_exit_code`] a script.
const SIGNAL_VARIABLE: &str = "CONSOLE_TEST_SIGNAL_EXIT_CODE";

/// `Tests/Fixtures/application_signal_exit_code.php`, which
/// [`testSignalExitsWithTheExitCodeOfTheSignal`] starts as a process: this
/// test program with the signal in the environment. It exits before the
/// test ends. Without the variable there is nothing to do.
#[test]
fn application_signal_exit_code() -> R {
    let Some(signal) = std::env::var(SIGNAL_VARIABLE)
        .ok()
        .and_then(|signal| signal.parse::<i64>().ok())
    else {
        return Ok(());
    };

    let mut application = Application::default();
    application.set_dispatcher(Arc::new(EventDispatcher::new()));
    let mut command = Command::new(Some("signal"), None)?;
    command.set_code(Code::closure(move |_, output| {
        posix_kill(posix_getpid(), signal)?;

        output.writeln("should not be displayed")?;

        Ok(0)
    }));
    application.add_command(command)?;
    application.set_default_command("signal", true)?;
    let mut input = Input::array(PhpArray::new(), None)?;
    let mut output = ConsoleOutput::new(VERBOSITY_NORMAL, None, None);
    application.run(&mut input, &mut output)?;
    Ok(())
}

#[rstest]
#[case::sigint(SIGINT)]
#[case::sigquit(SIGQUIT)]
#[case::sigterm(SIGTERM)]
#[case::sigusr1(SIGUSR1)]
#[case::sigusr2(SIGUSR2)]
#[case::sigalrm(SIGALRM)]
fn testSignalExitsWithTheExitCodeOfTheSignal(#[case] signal: i64) {
    let process = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "application_signals::application_signal_exit_code",
            "--nocapture",
        ])
        .env(SIGNAL_VARIABLE, signal.to_string())
        .output()
        .unwrap();

    assert_eq!(
        Some(128 + signal),
        process.status.code().map(i64::from),
        "{}",
        String::from_utf8_lossy(&process.stderr)
    );
    let output = String::from_utf8_lossy(&process.stdout);
    assert!(!output.contains("should not be displayed"), "{output}");
}

#[test]
fn testSignalHandlersAreCleanedUpAfterCommandRuns() -> R {
    let _tear_down = TearDown;
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    application.add_command(signable_command(false).0)?;

    let signal_registry = application.get_signal_registry()?;
    let mut tester = ApplicationTester::new(application);

    assert_eq!(
        0,
        get_handlers_for_signal(&signal_registry, SIGUSR1).len(),
        "Registry should be empty initially."
    );

    tester.run(php_array!["command" => "signal"], RunOptions::default())?;
    assert_eq!(
        0,
        get_handlers_for_signal(&signal_registry, SIGUSR1).len(),
        "Registry should be empty after first run."
    );

    tester.run(php_array!["command" => "signal"], RunOptions::default())?;
    assert_eq!(
        0,
        get_handlers_for_signal(&signal_registry, SIGUSR1).len(),
        "Registry should still be empty after second run."
    );
    Ok(())
}

/// `new class implements SignalableCommandInterface { use
/// SignalableInvokableCommandTrait; }`.
#[derive(Debug, Default)]
struct SignalableInvokable {
    signaled: AtomicBool,
}

const SIGNALABLE_INVOKABLE: &str = "SignalableCommandInterface@anonymous";

impl PhpObject for SignalableInvokable {
    fn class(&self) -> &str {
        SIGNALABLE_INVOKABLE
    }

    fn properties(&self) -> PhpArray {
        php_array!["signaled" => self.signaled.load(Ordering::SeqCst)]
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(SIGNALABLE_INVOKABLE)
            || class.eq_ignore_ascii_case(SIGNALABLE_COMMAND_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        vec![
            "__invoke".to_owned(),
            "getSubscribedSignals".to_owned(),
            "handleSignal".to_owned(),
        ]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("getSubscribedSignals") {
            let signals = if SignalRegistry::is_supported() {
                vec![Value::Int(SIGUSR1)]
            } else {
                Vec::new()
            };
            return Some(Ok(Value::Array(PhpArray::list(signals))));
        }
        if name.eq_ignore_ascii_case("handleSignal") {
            self.signaled.store(true, Ordering::SeqCst);
            return Some(Ok(Value::Bool(false)));
        }
        None
    }
}

/// `SignalableInvokableCommandTrait::__invoke()`.
fn signalable_invoke(signaled: impl Fn() -> bool) -> Result<Value, ConsoleError> {
    posix_kill(posix_getpid(), SIGUSR1)?;

    for _ in 0..1000 {
        pcntl::usleep(100)?;
        if signaled() {
            return Ok(Value::Int(1));
        }
    }

    Ok(Value::Int(0))
}

#[test]
fn testSignalableInvokableCommand() -> R {
    let _tear_down = TearDown;
    let mut command = Command::new(None, None)?;
    command.set_name("signal-invokable")?;
    let invokable = Value::new_object(SignalableInvokable::default());
    let object = invokable.as_object().expect("an object").clone();
    let this = invokable.clone();
    command.set_code(Code::from(
        Function::method(SIGNALABLE_INVOKABLE, "__invoke", Vec::new(), move |_| {
            signalable_invoke(|| {
                this.as_object()
                    .and_then(|o| o.property(b"signaled"))
                    .is_some_and(|v| v.is_truthy())
            })
        })
        .bound_to(invokable),
    ));

    let mut application = create_signalable_application(command, None);
    application.set_signals_to_dispatch_event(&[SIGUSR1]);

    assert_eq!(1, run(&mut application, "signal-invokable"));
    assert!(
        object
            .properties()
            .get(&"signaled".into())
            .is_some_and(Value::is_truthy)
    );
    Ok(())
}

/// `new class('signal:exception') extends Command implements
/// SignalableCommandInterface`.
struct ExceptionCommand;

impl SignalableCommandInterface for ExceptionCommand {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>, ConsoleError> {
        Ok(vec![SIGUSR1])
    }

    fn handle_signal(&self, _: i64, _: Option<i64>) -> Result<Option<i64>, ConsoleError> {
        Ok(None)
    }
}

impl CommandHandler for ExceptionCommand {
    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::new(Self))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        Err(ConsoleError::Other {
            class: "RuntimeException".to_owned(),
            message: "Test exception".to_owned(),
        })
    }
}

#[test]
fn testSignalHandlersCleanupOnException() -> R {
    let _tear_down = TearDown;
    let command = Command::with_handler(ExceptionCommand, Some("signal:exception"))?;

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(true);
    application.add_command(command)?;

    let signal_registry = application.get_signal_registry()?;
    let mut tester = ApplicationTester::new(application);

    assert_eq!(
        0,
        get_handlers_for_signal(&signal_registry, SIGUSR1).len(),
        "Pre-condition: Registry must be empty."
    );

    tester.run(
        php_array!["command" => "signal:exception"],
        RunOptions::default(),
    )?;
    assert_eq!(
        0,
        get_handlers_for_signal(&signal_registry, SIGUSR1).len(),
        "Signal handlers must be cleaned up even on exception."
    );
    Ok(())
}

/// `new class extends Command implements SignalableCommandInterface {
/// use SignalableInvokableCommandTrait; }`.
struct InvokableSubclass(Arc<AtomicBool>);

impl SignalableCommandInterface for InvokableSubclass {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>, ConsoleError> {
        Ok(if SignalRegistry::is_supported() {
            vec![SIGUSR1]
        } else {
            Vec::new()
        })
    }

    fn handle_signal(&self, _: i64, _: Option<i64>) -> Result<Option<i64>, ConsoleError> {
        self.0.store(true, Ordering::SeqCst);
        Ok(None)
    }
}

impl CommandHandler for InvokableSubclass {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Command@anonymous"
    }

    fn invoke(&self) -> Option<Function> {
        let signaled = Arc::clone(&self.0);
        Some(Function::method(
            "Command@anonymous",
            "__invoke",
            Vec::new(),
            move |_| signalable_invoke(|| signaled.load(Ordering::SeqCst)),
        ))
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::new(Self(Arc::clone(&self.0))))
    }
}

#[test]
fn testSignalableInvokableCommandThatExtendsBaseCommand() -> R {
    let _tear_down = TearDown;
    let signaled = Arc::new(AtomicBool::new(false));
    let mut command = Command::with_handler(InvokableSubclass(Arc::clone(&signaled)), None)?;
    command.set_name("signal-invokable")?;

    let mut application = create_signalable_application(command, None);
    application.set_signals_to_dispatch_event(&[SIGUSR1]);

    assert_eq!(1, run(&mut application, "signal-invokable"));
    assert!(is_set(&signaled));
    Ok(())
}

#[test]
fn testAlarmSubscriberNotCalledByDefault() {
    let _tear_down = TearDown;
    let (command, _) = base_signable_command(false, SIGUSR1);

    let dispatcher = EventDispatcher::new();
    let subscriber = alarm_event_subscriber(&dispatcher);

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));

    assert_eq!(0, run(&mut application, "signal"));
    assert!(!is_set(&subscriber));
}

#[test]
fn testAlarmSubscriberNotCalledForOtherSignals() {
    let _tear_down = TearDown;
    let (command, _) = signable_command(true);

    let dispatcher = EventDispatcher::new();
    let subscriber1 = signal_event_subscriber(&dispatcher);
    let subscriber2 = alarm_event_subscriber(&dispatcher);

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));

    assert_eq!(1, run(&mut application, "signal"));
    assert!(is_set(&subscriber1));
    assert!(!is_set(&subscriber2));
}

#[test]
fn testAlarmSubscriber() {
    let _tear_down = TearDown;
    let (command, _) = base_signable_command(true, SIGALRM);

    let dispatcher = EventDispatcher::new();
    let subscriber1 = alarm_event_subscriber(&dispatcher);
    let subscriber2 = alarm_event_subscriber(&dispatcher);

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));

    assert_eq!(1, run(&mut application, "signal"));
    assert!(is_set(&subscriber1));
    assert!(is_set(&subscriber2));
}

#[test]
fn testAlarmDispatchWithoutEventDispatcher() {
    let _tear_down = TearDown;
    let (command, props) = alarmable_command(1);
    props.r#loop.store(11000, Ordering::SeqCst);

    let mut application = create_signalable_application(command, None);

    assert_eq!(1, run(&mut application, "alarm"));
    assert_eq!(Some(1), application.get_alarm_interval());
    assert!(props.signaled());
}

#[test]
fn testAlarmableCommandWithoutInterval() {
    let _tear_down = TearDown;
    let (command, props) = alarmable_command(0);
    props.r#loop.store(11000, Ordering::SeqCst);

    let dispatcher = EventDispatcher::new();

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_dispatcher(Arc::new(dispatcher));
    application.add_command(command).unwrap();

    assert_eq!(0, run(&mut application, "alarm"));
    assert!(!props.signaled());
}

/// What `signal:inner` and `signal:outer` assert while they run.
#[derive(Default)]
struct NestedChecks {
    inner_handlers: Mutex<Vec<usize>>,
    outer_before: Mutex<Vec<SignalHandler>>,
    outer_after: Mutex<Vec<SignalHandler>>,
}

/// `new class('signal:inner')` and `new class('signal:outer')`.
struct NestedCommand {
    signal_registry: SignalRegistry,
    checks: Arc<NestedChecks>,
    /// `signal:inner`, for the outer command
    /// (`$this->getApplication()->find('signal:inner')`).
    inner: Option<Arc<OnceLock<SharedCommand>>>,
}

impl SignalableCommandInterface for NestedCommand {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>, ConsoleError> {
        Ok(vec![SIGUSR1])
    }

    fn handle_signal(&self, _: i64, _: Option<i64>) -> Result<Option<i64>, ConsoleError> {
        Ok(None)
    }
}

impl CommandHandler for NestedCommand {
    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::new(Self {
            signal_registry: self.signal_registry.clone(),
            checks: Arc::clone(&self.checks),
            inner: None,
        }))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        let Some(inner) = &self.inner else {
            let handlers = get_handlers_for_signal(&self.signal_registry, SIGUSR1);
            self.checks
                .inner_handlers
                .lock()
                .unwrap()
                .push(handlers.len());
            output.write("Inner execute.")?;

            return Ok(0);
        };

        let handlers_before = get_handlers_for_signal(&self.signal_registry, SIGUSR1);
        *self.checks.outer_before.lock().unwrap() = handlers_before;

        output.write("Outer pre-run.")?;

        let mut input = Input::array(PhpArray::new(), None)?;
        inner
            .get()
            .expect("signal:inner")
            .lock()
            .run(&mut input, output)?;

        output.write("Outer post-run.")?;

        let handlers_after = get_handlers_for_signal(&self.signal_registry, SIGUSR1);
        *self.checks.outer_after.lock().unwrap() = handlers_after;

        Ok(0)
    }
}

#[test]
fn testNestedCommandsIsolateSignalHandlers() -> R {
    let _tear_down = TearDown;
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);

    let signal_registry = application.get_signal_registry()?;
    let checks = Arc::new(NestedChecks::default());
    let inner = Arc::new(OnceLock::new());

    let inner_command = Command::with_handler(
        NestedCommand {
            signal_registry: signal_registry.clone(),
            checks: Arc::clone(&checks),
            inner: None,
        },
        Some("signal:inner"),
    )?;
    let outer_command = Command::with_handler(
        NestedCommand {
            signal_registry: signal_registry.clone(),
            checks: Arc::clone(&checks),
            inner: Some(Arc::clone(&inner)),
        },
        Some("signal:outer"),
    )?;

    let inner_command = SharedCommand::new(inner_command);
    inner.set(inner_command.clone()).unwrap();
    application.add_command(inner_command)?;
    application.add_command(outer_command)?;

    let mut tester = ApplicationTester::new(application);

    assert_eq!(
        0,
        get_handlers_for_signal(&signal_registry, SIGUSR1).len(),
        "Pre-condition: Registry must be empty."
    );
    tester.run(
        php_array!["command" => "signal:outer"],
        RunOptions::default(),
    )?;
    assert!(
        tester
            .get_display(false)?
            .contains("Outer pre-run.Inner execute.Outer post-run.")
    );

    assert_eq!(
        vec![1],
        *checks.inner_handlers.lock().unwrap(),
        "Inner command should only see its own handler."
    );
    let handlers_before = checks.outer_before.lock().unwrap().clone();
    let handlers_after = checks.outer_after.lock().unwrap().clone();
    assert_eq!(
        1,
        handlers_before.len(),
        "Outer command must have its handler registered."
    );
    assert_eq!(
        1,
        handlers_after.len(),
        "Outer command's handler must be restored."
    );
    assert!(
        Arc::ptr_eq(&handlers_before[0], &handlers_after[0]),
        "Handler stack must be identical after pop."
    );

    assert_eq!(
        0,
        get_handlers_for_signal(&signal_registry, SIGUSR1).len(),
        "Registry must be empty after all commands are finished."
    );
    Ok(())
}

#[test]
fn testAlarmableCommandHandlerCalledAfterEventListener() {
    let _tear_down = TearDown;
    let (command, props) = alarmable_command(1);
    props.r#loop.store(11000, Ordering::SeqCst);

    let dispatcher = EventDispatcher::new();
    alarm_event_subscriber(&dispatcher);

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));

    assert_eq!(1, run(&mut application, "alarm"));
    assert_eq!(
        vec![ALARM_EVENT_SUBSCRIBER, ALARMABLE_COMMAND],
        props.signal_handlers()
    );
}

#[test]
fn testOriginalHandlerRestoredAfterPop() -> R {
    let _tear_down = TearDown;
    assert_eq!(
        SignalDisposition::Default,
        pcntl::pcntl_signal_get_handler(SIGUSR1)?,
        "Pre-condition: Original handler for SIGUSR1 must be SIG_DFL."
    );

    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_catch_exceptions(false);
    application.add_command(signable_command(false).0)?;

    let mut tester = ApplicationTester::new(application);
    tester.run(php_array!["command" => "signal"], RunOptions::default())?;

    assert_eq!(
        SignalDisposition::Default,
        pcntl::pcntl_signal_get_handler(SIGUSR1)?,
        "OS-level handler for SIGUSR1 must be restored to SIG_DFL."
    );

    tester.run(php_array!["command" => "signal"], RunOptions::default())?;
    assert_eq!(
        SignalDisposition::Default,
        pcntl::pcntl_signal_get_handler(SIGUSR1)?,
        "OS-level handler must remain SIG_DFL after a second run."
    );
    Ok(())
}

#[rstest]
#[case::false_(None)]
#[case::four(Some(4))]
fn testAlarmSubscriberCalledAfterSignalSubscriberAndInheritsExitCode(
    #[case] exit_code: Option<i64>,
) {
    let _tear_down = TearDown;
    let (command, props) = base_signable_command(true, SIGALRM);

    let dispatcher = EventDispatcher::new();
    signal_event_subscriber_with(&dispatcher, move |event| {
        match exit_code {
            None => event.abort_exit(),
            Some(exit_code) => event.set_exit_code(exit_code)?,
        }
        Ok(())
    });
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_by_subscriber = Arc::clone(&seen);
    alarm_event_subscriber_with(&dispatcher, move |event| {
        seen_by_subscriber
            .lock()
            .unwrap()
            .push(event.get_exit_code());
    });

    let mut application = create_signalable_application(command, Some(Arc::new(dispatcher)));

    assert_eq!(1, run(&mut application, "signal"));
    // TestCase::assertSame($this->exitCode, $event->getExitCode())
    assert_eq!(vec![exit_code], *seen.lock().unwrap());
    assert_eq!(
        vec![SIGNAL_EVENT_SUBSCRIBER, ALARM_EVENT_SUBSCRIBER],
        props.signal_handlers()
    );
}

#[test]
fn testPendingAlarmIsCancelledWhenTheCommandEnds() {
    for with_dispatcher in [false, true] {
        let _tear_down = TearDown;
        let (command, _props) = alarmable_command(600);
        let dispatcher = with_dispatcher.then(|| Arc::new(EventDispatcher::new()));
        let mut application = create_signalable_application(command, dispatcher);

        assert_eq!(0, run(&mut application, "alarm"));
        assert!(matches!(
            pcntl::pcntl_signal_get_handler(SIGALRM).unwrap(),
            SignalDisposition::Default
        ));
        assert_eq!(0, pcntl::pcntl_alarm(0));
    }
}

/// The `outer` command of `Fixtures/application_nested_signal.php`.
struct Outer {
    dispatcher: Arc<EventDispatcher>,
    trace: Trace,
}

/// What the commands and the handler write to the console output.
type Trace = Arc<Mutex<Vec<&'static str>>>;

struct OuterSignals(Trace);

impl SignalableCommandInterface for OuterSignals {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>, ConsoleError> {
        Ok(vec![SIGUSR1])
    }

    fn handle_signal(&self, _: i64, _: Option<i64>) -> Result<Option<i64>, ConsoleError> {
        self.0.lock().unwrap().push("Outer handled the signal.");
        Ok(None)
    }
}

impl CommandHandler for Outer {
    fn class(&self) -> &'static str {
        "Command@anonymous"
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::new(OuterSignals(Arc::clone(&self.trace))))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        let trace = Arc::clone(&self.trace);
        let mut command = Command::new(Some("inner"), None)?;
        command.set_code(Code::closure(move |_, _| {
            posix_kill(posix_getpid(), SIGUSR1)?;
            trace.lock().unwrap().push("Inner done.");

            Ok(0)
        }));
        let mut inner = Application::default();
        inner.set_auto_exit(false);
        let dispatcher = Arc::clone(&self.dispatcher);
        inner.set_dispatcher(dispatcher);
        inner.add_command(command)?;
        run(&mut inner, "inner");
        self.trace.lock().unwrap().push("Outer done.");

        Ok(0)
    }
}

/// Upstream runs the fixture in a PHP process of its own, as an exit would
/// end the test; here an exit ends the outer command before its last line.
#[test]
fn testNestedApplicationLeavesTheExitToTheOuterApplication() {
    let _tear_down = TearDown;
    let dispatcher = Arc::new(EventDispatcher::new());
    let trace = Trace::default();
    let outer = Outer {
        dispatcher: Arc::clone(&dispatcher),
        trace: Arc::clone(&trace),
    };
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.set_dispatcher(dispatcher);
    application
        .add_command(Command::with_handler(outer, Some("outer")).unwrap())
        .unwrap();

    assert_eq!(0, run(&mut application, "outer"));
    assert_eq!(
        ["Outer handled the signal.", "Inner done.", "Outer done."],
        **trace.lock().unwrap()
    );
}

/// `ThrowingAlarmableCommand`.
struct ThrowingAlarmableCommand {
    alarms: Arc<AtomicI64>,
}

/// Its `getSubscribedSignals()` and `handleSignal()`.
struct ThrowingAlarm {
    alarms: Arc<AtomicI64>,
}

impl SignalableCommandInterface for ThrowingAlarm {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>, ConsoleError> {
        Ok(vec![SIGALRM])
    }

    fn handle_signal(
        &self,
        _signal: i64,
        _previous_exit_code: Option<i64>,
    ) -> Result<Option<i64>, ConsoleError> {
        if 0 == self.alarms.fetch_add(1, Ordering::SeqCst) {
            return Err(ConsoleError::Other {
                class: "RuntimeException".to_owned(),
                message: "The first alarm fails.".to_owned(),
            });
        }

        Ok(None)
    }
}

impl CommandHandler for ThrowingAlarmableCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Tests\\ThrowingAlarmableCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::new("alarm:throwing"))
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::new(ThrowingAlarm {
            alarms: Arc::clone(&self.alarms),
        }))
    }

    fn initialize(
        &mut self,
        command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> R {
        command
            .get_application()
            .expect("an application")
            .set_alarm_interval(Some(1))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        _input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<i64, ConsoleError> {
        let deadline = Instant::now() + Duration::from_secs(5);

        for _ in 0..2 {
            let mut waited = Ok(());
            while waited.is_ok()
                && self.alarms.load(Ordering::SeqCst) < 2
                && Instant::now() < deadline
            {
                waited = pcntl::usleep(1000);
            }
            if waited.is_ok() {
                break;
            }
        }

        Ok(0)
    }
}

#[rstest]
#[case::without_dispatcher(false)]
#[case::with_dispatcher(true)]
fn testAlarmIsRescheduledWhenTheAlarmHandlerThrows(#[case] with_dispatcher: bool) {
    let _tear_down = TearDown;
    let alarms = Arc::new(AtomicI64::new(0));
    let command = Command::with_handler(
        ThrowingAlarmableCommand {
            alarms: Arc::clone(&alarms),
        },
        None,
    )
    .unwrap();
    let dispatcher = with_dispatcher.then(|| Arc::new(EventDispatcher::new()));
    let mut application = create_signalable_application(command, dispatcher);

    assert_eq!(0, run(&mut application, "alarm:throwing"));
    assert_eq!(2, alarms.load(Ordering::SeqCst));
}
