//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\YamlFrameworkExtensionTest.php:
//! `FrameworkExtensionTestCase`'s tests (`test_case.rs`) on the
//! `Fixtures/yml` files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/YamlFrameworkExtensionTest.php

use crate::harness::{FromFile, Loader, run};
use crate::test_case::{self, INVALID_CONFIGURATION, assert_throws};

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
fn testWorkflows() {
    run(Loader::Yaml, test_case::testWorkflows);
}

#[test]
fn testWorkflowAreValidated() {
    run(Loader::Yaml, test_case::testWorkflowAreValidated);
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

#[test]
fn testAssets() {
    run(Loader::Yaml, test_case::testAssets);
}

#[test]
fn testAssetsDefaultVersionStrategyAsService() {
    run(
        Loader::Yaml,
        test_case::testAssetsDefaultVersionStrategyAsService,
    );
}

#[test]
fn testWebLink() {
    run(Loader::Yaml, test_case::testWebLink);
}

#[test]
fn testControllerExpressionLanguageIsLazy() {
    run(
        Loader::Yaml,
        test_case::testControllerExpressionLanguageIsLazy,
    );
}

#[test]
fn testCacheAttributeListenerUsesACachedExpressionLanguage() {
    run(
        Loader::Yaml,
        test_case::testCacheAttributeListenerUsesACachedExpressionLanguage,
    );
}

#[test]
fn testMessengerServicesRemovedWhenDisabled() {
    run(
        Loader::Yaml,
        test_case::testMessengerServicesRemovedWhenDisabled,
    );
}

#[test]
fn testMessenger() {
    run(Loader::Yaml, test_case::testMessenger);
}

#[test]
fn testMessengerWithoutConsole() {
    run(Loader::Yaml, test_case::testMessengerWithoutConsole);
}

#[test]
fn testMessengerMultipleFailureTransports() {
    run(
        Loader::Yaml,
        test_case::testMessengerMultipleFailureTransports,
    );
}

#[test]
fn testMessengerMultipleFailureTransportsWithGlobalFailureTransport() {
    run(
        Loader::Yaml,
        test_case::testMessengerMultipleFailureTransportsWithGlobalFailureTransport,
    );
}

#[test]
fn testMessengerTransports() {
    run(Loader::Yaml, test_case::testMessengerTransports);
}

#[test]
fn testLegacyMessengerRouting() {
    run(Loader::Yaml, test_case::testLegacyMessengerRouting);
}

#[test]
fn testMessengerRouting() {
    run(Loader::Yaml, test_case::testMessengerRouting);
}

#[test]
fn testMessengerRoutingSingle() {
    run(Loader::Yaml, test_case::testMessengerRoutingSingle);
}

#[test]
fn testMessengerTransportConfiguration() {
    run(Loader::Yaml, test_case::testMessengerTransportConfiguration);
}

#[test]
fn testMessengerWithMultipleBusesWithoutDeduplicateMiddleware() {
    run(
        Loader::Yaml,
        test_case::testMessengerWithMultipleBusesWithoutDeduplicateMiddleware,
    );
}

#[test]
fn testMessengerWithAddBusNameStampMiddleware() {
    run(
        Loader::Yaml,
        test_case::testMessengerWithAddBusNameStampMiddleware,
    );
}

#[test]
fn testMessengerWithMultipleBusesWithDeduplicateMiddleware() {
    run(
        Loader::Yaml,
        test_case::testMessengerWithMultipleBusesWithDeduplicateMiddleware,
    );
}

#[test]
fn testMessengerMiddlewareFactoryErroneousFormat() {
    run(
        Loader::Yaml,
        test_case::testMessengerMiddlewareFactoryErroneousFormat,
    );
}

#[test]
fn testMessengerInvalidTransportRouting() {
    run(
        Loader::Yaml,
        test_case::testMessengerInvalidTransportRouting,
    );
}

#[test]
fn testMessengerInvalidWildcardRouting() {
    run(Loader::Yaml, test_case::testMessengerInvalidWildcardRouting);
}

#[test]
fn testTranslator() {
    run(Loader::Yaml, test_case::testTranslator);
}

#[test]
fn testTranslatorProvidersMergedEnabledLocales() {
    run(
        Loader::Yaml,
        test_case::testTranslatorProvidersMergedEnabledLocales,
    );
}

#[test]
fn testTranslatorMultipleFallbacks() {
    run(Loader::Yaml, test_case::testTranslatorMultipleFallbacks);
}

#[test]
fn testTranslatorCacheDirDisabled() {
    run(Loader::Yaml, test_case::testTranslatorCacheDirDisabled);
}

#[test]
fn testTranslatorGlobals() {
    run(Loader::Yaml, test_case::testTranslatorGlobals);
}

#[test]
fn testTranslatorWithoutGlobals() {
    run(Loader::Yaml, test_case::testTranslatorWithoutGlobals);
}

#[test]
fn testValidation() {
    run(Loader::Yaml, test_case::testValidation);
}

#[test]
fn testFileLinkFormat() {
    run(Loader::Yaml, test_case::testFileLinkFormat);
}

#[test]
fn testValidationAttributes() {
    run(Loader::Yaml, test_case::testValidationAttributes);
}

#[test]
fn testValidationPaths() {
    run(Loader::Yaml, test_case::testValidationPaths);
}

#[test]
fn testValidationPathsUsingCustomBundlePath() {
    run(
        Loader::Yaml,
        test_case::testValidationPathsUsingCustomBundlePath,
    );
}

#[test]
fn testValidationNoStaticMethod() {
    run(Loader::Yaml, test_case::testValidationNoStaticMethod);
}

#[test]
fn testEmailValidationModeIsPassedToEmailValidator() {
    run(
        Loader::Yaml,
        test_case::testEmailValidationModeIsPassedToEmailValidator,
    );
}

#[test]
fn testValidationTranslationDomain() {
    run(Loader::Yaml, test_case::testValidationTranslationDomain);
}

#[test]
fn testValidationPropertyMetadataExistenceCheck() {
    run(
        Loader::Yaml,
        test_case::testValidationPropertyMetadataExistenceCheck,
    );
}

#[test]
fn testValidationMapping() {
    run(Loader::Yaml, test_case::testValidationMapping);
}

#[test]
fn testValidationAutoMapping() {
    run(Loader::Yaml, test_case::testValidationAutoMapping);
}

#[test]
fn testFormsCanBeEnabledWithoutCsrfProtection() {
    run(
        Loader::Yaml,
        test_case::testFormsCanBeEnabledWithoutCsrfProtection,
    );
}

#[test]
fn testFormCsrfFieldAttr() {
    run(Loader::Yaml, test_case::testFormCsrfFieldAttr);
}

#[test]
fn testStopwatchEnabledWithDebugModeEnabled() {
    run(
        Loader::Yaml,
        test_case::testStopwatchEnabledWithDebugModeEnabled,
    );
}

#[test]
fn testStopwatchEnabledWithDebugModeDisabled() {
    run(
        Loader::Yaml,
        test_case::testStopwatchEnabledWithDebugModeDisabled,
    );
}

#[test]
fn testSerializerDisabled() {
    run(Loader::Yaml, test_case::testSerializerDisabled);
}

#[test]
fn testSerializerEnabled() {
    run(Loader::Yaml, test_case::testSerializerEnabled);
}

#[test]
fn testSerializerWithoutTranslator() {
    run(Loader::Yaml, test_case::testSerializerWithoutTranslator);
}

#[test]
fn testSerializerDefaultParameters() {
    run(Loader::Yaml, test_case::testSerializerDefaultParameters);
}

#[test]
fn testSerializerParametersAreSet() {
    run(Loader::Yaml, test_case::testSerializerParametersAreSet);
}

#[test]
fn testRegisterSerializerExtractor() {
    run(Loader::Yaml, test_case::testRegisterSerializerExtractor);
}

#[test]
fn testDataUriNormalizerRegistered() {
    run(Loader::Yaml, test_case::testDataUriNormalizerRegistered);
}

#[test]
fn testDateIntervalNormalizerRegistered() {
    run(
        Loader::Yaml,
        test_case::testDateIntervalNormalizerRegistered,
    );
}

#[test]
fn testDateTimeNormalizerRegistered() {
    run(Loader::Yaml, test_case::testDateTimeNormalizerRegistered);
}

#[test]
fn testFormErrorNormalizerRegistred() {
    run(Loader::Yaml, test_case::testFormErrorNormalizerRegistred);
}

#[test]
fn testJsonSerializableNormalizerRegistered() {
    run(
        Loader::Yaml,
        test_case::testJsonSerializableNormalizerRegistered,
    );
}

#[test]
fn testObjectNormalizerRegistered() {
    run(Loader::Yaml, test_case::testObjectNormalizerRegistered);
}

#[test]
fn testConstraintViolationListNormalizerRegistered() {
    run(
        Loader::Yaml,
        test_case::testConstraintViolationListNormalizerRegistered,
    );
}

#[test]
fn testTranslatableNormalizerRegistered() {
    run(
        Loader::Yaml,
        test_case::testTranslatableNormalizerRegistered,
    );
}

#[test]
fn testBackedEnumNormalizerRegistered() {
    run(Loader::Yaml, test_case::testBackedEnumNormalizerRegistered);
}

#[test]
fn testSerializerCacheActivated() {
    run(Loader::Yaml, test_case::testSerializerCacheActivated);
}

#[test]
fn testSerializerCacheUsedWithoutAttributesAndMappingFiles() {
    run(
        Loader::Yaml,
        test_case::testSerializerCacheUsedWithoutAttributesAndMappingFiles,
    );
}

#[test]
fn testSerializerCacheUsesTheClearablePoolInDebug() {
    run(
        Loader::Yaml,
        test_case::testSerializerCacheUsesTheClearablePoolInDebug,
    );
}

#[test]
fn testSerializerMappingFilesAreTrackedWhenCacheIsUsed() {
    run(
        Loader::Yaml,
        test_case::testSerializerMappingFilesAreTrackedWhenCacheIsUsed,
    );
}

#[test]
fn testSerializerMappingFilesAreNotTrackedWhenCacheIsNotUsed() {
    run(
        Loader::Yaml,
        test_case::testSerializerMappingFilesAreNotTrackedWhenCacheIsNotUsed,
    );
}

#[test]
fn testSerializerCacheUsedWithoutAttributesAndMappingFilesNoDebug() {
    run(
        Loader::Yaml,
        test_case::testSerializerCacheUsedWithoutAttributesAndMappingFilesNoDebug,
    );
}

#[test]
fn testSerializerCacheNotActivatedWithAttributes() {
    run(
        Loader::Yaml,
        test_case::testSerializerCacheNotActivatedWithAttributes,
    );
}

#[test]
fn testSerializerMapping() {
    run(Loader::Yaml, test_case::testSerializerMapping);
}

#[test]
fn testSerializerServiceIsRegisteredWhenEnabled() {
    run(
        Loader::Yaml,
        test_case::testSerializerServiceIsRegisteredWhenEnabled,
    );
}

#[test]
fn testSerializerServiceIsNotRegisteredWhenDisabled() {
    run(
        Loader::Yaml,
        test_case::testSerializerServiceIsNotRegisteredWhenDisabled,
    );
}

#[test]
fn testTypeInfoEnabled() {
    run(Loader::Yaml, test_case::testTypeInfoEnabled);
}

#[test]
fn testPropertyInfoEnabled() {
    run(Loader::Yaml, test_case::testPropertyInfoEnabled);
}

#[test]
fn testPropertyInfoWithConstructorExtractorDisabled() {
    run(
        Loader::Yaml,
        test_case::testPropertyInfoWithConstructorExtractorDisabled,
    );
}

#[test]
fn testPropertyInfoCacheActivated() {
    run(Loader::Yaml, test_case::testPropertyInfoCacheActivated);
}

#[test]
fn testPropertyInfoCacheDisabled() {
    run(Loader::Yaml, test_case::testPropertyInfoCacheDisabled);
}

#[test]
fn testCacheDefaultRedisProvider() {
    run(Loader::Yaml, test_case::testCacheDefaultRedisProvider);
}

#[test]
fn testCacheDefaultValkeyProvider() {
    run(Loader::Yaml, test_case::testCacheDefaultValkeyProvider);
}

#[test]
fn testCachePoolServices() {
    run(Loader::Yaml, test_case::testCachePoolServices);
}

#[test]
fn testRedisTagAwareAdapter() {
    run(Loader::Yaml, test_case::testRedisTagAwareAdapter);
}

#[test]
fn testAppRedisTagAwareAdapter() {
    run(Loader::Yaml, test_case::testAppRedisTagAwareAdapter);
}

#[test]
fn testCacheTaggableTagAppliedToPools() {
    run(Loader::Yaml, test_case::testCacheTaggableTagAppliedToPools);
}

#[test]
fn testCacheTaggableTagAppliedToRedisAwareAppPool() {
    run(
        Loader::Yaml,
        test_case::testCacheTaggableTagAppliedToRedisAwareAppPool,
    );
}

#[test]
fn testCachePoolInvalidateTagsCommandRegistered() {
    run(
        Loader::Yaml,
        test_case::testCachePoolInvalidateTagsCommandRegistered,
    );
}

#[test]
fn testCachePoolClearerIsRegisteredInDebugWithoutTheProfiler() {
    run(
        Loader::Yaml,
        test_case::testCachePoolClearerIsRegisteredInDebugWithoutTheProfiler,
    );
}

#[test]
fn testCachePoolClearerIsNotRegisteredWithoutDebug() {
    run(
        Loader::Yaml,
        test_case::testCachePoolClearerIsNotRegisteredWithoutDebug,
    );
}

#[test]
fn testSessionCookieSecureAuto() {
    run(Loader::Yaml, test_case::testSessionCookieSecureAuto);
}

#[test]
fn testRobotsTagListenerIsRegisteredInDebugMode() {
    run(
        Loader::Yaml,
        test_case::testRobotsTagListenerIsRegisteredInDebugMode,
    );
}

#[test]
fn testHttpClientDefaultOptions() {
    run(Loader::Yaml, test_case::testHttpClientDefaultOptions);
}

#[test]
fn testScopedHttpClientWithoutQueryOption() {
    run(
        Loader::Yaml,
        test_case::testScopedHttpClientWithoutQueryOption,
    );
}

#[test]
fn testHttpClientOverrideDefaultOptions() {
    run(
        Loader::Yaml,
        test_case::testHttpClientOverrideDefaultOptions,
    );
}

#[test]
fn testCachingHttpClient() {
    run(Loader::Yaml, test_case::testCachingHttpClient);
}

#[test]
fn testHttpClientRetry() {
    run(Loader::Yaml, test_case::testHttpClientRetry);
}

#[test]
fn testHttpClientWithQueryParameterKey() {
    run(Loader::Yaml, test_case::testHttpClientWithQueryParameterKey);
}

#[test]
fn testHttpClientFullDefaultOptions() {
    run(Loader::Yaml, test_case::testHttpClientFullDefaultOptions);
}

#[test]
fn testHttpClientRateLimiter() {
    run(Loader::Yaml, test_case::testHttpClientRateLimiter);
}

#[test]
fn testRateLimiterAttributeListener() {
    run(Loader::Yaml, test_case::testRateLimiterAttributeListener);
}

#[test]
fn testMailer() {
    run(Loader::Yaml, test_case::testMailer);
}

#[test]
fn testMailerWithDisabledMessageBus() {
    run(Loader::Yaml, test_case::testMailerWithDisabledMessageBus);
}

#[test]
fn testLoggerListenerRegistration() {
    run(Loader::Yaml, test_case::testLoggerListenerRegistration);
}

#[test]
fn testMailerWithSpecificMessageBus() {
    run(Loader::Yaml, test_case::testMailerWithSpecificMessageBus);
}

#[test]
fn testHttpClientNoMock() {
    run(Loader::Yaml, test_case::testHttpClientNoMock);
}

#[test]
fn testHttpClientMockResponseFactory() {
    run(Loader::Yaml, test_case::testHttpClientMockResponseFactory);
}

#[test]
fn testHttpClientUseMockClientButOverrideInScopedClientsAndEnableFactories() {
    run(
        Loader::Yaml,
        test_case::testHttpClientUseMockClientButOverrideInScopedClientsAndEnableFactories,
    );
}

#[test]
fn testHttpClientRootClientMockedFromTopLevelFactory() {
    run(
        Loader::Yaml,
        test_case::testHttpClientRootClientMockedFromTopLevelFactory,
    );
}

#[test]
fn testHttpClientRootClientMockedFromBooleanTopLevel() {
    run(
        Loader::Yaml,
        test_case::testHttpClientRootClientMockedFromBooleanTopLevel,
    );
}

#[test]
fn testHttpClientMockResponseFactoryKeepsTransportDecoratable() {
    run(
        Loader::Yaml,
        test_case::testHttpClientMockResponseFactoryKeepsTransportDecoratable,
    );
}

#[test]
fn testHttpClientRootClientNotMockedByDefault() {
    run(
        Loader::Yaml,
        test_case::testHttpClientRootClientNotMockedByDefault,
    );
}

#[test]
fn testRegisterParameterCollectingBehaviorDescribingTags() {
    run(
        Loader::Yaml,
        test_case::testRegisterParameterCollectingBehaviorDescribingTags,
    );
}

#[test]
fn testNotifierWithoutMailer() {
    run(Loader::Yaml, test_case::testNotifierWithoutMailer);
}

#[test]
fn testNotifierWithoutMessenger() {
    run(Loader::Yaml, test_case::testNotifierWithoutMessenger);
}

#[test]
fn testNotificationLoggerListenerIsResettable() {
    run(
        Loader::Yaml,
        test_case::testNotificationLoggerListenerIsResettable,
    );
}

#[test]
fn testNotifierWithMailerAndMessenger() {
    run(Loader::Yaml, test_case::testNotifierWithMailerAndMessenger);
}

#[test]
fn testNotifierWithoutTransports() {
    run(Loader::Yaml, test_case::testNotifierWithoutTransports);
}

#[test]
fn testIfNotifierTransportsAreKnownByFrameworkExtension() {
    run(
        Loader::Yaml,
        test_case::testIfNotifierTransportsAreKnownByFrameworkExtension,
    );
}

#[test]
fn testLocaleSwitcherServiceRegistered() {
    run(Loader::Yaml, test_case::testLocaleSwitcherServiceRegistered);
}

#[test]
fn testHtmlSanitizer() {
    run(Loader::Yaml, test_case::testHtmlSanitizer);
}

#[test]
fn testHtmlSanitizerDefaultNullAllowedLinkMediaHost() {
    run(
        Loader::Yaml,
        test_case::testHtmlSanitizerDefaultNullAllowedLinkMediaHost,
    );
}

#[test]
fn testHtmlSanitizerDefaultConfig() {
    run(Loader::Yaml, test_case::testHtmlSanitizerDefaultConfig);
}

#[test]
fn testNotifierWithDisabledMessageBus() {
    run(Loader::Yaml, test_case::testNotifierWithDisabledMessageBus);
}

#[test]
fn testNotifierWithSpecificMessageBus() {
    run(Loader::Yaml, test_case::testNotifierWithSpecificMessageBus);
}

#[test]
fn testTrustedProxiesWithPrivateRanges() {
    run(Loader::Yaml, test_case::testTrustedProxiesWithPrivateRanges);
}

#[test]
fn testWebhook() {
    run(Loader::Yaml, test_case::testWebhook);
}

#[test]
fn testWebhookRequestParserIsWiredWithTheConfiguredHeaderNames() {
    run(
        Loader::Yaml,
        test_case::testWebhookRequestParserIsWiredWithTheConfiguredHeaderNames,
    );
}

#[test]
fn testWebhookWithoutSerializer() {
    run(Loader::Yaml, test_case::testWebhookWithoutSerializer);
}

#[test]
fn testAssetsPackageWithoutVersionKeepsTheBaseUrls() {
    run(
        Loader::Yaml,
        test_case::testAssetsPackageWithoutVersionKeepsTheBaseUrls,
    );
}

#[test]
fn testAssetMapperWithoutAssets() {
    run(Loader::Yaml, test_case::testAssetMapperWithoutAssets);
}

#[test]
fn testAssetMapperDevServerPrefix() {
    run(Loader::Yaml, test_case::testAssetMapperDevServerPrefix);
}

#[test]
fn testAssetMapperAssetPackageSkipsTheVersionOfMappedAssets() {
    run(
        Loader::Yaml,
        test_case::testAssetMapperAssetPackageSkipsTheVersionOfMappedAssets,
    );
}

#[test]
fn testTranslatorDefaultPathContainingAPercentSign() {
    run(
        Loader::Yaml,
        test_case::testTranslatorDefaultPathContainingAPercentSign,
    );
}

#[test]
fn testDefaultLock() {
    run(Loader::Yaml, test_case::testDefaultLock);
}

#[test]
fn testNamedLocks() {
    run(Loader::Yaml, test_case::testNamedLocks);
}

#[test]
fn testLockWithService() {
    run(Loader::Yaml, test_case::testLockWithService);
}

#[test]
fn testLockWithServiceAndEnv() {
    run(Loader::Yaml, test_case::testLockWithServiceAndEnv);
}

#[test]
fn testDefaultSemaphore() {
    run(Loader::Yaml, test_case::testDefaultSemaphore);
}

#[test]
fn testNamedSemaphores() {
    run(Loader::Yaml, test_case::testNamedSemaphores);
}

#[test]
fn testSemaphoreWithService() {
    run(Loader::Yaml, test_case::testSemaphoreWithService);
}

#[test]
fn testSemaphoreWithLock() {
    run(Loader::Yaml, test_case::testSemaphoreWithLock);
}

#[test]
fn testSemaphoreWithNamedLock() {
    run(Loader::Yaml, test_case::testSemaphoreWithNamedLock);
}

#[test]
fn testJsonStreamerEnabled() {
    run(Loader::Yaml, test_case::testJsonStreamerEnabled);
}

#[test]
fn testObjectMapperEnabled() {
    run(Loader::Yaml, test_case::testObjectMapperEnabled);
}

#[test]
fn testSecretsDecryptionEnvVarWithDot() {
    run(Loader::Yaml, test_case::testSecretsDecryptionEnvVarWithDot);
}

#[test]
fn testSecretsDecryptionEnvVarWithInvalidCharacters() {
    run(
        Loader::Yaml,
        test_case::testSecretsDecryptionEnvVarWithInvalidCharacters,
    );
}

#[test]
fn testEventDispatcherService() {
    run(Loader::Yaml, test_case::testEventDispatcherService);
}

#[test]
fn testJsonPathEnabled() {
    run(Loader::Yaml, test_case::testJsonPathEnabled);
}

#[test]
fn testJsonPathFunctionAttributeAutoconfiguration() {
    run(
        Loader::Yaml,
        test_case::testJsonPathFunctionAttributeAutoconfiguration,
    );
}

#[test]
fn testJsonPathFunctionMetadataIsCollectedOnCompilation() {
    run(
        Loader::Yaml,
        test_case::testJsonPathFunctionMetadataIsCollectedOnCompilation,
    );
}

// The tests `YamlFrameworkExtensionTest` itself declares.

#[test]
fn testWorkflowWithSimplisticPlaceFollowedByComplexPlaceWithAlternativeSyntax() {
    run(Loader::Yaml, |t| {
        assert_throws(
            t.try_create_container_from_file(
                "workflow_with_simplistic_place_follow_by_complex_place_config_with_alternative_syntax",
                FromFile::default(),
            ),
            INVALID_CONFIGURATION,
            Some("Unrecognized option \"wait_for_journalist\" under \"framework.workflows.workflows.article.places.1\". Available options are \"metadata\", \"name\"."),
        );
    });
}

#[test]
fn testWorkflowWithComplexPlaceFollowedBySimplisticPlaceWithAlternativeSyntax() {
    run(Loader::Yaml, |t| {
        assert_throws(
            t.try_create_container_from_file(
                "workflow_with_complex_place_follow_by_simplistic_place_config_with_alternative_syntax",
                FromFile::default(),
            ),
            INVALID_CONFIGURATION,
            Some("Unrecognized option \"draft\" under \"framework.workflows.workflows.article.places.0\". Available options are \"metadata\", \"name\"."),
        );
    });
}

#[test]
fn testValidationService() {
    run(Loader::Yaml, test_case::testValidationService);
}

#[test]
fn testComparisonAndRangeValidatorsUseTheClock() {
    run(
        Loader::Yaml,
        test_case::testComparisonAndRangeValidatorsUseTheClock,
    );
}

#[test]
fn testSessionDefaultSavePathUsesShareDir() {
    run(
        Loader::Yaml,
        test_case::testSessionDefaultSavePathUsesShareDir,
    );
}

#[test]
fn testPropertyInfoWithTypeInfoEnabled() {
    run(Loader::Yaml, test_case::testPropertyInfoWithTypeInfoEnabled);
}

#[test]
fn testSessionListenerInTestMode() {
    run(Loader::Yaml, test_case::testSessionListenerInTestMode);
}

#[test]
fn testHttpClientsSharingACachePoolHaveTheirOwnNamespaceInIt() {
    run(
        Loader::Yaml,
        test_case::testHttpClientsSharingACachePoolHaveTheirOwnNamespaceInIt,
    );
}

#[test]
fn testScopedHttpClientWithCachingSendsTheOptionsOfTheScopeOnlyToUrlsInTheScope() {
    run(
        Loader::Yaml,
        test_case::testScopedHttpClientWithCachingSendsTheOptionsOfTheScopeOnlyToUrlsInTheScope,
    );
}

#[test]
fn testMailerHeadersFromEnvVars() {
    run(Loader::Yaml, test_case::testMailerHeadersFromEnvVars);
}

#[test]
fn testNamesWithDashes() {
    run(Loader::Yaml, test_case::testNamesWithDashes);
}
