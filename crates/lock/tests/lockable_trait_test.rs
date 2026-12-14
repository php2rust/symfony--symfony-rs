//! Port of `LockableTraitTest` (symfony/console), with its fixtures
//! `FooLockCommand`, `FooLock2Command`, `FooLock3Command` and
//! `FooLock4InvokableCommand` as closures over a [`LockableTrait`].
//!
//! The tests share lock files ("foo:lock"), so they run one at a time, as
//! PHPUnit runs them.
//!
//! Upstream: symfony/console Tests/Command/LockableTraitTest.php Tests/Fixtures/FooLockCommand.php Tests/Fixtures/FooLock2Command.php Tests/Fixtures/FooLock3Command.php Tests/Fixtures/FooLock4InvokableCommand.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{PhpArray, Value};
use symfony_console::ConsoleError;
use symfony_console::command::command::{Code, Command, FAILURE, SUCCESS};
use symfony_console::command::invokable_command::Function;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_lock::exception::Result as LockResult;
use symfony_lock::lock::Lock;
use symfony_lock::lock_factory::{DEFAULT_TTL, LockFactory};
use symfony_lock::lock_interface::LockInterface;
use symfony_lock::lockable_trait::{LockFactoryInterface, LockableTrait};
use symfony_lock::store::flock_store::FlockStore;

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
    fn create_lock(&self, _resource: &str) -> Box<dyn LockInterface> {
        self.create_lock_calls.fetch_add(1, Ordering::Relaxed);
        Box::new(NotAcquired)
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
