//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\PhpFrameworkExtensionTest.php:
//! `FrameworkExtensionTestCase`'s tests (`test_case.rs`) on the
//! `Fixtures/php` files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/PhpFrameworkExtensionTest.php

use crate::harness::{Loader, run};
use crate::test_case;

#[test]
fn testFormCsrfProtection() {
    run(Loader::Php, test_case::testFormCsrfProtection);
}

#[test]
fn testFormCsrfProtectionWithCsrfDisabled() {
    run(
        Loader::Php,
        test_case::testFormCsrfProtectionWithCsrfDisabled,
    );
}

#[test]
fn testPropertyAccessWithDefaultValue() {
    run(Loader::Php, test_case::testPropertyAccessWithDefaultValue);
}

#[test]
fn testHttpMethodOverride() {
    run(Loader::Php, test_case::testHttpMethodOverride);
}

#[test]
fn testAllowedHttpMethodOverride() {
    run(Loader::Php, test_case::testAllowedHttpMethodOverride);
}

#[test]
fn testAllowedHttpMethodOverrideWithSpecificMethods() {
    run(
        Loader::Php,
        test_case::testAllowedHttpMethodOverrideWithSpecificMethods,
    );
}

#[test]
fn testEsi() {
    run(Loader::Php, test_case::testEsi);
}

#[test]
fn testEsiDisabled() {
    run(Loader::Php, test_case::testEsiDisabled);
}

#[test]
fn testPropertyAccessWithOverriddenValues() {
    run(
        Loader::Php,
        test_case::testPropertyAccessWithOverriddenValues,
    );
}

#[test]
fn testPropertyAccessCache() {
    run(Loader::Php, test_case::testPropertyAccessCache);
}

#[test]
fn testPropertyAccessCacheWithDebug() {
    run(Loader::Php, test_case::testPropertyAccessCacheWithDebug);
}

#[test]
fn testRequestAndSessionValueResolversRunBeforeEntityValueResolver() {
    run(
        Loader::Php,
        test_case::testRequestAndSessionValueResolversRunBeforeEntityValueResolver,
    );
}

#[test]
fn testCsrfProtectionNeedsSessionToBeEnabled() {
    run(
        Loader::Php,
        test_case::testCsrfProtectionNeedsSessionToBeEnabled,
    );
}

#[test]
fn testCsrfProtectionForFormsEnablesCsrfProtectionAutomatically() {
    run(
        Loader::Php,
        test_case::testCsrfProtectionForFormsEnablesCsrfProtectionAutomatically,
    );
}

#[test]
fn testFormsCsrfIsEnabledByDefault() {
    run(Loader::Php, test_case::testFormsCsrfIsEnabledByDefault);
}

#[test]
fn testTrustXSendfileTypeHeader() {
    run(Loader::Php, test_case::testTrustXSendfileTypeHeader);
}

#[test]
fn testFragmentsAndHinclude() {
    run(Loader::Php, test_case::testFragmentsAndHinclude);
}

#[test]
fn testSsi() {
    run(Loader::Php, test_case::testSsi);
}

#[test]
fn testSsiDisabled() {
    run(Loader::Php, test_case::testSsiDisabled);
}

#[test]
fn testEsiAndSsiWithoutFragments() {
    run(Loader::Php, test_case::testEsiAndSsiWithoutFragments);
}

#[test]
fn testEnabledProfiler() {
    run(Loader::Php, test_case::testEnabledProfiler);
}

#[test]
fn testDisabledProfiler() {
    run(Loader::Php, test_case::testDisabledProfiler);
}

#[test]
fn testProfilerWithoutConsole() {
    run(Loader::Php, test_case::testProfilerWithoutConsole);
}

#[test]
fn testProfilerCollectSerializerDataEnabled() {
    run(
        Loader::Php,
        test_case::testProfilerCollectSerializerDataEnabled,
    );
}

#[test]
fn testWorkflowCannotHaveBothSupportsAndSupportStrategy() {
    run(
        Loader::Php,
        test_case::testWorkflowCannotHaveBothSupportsAndSupportStrategy,
    );
}

#[test]
fn testWorkflowShouldHaveOneOfSupportsAndSupportStrategy() {
    run(
        Loader::Php,
        test_case::testWorkflowShouldHaveOneOfSupportsAndSupportStrategy,
    );
}

#[test]
fn testWorkflowWithSimplisticPlaceFollowedByComplexPlace() {
    run(
        Loader::Php,
        test_case::testWorkflowWithSimplisticPlaceFollowedByComplexPlace,
    );
}

#[test]
fn testWorkflowWithComplexPlaceFollowedBySimplisticPlace() {
    run(
        Loader::Php,
        test_case::testWorkflowWithComplexPlaceFollowedBySimplisticPlace,
    );
}

#[test]
fn testWorkflowMultipleTransitionsWithSameName() {
    run(
        Loader::Php,
        test_case::testWorkflowMultipleTransitionsWithSameName,
    );
}

#[test]
fn testWorkflowEnumPlaces() {
    run(Loader::Php, test_case::testWorkflowEnumPlaces);
}

#[test]
fn testWorkflowGlobPlaces() {
    run(Loader::Php, test_case::testWorkflowGlobPlaces);
}

#[test]
fn testWorkflowGuardExpressions() {
    run(Loader::Php, test_case::testWorkflowGuardExpressions);
}

#[test]
fn testWorkflowServicesCanBeEnabled() {
    run(Loader::Php, test_case::testWorkflowServicesCanBeEnabled);
}

#[test]
fn testWorkflowsExplicitlyEnabled() {
    run(Loader::Php, test_case::testWorkflowsExplicitlyEnabled);
}

#[test]
fn testWorkflowsNamedExplicitlyEnabled() {
    run(Loader::Php, test_case::testWorkflowsNamedExplicitlyEnabled);
}

#[test]
fn testWorkflowsWithNoDispatchedEvents() {
    run(Loader::Php, test_case::testWorkflowsWithNoDispatchedEvents);
}

#[test]
fn testWorkflowsWithSpecifiedDispatchedEvents() {
    run(
        Loader::Php,
        test_case::testWorkflowsWithSpecifiedDispatchedEvents,
    );
}

#[test]
fn testWorkflowTransitionsPerformNoDeepMerging() {
    run(
        Loader::Php,
        test_case::testWorkflowTransitionsPerformNoDeepMerging,
    );
}

#[test]
fn testEnabledPhpErrorsConfig() {
    run(Loader::Php, test_case::testEnabledPhpErrorsConfig);
}

#[test]
fn testDisabledPhpErrorsConfig() {
    run(Loader::Php, test_case::testDisabledPhpErrorsConfig);
}

#[test]
fn testPhpErrorsWithLogLevel() {
    run(Loader::Php, test_case::testPhpErrorsWithLogLevel);
}

#[test]
fn testPhpErrorsWithLogLevels() {
    run(Loader::Php, test_case::testPhpErrorsWithLogLevels);
}

#[test]
fn testExceptionsConfig() {
    run(Loader::Php, test_case::testExceptionsConfig);
}

#[test]
fn testRouter() {
    run(Loader::Php, test_case::testRouter);
}

#[test]
fn testRouterRequestContextInlinesHostAndScheme() {
    run(
        Loader::Php,
        test_case::testRouterRequestContextInlinesHostAndScheme,
    );
}

#[test]
fn testRouterRequestContextUsesHostAndSchemeParameters() {
    run(
        Loader::Php,
        test_case::testRouterRequestContextUsesHostAndSchemeParameters,
    );
}

#[test]
fn testRouterEnabledLocalesWithEnvPlaceholders() {
    run(
        Loader::Php,
        test_case::testRouterEnabledLocalesWithEnvPlaceholders,
    );
}

#[test]
fn testRouterRequiresResourceOption() {
    run(Loader::Php, test_case::testRouterRequiresResourceOption);
}

#[test]
fn testSession() {
    run(Loader::Php, test_case::testSession);
}

#[test]
fn testNullSessionHandler() {
    run(Loader::Php, test_case::testNullSessionHandler);
}

#[test]
fn testRequest() {
    run(Loader::Php, test_case::testRequest);
}

#[test]
fn testEmptyRequestFormats() {
    run(Loader::Php, test_case::testEmptyRequestFormats);
}
