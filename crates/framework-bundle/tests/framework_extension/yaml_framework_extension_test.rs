//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\YamlFrameworkExtensionTest.php:
//! `FrameworkExtensionTestCase`'s tests (`test_case.rs`) on the
//! `Fixtures/yml` files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/YamlFrameworkExtensionTest.php

use crate::harness::{Loader, run};
use crate::test_case;

#[test]
fn testFormCsrfProtection() {
    run(Loader::Yaml, test_case::testFormCsrfProtection);
}

#[test]
fn testFormCsrfProtectionWithCsrfDisabled() {
    run(
        Loader::Yaml,
        test_case::testFormCsrfProtectionWithCsrfDisabled,
    );
}

#[test]
fn testPropertyAccessWithDefaultValue() {
    run(Loader::Yaml, test_case::testPropertyAccessWithDefaultValue);
}

#[test]
fn testHttpMethodOverride() {
    run(Loader::Yaml, test_case::testHttpMethodOverride);
}

#[test]
fn testAllowedHttpMethodOverride() {
    run(Loader::Yaml, test_case::testAllowedHttpMethodOverride);
}

#[test]
fn testAllowedHttpMethodOverrideWithSpecificMethods() {
    run(
        Loader::Yaml,
        test_case::testAllowedHttpMethodOverrideWithSpecificMethods,
    );
}

#[test]
fn testEsi() {
    run(Loader::Yaml, test_case::testEsi);
}

#[test]
fn testEsiDisabled() {
    run(Loader::Yaml, test_case::testEsiDisabled);
}

#[test]
fn testPropertyAccessWithOverriddenValues() {
    run(
        Loader::Yaml,
        test_case::testPropertyAccessWithOverriddenValues,
    );
}

#[test]
fn testPropertyAccessCache() {
    run(Loader::Yaml, test_case::testPropertyAccessCache);
}

#[test]
fn testPropertyAccessCacheWithDebug() {
    run(Loader::Yaml, test_case::testPropertyAccessCacheWithDebug);
}

#[test]
fn testRequestAndSessionValueResolversRunBeforeEntityValueResolver() {
    run(
        Loader::Yaml,
        test_case::testRequestAndSessionValueResolversRunBeforeEntityValueResolver,
    );
}

#[test]
fn testCsrfProtectionNeedsSessionToBeEnabled() {
    run(
        Loader::Yaml,
        test_case::testCsrfProtectionNeedsSessionToBeEnabled,
    );
}

#[test]
fn testCsrfProtectionForFormsEnablesCsrfProtectionAutomatically() {
    run(
        Loader::Yaml,
        test_case::testCsrfProtectionForFormsEnablesCsrfProtectionAutomatically,
    );
}

#[test]
fn testFormsCsrfIsEnabledByDefault() {
    run(Loader::Yaml, test_case::testFormsCsrfIsEnabledByDefault);
}

#[test]
fn testTrustXSendfileTypeHeader() {
    run(Loader::Yaml, test_case::testTrustXSendfileTypeHeader);
}

#[test]
fn testFragmentsAndHinclude() {
    run(Loader::Yaml, test_case::testFragmentsAndHinclude);
}

#[test]
fn testSsi() {
    run(Loader::Yaml, test_case::testSsi);
}

#[test]
fn testSsiDisabled() {
    run(Loader::Yaml, test_case::testSsiDisabled);
}

#[test]
fn testEsiAndSsiWithoutFragments() {
    run(Loader::Yaml, test_case::testEsiAndSsiWithoutFragments);
}

#[test]
fn testEnabledProfiler() {
    run(Loader::Yaml, test_case::testEnabledProfiler);
}

#[test]
fn testDisabledProfiler() {
    run(Loader::Yaml, test_case::testDisabledProfiler);
}

#[test]
fn testProfilerWithoutConsole() {
    run(Loader::Yaml, test_case::testProfilerWithoutConsole);
}

#[test]
fn testProfilerCollectSerializerDataEnabled() {
    run(
        Loader::Yaml,
        test_case::testProfilerCollectSerializerDataEnabled,
    );
}

#[test]
fn testWorkflowCannotHaveBothSupportsAndSupportStrategy() {
    run(
        Loader::Yaml,
        test_case::testWorkflowCannotHaveBothSupportsAndSupportStrategy,
    );
}

#[test]
fn testWorkflowShouldHaveOneOfSupportsAndSupportStrategy() {
    run(
        Loader::Yaml,
        test_case::testWorkflowShouldHaveOneOfSupportsAndSupportStrategy,
    );
}

#[test]
fn testWorkflowWithSimplisticPlaceFollowedByComplexPlace() {
    run(
        Loader::Yaml,
        test_case::testWorkflowWithSimplisticPlaceFollowedByComplexPlace,
    );
}

#[test]
fn testWorkflowWithComplexPlaceFollowedBySimplisticPlace() {
    run(
        Loader::Yaml,
        test_case::testWorkflowWithComplexPlaceFollowedBySimplisticPlace,
    );
}

#[test]
fn testWorkflowMultipleTransitionsWithSameName() {
    run(
        Loader::Yaml,
        test_case::testWorkflowMultipleTransitionsWithSameName,
    );
}

#[test]
fn testWorkflowEnumPlaces() {
    run(Loader::Yaml, test_case::testWorkflowEnumPlaces);
}

#[test]
fn testWorkflowGlobPlaces() {
    run(Loader::Yaml, test_case::testWorkflowGlobPlaces);
}

#[test]
fn testWorkflowGuardExpressions() {
    run(Loader::Yaml, test_case::testWorkflowGuardExpressions);
}

#[test]
fn testWorkflowServicesCanBeEnabled() {
    run(Loader::Yaml, test_case::testWorkflowServicesCanBeEnabled);
}

#[test]
fn testWorkflowsExplicitlyEnabled() {
    run(Loader::Yaml, test_case::testWorkflowsExplicitlyEnabled);
}

#[test]
fn testWorkflowsNamedExplicitlyEnabled() {
    run(Loader::Yaml, test_case::testWorkflowsNamedExplicitlyEnabled);
}

#[test]
fn testWorkflowsWithNoDispatchedEvents() {
    run(Loader::Yaml, test_case::testWorkflowsWithNoDispatchedEvents);
}

#[test]
fn testWorkflowsWithSpecifiedDispatchedEvents() {
    run(
        Loader::Yaml,
        test_case::testWorkflowsWithSpecifiedDispatchedEvents,
    );
}

#[test]
fn testWorkflowTransitionsPerformNoDeepMerging() {
    run(
        Loader::Yaml,
        test_case::testWorkflowTransitionsPerformNoDeepMerging,
    );
}

#[test]
fn testEnabledPhpErrorsConfig() {
    run(Loader::Yaml, test_case::testEnabledPhpErrorsConfig);
}

#[test]
fn testDisabledPhpErrorsConfig() {
    run(Loader::Yaml, test_case::testDisabledPhpErrorsConfig);
}

#[test]
fn testPhpErrorsWithLogLevel() {
    run(Loader::Yaml, test_case::testPhpErrorsWithLogLevel);
}

#[test]
fn testPhpErrorsWithLogLevels() {
    run(Loader::Yaml, test_case::testPhpErrorsWithLogLevels);
}

#[test]
fn testExceptionsConfig() {
    run(Loader::Yaml, test_case::testExceptionsConfig);
}

#[test]
fn testRouter() {
    run(Loader::Yaml, test_case::testRouter);
}

#[test]
fn testRouterRequestContextInlinesHostAndScheme() {
    run(
        Loader::Yaml,
        test_case::testRouterRequestContextInlinesHostAndScheme,
    );
}

#[test]
fn testRouterRequestContextUsesHostAndSchemeParameters() {
    run(
        Loader::Yaml,
        test_case::testRouterRequestContextUsesHostAndSchemeParameters,
    );
}

#[test]
fn testRouterEnabledLocalesWithEnvPlaceholders() {
    run(
        Loader::Yaml,
        test_case::testRouterEnabledLocalesWithEnvPlaceholders,
    );
}

#[test]
fn testRouterRequiresResourceOption() {
    run(Loader::Yaml, test_case::testRouterRequiresResourceOption);
}

#[test]
fn testSession() {
    run(Loader::Yaml, test_case::testSession);
}

#[test]
fn testNullSessionHandler() {
    run(Loader::Yaml, test_case::testNullSessionHandler);
}

#[test]
fn testRequest() {
    run(Loader::Yaml, test_case::testRequest);
}

#[test]
fn testEmptyRequestFormats() {
    run(Loader::Yaml, test_case::testEmptyRequestFormats);
}
