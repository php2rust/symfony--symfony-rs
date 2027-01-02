//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\PhpFrameworkExtensionTest.php:
//! `FrameworkExtensionTestCase`'s tests (`test_case.rs`) on the
//! `Fixtures/php` files.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/PhpFrameworkExtensionTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

use crate::harness::{
    Loader, class_exists, class_metadata, run, try_create_container_from_closure,
};
use crate::test_case::{
    self, INVALID_CONFIGURATION, argument, assert_equals, assert_same, assert_throws, at,
    definition, id_of, reference,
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
fn testCacheAttributeListenerUsesACachedExpressionLanguage() {
    run(
        Loader::Php,
        test_case::testCacheAttributeListenerUsesACachedExpressionLanguage,
    );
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
fn testFileLinkFormat() {
    run(Loader::Php, test_case::testFileLinkFormat);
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
fn testValidationTranslationDomain() {
    run(Loader::Php, test_case::testValidationTranslationDomain);
}

#[test]
fn testValidationMapping() {
    run(Loader::Php, test_case::testValidationMapping);
}

#[test]
fn testFormsCanBeEnabledWithoutCsrfProtection() {
    run(
        Loader::Php,
        test_case::testFormsCanBeEnabledWithoutCsrfProtection,
    );
}

#[test]
fn testFormsCanBeEnabledWithoutValidation() {
    run(
        Loader::Php,
        test_case::testFormsCanBeEnabledWithoutValidation,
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
fn testRegisterSerializerExtractor() {
    run(Loader::Php, test_case::testRegisterSerializerExtractor);
}

#[test]
fn testSerializerMapping() {
    run(Loader::Php, test_case::testSerializerMapping);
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
fn testLoggerListenerRegistration() {
    run(Loader::Php, test_case::testLoggerListenerRegistration);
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
fn testTrustedProxiesWithPrivateRanges() {
    run(Loader::Php, test_case::testTrustedProxiesWithPrivateRanges);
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

// The tests `PhpFrameworkExtensionTest` itself declares.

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

        assert!(!container.has_alias("lock.factory"));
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
            php_array![
                "first" => reference("limiter.first"),
                "second" => reference("limiter.second"),
            ],
            limiters.values(),
        );
        assert_same(php_array![], argument(&definition, 1_i64));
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
            Some(
                "Compound rate limiter \"compound\" references unknown limiter(s) \"invalid1\", \"invalid2\".",
            ),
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
fn testSessionDefaultSavePathUsesShareDir() {
    run(
        Loader::Php,
        test_case::testSessionDefaultSavePathUsesShareDir,
    );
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
fn testNamesWithDashes() {
    run(Loader::Php, test_case::testNamesWithDashes);
}

#[test]
fn testPropertyAccessConfigurationIsForwardedToPropertyAccessBundle() {
    run(
        Loader::Php,
        test_case::testPropertyAccessConfigurationIsForwardedToPropertyAccessBundle,
    );
}

#[test]
fn testControllerExpressionLanguageListsTheVariablesOfControllerEvents() {
    run(
        Loader::Php,
        test_case::testControllerExpressionLanguageListsTheVariablesOfControllerEvents,
    );
}

#[test]
fn testControllerExpressionLanguageListsEveryExpressionPropertyOfHttpKernelAttributes() {
    run(Loader::Php, test_case::testControllerExpressionLanguageListsEveryExpressionPropertyOfHttpKernelAttributes);
}

#[test]
fn testFragmentsWithoutHincludeDefaultTemplate() {
    run(
        Loader::Php,
        test_case::testFragmentsWithoutHincludeDefaultTemplate,
    );
}

#[test]
fn testUriSignerSecretDefaultsToTheKernelSecret() {
    run(
        Loader::Php,
        test_case::testUriSignerSecretDefaultsToTheKernelSecret,
    );
}

#[test]
fn testUriSignerSecrets() {
    run(Loader::Php, test_case::testUriSignerSecrets);
}

#[test]
fn testTheEnvVarOfTheTestOptionIsResolvedWhenTheContainerIsCompiled() {
    run(
        Loader::Php,
        test_case::testTheEnvVarOfTheTestOptionIsResolvedWhenTheContainerIsCompiled,
    );
}

#[test]
fn testHincludeGlobalTemplateParameterIsDeprecated() {
    run(
        Loader::Php,
        test_case::testHincludeGlobalTemplateParameterIsDeprecated,
    );
}

#[test]
fn testProfilerExclusions() {
    run(Loader::Php, test_case::testProfilerExclusions);
}

#[test]
fn testWorkflowsConfigurationIsForwardedToWorkflowBundle() {
    run(
        Loader::Php,
        test_case::testWorkflowsConfigurationIsForwardedToWorkflowBundle,
    );
}

#[test]
fn testWebLinkConfigurationIsForwardedToWebLinkBundle() {
    run(
        Loader::Php,
        test_case::testWebLinkConfigurationIsForwardedToWebLinkBundle,
    );
}

#[test]
fn testRemoteEventConfigurationIsForwardedToRemoteEventBundle() {
    run(
        Loader::Php,
        test_case::testRemoteEventConfigurationIsForwardedToRemoteEventBundle,
    );
}

#[test]
fn testNotifierConfigurationIsForwardedToNotifierBundle() {
    run(
        Loader::Php,
        test_case::testNotifierConfigurationIsForwardedToNotifierBundle,
    );
}

#[test]
fn testRouterConfigurationIsForwardedToRouterBundle() {
    run(
        Loader::Php,
        test_case::testRouterConfigurationIsForwardedToRouterBundle,
    );
}

#[test]
fn testAssetsConfigurationIsForwardedToAssetBundle() {
    run(
        Loader::Php,
        test_case::testAssetsConfigurationIsForwardedToAssetBundle,
    );
}

#[test]
fn testMailerConfigurationIsForwardedToMailerBundle() {
    run(
        Loader::Php,
        test_case::testMailerConfigurationIsForwardedToMailerBundle,
    );
}

#[test]
fn testWebhookConfigurationIsForwardedToWebhookBundle() {
    run(
        Loader::Php,
        test_case::testWebhookConfigurationIsForwardedToWebhookBundle,
    );
}

#[test]
fn testSemaphoreConfigurationIsForwardedToSemaphoreBundle() {
    run(
        Loader::Php,
        test_case::testSemaphoreConfigurationIsForwardedToSemaphoreBundle,
    );
}

#[test]
fn testMessengerConfigurationIsForwardedToMessengerBundle() {
    run(
        Loader::Php,
        test_case::testMessengerConfigurationIsForwardedToMessengerBundle,
    );
}

#[test]
fn testHtmlSanitizerConfigurationIsForwardedToHtmlSanitizerBundle() {
    run(
        Loader::Php,
        test_case::testHtmlSanitizerConfigurationIsForwardedToHtmlSanitizerBundle,
    );
}

#[test]
fn testTypeInfoConfigurationIsForwardedToTypeInfoBundle() {
    run(
        Loader::Php,
        test_case::testTypeInfoConfigurationIsForwardedToTypeInfoBundle,
    );
}

#[test]
fn testUidConfigurationIsForwardedToUidBundle() {
    run(
        Loader::Php,
        test_case::testUidConfigurationIsForwardedToUidBundle,
    );
}

#[test]
fn testLockConfigurationIsForwardedToLockBundle() {
    run(
        Loader::Php,
        test_case::testLockConfigurationIsForwardedToLockBundle,
    );
}

#[test]
fn testLockAttributeListener() {
    run(Loader::Php, test_case::testLockAttributeListener);
}

#[test]
fn testLockAttributeListenerIsRemovedWhenLockIsDisabled() {
    run(
        Loader::Php,
        test_case::testLockAttributeListenerIsRemovedWhenLockIsDisabled,
    );
}

#[test]
fn testLockValueResolver() {
    run(Loader::Php, test_case::testLockValueResolver);
}

#[test]
fn testPhpErrorsThrowFollowsDebugByDefault() {
    run(
        Loader::Php,
        test_case::testPhpErrorsThrowFollowsDebugByDefault,
    );
}

#[test]
fn testNullPhpErrorsSettingsFollowDebug() {
    run(Loader::Php, test_case::testNullPhpErrorsSettingsFollowDebug);
}

#[test]
fn testIdeFollowsDebugByDefault() {
    run(Loader::Php, test_case::testIdeFollowsDebugByDefault);
}

#[test]
fn testDebugHandlersListenerResolvesTheRuntimeModeFromEnvOnDemand() {
    run(
        Loader::Php,
        test_case::testDebugHandlersListenerResolvesTheRuntimeModeFromEnvOnDemand,
    );
}

#[test]
fn testDebugHandlersListenerGetsAStaticRuntimeModeAsParameter() {
    run(
        Loader::Php,
        test_case::testDebugHandlersListenerGetsAStaticRuntimeModeAsParameter,
    );
}

#[test]
fn testDebugHandlersListenerIsReset() {
    run(Loader::Php, test_case::testDebugHandlersListenerIsReset);
}

#[test]
fn testSessionStorageFactoryFollowsTestByDefault() {
    run(
        Loader::Php,
        test_case::testSessionStorageFactoryFollowsTestByDefault,
    );
}

#[test]
fn testRequestAndResponseSerializersDefaultToTheSerializerService() {
    run(
        Loader::Php,
        test_case::testRequestAndResponseSerializersDefaultToTheSerializerService,
    );
}

#[test]
fn testRequestAndResponseSerializers() {
    run(Loader::Php, test_case::testRequestAndResponseSerializers);
}

#[test]
fn testEmptySerializerIdsAreNotIgnored() {
    run(Loader::Php, test_case::testEmptySerializerIdsAreNotIgnored);
}

#[test]
fn testSerializeControllerResultTypeCacheIsDisabledInDebug() {
    run(
        Loader::Php,
        test_case::testSerializeControllerResultTypeCacheIsDisabledInDebug,
    );
}

#[test]
fn testSerializeControllerResultTypeCacheRequiresTheJsonStreamer() {
    run(
        Loader::Php,
        test_case::testSerializeControllerResultTypeCacheRequiresTheJsonStreamer,
    );
}

#[test]
fn testRequestSerializerWithoutTheSerializerService() {
    run(
        Loader::Php,
        test_case::testRequestSerializerWithoutTheSerializerService,
    );
}

#[test]
fn testFormDataClassAttributeAutoconfiguration() {
    run(
        Loader::Php,
        test_case::testFormDataClassAttributeAutoconfiguration,
    );
}

#[test]
fn testFormTypeGuesserReadingTheDeclaredTypeOfProperties() {
    run(
        Loader::Php,
        test_case::testFormTypeGuesserReadingTheDeclaredTypeOfProperties,
    );
}

#[test]
fn testFormTypeGuesserReadingTheDeclaredTypeOfPropertiesIsNotCachedInDebug() {
    run(
        Loader::Php,
        test_case::testFormTypeGuesserReadingTheDeclaredTypeOfPropertiesIsNotCachedInDebug,
    );
}

#[test]
fn testDoctrineMappedClassAttributesAreForwardedToTheTag() {
    run(
        Loader::Php,
        test_case::testDoctrineMappedClassAttributesAreForwardedToTheTag,
    );
}

#[test]
fn testPropertyInfoConfigurationIsForwardedToPropertyInfoBundle() {
    run(
        Loader::Php,
        test_case::testPropertyInfoConfigurationIsForwardedToPropertyInfoBundle,
    );
}

#[test]
fn testCacheConfigurationIsForwardedToCacheBundle() {
    run(
        Loader::Php,
        test_case::testCacheConfigurationIsForwardedToCacheBundle,
    );
}

#[test]
fn testTheSectionPoolsAreRegisteredAlongsideTheirSection() {
    run(
        Loader::Php,
        test_case::testTheSectionPoolsAreRegisteredAlongsideTheirSection,
    );
}

#[test]
fn testCacheDefaultProviderDeducesTheAdapterFromTheDsn() {
    run(
        Loader::Php,
        test_case::testCacheDefaultProviderDeducesTheAdapterFromTheDsn,
    );
}

#[test]
fn testCachePoolProviderWithoutAdapterDeducesTheAdapterFromTheDsn() {
    run(
        Loader::Php,
        test_case::testCachePoolProviderWithoutAdapterDeducesTheAdapterFromTheDsn,
    );
}

#[test]
fn testCacheDefaultMongodbProvider() {
    run(Loader::Php, test_case::testCacheDefaultMongodbProvider);
}

#[test]
fn testCacheMongodbPoolDeducesTheAdapterFromTheDsn() {
    run(
        Loader::Php,
        test_case::testCacheMongodbPoolDeducesTheAdapterFromTheDsn,
    );
}

#[test]
fn testPdoTagAwareAdapter() {
    run(Loader::Php, test_case::testPdoTagAwareAdapter);
}

#[test]
fn testNullRobotsTagSettingFollowsDebug() {
    run(Loader::Php, test_case::testNullRobotsTagSettingFollowsDebug);
}

#[test]
fn testTheEnvVarOfTheRobotsTagOptionIsResolvedWhenTheContainerIsCompiled() {
    run(
        Loader::Php,
        test_case::testTheEnvVarOfTheRobotsTagOptionIsResolvedWhenTheContainerIsCompiled,
    );
}

#[test]
fn testSessionCookieSecureResolvesEnvVars() {
    run(
        Loader::Php,
        test_case::testSessionCookieSecureResolvesEnvVars,
    );
}

#[test]
fn testRateLimitValueResolver() {
    run(Loader::Php, test_case::testRateLimitValueResolver);
}

#[test]
fn testRateLimiterAttributeListenerIsRemovedWhenRateLimiterIsDisabled() {
    run(
        Loader::Php,
        test_case::testRateLimiterAttributeListenerIsRemovedWhenRateLimiterIsDisabled,
    );
}

#[test]
fn testControllerExpressionLanguageRegistersTheSecurityProvider() {
    run(
        Loader::Php,
        test_case::testControllerExpressionLanguageRegistersTheSecurityProvider,
    );
}

#[test]
fn testAssetMapperMinimumReleaseAge() {
    run(Loader::Php, test_case::testAssetMapperMinimumReleaseAge);
}

#[test]
fn testAssetMapperImportmapEntries() {
    run(Loader::Php, test_case::testAssetMapperImportmapEntries);
}

#[test]
fn testAssetMapperMetadataDirIsConfigurable() {
    run(
        Loader::Php,
        test_case::testAssetMapperMetadataDirIsConfigurable,
    );
}

#[test]
fn testAssetMapperMetadataDirFallsBackToThePublicAssetsDirectory() {
    run(
        Loader::Php,
        test_case::testAssetMapperMetadataDirFallsBackToThePublicAssetsDirectory,
    );
}

#[test]
fn testJsonStreamerConfigurationIsForwardedToJsonStreamerBundle() {
    run(
        Loader::Php,
        test_case::testJsonStreamerConfigurationIsForwardedToJsonStreamerBundle,
    );
}

#[test]
fn testYamlLintCommandUsesTheKernelConfigDir() {
    run(
        Loader::Php,
        test_case::testYamlLintCommandUsesTheKernelConfigDir,
    );
}

#[test]
fn testYamlLintCommandWithoutKernelConfigDir() {
    run(
        Loader::Php,
        test_case::testYamlLintCommandWithoutKernelConfigDir,
    );
}

/// `RateLimiterBuilder::class`.
const RATE_LIMITER_BUILDER: &str = "Symfony\\Component\\RateLimiter\\RateLimiterBuilder";

/// The values of the first argument of a compound limiter.
#[track_caller]
fn compound_limiters(definition: &Definition) -> PhpArray {
    IteratorArgument::from_value(&argument(definition, 0_i64))
        .expect("IteratorArgument")
        .values()
}

/// The container of a config with `lock` and a rate limiter `builder`.
#[track_caller]
fn container_with_builder(lock: Option<bool>, builder: Option<PhpArray>) -> ContainerBuilder {
    assert!(class_exists(RATE_LIMITER_BUILDER));
    let mut config = PhpArray::new();
    if let Some(lock) = lock {
        config.insert("lock", Value::Bool(lock));
    }
    config.insert(
        "rate_limiter",
        builder.map_or(Value::Bool(true), |builder| {
            php_array!["builder" => builder].into()
        }),
    );
    container_with(config)
}

#[test]
fn testRateLimiterCompoundPolicyWithKeys() {
    php(|| {
        let container = container_with(rate_limiter_config(
            true.into(),
            php_array![
                "per_user" => php_array![
                    "policy" => "fixed_window",
                    "limit" => 10,
                    "interval" => "1 hour",
                ],
                "global_quota" => php_array![
                    "policy" => "fixed_window",
                    "limit" => 5000,
                    "interval" => "1 hour",
                ],
                "api" => php_array![
                    "policy" => "compound",
                    "limiters" => php_array![
                        "per_user" => Value::Null,
                        "global_quota" => php_array!["key" => "global"],
                    ],
                ],
            ],
        ));

        let definition = definition(&container, "limiter.api");
        assert_eq!(
            Some(COMPOUND_RATE_LIMITER_FACTORY.to_owned()),
            definition.class()
        );
        assert_equals(
            php_array![
                "per_user" => reference("limiter.per_user"),
                "global_quota" => reference("limiter.global_quota"),
            ],
            compound_limiters(&definition),
        );
        assert_same(
            php_array!["global_quota" => "global"],
            argument(&definition, 1_i64),
        );
    });
}

#[test]
fn testRateLimiterCompoundPolicyWithSingleStringLimiter() {
    php(|| {
        let container = container_with(php_array!["rate_limiter" => php_array![
            "first" => fixed_window(),
            "compound" => php_array!["policy" => "compound", "limiters" => "first"],
        ]]);

        assert_equals(
            php_array!["first" => reference("limiter.first")],
            compound_limiters(&definition(&container, "limiter.compound")),
        );
    });
}

#[test]
fn testRateLimiterBuilderDefault() {
    php(|| {
        let container = container_with_builder(Some(false), None);

        assert_eq!(
            "cache.rate_limiter",
            id_of(&argument(
                &definition(&container, "limiter_builder.storage"),
                0_i64
            ))
        );

        let builder = definition(&container, "limiter_builder");
        assert_eq!("limiter_builder.storage", id_of(&argument(&builder, 0_i64)));
        assert_same(Value::Null, argument(&builder, 1_i64));

        assert_eq!(
            "limiter_builder",
            container.get_alias(RATE_LIMITER_BUILDER).unwrap().id()
        );
    });
}

#[test]
fn testRateLimiterBuilderDefaultWithLock() {
    php(|| {
        let container = container_with_builder(Some(true), None);

        let builder = definition(&container, "limiter_builder");
        assert_eq!("lock.factory", id_of(&argument(&builder, 1_i64)));
    });
}

#[test]
fn testRateLimiterBuilderWithCustomCachePool() {
    php(|| {
        let container = container_with_builder(None, Some(php_array!["cache_pool" => "cache.app"]));

        assert_eq!(
            "cache.app",
            id_of(&argument(
                &definition(&container, "limiter_builder.storage"),
                0_i64
            ))
        );
        assert_eq!(
            "limiter_builder.storage",
            id_of(&argument(&definition(&container, "limiter_builder"), 0_i64))
        );
    });
}

#[test]
fn testRateLimiterBuilderWithCustomStorageService() {
    php(|| {
        let container =
            container_with_builder(None, Some(php_array!["storage_service" => "my.storage"]));

        assert!(!container.has_definition("limiter_builder.storage"));
        assert_eq!(
            "my.storage",
            id_of(&argument(&definition(&container, "limiter_builder"), 0_i64))
        );
    });
}

#[test]
fn testRateLimiterBuilderWithCustomLockFactory() {
    php(|| {
        let container = container_with_builder(
            Some(true),
            Some(php_array!["lock_factory" => "my.lock_factory"]),
        );

        assert_eq!(
            "my.lock_factory",
            id_of(&argument(&definition(&container, "limiter_builder"), 1_i64))
        );
    });
}

#[test]
fn testRateLimiterBuilderLockCanBeDisabledWhileLockIsEnabled() {
    php(|| {
        let container =
            container_with_builder(Some(true), Some(php_array!["lock_factory" => Value::Null]));

        assert_same(
            Value::Null,
            argument(&definition(&container, "limiter_builder"), 1_i64),
        );
    });
}

#[test]
fn testRateLimiterBuilderThrowsWhenLockIsNotConfigured() {
    php(|| {
        assert_throws(
            with_framework_config(php_array![
                "lock" => false,
                "rate_limiter" => php_array![
                    "builder" => php_array!["lock_factory" => "lock.factory"],
                ],
            ]),
            "Symfony\\Component\\DependencyInjection\\Exception\\LogicException",
            Some("Rate Limiter Builder requires the Lock component to be configured."),
        );
    });
}
