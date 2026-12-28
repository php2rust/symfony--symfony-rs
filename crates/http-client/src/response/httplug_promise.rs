//! Port of Symfony\Component\HttpClient\Response\HttplugPromise.php: an
//! `Http\Promise\Promise` over a Guzzle promise.
//!
//! The promise is a PHP object (`Http\Promise\Promise`), so a callback can
//! return one and the Guzzle chain follows it as a thenable.
//! [`register`] makes `php_http_promise::as_promise()` know the type, as
//! `wait()` needs for `instanceof HttplugPromiseInterface`.
//!
//! Upstream: symfony/http-client Response/HttplugPromise.php

use std::fmt;
use std::sync::{Arc, Weak};

use guzzle_promises::create as guzzle_create;
use guzzle_promises::promise_interface::{
    self as guzzle, PromiseRef as GuzzlePromiseRef, State as GuzzleState,
};
use php_http_promise::promise::{
    PROMISE_INTERFACE, PROMISE_METHODS, call_promise_method, register_promise_type, to_thrown,
};
use php_http_promise::{Callback, Promise, PromiseRef, State, Throws, as_promise};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// `HttplugPromise`.
pub struct HttplugPromise {
    promise: GuzzlePromiseRef,
    this: Weak<Self>,
}

impl HttplugPromise {
    /// The fully qualified class name.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpClient\\Response\\HttplugPromise";

    /// `new HttplugPromise($promise)`.
    pub fn new(promise: GuzzlePromiseRef) -> Arc<Self> {
        register();
        Arc::new_cyclic(|this| Self {
            promise,
            this: this.clone(),
        })
    }

    /// The `HttplugPromise` a PHP value holds, if it is one.
    pub fn from_value(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref()
    }

    /// `cancel()`.
    ///
    /// # Errors
    ///
    /// What the cancel function of the promise throws.
    pub fn cancel(&self) -> Throws<()> {
        self.promise.cancel()
    }

    /// `wrapThenCallback($callback)`: `Create::promiseFor($callback($value))`.
    fn wrap_then_callback(callback: Option<Callback>) -> Option<guzzle::Callback> {
        let callback = callback?;
        Some(guzzle::callback(move |value| {
            Ok(guzzle_create::promise_for(callback(value)?).to_value())
        }))
    }
}

/// Makes `php_http_promise::as_promise()` know [`HttplugPromise`].
pub fn register() {
    register_promise_type::<HttplugPromise>();
}

impl fmt::Debug for HttplugPromise {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::CLASS)
    }
}

impl Promise for HttplugPromise {
    fn then(
        &self,
        on_fulfilled: Option<Callback>,
        on_rejected: Option<Callback>,
    ) -> Throws<PromiseRef> {
        Ok(Self::new(self.promise.then(
            Self::wrap_then_callback(on_fulfilled),
            Self::wrap_then_callback(on_rejected),
        )))
    }

    fn get_state(&self) -> State {
        match self.promise.get_state() {
            GuzzleState::Pending => State::Pending,
            GuzzleState::Fulfilled => State::Fulfilled,
            GuzzleState::Rejected => State::Rejected,
        }
    }

    /// `wait($unwrap)`: waits on a promise that the result is, too.
    fn wait(&self, unwrap: bool) -> Throws<Value> {
        let mut result = self.promise.wait(unwrap)?;
        loop {
            if let Some(promise) = as_promise(&result) {
                result = promise.wait(unwrap)?;
            } else if let Some(promise) = guzzle::as_promise(&result) {
                result = promise.wait(unwrap)?;
            } else {
                return Ok(result);
            }
        }
    }

    fn to_value(&self) -> Value {
        self.this.upgrade().map_or(Value::Null, |this| {
            Value::Object(this as php2rs_compatibility_tools::value::Object)
        })
    }
}

impl PhpObject for HttplugPromise {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        matches!(
            class.trim_start_matches('\\'),
            Self::CLASS | PROMISE_INTERFACE
        )
    }

    fn methods(&self) -> Vec<String> {
        PROMISE_METHODS
            .iter()
            .chain(&["cancel"])
            .map(|m| (*m).to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("cancel") {
            return Some(
                self.cancel()
                    .map(|()| Value::Null)
                    .map_err(|e| to_thrown(&e)),
            );
        }
        call_promise_method(self, Self::CLASS, name, arguments)
    }
}
