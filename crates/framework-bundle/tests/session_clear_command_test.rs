//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\SessionClearCommandTest.php.
//! The mocks are one handler that counts the calls of `clear()`.
//!
//! Upstream: symfony/framework-bundle Tests/Command/SessionClearCommandTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, php_array};
use php2rs_rustfony_framework_bundle::command::session_clear_command::SessionClearCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_http_foundation::exception::{Class, Error};
use symfony_http_foundation::session::storage::handler::clearable_session_handler_interface::ClearableSessionHandlerInterface;
use symfony_http_foundation::session::storage::handler::{HandlerResult, SessionHandlerInterface};

/// `$this->createMock(ClearableSessionHandler::class)`, or a stub of
/// `BareSessionHandler`, which is not clearable.
#[derive(Debug, Default)]
struct MockHandler {
    bare: bool,
    /// The message of the `\LogicException` that `clear()` throws.
    throws: Option<&'static str>,
    clear_calls: AtomicUsize,
}

impl SessionHandlerInterface for MockHandler {
    fn class(&self) -> String {
        "MockObject".to_owned()
    }

    fn open(&self, _: &[u8], _: &[u8]) -> HandlerResult<bool> {
        Ok(false)
    }

    fn close(&self) -> HandlerResult<bool> {
        Ok(false)
    }

    fn read(&self, _: &[u8]) -> HandlerResult<Option<PhpString>> {
        Ok(None)
    }

    fn write(&self, _: &[u8], _: &[u8]) -> HandlerResult<bool> {
        Ok(false)
    }

    fn destroy(&self, _: &[u8]) -> HandlerResult<bool> {
        Ok(false)
    }

    fn gc(&self, _: i64) -> HandlerResult<Option<i64>> {
        Ok(None)
    }

    fn as_clearable(&self) -> Option<&dyn ClearableSessionHandlerInterface> {
        (!self.bare).then_some(self)
    }
}

impl ClearableSessionHandlerInterface for MockHandler {
    fn clear(&self) -> HandlerResult<()> {
        self.clear_calls.fetch_add(1, Ordering::SeqCst);
        match self.throws {
            Some(message) => Err(Arc::new(Error::new(Class::PhpLogic, message))),
            None => Ok(()),
        }
    }
}

/// `new CommandTester(new SessionClearCommand($handler))`.
fn tester(handler: &Arc<MockHandler>) -> CommandTester {
    CommandTester::new(SessionClearCommand::command(Arc::clone(handler) as _).unwrap())
}

fn clear_calls(handler: &MockHandler) -> usize {
    handler.clear_calls.load(Ordering::SeqCst)
}

#[test]
fn testClearSucceeds() {
    let handler = Arc::new(MockHandler::default());

    let mut tester = tester(&handler);
    let status_code = tester
        .execute(php_array!["--force" => true], ExecuteOptions::default())
        .unwrap();

    assert_eq!(0, status_code);
    assert!(tester.get_display(false).unwrap().contains("cleared"));
    assert_eq!(1, clear_calls(&handler));
}

#[test]
fn testUnsupportedHandler() {
    let handler = Arc::new(MockHandler {
        bare: true,
        ..MockHandler::default()
    });

    let mut tester = tester(&handler);
    let status_code = tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, status_code);
    assert!(tester.get_display(false).unwrap().contains("[ERROR]"));
}

#[test]
fn testLogicExceptionIsHandled() {
    let handler = Arc::new(MockHandler {
        throws: Some("Handler cannot clear sessions in this state."),
        ..MockHandler::default()
    });

    let mut tester = tester(&handler);
    let status_code = tester
        .execute(php_array!["--force" => true], ExecuteOptions::default())
        .unwrap();

    assert_eq!(1, status_code);
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .contains("Handler cannot clear sessions in this state.")
    );
    assert_eq!(1, clear_calls(&handler));
}

#[test]
fn testForceSkipsConfirmation() {
    let handler = Arc::new(MockHandler::default());

    let mut tester = tester(&handler);
    tester
        .execute(php_array!["--force" => true], ExecuteOptions::default())
        .unwrap();

    assert_eq!(0, tester.get_status_code().unwrap());
    assert_eq!(1, clear_calls(&handler));
}

#[test]
fn testInteractiveConfirmationDeclinedSkipsClearing() {
    let handler = Arc::new(MockHandler::default());

    let mut tester = tester(&handler);
    tester.set_inputs(["no"]);
    let status_code = tester
        .execute(
            PhpArray::new(),
            ExecuteOptions {
                interactive: Some(true),
                ..ExecuteOptions::default()
            },
        )
        .unwrap();

    assert_eq!(0, status_code);
    assert_eq!(0, clear_calls(&handler));
}
