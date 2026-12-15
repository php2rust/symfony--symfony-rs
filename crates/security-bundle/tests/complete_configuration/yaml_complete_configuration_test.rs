//! Port of `Tests/DependencyInjection/YamlCompleteConfigurationTest.php`: `CompleteConfigurationTestCase`
//! with the Yaml loader.
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/YamlCompleteConfigurationTest.php

use super::{Loader, complete_configuration_test_case as case};

#[test]
fn testAuthenticatorManager() {
    case::testAuthenticatorManager(Loader::Yaml);
}

#[test]
fn testRolesHierarchy() {
    case::testRolesHierarchy(Loader::Yaml);
}

#[test]
fn testUserProviders() {
    case::testUserProviders(Loader::Yaml);
}

#[test]
fn testFirewalls() {
    case::testFirewalls(Loader::Yaml);
}

#[test]
fn testFirewallRequestMatchers() {
    case::testFirewallRequestMatchers(Loader::Yaml);
}

#[test]
fn testUserCheckerAliasIsRegistered() {
    case::testUserCheckerAliasIsRegistered(Loader::Yaml);
}

#[test]
fn testAccess() {
    case::testAccess(Loader::Yaml);
}

#[test]
fn testMerge() {
    case::testMerge(Loader::Yaml);
}

#[test]
fn testHashers() {
    case::testHashers(Loader::Yaml);
}

#[test]
fn testHashersWithLibsodium() {
    case::testHashersWithLibsodium(Loader::Yaml);
}

#[test]
fn testHashersWithArgon2i() {
    case::testHashersWithArgon2i(Loader::Yaml);
}

#[test]
fn testMigratingHasher() {
    case::testMigratingHasher(Loader::Yaml);
}

#[test]
fn testHashersWithBCrypt() {
    case::testHashersWithBCrypt(Loader::Yaml);
}

#[test]
fn testUserCheckerConfig() {
    case::testUserCheckerConfig(Loader::Yaml);
}

#[test]
fn testUserCheckerConfigWithDefaultChecker() {
    case::testUserCheckerConfigWithDefaultChecker(Loader::Yaml);
}

#[test]
fn testUserCheckerConfigWithNoCheckers() {
    case::testUserCheckerConfigWithNoCheckers(Loader::Yaml);
}

#[test]
fn testUserPasswordHasherCommandIsRegistered() {
    case::testUserPasswordHasherCommandIsRegistered(Loader::Yaml);
}

#[test]
fn testDefaultAccessDecisionManagerStrategyIsAffirmative() {
    case::testDefaultAccessDecisionManagerStrategyIsAffirmative(Loader::Yaml);
}

#[test]
fn testCustomAccessDecisionManagerService() {
    case::testCustomAccessDecisionManagerService(Loader::Yaml);
}

#[test]
fn testAccessDecisionManagerServiceAndStrategyCannotBeUsedAtTheSameTime() {
    case::testAccessDecisionManagerServiceAndStrategyCannotBeUsedAtTheSameTime(Loader::Yaml);
}

#[test]
fn testAccessDecisionManagerOptionsAreNotOverriddenByImplicitStrategy() {
    case::testAccessDecisionManagerOptionsAreNotOverriddenByImplicitStrategy(Loader::Yaml);
}

#[test]
fn testAccessDecisionManagerWithStrategyService() {
    case::testAccessDecisionManagerWithStrategyService(Loader::Yaml);
}

#[test]
fn testFirewallUndefinedUserProvider() {
    case::testFirewallUndefinedUserProvider(Loader::Yaml);
}

#[test]
fn testFirewallListenerUndefinedProvider() {
    case::testFirewallListenerUndefinedProvider(Loader::Yaml);
}

#[test]
fn testFirewallWithUserProvider() {
    case::testFirewallWithUserProvider(Loader::Yaml);
}

#[test]
fn testFirewallListenerWithProvider() {
    case::testFirewallListenerWithProvider(Loader::Yaml);
}

#[test]
fn testFirewallLogoutClearSiteData() {
    case::testFirewallLogoutClearSiteData(Loader::Yaml);
}

#[test]
fn testFirewallPatterns() {
    case::testFirewallPatterns(Loader::Yaml);
}

#[test]
fn testAccessTokenOidc() {
    case::testAccessTokenOidc(Loader::Yaml);
}

#[test]
fn testAccessTokenOidcWithEncryption() {
    case::testAccessTokenOidcWithEncryption(Loader::Yaml);
}

#[test]
fn testAccessTokenOidcUserInfoWithDiscovery() {
    case::testAccessTokenOidcUserInfoWithDiscovery(Loader::Yaml);
}
