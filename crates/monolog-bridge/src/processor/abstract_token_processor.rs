//! Port of Symfony\Bridge\Monolog\Processor\AbstractTokenProcessor.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Processor/AbstractTokenProcessor.php
//!
//! The abstract methods `getKey()` and `getToken()` are the
//! [`TokenSource`] trait; [`AbstractTokenProcessor`] is the processor over
//! one.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use monolog::LogRecord;
use monolog::processor::ProcessorInterface;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_security_core::authentication::token::storage::token_storage::TokenStorageInterface;
use symfony_security_core::authentication::token::token_interface::TokenRef;

/// `getKey()` and `getToken()` of a token processor.
pub trait TokenSource: Send + Sync {
    /// `getKey()`.
    fn get_key(&self) -> &'static str;

    /// `getToken()`.
    ///
    /// # Errors
    ///
    /// What the token storage throws.
    fn get_token(
        &self,
        token_storage: &dyn TokenStorageInterface,
    ) -> Result<Option<TokenRef>, Thrown>;
}

/// `AbstractTokenProcessor`.
pub struct AbstractTokenProcessor<S> {
    source: S,
    token_storage: Arc<dyn TokenStorageInterface>,
    processing: AtomicBool,
}

impl<S> std::fmt::Debug for AbstractTokenProcessor<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AbstractTokenProcessor")
            .field("processing", &self.processing)
            .finish_non_exhaustive()
    }
}

impl<S: TokenSource> AbstractTokenProcessor<S> {
    /// `new $class($tokenStorage)`.
    pub fn with_source(source: S, token_storage: Arc<dyn TokenStorageInterface>) -> Self {
        Self {
            source,
            token_storage,
            processing: AtomicBool::new(false),
        }
    }

    /// `__invoke($record)`: a call made while one runs (a record logged
    /// while the token is read) leaves the record as it is.
    ///
    /// # Errors
    ///
    /// What the token storage throws.
    pub fn invoke(&self, mut record: LogRecord) -> Result<LogRecord, Thrown> {
        if self.processing.swap(true, Ordering::SeqCst) {
            return Ok(record);
        }

        let result = self.add_token(&mut record);
        self.processing.store(false, Ordering::SeqCst);
        result.map(|()| record)
    }

    fn add_token(&self, record: &mut LogRecord) -> Result<(), Thrown> {
        let key = self.source.get_key();
        record.extra.insert(key, Value::Null);
        if let Some(token) = self.source.get_token(self.token_storage.as_ref())? {
            let mut data = PhpArray::new();
            data.insert("authenticated", Value::Bool(token.get_user().is_some()));
            data.insert(
                "roles",
                Value::Array(PhpArray::list(
                    token.get_role_names().into_iter().map(Value::from),
                )),
            );
            data.insert("user_identifier", Value::from(token.get_user_identifier()));
            record.extra.insert(key, Value::Array(data));
        }
        Ok(())
    }
}

impl<S: TokenSource> ProcessorInterface for AbstractTokenProcessor<S> {
    fn process(&self, record: LogRecord) -> Result<LogRecord, Thrown> {
        self.invoke(record)
    }
}

/// The token storage's error as a PHP exception.
pub(crate) fn storage_error(e: &symfony_security_core::exception::Error) -> Thrown {
    e.to_thrown()
}
