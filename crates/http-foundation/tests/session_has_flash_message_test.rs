//! Port of SessionHasFlashMessageTest.php at symfony/http-foundation. Names and assertions
//! are PHPUnit's.
//!
//! Upstream: symfony/http-foundation Tests/Test/Constraint/SessionHasFlashMessageTest.php
#![allow(clippy::unwrap_used, reason = "test code; a panic is a test failure")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_foundation::exception::{Class, Error as HttpError, Result};
use php2rs_rustfony_http_foundation::request::Request;
use php2rs_rustfony_http_foundation::session::Session;
use php2rs_rustfony_http_foundation::session::flash_bag_aware_session_interface::FlashBagAwareSessionInterface;
use php2rs_rustfony_http_foundation::session::session_bag_interface::SessionBagInterface;
use php2rs_rustfony_http_foundation::session::session_interface::SessionInterface;
use php2rs_rustfony_http_foundation::session::storage::metadata_bag::MetadataBag;
use php2rs_rustfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use php2rs_rustfony_http_foundation::test::constraint::{
    Constraint, Error, SessionHasFlashMessage,
};

/// `provideMessages()`.
fn provide_messages() -> [Value; 2] {
    [
        Value::string("bar"),
        Value::Array(PhpArray::list([Value::string("bar"), Value::string("baz")])),
    ]
}

/// `\is_string($flashMessages) ? $flashMessages : implode(', ', $flashMessages)`.
fn listed(messages: &Value) -> &'static str {
    if matches!(messages, Value::String(_)) {
        "bar"
    } else {
        "bar, baz"
    }
}

/// `new Session(new MockArraySessionStorage())`.
fn session() -> Arc<Session> {
    Arc::new(
        Session::new(
            Arc::new(MockArraySessionStorage::default()),
            None,
            None,
            None,
        )
        .unwrap(),
    )
}

fn message(result: std::result::Result<bool, Error>) -> String {
    let Err(Error::ExpectationFailed(message)) = result else {
        panic!("ExpectationFailedException expected");
    };
    message
}

/// `$this->createStub(SessionInterface::class)`: every method returns its
/// type's default; it is not a `FlashBagAwareSessionInterface`.
#[derive(Debug)]
struct SessionStub;

impl SessionInterface for SessionStub {
    fn start(&self) -> Result<bool> {
        Ok(false)
    }
    fn get_id(&self) -> String {
        String::new()
    }
    fn set_id(&self, _id: &str) -> Result<()> {
        Ok(())
    }
    fn get_name(&self) -> String {
        String::new()
    }
    fn set_name(&self, _name: &str) -> Result<()> {
        Ok(())
    }
    fn invalidate(&self, _lifetime: Option<i64>) -> Result<bool> {
        Ok(false)
    }
    fn migrate(&self, _destroy: bool, _lifetime: Option<i64>) -> Result<bool> {
        Ok(false)
    }
    fn save(&self) -> Result<()> {
        Ok(())
    }
    fn has(&self, _name: &str) -> Result<bool> {
        Ok(false)
    }
    fn get(&self, _name: &str, _default: Value) -> Result<Value> {
        Ok(Value::Null)
    }
    fn set(&self, _name: &str, _value: Value) -> Result<()> {
        Ok(())
    }
    fn all(&self) -> Result<PhpArray> {
        Ok(PhpArray::new())
    }
    fn replace(&self, _attributes: &PhpArray) -> Result<()> {
        Ok(())
    }
    fn remove(&self, _name: &str) -> Result<Value> {
        Ok(Value::Null)
    }
    fn clear(&self) -> Result<()> {
        Ok(())
    }
    fn is_started(&self) -> bool {
        false
    }
    fn register_bag(&self, _bag: Arc<dyn SessionBagInterface>) -> Result<()> {
        Ok(())
    }
    fn get_bag(&self, _name: &str) -> Result<Arc<dyn SessionBagInterface>> {
        Err(HttpError::new(Class::PhpLogic, "a stub has no bag"))
    }
    fn get_metadata_bag(&self) -> Arc<MetadataBag> {
        Arc::new(MetadataBag::default())
    }
}

#[test]
fn testSuccessfulCase() {
    for flash_messages in provide_messages() {
        let mut request = Request::default();
        let session = session();
        request.set_session(session.clone());

        session
            .get_flash_bag()
            .unwrap()
            .set("foo", Value::string("bar"))
            .unwrap();

        let constraint = SessionHasFlashMessage::new("foo", flash_messages).unwrap();
        assert!(constraint.evaluate(&request, "", true).unwrap());
    }
}

#[test]
fn testNoMessage() {
    for flash_messages in provide_messages() {
        let mut request = Request::default();
        request.set_session(session());

        let listed = listed(&flash_messages);
        let constraint = SessionHasFlashMessage::new("foo", flash_messages).unwrap();

        assert!(message(constraint.evaluate(&request, "", false)).contains(&format!(
            "Failed asserting that session has flash message of type \"foo\" containing: {listed}."
        )));
    }
}

#[test]
fn testNoSession() {
    for flash_messages in provide_messages() {
        let request = Request::default();

        let listed = listed(&flash_messages);
        let constraint = SessionHasFlashMessage::new("foo", flash_messages).unwrap();

        assert!(message(constraint.evaluate(&request, "", false)).contains(&format!(
            "Failed asserting that session has flash message of type \"foo\" containing: {listed}, because the Request does not have a Session."
        )));
    }
}

#[test]
fn testNoFlashBag() {
    for flash_messages in provide_messages() {
        let mut request = Request::default();
        request.set_session(Arc::new(SessionStub));

        let listed = listed(&flash_messages);
        let constraint = SessionHasFlashMessage::new("foo", flash_messages).unwrap();

        assert!(message(constraint.evaluate(&request, "", false)).contains(&format!(
            "Failed asserting that session has flash message of type \"foo\" containing: {listed}, because the Session does not have a FlashBag"
        )));
    }
}
