//! `DecoratedRememberMeHandler` forwards each call to the handler it
//! decorates. Upstream has no test for the class.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_rustfony_security_bundle::remember_me::DecoratedRememberMeHandler;
use symfony_security_core::Error;
use symfony_security_core::user::{InMemoryUser, UserRef};
use symfony_security_http::remember_me::{RememberMeDetails, RememberMeHandlerInterface};

/// A handler that records its calls and returns `user`.
struct Recording {
    calls: Mutex<Vec<String>>,
    user: UserRef,
}

impl Recording {
    fn record(&self, call: String) {
        self.calls.lock().expect("calls").push(call);
    }
}

impl RememberMeHandlerInterface for Recording {
    fn create_remember_me_cookie(&self, user: &UserRef) -> Result<(), Error> {
        self.record(format!("create {}", user.get_user_identifier()));
        Ok(())
    }

    fn consume_remember_me_cookie(&self, details: &RememberMeDetails) -> Result<UserRef, Error> {
        self.record(format!("consume {}", details.get_user_identifier()));
        Ok(Arc::clone(&self.user))
    }

    fn clear_remember_me_cookie(&self) -> Result<(), Error> {
        self.record("clear".to_owned());
        Ok(())
    }
}

fn user() -> UserRef {
    Arc::new(InMemoryUser::new(Some("wouter"), None, Vec::new(), true).expect("user"))
}

#[test]
fn forwards_each_call_to_the_decorated_handler() -> Result<(), Error> {
    let inner = Arc::new(Recording {
        calls: Mutex::new(Vec::new()),
        user: user(),
    });
    let handler = DecoratedRememberMeHandler::new(Arc::<Recording>::clone(&inner));

    handler.create_remember_me_cookie(&user())?;
    let consumed = handler.consume_remember_me_cookie(&RememberMeDetails::new("wouter", 0, "v"))?;
    handler.clear_remember_me_cookie()?;

    assert!(Arc::ptr_eq(&consumed, &inner.user));
    assert_eq!(
        vec!["create wouter", "consume wouter", "clear"],
        *inner.calls.lock().expect("calls")
    );
    Ok(())
}
