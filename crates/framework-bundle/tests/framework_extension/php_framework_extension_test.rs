//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\PhpFrameworkExtensionTest.php:
//! `FrameworkExtensionTestCase`'s tests (`test_case.rs`) on the
//! `Fixtures/php` files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/PhpFrameworkExtensionTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::{ContainerBuilder, Result};
use symfony_workflow::dependency_injection::WorkflowValidatorPass;

use crate::harness::{
    Loader, class_exists, class_metadata, create_container_from_closure, run,
    try_create_container_from_closure,
};
use crate::test_case::{
    self, INVALID_CONFIGURATION, argument, assert_equals, assert_has_key, assert_same,
    assert_throws, at, count, definition, id_of,
};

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
fn testWorkflows() {
    run(Loader::Php, test_case::testWorkflows);
}

#[test]
fn testWorkflowAreValidated() {
    run(Loader::Php, test_case::testWorkflowAreValidated);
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

#[test]
fn testAssets() {
    run(Loader::Php, test_case::testAssets);
}

#[test]
fn testAssetsDefaultVersionStrategyAsService() {
    run(
        Loader::Php,
        test_case::testAssetsDefaultVersionStrategyAsService,
    );
}

#[test]
fn testWebLink() {
    run(Loader::Php, test_case::testWebLink);
}

#[test]
fn testControllerExpressionLanguageIsLazy() {
    run(
        Loader::Php,
        test_case::testControllerExpressionLanguageIsLazy,
    );
}

#[test]
fn testCacheAttributeListenerUsesACachedExpressionLanguage() {
    run(
        Loader::Php,
        test_case::testCacheAttributeListenerUsesACachedExpressionLanguage,
    );
}

#[test]
fn testMessengerServicesRemovedWhenDisabled() {
    run(
        Loader::Php,
        test_case::testMessengerServicesRemovedWhenDisabled,
    );
}

#[test]
fn testMessenger() {
    run(Loader::Php, test_case::testMessenger);
}

#[test]
fn testMessengerWithoutConsole() {
    run(Loader::Php, test_case::testMessengerWithoutConsole);
}

#[test]
fn testMessengerMultipleFailureTransports() {
    run(
        Loader::Php,
        test_case::testMessengerMultipleFailureTransports,
    );
}

#[test]
fn testMessengerMultipleFailureTransportsWithGlobalFailureTransport() {
    run(
        Loader::Php,
        test_case::testMessengerMultipleFailureTransportsWithGlobalFailureTransport,
    );
}

#[test]
fn testMessengerTransports() {
    run(Loader::Php, test_case::testMessengerTransports);
}

#[test]
fn testLegacyMessengerRouting() {
    run(Loader::Php, test_case::testLegacyMessengerRouting);
}

#[test]
fn testMessengerRouting() {
    run(Loader::Php, test_case::testMessengerRouting);
}

#[test]
fn testMessengerRoutingSingle() {
    run(Loader::Php, test_case::testMessengerRoutingSingle);
}

#[test]
fn testMessengerTransportConfiguration() {
    run(Loader::Php, test_case::testMessengerTransportConfiguration);
}

#[test]
fn testMessengerWithMultipleBusesWithoutDeduplicateMiddleware() {
    run(
        Loader::Php,
        test_case::testMessengerWithMultipleBusesWithoutDeduplicateMiddleware,
    );
}

#[test]
fn testMessengerWithAddBusNameStampMiddleware() {
    run(
        Loader::Php,
        test_case::testMessengerWithAddBusNameStampMiddleware,
    );
}

#[test]
fn testMessengerWithMultipleBusesWithDeduplicateMiddleware() {
    run(
        Loader::Php,
        test_case::testMessengerWithMultipleBusesWithDeduplicateMiddleware,
    );
}

#[test]
fn testMessengerMiddlewareFactoryErroneousFormat() {
    run(
        Loader::Php,
        test_case::testMessengerMiddlewareFactoryErroneousFormat,
    );
}

#[test]
fn testMessengerInvalidTransportRouting() {
    run(Loader::Php, test_case::testMessengerInvalidTransportRouting);
}

#[test]
fn testMessengerInvalidWildcardRouting() {
    run(Loader::Php, test_case::testMessengerInvalidWildcardRouting);
}

#[test]
fn testTranslator() {
    run(Loader::Php, test_case::testTranslator);
}

#[test]
fn testTranslatorProvidersMergedEnabledLocales() {
    run(
        Loader::Php,
        test_case::testTranslatorProvidersMergedEnabledLocales,
    );
}

#[test]
fn testTranslatorMultipleFallbacks() {
    run(Loader::Php, test_case::testTranslatorMultipleFallbacks);
}

#[test]
fn testTranslatorCacheDirDisabled() {
    run(Loader::Php, test_case::testTranslatorCacheDirDisabled);
}

#[test]
fn testTranslatorGlobals() {
    run(Loader::Php, test_case::testTranslatorGlobals);
}

#[test]
fn testTranslatorWithoutGlobals() {
    run(Loader::Php, test_case::testTranslatorWithoutGlobals);
}

#[test]
fn testValidation() {
    run(Loader::Php, test_case::testValidation);
}

#[test]
fn testFileLinkFormat() {
    run(Loader::Php, test_case::testFileLinkFormat);
}

#[test]
fn testValidationAttributes() {
    run(Loader::Php, test_case::testValidationAttributes);
}

#[test]
fn testValidationPaths() {
    run(Loader::Php, test_case::testValidationPaths);
}

#[test]
fn testValidationPathsUsingCustomBundlePath() {
    run(
        Loader::Php,
        test_case::testValidationPathsUsingCustomBundlePath,
    );
}

#[test]
fn testValidationNoStaticMethod() {
    run(Loader::Php, test_case::testValidationNoStaticMethod);
}

#[test]
fn testEmailValidationModeIsPassedToEmailValidator() {
    run(
        Loader::Php,
        test_case::testEmailValidationModeIsPassedToEmailValidator,
    );
}

#[test]
fn testValidationTranslationDomain() {
    run(Loader::Php, test_case::testValidationTranslationDomain);
}

#[test]
fn testValidationPropertyMetadataExistenceCheck() {
    run(
        Loader::Php,
        test_case::testValidationPropertyMetadataExistenceCheck,
    );
}

#[test]
fn testValidationMapping() {
    run(Loader::Php, test_case::testValidationMapping);
}

#[test]
fn testValidationAutoMapping() {
    run(Loader::Php, test_case::testValidationAutoMapping);
}

#[test]
fn testFormsCanBeEnabledWithoutCsrfProtection() {
    run(
        Loader::Php,
        test_case::testFormsCanBeEnabledWithoutCsrfProtection,
    );
}

#[test]
fn testFormCsrfFieldAttr() {
    run(Loader::Php, test_case::testFormCsrfFieldAttr);
}

#[test]
fn testStopwatchEnabledWithDebugModeEnabled() {
    run(
        Loader::Php,
        test_case::testStopwatchEnabledWithDebugModeEnabled,
    );
}

#[test]
fn testStopwatchEnabledWithDebugModeDisabled() {
    run(
        Loader::Php,
        test_case::testStopwatchEnabledWithDebugModeDisabled,
    );
}

#[test]
fn testSerializerDisabled() {
    run(Loader::Php, test_case::testSerializerDisabled);
}

#[test]
fn testSerializerEnabled() {
    run(Loader::Php, test_case::testSerializerEnabled);
}

#[test]
fn testSerializerWithoutTranslator() {
    run(Loader::Php, test_case::testSerializerWithoutTranslator);
}

#[test]
fn testSerializerDefaultParameters() {
    run(Loader::Php, test_case::testSerializerDefaultParameters);
}

#[test]
fn testSerializerParametersAreSet() {
    run(Loader::Php, test_case::testSerializerParametersAreSet);
}

#[test]
fn testRegisterSerializerExtractor() {
    run(Loader::Php, test_case::testRegisterSerializerExtractor);
}

#[test]
fn testDataUriNormalizerRegistered() {
    run(Loader::Php, test_case::testDataUriNormalizerRegistered);
}

#[test]
fn testDateIntervalNormalizerRegistered() {
    run(Loader::Php, test_case::testDateIntervalNormalizerRegistered);
}

#[test]
fn testDateTimeNormalizerRegistered() {
    run(Loader::Php, test_case::testDateTimeNormalizerRegistered);
}

#[test]
fn testFormErrorNormalizerRegistred() {
    run(Loader::Php, test_case::testFormErrorNormalizerRegistred);
}

#[test]
fn testJsonSerializableNormalizerRegistered() {
    run(
        Loader::Php,
        test_case::testJsonSerializableNormalizerRegistered,
    );
}

#[test]
fn testObjectNormalizerRegistered() {
    run(Loader::Php, test_case::testObjectNormalizerRegistered);
}

#[test]
fn testConstraintViolationListNormalizerRegistered() {
    run(
        Loader::Php,
        test_case::testConstraintViolationListNormalizerRegistered,
    );
}

#[test]
fn testTranslatableNormalizerRegistered() {
    run(Loader::Php, test_case::testTranslatableNormalizerRegistered);
}

#[test]
fn testBackedEnumNormalizerRegistered() {
    run(Loader::Php, test_case::testBackedEnumNormalizerRegistered);
}

#[test]
fn testSerializerCacheActivated() {
    run(Loader::Php, test_case::testSerializerCacheActivated);
}

#[test]
fn testSerializerCacheUsedWithoutAttributesAndMappingFiles() {
    run(
        Loader::Php,
        test_case::testSerializerCacheUsedWithoutAttributesAndMappingFiles,
    );
}

#[test]
fn testSerializerCacheUsesTheClearablePoolInDebug() {
    run(
        Loader::Php,
        test_case::testSerializerCacheUsesTheClearablePoolInDebug,
    );
}

#[test]
fn testSerializerMappingFilesAreTrackedWhenCacheIsUsed() {
    run(
        Loader::Php,
        test_case::testSerializerMappingFilesAreTrackedWhenCacheIsUsed,
    );
}

#[test]
fn testSerializerMappingFilesAreNotTrackedWhenCacheIsNotUsed() {
    run(
        Loader::Php,
        test_case::testSerializerMappingFilesAreNotTrackedWhenCacheIsNotUsed,
    );
}

#[test]
fn testSerializerCacheUsedWithoutAttributesAndMappingFilesNoDebug() {
    run(
        Loader::Php,
        test_case::testSerializerCacheUsedWithoutAttributesAndMappingFilesNoDebug,
    );
}

#[test]
fn testSerializerCacheNotActivatedWithAttributes() {
    run(
        Loader::Php,
        test_case::testSerializerCacheNotActivatedWithAttributes,
    );
}

#[test]
fn testSerializerMapping() {
    run(Loader::Php, test_case::testSerializerMapping);
}

#[test]
fn testSerializerServiceIsRegisteredWhenEnabled() {
    run(
        Loader::Php,
        test_case::testSerializerServiceIsRegisteredWhenEnabled,
    );
}

#[test]
fn testSerializerServiceIsNotRegisteredWhenDisabled() {
    run(
        Loader::Php,
        test_case::testSerializerServiceIsNotRegisteredWhenDisabled,
    );
}

#[test]
fn testTypeInfoEnabled() {
    run(Loader::Php, test_case::testTypeInfoEnabled);
}

#[test]
fn testPropertyInfoEnabled() {
    run(Loader::Php, test_case::testPropertyInfoEnabled);
}

#[test]
fn testPropertyInfoWithConstructorExtractorDisabled() {
    run(
        Loader::Php,
        test_case::testPropertyInfoWithConstructorExtractorDisabled,
    );
}

#[test]
fn testPropertyInfoCacheActivated() {
    run(Loader::Php, test_case::testPropertyInfoCacheActivated);
}

#[test]
fn testPropertyInfoCacheDisabled() {
    run(Loader::Php, test_case::testPropertyInfoCacheDisabled);
}

#[test]
fn testCacheDefaultRedisProvider() {
    run(Loader::Php, test_case::testCacheDefaultRedisProvider);
}

#[test]
fn testCacheDefaultValkeyProvider() {
    run(Loader::Php, test_case::testCacheDefaultValkeyProvider);
}

#[test]
fn testCachePoolServices() {
    run(Loader::Php, test_case::testCachePoolServices);
}

#[test]
fn testRedisTagAwareAdapter() {
    run(Loader::Php, test_case::testRedisTagAwareAdapter);
}

#[test]
fn testAppRedisTagAwareAdapter() {
    run(Loader::Php, test_case::testAppRedisTagAwareAdapter);
}

#[test]
fn testCacheTaggableTagAppliedToPools() {
    run(Loader::Php, test_case::testCacheTaggableTagAppliedToPools);
}

#[test]
fn testCacheTaggableTagAppliedToRedisAwareAppPool() {
    run(
        Loader::Php,
        test_case::testCacheTaggableTagAppliedToRedisAwareAppPool,
    );
}

#[test]
fn testCachePoolInvalidateTagsCommandRegistered() {
    run(
        Loader::Php,
        test_case::testCachePoolInvalidateTagsCommandRegistered,
    );
}

#[test]
fn testCachePoolClearerIsRegisteredInDebugWithoutTheProfiler() {
    run(
        Loader::Php,
        test_case::testCachePoolClearerIsRegisteredInDebugWithoutTheProfiler,
    );
}

#[test]
fn testCachePoolClearerIsNotRegisteredWithoutDebug() {
    run(
        Loader::Php,
        test_case::testCachePoolClearerIsNotRegisteredWithoutDebug,
    );
}

#[test]
fn testSessionCookieSecureAuto() {
    run(Loader::Php, test_case::testSessionCookieSecureAuto);
}

#[test]
fn testRobotsTagListenerIsRegisteredInDebugMode() {
    run(
        Loader::Php,
        test_case::testRobotsTagListenerIsRegisteredInDebugMode,
    );
}

#[test]
fn testHttpClientDefaultOptions() {
    run(Loader::Php, test_case::testHttpClientDefaultOptions);
}

#[test]
fn testScopedHttpClientWithoutQueryOption() {
    run(
        Loader::Php,
        test_case::testScopedHttpClientWithoutQueryOption,
    );
}

#[test]
fn testHttpClientOverrideDefaultOptions() {
    run(Loader::Php, test_case::testHttpClientOverrideDefaultOptions);
}

#[test]
fn testCachingHttpClient() {
    run(Loader::Php, test_case::testCachingHttpClient);
}

#[test]
fn testHttpClientRetry() {
    run(Loader::Php, test_case::testHttpClientRetry);
}

#[test]
fn testHttpClientWithQueryParameterKey() {
    run(Loader::Php, test_case::testHttpClientWithQueryParameterKey);
}

#[test]
fn testHttpClientFullDefaultOptions() {
    run(Loader::Php, test_case::testHttpClientFullDefaultOptions);
}

#[test]
fn testHttpClientRateLimiter() {
    run(Loader::Php, test_case::testHttpClientRateLimiter);
}

#[test]
fn testRateLimiterAttributeListener() {
    run(Loader::Php, test_case::testRateLimiterAttributeListener);
}

#[test]
fn testMailer() {
    run(Loader::Php, test_case::testMailer);
}

#[test]
fn testMailerWithDisabledMessageBus() {
    run(Loader::Php, test_case::testMailerWithDisabledMessageBus);
}

#[test]
fn testLoggerListenerRegistration() {
    run(Loader::Php, test_case::testLoggerListenerRegistration);
}

#[test]
fn testMailerWithSpecificMessageBus() {
    run(Loader::Php, test_case::testMailerWithSpecificMessageBus);
}

#[test]
fn testHttpClientNoMock() {
    run(Loader::Php, test_case::testHttpClientNoMock);
}

#[test]
fn testHttpClientMockResponseFactory() {
    run(Loader::Php, test_case::testHttpClientMockResponseFactory);
}

#[test]
fn testHttpClientUseMockClientButOverrideInScopedClientsAndEnableFactories() {
    run(
        Loader::Php,
        test_case::testHttpClientUseMockClientButOverrideInScopedClientsAndEnableFactories,
    );
}

#[test]
fn testHttpClientRootClientMockedFromTopLevelFactory() {
    run(
        Loader::Php,
        test_case::testHttpClientRootClientMockedFromTopLevelFactory,
    );
}

#[test]
fn testHttpClientRootClientMockedFromBooleanTopLevel() {
    run(
        Loader::Php,
        test_case::testHttpClientRootClientMockedFromBooleanTopLevel,
    );
}

#[test]
fn testHttpClientMockResponseFactoryKeepsTransportDecoratable() {
    run(
        Loader::Php,
        test_case::testHttpClientMockResponseFactoryKeepsTransportDecoratable,
    );
}

#[test]
fn testHttpClientRootClientNotMockedByDefault() {
    run(
        Loader::Php,
        test_case::testHttpClientRootClientNotMockedByDefault,
    );
}

#[test]
fn testRegisterParameterCollectingBehaviorDescribingTags() {
    run(
        Loader::Php,
        test_case::testRegisterParameterCollectingBehaviorDescribingTags,
    );
}

#[test]
fn testNotifierWithoutMailer() {
    run(Loader::Php, test_case::testNotifierWithoutMailer);
}

#[test]
fn testNotifierWithoutMessenger() {
    run(Loader::Php, test_case::testNotifierWithoutMessenger);
}

#[test]
fn testNotificationLoggerListenerIsResettable() {
    run(
        Loader::Php,
        test_case::testNotificationLoggerListenerIsResettable,
    );
}

#[test]
fn testNotifierWithMailerAndMessenger() {
    run(Loader::Php, test_case::testNotifierWithMailerAndMessenger);
}

#[test]
fn testNotifierWithoutTransports() {
    run(Loader::Php, test_case::testNotifierWithoutTransports);
}

#[test]
fn testIfNotifierTransportsAreKnownByFrameworkExtension() {
    run(
        Loader::Php,
        test_case::testIfNotifierTransportsAreKnownByFrameworkExtension,
    );
}

#[test]
fn testLocaleSwitcherServiceRegistered() {
    run(Loader::Php, test_case::testLocaleSwitcherServiceRegistered);
}

#[test]
fn testHtmlSanitizer() {
    run(Loader::Php, test_case::testHtmlSanitizer);
}

#[test]
fn testHtmlSanitizerDefaultNullAllowedLinkMediaHost() {
    run(
        Loader::Php,
        test_case::testHtmlSanitizerDefaultNullAllowedLinkMediaHost,
    );
}

#[test]
fn testHtmlSanitizerDefaultConfig() {
    run(Loader::Php, test_case::testHtmlSanitizerDefaultConfig);
}

#[test]
fn testNotifierWithDisabledMessageBus() {
    run(Loader::Php, test_case::testNotifierWithDisabledMessageBus);
}

#[test]
fn testNotifierWithSpecificMessageBus() {
    run(Loader::Php, test_case::testNotifierWithSpecificMessageBus);
}

#[test]
fn testTrustedProxiesWithPrivateRanges() {
    run(Loader::Php, test_case::testTrustedProxiesWithPrivateRanges);
}

#[test]
fn testWebhook() {
    run(Loader::Php, test_case::testWebhook);
}

#[test]
fn testWebhookRequestParserIsWiredWithTheConfiguredHeaderNames() {
    run(
        Loader::Php,
        test_case::testWebhookRequestParserIsWiredWithTheConfiguredHeaderNames,
    );
}

#[test]
fn testWebhookWithoutSerializer() {
    run(Loader::Php, test_case::testWebhookWithoutSerializer);
}

#[test]
fn testAssetsPackageWithoutVersionKeepsTheBaseUrls() {
    run(
        Loader::Php,
        test_case::testAssetsPackageWithoutVersionKeepsTheBaseUrls,
    );
}

#[test]
fn testAssetMapperWithoutAssets() {
    run(Loader::Php, test_case::testAssetMapperWithoutAssets);
}

#[test]
fn testAssetMapperDevServerPrefix() {
    run(Loader::Php, test_case::testAssetMapperDevServerPrefix);
}

#[test]
fn testAssetMapperAssetPackageSkipsTheVersionOfMappedAssets() {
    run(
        Loader::Php,
        test_case::testAssetMapperAssetPackageSkipsTheVersionOfMappedAssets,
    );
}

#[test]
fn testTranslatorDefaultPathContainingAPercentSign() {
    run(
        Loader::Php,
        test_case::testTranslatorDefaultPathContainingAPercentSign,
    );
}

#[test]
fn testDefaultLock() {
    run(Loader::Php, test_case::testDefaultLock);
}

#[test]
fn testNamedLocks() {
    run(Loader::Php, test_case::testNamedLocks);
}

#[test]
fn testLockWithService() {
    run(Loader::Php, test_case::testLockWithService);
}

#[test]
fn testLockWithServiceAndEnv() {
    run(Loader::Php, test_case::testLockWithServiceAndEnv);
}

#[test]
fn testDefaultSemaphore() {
    run(Loader::Php, test_case::testDefaultSemaphore);
}

#[test]
fn testNamedSemaphores() {
    run(Loader::Php, test_case::testNamedSemaphores);
}

#[test]
fn testSemaphoreWithService() {
    run(Loader::Php, test_case::testSemaphoreWithService);
}

#[test]
fn testSemaphoreWithLock() {
    run(Loader::Php, test_case::testSemaphoreWithLock);
}

#[test]
fn testSemaphoreWithNamedLock() {
    run(Loader::Php, test_case::testSemaphoreWithNamedLock);
}

#[test]
fn testJsonStreamerEnabled() {
    run(Loader::Php, test_case::testJsonStreamerEnabled);
}

#[test]
fn testObjectMapperEnabled() {
    run(Loader::Php, test_case::testObjectMapperEnabled);
}

#[test]
fn testSecretsDecryptionEnvVarWithDot() {
    run(Loader::Php, test_case::testSecretsDecryptionEnvVarWithDot);
}

#[test]
fn testSecretsDecryptionEnvVarWithInvalidCharacters() {
    run(
        Loader::Php,
        test_case::testSecretsDecryptionEnvVarWithInvalidCharacters,
    );
}

#[test]
fn testEventDispatcherService() {
    run(Loader::Php, test_case::testEventDispatcherService);
}

#[test]
fn testJsonPathEnabled() {
    run(Loader::Php, test_case::testJsonPathEnabled);
}

#[test]
fn testJsonPathFunctionAttributeAutoconfiguration() {
    run(
        Loader::Php,
        test_case::testJsonPathFunctionAttributeAutoconfiguration,
    );
}

#[test]
fn testJsonPathFunctionMetadataIsCollectedOnCompilation() {
    run(
        Loader::Php,
        test_case::testJsonPathFunctionMetadataIsCollectedOnCompilation,
    );
}

// The tests `PhpFrameworkExtensionTest` itself declares.

/// `__CLASS__`.
const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\PhpFrameworkExtensionTest";

/// `createContainerFromClosure()` of a closure that loads `config` into
/// the framework extension, or what it throws.
fn with_framework_config(config: PhpArray) -> Result<ContainerBuilder> {
    try_create_container_from_closure(
        move |container| {
            container.load_from_extension("framework", Some(config.clone()))?;
            Ok(())
        },
        &PhpArray::new(),
        true,
    )
}

/// `with_framework_config()` that must not throw.
#[track_caller]
fn container_with(config: PhpArray) -> ContainerBuilder {
    with_framework_config(config).unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
}

/// Runs a test when `upstream/` is fetched.
fn php(test: fn()) {
    run(Loader::Php, |_| test());
}

#[test]
fn testAssetsCannotHavePathAndUrl() {
    php(|| {
        assert_throws(
            with_framework_config(php_array![
                "assets" => php_array![
                    "base_urls" => "http://cdn.example.com",
                    "base_path" => "/foo",
                ],
            ]),
            "LogicException",
            None,
        );
    });
}

#[test]
fn testAssetPackageCannotHavePathAndUrl() {
    php(|| {
        assert_throws(
            with_framework_config(php_array![
                "assets" => php_array![
                    "packages" => php_array![
                        "impossible" => php_array![
                            "base_urls" => "http://cdn.example.com",
                            "base_path" => "/foo",
                        ],
                    ],
                ],
            ]),
            "LogicException",
            None,
        );
    });
}

/// `provideWorkflowValidationCustomTests()`.
fn provide_workflow_validation_custom_tests() -> [(&'static str, &'static str); 3] {
    [
        (
            "classDoesNotExist",
            "Invalid configuration for path \"framework.workflows.workflows.article.definition_validators.0\": The validation class \"classDoesNotExist\" does not exist.",
        ),
        (
            "DateTime",
            "Invalid configuration for path \"framework.workflows.workflows.article.definition_validators.0\": The validation class \"DateTime\" is not an instance of \"Symfony\\Component\\Workflow\\Validator\\DefinitionValidatorInterface\".",
        ),
        (
            "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\WorkflowValidatorWithConstructor",
            "Invalid configuration for path \"framework.workflows.workflows.article.definition_validators.0\": The \"Symfony\\\\Bundle\\\\FrameworkBundle\\\\Tests\\\\DependencyInjection\\\\WorkflowValidatorWithConstructor\" validation class constructor must not have any arguments.",
        ),
    ]
}

#[test]
fn testWorkflowValidationStateMachine() {
    php(|| {
        let result = try_create_container_from_closure(
            |container| {
                container.load_from_extension(
                    "framework",
                    Some(php_array![
                        "workflows" => php_array![
                            "article" => php_array![
                                "type" => "state_machine",
                                "supports" => php_array![CLASS],
                                "places" => php_array!["a", "b", "c"],
                                "transitions" => php_array![
                                    "a_to_b" => php_array![
                                        "from" => php_array!["a"],
                                        "to" => php_array!["b", "c"],
                                    ],
                                ],
                            ],
                        ],
                    ]),
                )?;
                container.add_compiler_pass(
                    Pass::new(WorkflowValidatorPass::new()),
                    PassType::BeforeOptimization,
                    0,
                )?;
                Ok(())
            },
            &PhpArray::new(),
            true,
        );
        assert_throws(
            result,
            "Symfony\\Component\\Workflow\\Exception\\InvalidDefinitionException",
            Some(
                "A transition from a place/state must have an unique name. Multiple transitions named \"a_to_b\" from place/state \"a\" were found on StateMachine \"article\".",
            ),
        );
    });
}

#[test]
fn testWorkflowValidationCustomBroken() {
    php(|| {
        for (class, message) in provide_workflow_validation_custom_tests() {
            assert_throws(
                with_framework_config(php_array![
                    "workflows" => php_array![
                        "article" => php_array![
                            "type" => "state_machine",
                            "supports" => php_array![CLASS],
                            "places" => php_array!["a", "b"],
                            "transitions" => php_array![
                                "a_to_b" => php_array![
                                    "from" => php_array!["a"],
                                    "to" => php_array!["b"],
                                ],
                            ],
                            "definition_validators" => php_array![class],
                        ],
                    ],
                ]),
                INVALID_CONFIGURATION,
                Some(message),
            );
        }
    });
}

#[test]
fn testWorkflowDefaultMarkingStoreDefinition() {
    php(|| {
        let workflow = |marking_store: Option<PhpArray>| {
            let mut workflow = php_array![
                "type" => "state_machine",
                "supports" => php_array![CLASS],
                "places" => php_array!["a", "b"],
                "transitions" => php_array![
                    "a_to_b" => php_array!["from" => php_array!["a"], "to" => php_array!["b"]],
                ],
            ];
            if let Some(marking_store) = marking_store {
                workflow.insert("marking_store", Value::from(marking_store));
            }
            workflow
        };
        let container = container_with(php_array![
            "workflows" => php_array![
                "workflow_a" => workflow(Some(php_array!["type" => "method", "property" => "status"])),
                "workflow_b" => workflow(None),
            ],
        ]);

        let arguments_a =
            Value::Array(definition(&container, "state_machine.workflow_a").arguments());
        assert_has_key("index_1", &arguments_a);
        assert_ne!(
            Value::Null,
            at(&arguments_a, "index_1"),
            "workflow_a marking_store argument is not null"
        );

        let arguments_b =
            Value::Array(definition(&container, "state_machine.workflow_b").arguments());
        assert_has_key("index_1", &arguments_b);
        assert_same(Value::Null, at(&arguments_b, "index_1"));
    });
}

/// A `rate_limiter` config with `lock`.
fn rate_limiter_config(lock: Value, limiters: PhpArray) -> PhpArray {
    php_array!["lock" => lock, "rate_limiter" => limiters]
}

/// The same with the base options of the `WithoutDefaultLockResource` tests.
fn rate_limiter_config_with_flock(limiters: PhpArray) -> PhpArray {
    php_array![
        "http_method_override" => false,
        "handle_all_throwables" => true,
        "php_errors" => php_array!["log" => true],
        "lock" => php_array!["foo" => "flock"],
        "rate_limiter" => limiters,
    ]
}

/// `['policy' => 'fixed_window', 'limit' => 10, 'interval' => '1 hour']`.
fn fixed_window() -> PhpArray {
    php_array!["policy" => "fixed_window", "limit" => 10, "interval" => "1 hour"]
}

/// `$container->getDefinition($id)->getArgument(2)` throws
/// `OutOfBoundsException` matching `/^The argument "2" doesn't exist.*\.$/`.
#[track_caller]
fn assert_no_argument_2(container: &ContainerBuilder, id: &str) {
    let Err(e) = definition(container, id).argument(2_i64) else {
        panic!("Failed asserting that exception of type \"OutOfBoundsException\" is thrown.");
    };
    assert!(e.instance_of("OutOfBoundsException"), "{}", e.class());
    let message = e.message();
    assert!(
        message.starts_with("The argument \"2\" doesn't exist") && message.ends_with('.'),
        "{message}"
    );
}

#[test]
fn testRateLimiterLockFactoryWithLockDisabled() {
    php(|| {
        let mut with_lock = fixed_window();
        with_lock.insert("lock_factory", Value::from("lock.factory"));
        let result = with_framework_config(rate_limiter_config(
            false.into(),
            php_array!["with_lock" => with_lock],
        ));
        let Err(e) = result else {
            panic!("No LogicException thrown");
        };
        assert!(
            e.instance_of("Symfony\\Component\\DependencyInjection\\Exception\\LogicException")
        );
        assert_eq!(
            "Rate limiter \"with_lock\" requires the Lock component to be configured.",
            e.message().as_str()
        );
    });
}

#[test]
fn testRateLimiterAutoLockFactoryWithLockEnabled() {
    php(|| {
        let container = container_with(rate_limiter_config(
            true.into(),
            php_array!["with_lock" => fixed_window()],
        ));

        let with_lock = definition(&container, "limiter.with_lock");
        assert_equals("lock.factory", id_of(&argument(&with_lock, 2_i64)));
    });
}

#[test]
fn testRateLimiterAutoLockFactoryWithLockDisabled() {
    php(|| {
        let container = container_with(rate_limiter_config(
            false.into(),
            php_array!["without_lock" => fixed_window()],
        ));

        assert_no_argument_2(&container, "limiter.without_lock");
    });
}

#[test]
fn testRateLimiterAutoLockFactoryWithoutDefaultLockResource() {
    php(|| {
        let container = container_with(rate_limiter_config_with_flock(
            php_array!["without_lock" => fixed_window()],
        ));

        assert_no_argument_2(&container, "limiter.without_lock");
    });
}

#[test]
fn testRateLimiterCustomLockFactoryWithoutDefaultLockResource() {
    php(|| {
        let mut with_lock = fixed_window();
        with_lock.insert("lock_factory", Value::from("app.lock_factory"));
        let container = container_with(rate_limiter_config_with_flock(
            php_array!["with_lock" => with_lock],
        ));

        assert_same(
            "app.lock_factory",
            id_of(&argument(
                &definition(&container, "limiter.with_lock"),
                2_i64,
            )),
        );
    });
}

#[test]
fn testRateLimiterDisableLockFactory() {
    php(|| {
        let mut without_lock = fixed_window();
        without_lock.insert("lock_factory", Value::Null);
        let container = container_with(rate_limiter_config(
            true.into(),
            php_array!["without_lock" => without_lock],
        ));

        assert_no_argument_2(&container, "limiter.without_lock");
    });
}

#[test]
fn testRateLimiterIsTagged() {
    php(|| {
        let container = container_with(rate_limiter_config(
            true.into(),
            php_array!["first" => fixed_window(), "second" => fixed_window()],
        ));

        for name in ["first", "second"] {
            let tag = Value::Array(
                definition(&container, &format!("limiter.{name}")).tag("rate_limiter"),
            );
            assert_same(name, at(&at(&tag, 0), "name"));
        }
    });
}

/// `class_exists(CompoundRateLimiterFactory::class)`.
const COMPOUND_RATE_LIMITER_FACTORY: &str =
    "Symfony\\Component\\RateLimiter\\CompoundRateLimiterFactory";

#[test]
fn testRateLimiterCompoundPolicy() {
    php(|| {
        if !class_exists(COMPOUND_RATE_LIMITER_FACTORY) {
            // markTestSkipped('CompoundRateLimiterFactory is not available.')
            return;
        }

        let container = container_with(rate_limiter_config(
            true.into(),
            php_array![
                "first" => fixed_window(),
                "second" => php_array!["policy" => "sliding_window", "limit" => 10, "interval" => "1 hour"],
                "compound" => php_array!["policy" => "compound", "limiters" => php_array!["first", "second"]],
            ],
        ));

        assert_same(
            php_array![
                "policy" => "fixed_window",
                "limit" => 10,
                "interval" => "1 hour",
                "anchor_at" => Value::Null,
                "id" => "first",
            ],
            argument(&definition(&container, "limiter.first"), 0_i64),
        );
        assert_same(
            php_array![
                "policy" => "sliding_window",
                "limit" => 10,
                "interval" => "1 hour",
                "anchor_at" => Value::Null,
                "id" => "second",
            ],
            argument(&definition(&container, "limiter.second"), 0_i64),
        );

        let definition = definition(&container, "limiter.compound");
        assert_eq!(
            Some(COMPOUND_RATE_LIMITER_FACTORY.to_owned()),
            definition.class()
        );
        let limiters =
            IteratorArgument::from_value(&argument(&definition, 0_i64)).expect("IteratorArgument");
        assert_equals(
            php_array!["limiter.first", "limiter.second"],
            limiters.values(),
        );
        assert_same(
            "limiter.compound",
            container
                .get_alias(
                    "Symfony\\Component\\RateLimiter\\RateLimiterFactoryInterface $compoundLimiter",
                )
                .unwrap()
                .id(),
        );
    });
}

#[test]
fn testRateLimiterCompoundPolicyNoLimiters() {
    php(|| {
        if !class_exists(COMPOUND_RATE_LIMITER_FACTORY) {
            // markTestSkipped('CompoundRateLimiterFactory is not available.')
            return;
        }

        assert_throws(
            with_framework_config(php_array![
                "rate_limiter" => php_array!["compound" => php_array!["policy" => "compound"]],
            ]),
            "LogicException",
            None,
        );
    });
}

#[test]
fn testRateLimiterCompoundPolicyInvalidLimiters() {
    php(|| {
        if !class_exists(COMPOUND_RATE_LIMITER_FACTORY) {
            // markTestSkipped('CompoundRateLimiterFactory is not available.')
            return;
        }

        assert_throws(
            with_framework_config(php_array![
                "rate_limiter" => php_array![
                    "compound" => php_array!["policy" => "compound", "limiters" => php_array!["invalid1", "invalid2"]],
                ],
            ]),
            "LogicException",
            None,
        );
    });
}

#[test]
fn testRateLimiterAnchorAtRequiresMonthlyOrYearlyInterval() {
    php(|| {
        assert_throws(
            with_framework_config(php_array![
                "rate_limiter" => php_array![
                    "sub_month" => php_array![
                        "policy" => "fixed_window",
                        "limit" => 10,
                        "interval" => "1 hour",
                        "anchor_at" => "2024-01-01 00:00:00 UTC",
                    ],
                ],
            ]),
            INVALID_CONFIGURATION,
            Some("The \"anchor_at\" option requires an \"interval\" of at least one month."),
        );
    });
}

#[test]
fn testValidatorEmailValidationMode() {
    php(|| {
        // emailValidationModeProvider(): Email::VALIDATION_MODES
        let modes = class_metadata("Symfony\\Component\\Validator\\Constraints\\Email")
            .and_then(|c| {
                c.constants
                    .iter()
                    .find(|(name, _)| name == "VALIDATION_MODES")
                    .map(|(_, v)| v.clone())
            })
            .expect("Email::VALIDATION_MODES");
        let Value::Array(modes) = modes else {
            panic!("VALIDATION_MODES is not an array");
        };
        assert!(!modes.is_empty());
        for (_, mode) in modes.iter() {
            // expectNotToPerformAssertions()
            container_with(php_array![
                "validation" => php_array!["email_validation_mode" => mode.clone()],
            ]);
        }
    });
}

/// `Symfony\Component\Messenger\Tests\Fixtures\DummyMessage::class`.
const MESSENGER_DUMMY_MESSAGE: &str =
    "Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessage";

/// The container of the signing serializer tests: a signed handler and
/// a framework config.
fn signing_container(config: PhpArray) -> ContainerBuilder {
    create_container_from_closure(move |container| {
        container
            .register("signed_handler", Some("stdClass"))?
            .add_tag(
                "messenger.message_handler",
                php_array!["handles" => MESSENGER_DUMMY_MESSAGE, "sign" => true],
            );
        container.load_from_extension("framework", Some(config.clone()))?;
        Ok(())
    })
}

/// The messenger config of the signing serializer tests, with `routing`.
fn signing_messenger_config(routing: PhpArray) -> PhpArray {
    php_array![
        "messenger" => php_array![
            "transports" => php_array!["async" => php_array!["dsn" => "in-memory://"]],
            "routing" => routing,
            "buses" => php_array![
                "message_bus" => php_array!["default_middleware" => php_array!["enabled" => true]],
            ],
        ],
    ]
}

/// The checks of the two routed signing serializer tests.
#[track_caller]
fn assert_signing_serializer_wiring(container: &ContainerBuilder) {
    assert!(container.has_definition("messenger.signing_serializer"));
    let mapping = argument(
        &definition(container, "messenger.signing_serializer"),
        2_i64,
    );
    assert_has_key(MESSENGER_DUMMY_MESSAGE, &mapping);
    assert!(count(&at(&mapping, MESSENGER_DUMMY_MESSAGE)) > 0);

    assert!(container.has_definition("message_bus"));
    assert_same(
        "message_bus",
        container.get_alias("messenger.default_bus").unwrap().id(),
    );
}

#[test]
fn testLegacyMessengerSigningSerializerWiring() {
    php(|| {
        let (container, deprecations) = symfony_deprecation_contracts::collect(|| {
            signing_container(signing_messenger_config(php_array![
                MESSENGER_DUMMY_MESSAGE => php_array!["senders" => php_array!["async"]],
            ]))
        });
        let expected: &[u8] = b"Since symfony/framework-bundle 8.1: Using the \"senders\" nesting level for messenger routing configuration is deprecated and will be removed in version 9.0. Use a flat list of senders instead.";
        assert!(
            deprecations.iter().any(|d| d.message == expected),
            "Expected deprecation with message was not triggered: {deprecations:?}"
        );

        assert_signing_serializer_wiring(&container);
    });
}

#[test]
fn testMessengerSigningSerializerWiring() {
    php(|| {
        let container = signing_container(signing_messenger_config(php_array![
            MESSENGER_DUMMY_MESSAGE => php_array!["async"],
        ]));

        assert_signing_serializer_wiring(&container);
    });
}

#[test]
fn testMessengerSigningSerializerWiringForUnroutedMessages() {
    php(|| {
        let mut config = signing_messenger_config(php_array![]);
        config.insert("handle_all_throwables", Value::Bool(true));
        config.insert("php_errors", Value::from(php_array!["log" => true]));
        let container = signing_container(config);

        assert!(container.has_definition("messenger.signing_serializer"));
        let mapping = argument(
            &definition(&container, "messenger.signing_serializer"),
            2_i64,
        );
        assert_has_key("*", &mapping);
        let Value::Array(all) = at(&mapping, "*") else {
            panic!("the '*' mapping is not an array");
        };
        assert!(
            all.iter()
                .any(|(_, s)| *s == Value::from("messenger.default_serializer")),
            "{all:?}"
        );
    });
}

#[test]
fn testMessengerRedispatchAndServiceCallMessagesRequireSignature() {
    php(|| {
        let container = container_with(php_array![
            "handle_all_throwables" => true,
            "php_errors" => php_array!["log" => true],
            "messenger" => php_array![
                "transports" => php_array!["async" => php_array!["dsn" => "in-memory://"]],
            ],
            "scheduler" => true,
        ]);

        for id in [
            "messenger.redispatch_message_handler",
            "scheduler.messenger.service_call_message_handler",
        ] {
            assert_same(
                php_array![php_array!["sign" => true]],
                definition(&container, id).tag("messenger.message_handler"),
            );
        }
    });
}

/// The recorded run skipped the mailer webhook tests: the installed
/// Brevo and Postmark bridges have no `PROVIDER_IPS`.
fn mailer_webhook_bridges_missing() -> bool {
    let has_provider_ips = |class: &str| {
        class_metadata(class).is_some_and(|c| c.constants.iter().any(|(n, _)| n == "PROVIDER_IPS"))
    };
    !class_exists("Symfony\\Component\\Webhook\\Client\\AbstractRequestParser")
        || !has_provider_ips(
            "Symfony\\Component\\Mailer\\Bridge\\Brevo\\Webhook\\BrevoRequestParser",
        )
        || !has_provider_ips(
            "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Webhook\\PostmarkRequestParser",
        )
}

#[test]
fn testMailerWebhookProdExcludesLocalhost() {
    php(|| {
        // markTestSkipped('PROVIDER_IPS not available on the installed bridges.')
        assert!(
            mailer_webhook_bridges_missing(),
            "the recorded run skipped this test"
        );
    });
}

#[test]
fn testMailerWebhookDebugAddsLocalhost() {
    php(|| {
        // markTestSkipped('PROVIDER_IPS not available on the installed bridges.')
        assert!(
            mailer_webhook_bridges_missing(),
            "the recorded run skipped this test"
        );
    });
}

#[test]
fn testValidationService() {
    run(Loader::Php, test_case::testValidationService);
}

#[test]
fn testComparisonAndRangeValidatorsUseTheClock() {
    run(
        Loader::Php,
        test_case::testComparisonAndRangeValidatorsUseTheClock,
    );
}

#[test]
fn testSessionDefaultSavePathUsesShareDir() {
    run(
        Loader::Php,
        test_case::testSessionDefaultSavePathUsesShareDir,
    );
}

#[test]
fn testPropertyInfoWithTypeInfoEnabled() {
    run(Loader::Php, test_case::testPropertyInfoWithTypeInfoEnabled);
}

#[test]
fn testSessionListenerInTestMode() {
    run(Loader::Php, test_case::testSessionListenerInTestMode);
}

#[test]
fn testHttpClientsSharingACachePoolHaveTheirOwnNamespaceInIt() {
    run(
        Loader::Php,
        test_case::testHttpClientsSharingACachePoolHaveTheirOwnNamespaceInIt,
    );
}

#[test]
fn testScopedHttpClientWithCachingSendsTheOptionsOfTheScopeOnlyToUrlsInTheScope() {
    run(
        Loader::Php,
        test_case::testScopedHttpClientWithCachingSendsTheOptionsOfTheScopeOnlyToUrlsInTheScope,
    );
}

#[test]
fn testMailerHeadersFromEnvVars() {
    run(Loader::Php, test_case::testMailerHeadersFromEnvVars);
}

#[test]
fn testNamesWithDashes() {
    run(Loader::Php, test_case::testNamesWithDashes);
}

#[test]
fn testMessengerFailureTransportGivenAsServiceId() {
    php(|| {
        let container = container_with(php_array![
            "messenger" => php_array![
                "transports" => php_array![
                    "orders" => php_array![
                        "dsn" => "in-memory://",
                        "failure_transport" => "messenger.transport.failed",
                    ],
                    "failed" => "in-memory://",
                ],
            ],
        ]);

        assert_same(
            php_array![php_array!["alias" => "failed", "is_failure_transport" => true]],
            Value::Array(
                definition(&container, "messenger.transport.failed").tag("messenger.receiver"),
            ),
        );
        assert_same(
            php_array!["orders" => "failed"],
            argument(
                &definition(
                    &container,
                    "messenger.failure.send_failed_message_to_failure_transport_listener",
                ),
                2_i64,
            ),
        );
    });
}
