//! Port of Symfony\Bridge\Monolog\Tests\Processor\TokenProcessorTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Tests/Processor/TokenProcessorTest.php

use std::sync::{Arc, Mutex, OnceLock, Weak};

use monolog::LogRecord;
use php2rs_compatibility_tools::value::{Key, Value, php_array};
use php2rs_rustfony_monolog_bridge::processor::TokenProcessor;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::{TokenStorage, TokenStorageInterface};
use symfony_security_core::exception::Error;

use crate::record_factory::create;
use crate::security::username_password_token;

#[test]
fn testProcessor() {
    let token = username_password_token("user", "ROLE_USER");
    let token_storage = Arc::new(TokenStorage::new());
    token_storage.set_token(Some(Arc::clone(&token))).unwrap();

    let processor = TokenProcessor::new(token_storage);
    let record = processor.invoke(create()).unwrap();

    let Some(Value::Array(data)) = record.extra.get(&Key::from("token")) else {
        panic!("no token in {:?}", record.extra);
    };
    assert_eq!(
        Some(&Value::from(token.get_user_identifier())),
        data.get(&Key::from("user_identifier"))
    );
    assert_eq!(
        Some(&Value::Array(php_array!["ROLE_USER"])),
        data.get(&Key::from("roles"))
    );
}

/// `$this->createStub(TokenStorageInterface::class)` whose `getToken()`
/// logs a record through the processor and returns `null`.
#[derive(Default)]
struct ReentrantTokenStorage {
    processor: OnceLock<Weak<TokenProcessor>>,
    inner_record: Mutex<Option<LogRecord>>,
}

impl TokenStorageInterface for ReentrantTokenStorage {
    fn get_token(&self) -> Result<Option<TokenRef>, Error> {
        // Simulate a re-entrant log call triggered during token resolution
        // (e.g. firewall initializer → EntityManager construction → deprecation warning)
        let processor = self.processor.get().and_then(Weak::upgrade).unwrap();
        let mut inner_record = self.inner_record.lock().unwrap();
        let record = inner_record.take().unwrap();
        *inner_record = Some(processor.invoke(record).unwrap());
        Ok(None)
    }

    fn set_token(&self, _: Option<TokenRef>) -> Result<(), Error> {
        Ok(())
    }
}

#[test]
fn testReentrantCallIsSkipped() {
    let token_storage = Arc::new(ReentrantTokenStorage {
        inner_record: Mutex::new(Some(create())),
        ..ReentrantTokenStorage::default()
    });
    let processor = Arc::new(TokenProcessor::new(
        Arc::clone(&token_storage) as Arc<dyn TokenStorageInterface>
    ));
    token_storage
        .processor
        .set(Arc::downgrade(&processor))
        .unwrap();

    let outer_record = processor.invoke(create()).unwrap();

    // Outer call completed and set the key (to null since getToken() returned null)
    assert_eq!(
        Some(&Value::Null),
        outer_record.extra.get(&Key::from("token"))
    );

    // Re-entrant call was silently dropped — record passed through unchanged
    let inner_record = token_storage.inner_record.lock().unwrap().take().unwrap();
    assert!(!inner_record.extra.contains_key(&Key::from("token")));
}
