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
fn testCacheAttributeListenerUsesACachedExpressionLanguage() {
    run(
        Loader::Yaml,
        test_case::testCacheAttributeListenerUsesACachedExpressionLanguage,
    );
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
fn testFileLinkFormat() {
    run(Loader::Yaml, test_case::testFileLinkFormat);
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
fn testValidationTranslationDomain() {
    run(Loader::Yaml, test_case::testValidationTranslationDomain);
}

#[test]
fn testValidationMapping() {
    run(Loader::Yaml, test_case::testValidationMapping);
}

#[test]
fn testFormsCanBeEnabledWithoutCsrfProtection() {
    run(
        Loader::Yaml,
        test_case::testFormsCanBeEnabledWithoutCsrfProtection,
    );
}

#[test]
fn testFormsCanBeEnabledWithoutValidation() {
    run(
        Loader::Yaml,
        test_case::testFormsCanBeEnabledWithoutValidation,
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
fn testRegisterSerializerExtractor() {
    run(Loader::Yaml, test_case::testRegisterSerializerExtractor);
}

#[test]
fn testSerializerMapping() {
    run(Loader::Yaml, test_case::testSerializerMapping);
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
fn testLoggerListenerRegistration() {
    run(Loader::Yaml, test_case::testLoggerListenerRegistration);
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
fn testTrustedProxiesWithPrivateRanges() {
    run(Loader::Yaml, test_case::testTrustedProxiesWithPrivateRanges);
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

// The tests `YamlFrameworkExtensionTest` itself declares.

#[test]
fn testSessionDefaultSavePathUsesShareDir() {
    run(
        Loader::Yaml,
        test_case::testSessionDefaultSavePathUsesShareDir,
    );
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
fn testNamesWithDashes() {
    run(Loader::Yaml, test_case::testNamesWithDashes);
}

#[test]
fn testPropertyAccessConfigurationIsForwardedToPropertyAccessBundle() {
    run(
        Loader::Yaml,
        test_case::testPropertyAccessConfigurationIsForwardedToPropertyAccessBundle,
    );
}

#[test]
fn testControllerExpressionLanguageListsTheVariablesOfControllerEvents() {
    run(
        Loader::Yaml,
        test_case::testControllerExpressionLanguageListsTheVariablesOfControllerEvents,
    );
}

#[test]
fn testControllerExpressionLanguageListsEveryExpressionPropertyOfHttpKernelAttributes() {
    run(Loader::Yaml, test_case::testControllerExpressionLanguageListsEveryExpressionPropertyOfHttpKernelAttributes);
}

#[test]
fn testFragmentsWithoutHincludeDefaultTemplate() {
    run(
        Loader::Yaml,
        test_case::testFragmentsWithoutHincludeDefaultTemplate,
    );
}

#[test]
fn testUriSignerSecretDefaultsToTheKernelSecret() {
    run(
        Loader::Yaml,
        test_case::testUriSignerSecretDefaultsToTheKernelSecret,
    );
}

#[test]
fn testUriSignerSecrets() {
    run(Loader::Yaml, test_case::testUriSignerSecrets);
}

#[test]
fn testTheEnvVarOfTheTestOptionIsResolvedWhenTheContainerIsCompiled() {
    run(
        Loader::Yaml,
        test_case::testTheEnvVarOfTheTestOptionIsResolvedWhenTheContainerIsCompiled,
    );
}

#[test]
fn testHincludeGlobalTemplateParameterIsDeprecated() {
    run(
        Loader::Yaml,
        test_case::testHincludeGlobalTemplateParameterIsDeprecated,
    );
}

#[test]
fn testProfilerExclusions() {
    run(Loader::Yaml, test_case::testProfilerExclusions);
}

#[test]
fn testWorkflowsConfigurationIsForwardedToWorkflowBundle() {
    run(
        Loader::Yaml,
        test_case::testWorkflowsConfigurationIsForwardedToWorkflowBundle,
    );
}

#[test]
fn testWebLinkConfigurationIsForwardedToWebLinkBundle() {
    run(
        Loader::Yaml,
        test_case::testWebLinkConfigurationIsForwardedToWebLinkBundle,
    );
}

#[test]
fn testRemoteEventConfigurationIsForwardedToRemoteEventBundle() {
    run(
        Loader::Yaml,
        test_case::testRemoteEventConfigurationIsForwardedToRemoteEventBundle,
    );
}

#[test]
fn testNotifierConfigurationIsForwardedToNotifierBundle() {
    run(
        Loader::Yaml,
        test_case::testNotifierConfigurationIsForwardedToNotifierBundle,
    );
}

#[test]
fn testRouterConfigurationIsForwardedToRouterBundle() {
    run(
        Loader::Yaml,
        test_case::testRouterConfigurationIsForwardedToRouterBundle,
    );
}

#[test]
fn testAssetsConfigurationIsForwardedToAssetBundle() {
    run(
        Loader::Yaml,
        test_case::testAssetsConfigurationIsForwardedToAssetBundle,
    );
}

#[test]
fn testMailerConfigurationIsForwardedToMailerBundle() {
    run(
        Loader::Yaml,
        test_case::testMailerConfigurationIsForwardedToMailerBundle,
    );
}

#[test]
fn testWebhookConfigurationIsForwardedToWebhookBundle() {
    run(
        Loader::Yaml,
        test_case::testWebhookConfigurationIsForwardedToWebhookBundle,
    );
}

#[test]
fn testSemaphoreConfigurationIsForwardedToSemaphoreBundle() {
    run(
        Loader::Yaml,
        test_case::testSemaphoreConfigurationIsForwardedToSemaphoreBundle,
    );
}

#[test]
fn testMessengerConfigurationIsForwardedToMessengerBundle() {
    run(
        Loader::Yaml,
        test_case::testMessengerConfigurationIsForwardedToMessengerBundle,
    );
}

#[test]
fn testHtmlSanitizerConfigurationIsForwardedToHtmlSanitizerBundle() {
    run(
        Loader::Yaml,
        test_case::testHtmlSanitizerConfigurationIsForwardedToHtmlSanitizerBundle,
    );
}

#[test]
fn testTypeInfoConfigurationIsForwardedToTypeInfoBundle() {
    run(
        Loader::Yaml,
        test_case::testTypeInfoConfigurationIsForwardedToTypeInfoBundle,
    );
}

#[test]
fn testUidConfigurationIsForwardedToUidBundle() {
    run(
        Loader::Yaml,
        test_case::testUidConfigurationIsForwardedToUidBundle,
    );
}

#[test]
fn testLockConfigurationIsForwardedToLockBundle() {
    run(
        Loader::Yaml,
        test_case::testLockConfigurationIsForwardedToLockBundle,
    );
}

#[test]
fn testLockAttributeListener() {
    run(Loader::Yaml, test_case::testLockAttributeListener);
}

#[test]
fn testLockAttributeListenerIsRemovedWhenLockIsDisabled() {
    run(
        Loader::Yaml,
        test_case::testLockAttributeListenerIsRemovedWhenLockIsDisabled,
    );
}

#[test]
fn testLockValueResolver() {
    run(Loader::Yaml, test_case::testLockValueResolver);
}

#[test]
fn testPhpErrorsThrowFollowsDebugByDefault() {
    run(
        Loader::Yaml,
        test_case::testPhpErrorsThrowFollowsDebugByDefault,
    );
}

#[test]
fn testNullPhpErrorsSettingsFollowDebug() {
    run(
        Loader::Yaml,
        test_case::testNullPhpErrorsSettingsFollowDebug,
    );
}

#[test]
fn testIdeFollowsDebugByDefault() {
    run(Loader::Yaml, test_case::testIdeFollowsDebugByDefault);
}

#[test]
fn testDebugHandlersListenerResolvesTheRuntimeModeFromEnvOnDemand() {
    run(
        Loader::Yaml,
        test_case::testDebugHandlersListenerResolvesTheRuntimeModeFromEnvOnDemand,
    );
}

#[test]
fn testDebugHandlersListenerGetsAStaticRuntimeModeAsParameter() {
    run(
        Loader::Yaml,
        test_case::testDebugHandlersListenerGetsAStaticRuntimeModeAsParameter,
    );
}

#[test]
fn testDebugHandlersListenerIsReset() {
    run(Loader::Yaml, test_case::testDebugHandlersListenerIsReset);
}

#[test]
fn testSessionStorageFactoryFollowsTestByDefault() {
    run(
        Loader::Yaml,
        test_case::testSessionStorageFactoryFollowsTestByDefault,
    );
}

#[test]
fn testRequestAndResponseSerializersDefaultToTheSerializerService() {
    run(
        Loader::Yaml,
        test_case::testRequestAndResponseSerializersDefaultToTheSerializerService,
    );
}

#[test]
fn testRequestAndResponseSerializers() {
    run(Loader::Yaml, test_case::testRequestAndResponseSerializers);
}

#[test]
fn testEmptySerializerIdsAreNotIgnored() {
    run(Loader::Yaml, test_case::testEmptySerializerIdsAreNotIgnored);
}

#[test]
fn testSerializeControllerResultTypeCacheIsDisabledInDebug() {
    run(
        Loader::Yaml,
        test_case::testSerializeControllerResultTypeCacheIsDisabledInDebug,
    );
}

#[test]
fn testSerializeControllerResultTypeCacheRequiresTheJsonStreamer() {
    run(
        Loader::Yaml,
        test_case::testSerializeControllerResultTypeCacheRequiresTheJsonStreamer,
    );
}

#[test]
fn testRequestSerializerWithoutTheSerializerService() {
    run(
        Loader::Yaml,
        test_case::testRequestSerializerWithoutTheSerializerService,
    );
}

#[test]
fn testFormDataClassAttributeAutoconfiguration() {
    run(
        Loader::Yaml,
        test_case::testFormDataClassAttributeAutoconfiguration,
    );
}

#[test]
fn testFormTypeGuesserReadingTheDeclaredTypeOfProperties() {
    run(
        Loader::Yaml,
        test_case::testFormTypeGuesserReadingTheDeclaredTypeOfProperties,
    );
}

#[test]
fn testFormTypeGuesserReadingTheDeclaredTypeOfPropertiesIsNotCachedInDebug() {
    run(
        Loader::Yaml,
        test_case::testFormTypeGuesserReadingTheDeclaredTypeOfPropertiesIsNotCachedInDebug,
    );
}

#[test]
fn testDoctrineMappedClassAttributesAreForwardedToTheTag() {
    run(
        Loader::Yaml,
        test_case::testDoctrineMappedClassAttributesAreForwardedToTheTag,
    );
}

#[test]
fn testPropertyInfoConfigurationIsForwardedToPropertyInfoBundle() {
    run(
        Loader::Yaml,
        test_case::testPropertyInfoConfigurationIsForwardedToPropertyInfoBundle,
    );
}

#[test]
fn testCacheConfigurationIsForwardedToCacheBundle() {
    run(
        Loader::Yaml,
        test_case::testCacheConfigurationIsForwardedToCacheBundle,
    );
}

#[test]
fn testTheSectionPoolsAreRegisteredAlongsideTheirSection() {
    run(
        Loader::Yaml,
        test_case::testTheSectionPoolsAreRegisteredAlongsideTheirSection,
    );
}

#[test]
fn testCacheDefaultProviderDeducesTheAdapterFromTheDsn() {
    run(
        Loader::Yaml,
        test_case::testCacheDefaultProviderDeducesTheAdapterFromTheDsn,
    );
}

#[test]
fn testCachePoolProviderWithoutAdapterDeducesTheAdapterFromTheDsn() {
    run(
        Loader::Yaml,
        test_case::testCachePoolProviderWithoutAdapterDeducesTheAdapterFromTheDsn,
    );
}

#[test]
fn testCacheDefaultMongodbProvider() {
    run(Loader::Yaml, test_case::testCacheDefaultMongodbProvider);
}

#[test]
fn testCacheMongodbPoolDeducesTheAdapterFromTheDsn() {
    run(
        Loader::Yaml,
        test_case::testCacheMongodbPoolDeducesTheAdapterFromTheDsn,
    );
}

#[test]
fn testPdoTagAwareAdapter() {
    run(Loader::Yaml, test_case::testPdoTagAwareAdapter);
}

#[test]
fn testNullRobotsTagSettingFollowsDebug() {
    run(
        Loader::Yaml,
        test_case::testNullRobotsTagSettingFollowsDebug,
    );
}

#[test]
fn testTheEnvVarOfTheRobotsTagOptionIsResolvedWhenTheContainerIsCompiled() {
    run(
        Loader::Yaml,
        test_case::testTheEnvVarOfTheRobotsTagOptionIsResolvedWhenTheContainerIsCompiled,
    );
}

#[test]
fn testSessionCookieSecureResolvesEnvVars() {
    run(
        Loader::Yaml,
        test_case::testSessionCookieSecureResolvesEnvVars,
    );
}

#[test]
fn testRateLimitValueResolver() {
    run(Loader::Yaml, test_case::testRateLimitValueResolver);
}

#[test]
fn testRateLimiterAttributeListenerIsRemovedWhenRateLimiterIsDisabled() {
    run(
        Loader::Yaml,
        test_case::testRateLimiterAttributeListenerIsRemovedWhenRateLimiterIsDisabled,
    );
}

#[test]
fn testControllerExpressionLanguageRegistersTheSecurityProvider() {
    run(
        Loader::Yaml,
        test_case::testControllerExpressionLanguageRegistersTheSecurityProvider,
    );
}

#[test]
fn testAssetMapperMinimumReleaseAge() {
    run(Loader::Yaml, test_case::testAssetMapperMinimumReleaseAge);
}

#[test]
fn testAssetMapperImportmapEntries() {
    run(Loader::Yaml, test_case::testAssetMapperImportmapEntries);
}

#[test]
fn testAssetMapperMetadataDirIsConfigurable() {
    run(
        Loader::Yaml,
        test_case::testAssetMapperMetadataDirIsConfigurable,
    );
}

#[test]
fn testAssetMapperMetadataDirFallsBackToThePublicAssetsDirectory() {
    run(
        Loader::Yaml,
        test_case::testAssetMapperMetadataDirFallsBackToThePublicAssetsDirectory,
    );
}

#[test]
fn testJsonStreamerConfigurationIsForwardedToJsonStreamerBundle() {
    run(
        Loader::Yaml,
        test_case::testJsonStreamerConfigurationIsForwardedToJsonStreamerBundle,
    );
}

#[test]
fn testYamlLintCommandUsesTheKernelConfigDir() {
    run(
        Loader::Yaml,
        test_case::testYamlLintCommandUsesTheKernelConfigDir,
    );
}

#[test]
fn testYamlLintCommandWithoutKernelConfigDir() {
    run(
        Loader::Yaml,
        test_case::testYamlLintCommandWithoutKernelConfigDir,
    );
}
