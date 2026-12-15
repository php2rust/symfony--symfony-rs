//! Port of `Tests/DependencyInjection/PhpCompleteConfigurationTest.php`: `CompleteConfigurationTestCase`
//! with the Php loader.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/PhpCompleteConfigurationTest.php

use super::{Loader, complete_configuration_test_case as case};

#[test]
fn testAuthenticatorManager() {
    case::testAuthenticatorManager(Loader::Php);
}

#[test]
fn testRolesHierarchy() {
    case::testRolesHierarchy(Loader::Php);
}

#[test]
fn testUserProviders() {
    case::testUserProviders(Loader::Php);
}

#[test]
fn testFirewalls() {
    case::testFirewalls(Loader::Php);
}

#[test]
fn testFirewallRequestMatchers() {
    case::testFirewallRequestMatchers(Loader::Php);
}

#[test]
fn testUserCheckerAliasIsRegistered() {
    case::testUserCheckerAliasIsRegistered(Loader::Php);
}

#[test]
fn testAccess() {
    case::testAccess(Loader::Php);
}

#[test]
fn testMerge() {
    case::testMerge(Loader::Php);
}

#[test]
fn testHashers() {
    case::testHashers(Loader::Php);
}

#[test]
fn testHashersWithLibsodium() {
    case::testHashersWithLibsodium(Loader::Php);
}

#[test]
fn testHashersWithArgon2i() {
    case::testHashersWithArgon2i(Loader::Php);
}

#[test]
fn testMigratingHasher() {
    case::testMigratingHasher(Loader::Php);
}

#[test]
fn testHashersWithBCrypt() {
    case::testHashersWithBCrypt(Loader::Php);
}

#[test]
fn testUserCheckerConfig() {
    case::testUserCheckerConfig(Loader::Php);
}

#[test]
fn testUserCheckerConfigWithDefaultChecker() {
    case::testUserCheckerConfigWithDefaultChecker(Loader::Php);
}

#[test]
fn testUserCheckerConfigWithNoCheckers() {
    case::testUserCheckerConfigWithNoCheckers(Loader::Php);
}

#[test]
fn testUserPasswordHasherCommandIsRegistered() {
    case::testUserPasswordHasherCommandIsRegistered(Loader::Php);
}

#[test]
fn testDefaultAccessDecisionManagerStrategyIsAffirmative() {
    case::testDefaultAccessDecisionManagerStrategyIsAffirmative(Loader::Php);
}

#[test]
fn testCustomAccessDecisionManagerService() {
    case::testCustomAccessDecisionManagerService(Loader::Php);
}

#[test]
fn testAccessDecisionManagerServiceAndStrategyCannotBeUsedAtTheSameTime() {
    case::testAccessDecisionManagerServiceAndStrategyCannotBeUsedAtTheSameTime(Loader::Php);
}

#[test]
fn testAccessDecisionManagerOptionsAreNotOverriddenByImplicitStrategy() {
    case::testAccessDecisionManagerOptionsAreNotOverriddenByImplicitStrategy(Loader::Php);
}

#[test]
fn testAccessDecisionManagerWithStrategyService() {
    case::testAccessDecisionManagerWithStrategyService(Loader::Php);
}

#[test]
fn testFirewallUndefinedUserProvider() {
    case::testFirewallUndefinedUserProvider(Loader::Php);
}

#[test]
fn testFirewallListenerUndefinedProvider() {
    case::testFirewallListenerUndefinedProvider(Loader::Php);
}

#[test]
fn testFirewallWithUserProvider() {
    case::testFirewallWithUserProvider(Loader::Php);
}

#[test]
fn testFirewallListenerWithProvider() {
    case::testFirewallListenerWithProvider(Loader::Php);
}

#[test]
fn testFirewallLogoutClearSiteData() {
    case::testFirewallLogoutClearSiteData(Loader::Php);
}

#[test]
fn testFirewallPatterns() {
    case::testFirewallPatterns(Loader::Php);
}

#[test]
fn testAccessTokenOidc() {
    case::testAccessTokenOidc(Loader::Php);
}

#[test]
fn testAccessTokenOidcWithEncryption() {
    case::testAccessTokenOidcWithEncryption(Loader::Php);
}

#[test]
fn testAccessTokenOidcUserInfoWithDiscovery() {
    case::testAccessTokenOidcUserInfoWithDiscovery(Loader::Php);
}
