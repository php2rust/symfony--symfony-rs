//! Port of `LockableTraitTest` (symfony/console), with its fixtures
//! `FooLockCommand`, `FooLock2Command`, `FooLock3Command`,
//! `FooLock4InvokableCommand`, `FooLockAliasedInvokableCommand`,
//! `FooLockMethodCommand`, `FooLockMethodsCommand` and
//! `FooLockReleaseFailureCommand` as closures over a [`LockableTrait`].
//!
//! The tests share lock files ("foo:lock"), so they run one at a time, as
//! PHPUnit runs them.
//!
//! Upstream: symfony/console Tests/Command/LockableTraitTest.php Tests/Fixtures/FooLockCommand.php Tests/Fixtures/FooLock2Command.php Tests/Fixtures/FooLock3Command.php Tests/Fixtures/FooLock4InvokableCommand.php Tests/Fixtures/FooLockAliasedInvokableCommand.php Tests/Fixtures/FooLockMethodCommand.php Tests/Fixtures/FooLockMethodsCommand.php Tests/Fixtures/FooLockReleaseFailureCommand.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_lock::exception::{
    Exception as LockException, ExceptionClass, Result as LockResult,
};
use php2rs_rustfony_lock::lock::Lock;
use php2rs_rustfony_lock::lock_factory::{DEFAULT_TTL, LockFactory};
use php2rs_rustfony_lock::lock_interface::LockInterface;
use php2rs_rustfony_lock::lockable_trait::{COMMAND_TTL, LockFactoryInterface, LockableTrait};
use php2rs_rustfony_lock::store::flock_store::FlockStore;
use rstest::rstest;
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Code, Command, FAILURE, SUCCESS};
use symfony_console::command::invokable_command::Function;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

type R = Result<(), ConsoleError>;

/// One test at a time: they lock the same names.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A command whose code runs `execute` with its `LockableTrait`.
fn lockable_command(
    name: &str,
    lockable: LockableTrait,
    execute: impl Fn(&mut LockableTrait, &str) -> Result<i64, ConsoleError> + Send + Sync + 'static,
) -> Result<Command, ConsoleError> {
    let mut command = Command::new(Some(name), None)?;
    let lockable = Mutex::new(lockable);
    let name = name.to_owned();
    command.set_code(Code::closure(move |_, _| {
        execute(
            &mut lockable.lock().unwrap_or_else(PoisonError::into_inner),
            &name,
        )
    }));
    Ok(command)
}

/// `FooLockCommand` and `FooLock3Command`'s `execute()`.
fn lock_then_release(lockable: &mut LockableTrait, name: &str) -> Result<i64, ConsoleError> {
    if !lockable.lock(None, false, Some(name))? {
        return Ok(1);
    }

    lockable.release()?;

    Ok(2)
}

/// `new \FooLockCommand()`.
fn foo_lock_command() -> Result<Command, ConsoleError> {
    lockable_command("foo:lock", LockableTrait::new(), lock_then_release)
}

/// `(new LockFactory(new FlockStore()))->createLock($name)`, as
/// `SemaphoreStore::isSupported()` is false here.
fn create_lock(name: &str) -> Lock {
    let store = FlockStore::new(None).expect("FlockStore");
    LockFactory::new(Arc::new(store)).create_lock(name, DEFAULT_TTL, true)
}

fn execute(command: Command) -> impl FnMut() -> Result<i64, ConsoleError> {
    let mut tester = CommandTester::new(command);
    move || tester.execute(PhpArray::new(), ExecuteOptions::default())
}

#[test]
fn testLockIsReleased() -> R {
    let _serial = serial();
    let mut tester = execute(foo_lock_command()?);
    assert_eq!(2, tester()?);
    assert_eq!(2, tester()?);
    Ok(())
}

#[test]
fn testLockReturnsFalseIfAlreadyLockedByAnotherCommand() -> R {
    let _serial = serial();
    let command = foo_lock_command()?;

    let lock = create_lock(command.get_name().unwrap_or_default());
    lock.acquire(false).expect("acquire");

    let mut tester = execute(command);
    assert_eq!(1, tester()?);

    lock.release().expect("release");
    assert_eq!(2, tester()?);
    Ok(())
}

#[test]
fn testMultipleLockCallsThrowLogicException() -> R {
    let _serial = serial();
    // FooLock2Command
    let command = lockable_command("foo:lock2", LockableTrait::new(), |lockable, name| {
        let locked = lockable
            .lock(None, false, Some(name))
            .and_then(|_| lockable.lock(None, false, Some(name)));
        match locked {
            Err(ConsoleError::Logic(_)) => Ok(1),
            Err(error) => Err(error),
            Ok(_) => Ok(2),
        }
    })?;

    let mut tester = execute(command);
    assert_eq!(1, tester()?);
    Ok(())
}

/// `createStub(SharedLockInterface::class)` whose `acquire()` gives false.
struct NotAcquired;

impl LockInterface for NotAcquired {
    fn acquire(&self, _blocking: bool) -> LockResult<bool> {
        Ok(false)
    }

    fn refresh(&self, _ttl: Option<f64>) -> LockResult<()> {
        Ok(())
    }

    fn is_acquired(&self) -> LockResult<bool> {
        Ok(false)
    }

    fn release(&self) -> LockResult<()> {
        Ok(())
    }

    fn is_expired(&self) -> bool {
        false
    }

    fn get_remaining_lifetime(&self) -> Option<f64> {
        None
    }
}

/// `createMock(LockFactory::class)`: counts `createLock()` calls.
#[derive(Default)]
struct MockLockFactory {
    create_lock_calls: AtomicUsize,
}

impl LockFactoryInterface for MockLockFactory {
    fn create_lock(
        &self,
        _resource: &str,
        _ttl: Option<f64>,
    ) -> Result<Box<dyn LockInterface>, ConsoleError> {
        self.create_lock_calls.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(NotAcquired))
    }
}

#[test]
fn testCustomLockFactoryIsUsed() -> R {
    let _serial = serial();
    let lock_factory = Arc::new(MockLockFactory::default());
    // new \FooLock3Command($lockFactory)
    let command = lockable_command(
        "foo:lock3",
        LockableTrait::with_lock_factory(Arc::clone(&lock_factory) as Arc<dyn LockFactoryInterface>),
        lock_then_release,
    )?;

    let mut tester = execute(command);

    assert_eq!(1, tester()?);
    // expects(once())->method('createLock')
    assert_eq!(1, lock_factory.create_lock_calls.load(Ordering::Relaxed));
    Ok(())
}

#[test]
fn testLockInvokableCommandReturnsFalseIfAlreadyLockedByAnotherCommand() -> R {
    let _serial = serial();
    let mut command = Command::new(Some("foo:lock4"), None)?;
    // new \FooLock4InvokableCommand(): #[AsCommand(name: 'foo:lock4')]
    let lockable = Mutex::new(LockableTrait::new());
    command.set_code(Code::Function(Arc::new(Function::method(
        "FooLock4InvokableCommand",
        "__invoke",
        Vec::new(),
        move |_| {
            let mut lockable = lockable.lock().unwrap_or_else(PoisonError::into_inner);
            if !lockable.lock(None, false, Some("foo:lock4"))? {
                return Ok(Value::Int(FAILURE));
            }

            lockable.release()?;

            Ok(Value::Int(SUCCESS))
        },
    ))));

    let lock = create_lock(command.get_name().unwrap_or_default());
    lock.acquire(false).expect("acquire");

    let mut tester = execute(command);
    assert_eq!(FAILURE, tester()?);

    lock.release().expect("release");
    assert_eq!(SUCCESS, tester()?);
    Ok(())
}

/// `createStub(SharedLockInterface::class)`: `acquire()` gives true, or
/// fails; `release()` does nothing, or fails.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LockStub {
    Acquired,
    AcquireFails,
    ReleaseFails,
}

impl LockInterface for LockStub {
    fn acquire(&self, _blocking: bool) -> LockResult<bool> {
        if *self == Self::AcquireFails {
            return Err(LockException::new(
                ExceptionClass::LockAcquiring,
                "Failed to acquire the \"foo:lock3\" lock.",
            ));
        }
        Ok(true)
    }

    fn refresh(&self, _ttl: Option<f64>) -> LockResult<()> {
        Ok(())
    }

    fn is_acquired(&self) -> LockResult<bool> {
        Ok(false)
    }

    fn release(&self) -> LockResult<()> {
        if *self == Self::ReleaseFails {
            return Err(LockException::new(
                ExceptionClass::LockReleasing,
                "Failed to release the \"foo\" lock.",
            ));
        }
        Ok(())
    }

    fn is_expired(&self) -> bool {
        false
    }

    fn get_remaining_lifetime(&self) -> Option<f64> {
        None
    }
}

/// `createStub(LockFactory::class)`: keeps the names it is given, and
/// gives one lock after the other (`None`: `createLock()` fails), then
/// locks that are acquired.
#[derive(Default)]
struct RecordingLockFactory {
    names: Mutex<Vec<String>>,
    /// `$ttl` of each call.
    ttls: Mutex<Vec<Option<f64>>>,
    locks: Mutex<Vec<Option<LockStub>>>,
}

impl RecordingLockFactory {
    fn giving(locks: &[Option<LockStub>]) -> Arc<Self> {
        Arc::new(Self {
            names: Mutex::default(),
            ttls: Mutex::default(),
            locks: Mutex::new(locks.iter().rev().copied().collect()),
        })
    }

    fn names(&self) -> Vec<String> {
        self.names
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn ttls(&self) -> Vec<Option<f64>> {
        self.ttls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn lockable(self: &Arc<Self>) -> LockableTrait {
        LockableTrait::with_lock_factory(Arc::clone(self) as Arc<dyn LockFactoryInterface>)
    }
}

impl LockFactoryInterface for RecordingLockFactory {
    fn create_lock(
        &self,
        resource: &str,
        ttl: Option<f64>,
    ) -> Result<Box<dyn LockInterface>, ConsoleError> {
        self.ttls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(ttl);
        self.names
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(resource.to_owned());
        let next = self
            .locks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop()
            .unwrap_or(Some(LockStub::Acquired));
        match next {
            Some(lock) => Ok(Box::new(lock)),
            None => Err(ConsoleError::Runtime(
                "Failed to create the lock.".to_owned(),
            )),
        }
    }
}

/// An invokable object that uses the trait, and the name of its class's
/// `#[AsCommand]`.
#[derive(Clone)]
struct Invokable {
    this: Value,
    lockable: Arc<Mutex<LockableTrait>>,
    class_attribute: Option<AsCommand>,
}

impl Invokable {
    fn new(lock_factory: &Arc<RecordingLockFactory>, class_attribute: Option<AsCommand>) -> Self {
        Self {
            this: StdClass::object(PhpArray::new()),
            lockable: Arc::new(Mutex::new(lock_factory.lockable())),
            class_attribute,
        }
    }

    /// `new \FooLockAliasedInvokableCommand($lockFactory)`.
    fn aliased(lock_factory: &Arc<RecordingLockFactory>) -> Self {
        // #[AsCommand('foo:lock-aliased', null, ['foo:la'], true)]
        let attribute = AsCommand::with("foo:lock-aliased", None, &["foo:la"], true, None, &[]);
        Self::new(lock_factory, Some(attribute))
    }

    /// The body that all the fixtures share.
    fn invoke(&self) -> Result<i64, ConsoleError> {
        let mut lockable = self.lockable.lock().unwrap_or_else(PoisonError::into_inner);
        let attribute_name = self.class_attribute.as_ref().map(|a| a.name.as_str());
        if !lockable.lock_invokable(None, false, COMMAND_TTL, &self.this, attribute_name)? {
            return Ok(FAILURE);
        }

        lockable.release()?;

        Ok(SUCCESS)
    }

    /// `$this->$method(...)`, with the `#[AsCommand]` of the method.
    fn code(&self, class: &str, method: &str, method_attribute: Option<AsCommand>) -> Code {
        let invokable = self.clone();
        let mut function = Function::method(class, method, Vec::new(), move |_| {
            invokable.invoke().map(Value::Int)
        })
        .bound_to(self.this.clone());
        function.class_attribute.clone_from(&self.class_attribute);
        function.method_attribute = method_attribute;
        Code::Function(Arc::new(function))
    }

    fn invokable_code(&self) -> Code {
        self.code("FooLockAliasedInvokableCommand", "__invoke", None)
    }
}

#[test]
fn testTheLockExpiresAfterFiveMinutesByDefault() -> R {
    let lock_factory = Arc::new(RecordingLockFactory::default());
    let command = lockable_command("foo:lock3", lock_factory.lockable(), lock_then_release)?;

    assert_eq!(2, execute(command)()?);
    assert_eq!(["foo:lock3"], *lock_factory.names());
    assert_eq!([Some(300.0)], *lock_factory.ttls());
    Ok(())
}

#[rstest]
#[case(None)]
#[case(Some(3600.0))]
fn testTheLockIsCreatedWithTheGivenTtl(#[case] ttl: Option<f64>) -> R {
    let lock_factory = Arc::new(RecordingLockFactory::default());
    // new \FooLock5InvokableCommand($lockFactory, $ttl): #[AsCommand(name: 'foo:lock5')]
    let lockable = Mutex::new(lock_factory.lockable());
    let mut function = Function::method(
        "FooLock5InvokableCommand",
        "__invoke",
        Vec::new(),
        move |_| {
            let mut lockable = lockable.lock().unwrap_or_else(PoisonError::into_inner);
            if !lockable.lock_for(None, false, ttl, Some("foo:lock5"))? {
                return Ok(Value::Int(1));
            }

            lockable.release()?;

            Ok(Value::Int(2))
        },
    );
    function.class_attribute = Some(AsCommand::new("foo:lock5"));
    let command = Command::new(None, Some(Code::Function(Arc::new(function))))?;

    assert_eq!(2, execute(command)()?);
    assert_eq!(["foo:lock5"], *lock_factory.names());
    assert_eq!([ttl], *lock_factory.ttls());
    Ok(())
}

#[test]
fn testLockFactoryIsInjectedBySetter() -> R {
    let _serial = serial();
    let lock_factory = Arc::new(MockLockFactory::default());
    let mut lockable = LockableTrait::new();
    lockable.set_lock_factory(Some(
        Arc::clone(&lock_factory) as Arc<dyn LockFactoryInterface>
    ));
    let command = lockable_command("foo:lock", lockable, lock_then_release)?;

    assert_eq!(1, execute(command)()?);
    assert_eq!(1, lock_factory.create_lock_calls.load(Ordering::Relaxed));
    Ok(())
}

#[test]
fn testInjectedLockFactoryDoesNotOverrideTheCommandOne() -> R {
    let _serial = serial();
    let command_factory = Arc::new(MockLockFactory::default());
    let injected_factory = Arc::new(MockLockFactory::default());

    let mut lockable = LockableTrait::with_lock_factory(
        Arc::clone(&command_factory) as Arc<dyn LockFactoryInterface>
    );
    lockable.set_lock_factory(Some(
        Arc::clone(&injected_factory) as Arc<dyn LockFactoryInterface>
    ));
    let command = lockable_command("foo:lock3", lockable, lock_then_release)?;

    assert_eq!(1, execute(command)()?);
    assert_eq!(1, command_factory.create_lock_calls.load(Ordering::Relaxed));
    assert_eq!(
        0,
        injected_factory.create_lock_calls.load(Ordering::Relaxed)
    );
    Ok(())
}

#[test]
fn testNoLockFactoryToInjectKeepsTheDefaultOne() -> R {
    let _serial = serial();
    let mut lockable = LockableTrait::new();
    lockable.set_lock_factory(None);
    let command = lockable_command("foo:lock", lockable, lock_then_release)?;

    assert_eq!(2, execute(command)()?);
    Ok(())
}

#[test]
fn testFailingToAcquireALockDoesNotKeepTheCommandFromLockingAgain() -> R {
    let lock_factory =
        RecordingLockFactory::giving(&[Some(LockStub::AcquireFails), Some(LockStub::Acquired)]);
    let command = lockable_command("foo:lock3", lock_factory.lockable(), lock_then_release)?;
    let mut tester = execute(command);

    let error = tester().expect_err("The first lock() call should have thrown.");
    assert_eq!("Failed to acquire the \"foo:lock3\" lock.", error.message());

    assert_eq!(2, tester()?);
    assert_eq!(2, lock_factory.names().len());
    Ok(())
}

#[test]
fn testInvokableCommandIsLockedOnItsNameAloneNotOnItsAliases() -> R {
    let lock_factory = Arc::new(RecordingLockFactory::default());
    let mut command = Command::new(Some("foo:lock-aliased"), None)?;
    command.set_code(Invokable::aliased(&lock_factory).invokable_code());

    assert_eq!(SUCCESS, execute(command)()?);
    assert_eq!(["foo:lock-aliased"], *lock_factory.names());
    Ok(())
}

#[test]
fn testInvokableCommandIsLockedOnTheNameItRunsUnder() -> R {
    let lock_factory = Arc::new(RecordingLockFactory::default());
    let code = Invokable::aliased(&lock_factory).invokable_code();
    let command = Command::new(Some("foo:lock-renamed"), Some(code))?;

    assert_eq!(SUCCESS, execute(command)()?);
    assert_eq!(["foo:lock-renamed"], *lock_factory.names());
    Ok(())
}

#[test]
fn testInvokableCalledDirectlyIsLockedOnTheNameOfItsAttribute() -> R {
    let lock_factory = Arc::new(RecordingLockFactory::default());
    let invokable = Invokable::aliased(&lock_factory);

    assert_eq!(SUCCESS, invokable.invoke()?);
    assert_eq!(["foo:lock-aliased"], *lock_factory.names());
    Ok(())
}

#[test]
fn testInvokableIsNoLongerLockedOnTheNameOfACommandThatFailed() -> R {
    let lock_factory = RecordingLockFactory::giving(&[None]);
    let invokable = Invokable::aliased(&lock_factory);
    let command = Command::new(Some("foo:lock-renamed"), Some(invokable.invokable_code()))?;

    let error = execute(command)().expect_err("The command should have failed.");
    assert_eq!("Failed to create the lock.", error.message());

    assert_eq!(SUCCESS, invokable.invoke()?);
    assert_eq!(
        ["foo:lock-renamed", "foo:lock-aliased"],
        *lock_factory.names()
    );
    Ok(())
}

#[test]
fn testFailingToReleaseALockDoesNotKeepTheCommandFromLockingAgain() -> R {
    // FooLockReleaseFailureCommand: its lock fails when it is released
    let lock_factory = RecordingLockFactory::giving(&[Some(LockStub::ReleaseFails)]);
    let command = lockable_command(
        "foo:lock-release-failure",
        lock_factory.lockable(),
        |lockable, name| {
            assert!(lockable.lock(None, false, Some(name))?);
            let error = lockable.release().expect_err("release() should fail");
            assert_eq!("Failed to release the \"foo\" lock.", error.message());

            lock_then_release(lockable, name)
        },
    )?;

    assert_eq!(2, execute(command)()?);
    Ok(())
}

#[test]
fn testMethodCommandsAreLockedOnTheirOwnName() -> R {
    let lock_factory = Arc::new(RecordingLockFactory::default());
    let attribute = |name: &str| AsCommand::new(name);
    let commands = Invokable::new(&lock_factory, Some(attribute("foo:lock-methods")));

    for method in ["import", "export"] {
        let code = commands.code("FooLockMethodsCommand", method, Some(attribute(method)));
        assert_eq!(SUCCESS, execute(Command::new(None, Some(code))?)()?);
    }

    assert_eq!(
        ["foo:lock-methods:import", "foo:lock-methods:export"],
        *lock_factory.names()
    );
    Ok(())
}

#[test]
fn testMethodCommandWithoutClassAttributeIsLockedOnItsName() -> R {
    let lock_factory = Arc::new(RecordingLockFactory::default());
    let attribute = AsCommand::new("foo:lock-method");
    let code =
        Invokable::new(&lock_factory, None).code("FooLockMethodCommand", "import", Some(attribute));
    let command = Command::new(None, Some(code))?;

    assert_eq!(SUCCESS, execute(command)()?);
    assert_eq!(["foo:lock-method"], *lock_factory.names());
    Ok(())
}
