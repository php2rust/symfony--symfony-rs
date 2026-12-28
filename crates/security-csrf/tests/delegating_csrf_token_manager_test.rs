//! Port of Symfony\Component\Security\Csrf\Tests\DelegatingCsrfTokenManagerTest.php.
//!
//! Upstream: symfony/security-csrf Tests/DelegatingCsrfTokenManagerTest.php

#![allow(clippy::unwrap_used, reason = "a panic is a test failure")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_rustfony_security_csrf::values::token_manager_value;
use php2rs_rustfony_security_csrf::{
    CsrfToken, CsrfTokenManagerInterface, DelegatingCsrfTokenManager, Error,
};
use psr_container::{ContainerInterface, Throwable};

/// `createMock(CsrfTokenManagerInterface::class)`: the calls with their
/// token id, and one answer for each method.
#[derive(Debug)]
struct MockManager {
    valid: bool,
    calls: Mutex<Vec<(&'static str, String)>>,
}

impl MockManager {
    fn new(valid: bool) -> Arc<Self> {
        Arc::new(Self {
            valid,
            calls: Mutex::default(),
        })
    }

    fn call(&self, method: &'static str, token_id: &str) {
        self.calls
            .lock()
            .unwrap()
            .push((method, token_id.to_owned()));
    }

    fn calls(&self) -> Vec<(&'static str, String)> {
        self.calls.lock().unwrap().clone()
    }
}

impl CsrfTokenManagerInterface for MockManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        self.call("getToken", token_id);
        Ok(CsrfToken::new(token_id, Some("T0K3N")))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, Error> {
        self.call("refreshToken", token_id);
        Ok(CsrfToken::new(token_id, Some("FR3SH")))
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, Error> {
        self.call("removeToken", token_id);
        Ok(Some("T0K3N".to_owned()))
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, Error> {
        self.call("isTokenValid", token.get_id());
        Ok(self.valid)
    }
}

/// `createLocator($managers)`.
struct Locator(HashMap<&'static str, Arc<MockManager>>);

impl ContainerInterface for Locator {
    fn get(&self, id: &[u8]) -> Result<Value, Throwable> {
        let manager = self.0.iter().find(|(name, _)| name.as_bytes() == id);
        let Some((_, manager)) = manager else {
            let id = String::from_utf8_lossy(id);
            return Err(Arc::new(Thrown::new(
                "Error",
                format!("Undefined array key \"{id}\""),
                0,
            )));
        };
        Ok(token_manager_value(manager.clone()))
    }

    fn has(&self, id: &[u8]) -> bool {
        self.0.keys().any(|name| name.as_bytes() == id)
    }
}

/// Each method was called once, with this token id.
fn once_each(token_id: &str) -> Vec<(&'static str, String)> {
    ["getToken", "refreshToken", "removeToken", "isTokenValid"]
        .map(|method| (method, token_id.to_owned()))
        .to_vec()
}

#[test]
fn testTokensAreHandledByTheManagerRegisteredForTheirId() {
    let logout_manager = MockManager::new(true);
    let fallback_manager = MockManager::new(true);
    let locator = Locator(HashMap::from([("logout", Arc::clone(&logout_manager))]));

    let manager = DelegatingCsrfTokenManager::new(fallback_manager.clone(), Arc::new(locator));

    assert_eq!("T0K3N", manager.get_token("logout").unwrap().get_value());
    assert_eq!(
        "FR3SH",
        manager.refresh_token("logout").unwrap().get_value()
    );
    assert_eq!(
        Some("T0K3N"),
        manager.remove_token("logout").unwrap().as_deref()
    );
    assert!(
        manager
            .is_token_valid(&CsrfToken::new("logout", Some("T0K3N")))
            .unwrap()
    );
    assert_eq!(once_each("logout"), logout_manager.calls());
    assert_eq!(0, fallback_manager.calls().len());
}

#[test]
fn testTokensWithNoDedicatedManagerAreHandledByTheDecoratedOne() {
    let logout_manager = MockManager::new(false);
    let fallback_manager = MockManager::new(false);
    let locator = Locator(HashMap::from([("logout", Arc::clone(&logout_manager))]));

    let manager = DelegatingCsrfTokenManager::new(fallback_manager.clone(), Arc::new(locator));

    assert_eq!("T0K3N", manager.get_token("submit").unwrap().get_value());
    assert_eq!(
        "FR3SH",
        manager.refresh_token("submit").unwrap().get_value()
    );
    assert_eq!(
        Some("T0K3N"),
        manager.remove_token("submit").unwrap().as_deref()
    );
    assert!(
        !manager
            .is_token_valid(&CsrfToken::new("submit", Some("T0K3N")))
            .unwrap()
    );
    assert_eq!(once_each("submit"), fallback_manager.calls());
    assert_eq!(0, logout_manager.calls().len());
}
