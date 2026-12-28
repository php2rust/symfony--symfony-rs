//! Port of CsrfTokenManagerTest.php.
//!
//! Upstream: symfony/security-csrf Tests/CsrfTokenManagerTest.php

use std::collections::BTreeSet;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_security_csrf::{
    CsrfToken, CsrfTokenManager, CsrfTokenManagerInterface, Error, Namespace,
};
use symfony_http_foundation::php::with_globals;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestStack;

use crate::mocks::{MockGenerator, MockStorage};

/// `setUp()`: `$_SERVER['HTTPS'] = 'on'` (this thread's superglobal).
fn set_up() {
    with_globals(|g| {
        g.server.insert(Key::from("HTTPS"), Value::from("on"));
    });
}

fn mocks() -> (Arc<MockGenerator>, Arc<MockStorage>) {
    (
        Arc::new(MockGenerator::default()),
        Arc::new(MockStorage::default()),
    )
}

fn manager(
    generator: &Arc<MockGenerator>,
    storage: &Arc<MockStorage>,
    namespace: Namespace,
) -> CsrfTokenManager {
    CsrfTokenManager::new(Some(generator.clone()), Some(storage.clone()), namespace)
}

/// A request stack with `new Request([], [], [], [], [], $server)`.
fn request_stack(server: php2rs_compatibility_tools::value::PhpArray) -> RequestStack {
    let request_stack = RequestStack::default();
    let request = match Request::new(Parameters {
        server,
        ..Parameters::default()
    }) {
        Ok(request) => request,
        Err(e) => panic!("{e}"),
    };
    request_stack.push(php2rs_compatibility_tools::value::Handle::new(request));
    request_stack
}

/// `getEmptyNamespaceMocks()`.
fn empty_namespace_mocks(
    generator: &Arc<MockGenerator>,
    storage: &Arc<MockStorage>,
) -> CsrfTokenManager {
    manager(generator, storage, Namespace::from(""))
}

/// `getHttpsNamespaceMocks()`.
fn https_namespace_mocks(
    generator: &Arc<MockGenerator>,
    storage: &Arc<MockStorage>,
) -> CsrfTokenManager {
    manager(generator, storage, Namespace::SuperGlobal)
}

/// `getCustomNamespaceMocks()`.
fn custom_namespace_mocks(
    generator: &Arc<MockGenerator>,
    storage: &Arc<MockStorage>,
) -> CsrfTokenManager {
    manager(generator, storage, Namespace::from("aNamespace-"))
}

/// `getRequestStackMocks()`.
fn request_stack_mocks(
    generator: &Arc<MockGenerator>,
    storage: &Arc<MockStorage>,
) -> CsrfTokenManager {
    let stack = request_stack(arr!["HTTPS" => "on"]);
    manager(generator, storage, Namespace::RequestStack(stack))
}

/// `getClosureMocks()`.
fn closure_mocks(generator: &Arc<MockGenerator>, storage: &Arc<MockStorage>) -> CsrfTokenManager {
    manager(
        generator,
        storage,
        Namespace::Callable(Arc::new(|| "generated-".to_owned())),
    )
}

/// `getRequestStackWithEmptyNamespaceMocks()`.
fn request_stack_with_empty_namespace_mocks(
    generator: &Arc<MockGenerator>,
    storage: &Arc<MockStorage>,
) -> CsrfTokenManager {
    let stack = request_stack(php2rs_compatibility_tools::value::PhpArray::new());
    manager(generator, storage, Namespace::RequestStack(stack))
}

fn assert_get_non_existing_token(
    namespace: &str,
    manager: &CsrfTokenManager,
    storage: &MockStorage,
    generator: &MockGenerator,
) -> Result<(), Error> {
    let id = format!("{namespace}token_id");
    storage.has_returns(false);
    generator.will_return("TOKEN");

    let token = manager.get_token("token_id")?;

    storage.assert_called("hasToken", 1, &[&id]);
    assert_eq!(1, generator.call_count());
    storage.assert_called("setToken", 1, &[&id, "TOKEN"]);
    assert_eq!("token_id", token.get_id());
    assert_ne!("TOKEN", token.get_value());
    Ok(())
}

fn assert_use_existing_token_if_available(
    namespace: &str,
    manager: &CsrfTokenManager,
    storage: &MockStorage,
    _generator: &MockGenerator,
) -> Result<(), Error> {
    let id = format!("{namespace}token_id");
    storage.has_returns(true);
    storage.get_returns("TOKEN");

    let token = manager.get_token("token_id")?;

    storage.assert_called("hasToken", 1, &[&id]);
    storage.assert_called("getToken", 1, &[&id]);
    assert_eq!("token_id", token.get_id());
    assert_ne!("TOKEN", token.get_value());
    Ok(())
}

/// With stubs (upstream passes `createStub()`s here): the storage has no
/// token and the generator gives `''`.
fn assert_randomize_the_token(
    _namespace: &str,
    manager: &CsrfTokenManager,
    _storage: &MockStorage,
    _generator: &MockGenerator,
) -> Result<(), Error> {
    let mut values = BTreeSet::new();
    let mut lengths = BTreeSet::new();
    for _ in 0..10 {
        let token = manager.get_token("token_id")?;
        values.insert(token.get_value().to_owned());
        lengths.insert(token.get_value().len());
    }

    assert_eq!(10, values.len());
    assert!(lengths.len() > 2, "{lengths:?}");
    Ok(())
}

fn assert_refresh_token_always_returns_new_token(
    namespace: &str,
    manager: &CsrfTokenManager,
    storage: &MockStorage,
    generator: &MockGenerator,
) -> Result<(), Error> {
    let id = format!("{namespace}token_id");
    generator.will_return("TOKEN");

    let token = manager.refresh_token("token_id")?;

    storage.assert_called("hasToken", 0, &[]);
    assert_eq!(1, generator.call_count());
    storage.assert_called("setToken", 1, &[&id, "TOKEN"]);
    assert_eq!("token_id", token.get_id());
    assert_ne!("TOKEN", token.get_value());
    Ok(())
}

fn assert_matching_token_is_valid(
    namespace: &str,
    manager: &CsrfTokenManager,
    storage: &MockStorage,
    _generator: &MockGenerator,
) -> Result<(), Error> {
    let id = format!("{namespace}token_id");
    storage.has_returns(true);
    storage.get_returns("TOKEN");

    let token = manager.get_token("token_id")?;
    assert_ne!("TOKEN", token.get_value());
    assert!(manager.is_token_valid(&token)?);

    storage.assert_called("hasToken", 2, &[&id]);
    storage.assert_called("getToken", 2, &[&id]);
    Ok(())
}

fn assert_matching_token_is_valid_with_legacy_token(
    namespace: &str,
    manager: &CsrfTokenManager,
    storage: &MockStorage,
    _generator: &MockGenerator,
) -> Result<(), Error> {
    let id = format!("{namespace}token_id");
    storage.has_returns(true);
    storage.get_returns("TOKEN");

    assert!(manager.is_token_valid(&CsrfToken::new("token_id", Some("TOKEN")))?);

    storage.assert_called("hasToken", 1, &[&id]);
    storage.assert_called("getToken", 1, &[&id]);
    Ok(())
}

fn assert_non_matching_token_is_not_valid(
    namespace: &str,
    manager: &CsrfTokenManager,
    storage: &MockStorage,
    _generator: &MockGenerator,
) -> Result<(), Error> {
    let id = format!("{namespace}token_id");
    storage.has_returns(true);
    storage.get_returns("TOKEN");

    assert!(!manager.is_token_valid(&CsrfToken::new("token_id", Some("FOOBAR")))?);

    storage.assert_called("hasToken", 1, &[&id]);
    storage.assert_called("getToken", 1, &[&id]);
    Ok(())
}

fn assert_non_existing_token_is_not_valid(
    namespace: &str,
    manager: &CsrfTokenManager,
    storage: &MockStorage,
    _generator: &MockGenerator,
) -> Result<(), Error> {
    let id = format!("{namespace}token_id");
    storage.has_returns(false);

    assert!(!manager.is_token_valid(&CsrfToken::new("token_id", Some("FOOBAR")))?);

    storage.assert_called("hasToken", 1, &[&id]);
    storage.assert_called("getToken", 0, &[]);
    Ok(())
}

fn assert_remove_token(
    namespace: &str,
    manager: &CsrfTokenManager,
    storage: &MockStorage,
    _generator: &MockGenerator,
) -> Result<(), Error> {
    let id = format!("{namespace}token_id");
    storage.remove_returns("REMOVED_TOKEN");

    assert_eq!(
        Some("REMOVED_TOKEN".to_owned()),
        manager.remove_token("token_id")?
    );

    storage.assert_called("removeToken", 1, &[&id]);
    Ok(())
}

#[test]
fn testTokenShouldNotTriggerDivisionByZero() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = manager(&generator, &storage, Namespace::SuperGlobal);

    // Scenario: the token that was returned is abc.def.ghi, and gets modified in the browser to abc..ghi
    storage.has_returns(true);
    storage.get_returns("def");

    assert!(!manager.is_token_valid(&CsrfToken::new("token_id", Some("abc..ghi")))?);

    storage.assert_called("hasToken", 1, &["https-token_id"]);
    storage.assert_called("getToken", 1, &["https-token_id"]);
    Ok(())
}

#[test]
fn testNamespaced() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    generator.will_return("random");
    let _request_stack = request_stack(arr!["HTTPS" => "on"]);

    let manager = manager(&generator, &storage, Namespace::SuperGlobal);

    let token = manager.get_token("foo")?;
    assert_eq!("foo", token.get_id());
    assert_eq!(1, generator.call_count());
    Ok(())
}

#[test]
fn testGetNonExistingTokenEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = empty_namespace_mocks(&generator, &storage);
    assert_get_non_existing_token("", &manager, &storage, &generator)
}

#[test]
fn testGetNonExistingTokenHttpsNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = https_namespace_mocks(&generator, &storage);
    assert_get_non_existing_token("https-", &manager, &storage, &generator)
}

#[test]
fn testGetNonExistingTokenCustomNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = custom_namespace_mocks(&generator, &storage);
    assert_get_non_existing_token("aNamespace-", &manager, &storage, &generator)
}

#[test]
fn testGetNonExistingTokenRequestStack() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_mocks(&generator, &storage);
    assert_get_non_existing_token("https-", &manager, &storage, &generator)
}

#[test]
fn testGetNonExistingTokenClosure() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = closure_mocks(&generator, &storage);
    assert_get_non_existing_token("generated-", &manager, &storage, &generator)
}

#[test]
fn testGetNonExistingTokenRequestStackEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_with_empty_namespace_mocks(&generator, &storage);
    assert_get_non_existing_token("", &manager, &storage, &generator)
}

#[test]
fn testUseExistingTokenIfAvailableEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = empty_namespace_mocks(&generator, &storage);
    assert_use_existing_token_if_available("", &manager, &storage, &generator)
}

#[test]
fn testUseExistingTokenIfAvailableHttpsNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = https_namespace_mocks(&generator, &storage);
    assert_use_existing_token_if_available("https-", &manager, &storage, &generator)
}

#[test]
fn testUseExistingTokenIfAvailableCustomNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = custom_namespace_mocks(&generator, &storage);
    assert_use_existing_token_if_available("aNamespace-", &manager, &storage, &generator)
}

#[test]
fn testUseExistingTokenIfAvailableRequestStack() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_mocks(&generator, &storage);
    assert_use_existing_token_if_available("https-", &manager, &storage, &generator)
}

#[test]
fn testUseExistingTokenIfAvailableClosure() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = closure_mocks(&generator, &storage);
    assert_use_existing_token_if_available("generated-", &manager, &storage, &generator)
}

#[test]
fn testUseExistingTokenIfAvailableRequestStackEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_with_empty_namespace_mocks(&generator, &storage);
    assert_use_existing_token_if_available("", &manager, &storage, &generator)
}

#[test]
fn testRandomizeTheTokenEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = empty_namespace_mocks(&generator, &storage);
    assert_randomize_the_token("", &manager, &storage, &generator)
}

#[test]
fn testRandomizeTheTokenHttpsNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = https_namespace_mocks(&generator, &storage);
    assert_randomize_the_token("https-", &manager, &storage, &generator)
}

#[test]
fn testRandomizeTheTokenCustomNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = custom_namespace_mocks(&generator, &storage);
    assert_randomize_the_token("aNamespace-", &manager, &storage, &generator)
}

#[test]
fn testRandomizeTheTokenRequestStack() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_mocks(&generator, &storage);
    assert_randomize_the_token("https-", &manager, &storage, &generator)
}

#[test]
fn testRandomizeTheTokenClosure() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = closure_mocks(&generator, &storage);
    assert_randomize_the_token("generated-", &manager, &storage, &generator)
}

#[test]
fn testRandomizeTheTokenRequestStackEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_with_empty_namespace_mocks(&generator, &storage);
    assert_randomize_the_token("", &manager, &storage, &generator)
}

#[test]
fn testRefreshTokenAlwaysReturnsNewTokenEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = empty_namespace_mocks(&generator, &storage);
    assert_refresh_token_always_returns_new_token("", &manager, &storage, &generator)
}

#[test]
fn testRefreshTokenAlwaysReturnsNewTokenHttpsNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = https_namespace_mocks(&generator, &storage);
    assert_refresh_token_always_returns_new_token("https-", &manager, &storage, &generator)
}

#[test]
fn testRefreshTokenAlwaysReturnsNewTokenCustomNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = custom_namespace_mocks(&generator, &storage);
    assert_refresh_token_always_returns_new_token("aNamespace-", &manager, &storage, &generator)
}

#[test]
fn testRefreshTokenAlwaysReturnsNewTokenRequestStack() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_mocks(&generator, &storage);
    assert_refresh_token_always_returns_new_token("https-", &manager, &storage, &generator)
}

#[test]
fn testRefreshTokenAlwaysReturnsNewTokenClosure() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = closure_mocks(&generator, &storage);
    assert_refresh_token_always_returns_new_token("generated-", &manager, &storage, &generator)
}

#[test]
fn testRefreshTokenAlwaysReturnsNewTokenRequestStackEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_with_empty_namespace_mocks(&generator, &storage);
    assert_refresh_token_always_returns_new_token("", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = empty_namespace_mocks(&generator, &storage);
    assert_matching_token_is_valid("", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidHttpsNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = https_namespace_mocks(&generator, &storage);
    assert_matching_token_is_valid("https-", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidCustomNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = custom_namespace_mocks(&generator, &storage);
    assert_matching_token_is_valid("aNamespace-", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidRequestStack() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_mocks(&generator, &storage);
    assert_matching_token_is_valid("https-", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidClosure() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = closure_mocks(&generator, &storage);
    assert_matching_token_is_valid("generated-", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidRequestStackEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_with_empty_namespace_mocks(&generator, &storage);
    assert_matching_token_is_valid("", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidWithLegacyTokenEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = empty_namespace_mocks(&generator, &storage);
    assert_matching_token_is_valid_with_legacy_token("", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidWithLegacyTokenHttpsNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = https_namespace_mocks(&generator, &storage);
    assert_matching_token_is_valid_with_legacy_token("https-", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidWithLegacyTokenCustomNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = custom_namespace_mocks(&generator, &storage);
    assert_matching_token_is_valid_with_legacy_token("aNamespace-", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidWithLegacyTokenRequestStack() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_mocks(&generator, &storage);
    assert_matching_token_is_valid_with_legacy_token("https-", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidWithLegacyTokenClosure() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = closure_mocks(&generator, &storage);
    assert_matching_token_is_valid_with_legacy_token("generated-", &manager, &storage, &generator)
}

#[test]
fn testMatchingTokenIsValidWithLegacyTokenRequestStackEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_with_empty_namespace_mocks(&generator, &storage);
    assert_matching_token_is_valid_with_legacy_token("", &manager, &storage, &generator)
}

#[test]
fn testNonMatchingTokenIsNotValidEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = empty_namespace_mocks(&generator, &storage);
    assert_non_matching_token_is_not_valid("", &manager, &storage, &generator)
}

#[test]
fn testNonMatchingTokenIsNotValidHttpsNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = https_namespace_mocks(&generator, &storage);
    assert_non_matching_token_is_not_valid("https-", &manager, &storage, &generator)
}

#[test]
fn testNonMatchingTokenIsNotValidCustomNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = custom_namespace_mocks(&generator, &storage);
    assert_non_matching_token_is_not_valid("aNamespace-", &manager, &storage, &generator)
}

#[test]
fn testNonMatchingTokenIsNotValidRequestStack() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_mocks(&generator, &storage);
    assert_non_matching_token_is_not_valid("https-", &manager, &storage, &generator)
}

#[test]
fn testNonMatchingTokenIsNotValidClosure() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = closure_mocks(&generator, &storage);
    assert_non_matching_token_is_not_valid("generated-", &manager, &storage, &generator)
}

#[test]
fn testNonMatchingTokenIsNotValidRequestStackEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_with_empty_namespace_mocks(&generator, &storage);
    assert_non_matching_token_is_not_valid("", &manager, &storage, &generator)
}

#[test]
fn testNonExistingTokenIsNotValidEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = empty_namespace_mocks(&generator, &storage);
    assert_non_existing_token_is_not_valid("", &manager, &storage, &generator)
}

#[test]
fn testNonExistingTokenIsNotValidHttpsNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = https_namespace_mocks(&generator, &storage);
    assert_non_existing_token_is_not_valid("https-", &manager, &storage, &generator)
}

#[test]
fn testNonExistingTokenIsNotValidCustomNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = custom_namespace_mocks(&generator, &storage);
    assert_non_existing_token_is_not_valid("aNamespace-", &manager, &storage, &generator)
}

#[test]
fn testNonExistingTokenIsNotValidRequestStack() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_mocks(&generator, &storage);
    assert_non_existing_token_is_not_valid("https-", &manager, &storage, &generator)
}

#[test]
fn testNonExistingTokenIsNotValidClosure() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = closure_mocks(&generator, &storage);
    assert_non_existing_token_is_not_valid("generated-", &manager, &storage, &generator)
}

#[test]
fn testNonExistingTokenIsNotValidRequestStackEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_with_empty_namespace_mocks(&generator, &storage);
    assert_non_existing_token_is_not_valid("", &manager, &storage, &generator)
}

#[test]
fn testRemoveTokenEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = empty_namespace_mocks(&generator, &storage);
    assert_remove_token("", &manager, &storage, &generator)
}

#[test]
fn testRemoveTokenHttpsNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = https_namespace_mocks(&generator, &storage);
    assert_remove_token("https-", &manager, &storage, &generator)
}

#[test]
fn testRemoveTokenCustomNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = custom_namespace_mocks(&generator, &storage);
    assert_remove_token("aNamespace-", &manager, &storage, &generator)
}

#[test]
fn testRemoveTokenRequestStack() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_mocks(&generator, &storage);
    assert_remove_token("https-", &manager, &storage, &generator)
}

#[test]
fn testRemoveTokenClosure() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = closure_mocks(&generator, &storage);
    assert_remove_token("generated-", &manager, &storage, &generator)
}

#[test]
fn testRemoveTokenRequestStackEmptyNamespace() -> Result<(), Error> {
    set_up();
    let (generator, storage) = mocks();
    let manager = request_stack_with_empty_namespace_mocks(&generator, &storage);
    assert_remove_token("", &manager, &storage, &generator)
}
