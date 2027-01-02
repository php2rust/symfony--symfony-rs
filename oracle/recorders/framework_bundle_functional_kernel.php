<?php
// FrameworkBundle's functional test kernel (its
// Tests/Functional/app/AppKernel.php) booted as AbstractWebTestCase boots
// it, for one test case (the first argument), on the install of an
// application that requires symfony/framework-bundle and what the test
// case's configuration needs: symfony/form, symfony/validator,
// symfony/security-csrf (forms, validation and CSRF protection are
// enabled) and symfony/yaml (the configuration files), and the test case's
// own packages (lib/upstream_install.php). FrameworkBundle's own
// require-dev adds components this port has no crate for (serializer,
// messenger, workflow, scheduler, json-streamer, translation's passes);
// they register services these test cases do not use.
//
// Test cases:
// - "TestServiceContainer" (TestServiceContainerTest,
//   KernelTestCaseFreshCacheTest, KernelBrowserTest's functional test):
//   symfony/browser-kit installed (test.client), var directory
//   "FBTestServiceContainerTest", the root configs config.yml (environment
//   "fbtestservicecontainertesttestservicecontainer"), test_disabled.yml
//   (environment "test_disabled"), both without debug, and config.yml with
//   debug (environment "fbkerneltestcasefreshcachetesttestservicecontainer",
//   key "config.yml debug");
// - "MimeType" (MimeTypeGuesserBootTest): symfony/mime installed too, var
//   directory "FBMimeTypeGuesserBootTest", config.yml without debug
//   (environment "fbmimetypeguesserboottestmimetype");
// - "AnnotatedController" (AnnotatedControllerTest): symfony/browser-kit
//   installed too (the test client), config.yml without debug, and the
//   requests of AbstractAttributeRoutingTestCase. (Psr4RoutingTest's case
//   is recorded apart.)
// - "Psr4Routing" (Psr4RoutingTest): as AnnotatedController with
//   symfony/uid installed too (the PSR-4 directory loader reads every
//   TestBundle controller, UidController included);
// - "RoutingConditionService" (RoutingConditionServiceTest): as
//   AnnotatedController with symfony/expression-language installed too
//   (route conditions), the requests of its provideRoutes(), and
//   (context_reset) the router context after the requests of its context
//   tests.
// - "Session" (SessionTest): as AnnotatedController with symfony/uid
//   installed too (TestBundle's routes load UidController), and
//   (sessions) the responses of each test's requests, without
//   insulation, each test with its own client(s), and the request of
//   SubRequestsTest::testStateAfterSubRequest();
// - "ControllerServiceResolution" (SubRequestsTest): symfony/browser-kit
//   installed too, and the request of
//   testSubRequestControllerServicesAreResolved();
// - "CachePoolClear" (CachePoolClearCommandTest) and "CachePools"
//   (CachePoolListCommandTest): symfony/console installed too, config.yml
//   without debug, and the runs of cache:pool:clear the tests make (but
//   testClearFailed's, which breaks the pool's files; cache:pool:list's
//   table needs intl, which this image lacks).
// - "RouterDebug" (RouterDebugCommandTest) and "ConfigDump"
//   (ConfigDebugCommandTest, without and with debug): symfony/console
//   installed too, and the command runs and completions that need no
//   intl.
// - "ContainerDebug" (ContainerDebugCommandTest): symfony/console
//   installed too, config.yml without and with debug, no_dump.yml with
//   debug, and debug:container's runs and completions that need no intl.
// - "AutowiringTypes" (AutowiringTypesTest): symfony/stopwatch installed
//   too (FrameworkBundle's require-dev), config.yml without and
//   with debug, and the classes AutowiredServices received.
// - "Serializer" (SerializerTest): symfony/serializer, translation,
//   property-access, property-info, uid and the two PHPDoc parsers
//   (as FrameworkBundle's require-dev) installed too, the test file's
//   SerializerKernel (a compiler pass), config.yml and
//   default_context.yaml without debug, and what the tests read.
// - "ContainerLint" (ContainerLintCommandTest): symfony/console installed
//   too, config.yml, escaped_percent.yml and missing_env_var.yml with
//   debug, and the fixture classes lint:container reflects.
// - "Mailer" (MailerTest): symfony/mailer and symfony/messenger
//   installed too (FrameworkBundle's require-dev: the mailer sends through
//   the message bus), config.yml without debug (testEnvelopeListener's
//   envelope) and with debug (testMailerAssertions' events and messages).
// - "Notifier" (NotificationTest): symfony/notifier, symfony/mailer and
//   symfony/messenger installed, stand-ins for egulias/email-validator and
//   MercureBundle, config.yml with debug, and the notifications of
//   /send_notification.
// - "TransDebug" (TranslationDebugCommandTest): symfony/translation and
//   nikic/php-parser (FrameworkBundle's require-dev: the PHP extractor)
//   installed too, config.yml without debug, and testDumpAllTrans's run
//   of debug:translation (its table measures text with intl's
//   Normalizer: the stand-in, see above).
// (scripts/record.sh framework-bundle-functional-kernel)
//
// The checkout is mounted read-only and the kernel writes
// config/reference.php in its project directory (PhpConfigReferenceDumpPass),
// so the recorder copies AppKernel.php, config/ and the test case's
// directory to /tmp/app and loads the kernel from there.
//
// Records:
// - "versions": the installed packages, their normalized versions and
//   whether only the root's require-dev reaches them;
// - "extensions": the loaded PHP extensions (FrameworkExtension asks
//   whether session is loaded);
// - "classes": every class PHP declared once the kernels booted, did what
//   the tests do with them (TestServiceContainer: the first kernel's test
//   container gave the services PublicService and ResettableService;
//   MimeType: MimeTypes::getDefault() guessed the recorder's own MIME
//   type), their services_resetter was created and the kernels shut down
//   (lib/declared_classes.php), without the classes of the containers the
//   kernels dumped (their namespace is a hash that changes with each
//   build);
// - "functions": the names of PHP's internal functions (is_callable() of a
//   name, which CheckTypeDeclarationsPass asks for a `callable` argument
//   such as container.getenv's 'getenv');
// - "kernels": for each root config, getContainerClass() and the services
//   the booted container holds, public ($services) then private
//   ($privates), in creation order, whether it has test.service_container
//   (MimeType) the MIME type MimeTypes::getDefault() guessed for a file
//   once the kernel booted, and (requests) each path's response status and
//   content and the URL the router generated, and (commands) each
//   command run's status code and display, or its exception's class and
//   message.
//
// Paths are written from ROOT: upstream/ is ROOT/vendor, the copied app
// directory ROOT/project, the kernels' var directory ROOT/var.
//
// Output: crates/framework-bundle/tests/data/functional/<test case>.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';

use Symfony\Bundle\FrameworkBundle\Tests\Functional\app\AppKernel;
use Symfony\Component\DependencyInjection\Container;
use Symfony\Component\Filesystem\Filesystem;
use Symfony\Component\Mime\MimeTypes;

// AbstractAttributeRoutingTestCase::getRoutes(), under /annotated.
$attributeRoutes = [
    '/annotated/null_request',
    '/annotated/null_argument',
    '/annotated/null_argument_with_route_param',
    '/annotated/null_argument_with_route_param/value',
    '/annotated/argument_with_route_param_and_default',
    '/annotated/argument_with_route_param_and_default/custom',
];
$cases = [
    'TestServiceContainer' => [
        // ExpressionLanguageTest boots this case too.
        'requires' => ['symfony/browser-kit', 'symfony/expression-language'],
        'var_dir' => 'FBTestServiceContainerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbtestservicecontainertesttestservicecontainer', false],
            'test_disabled.yml' => ['test_disabled.yml', 'test_disabled', false],
            'config.yml debug' => ['config.yml', 'fbkerneltestcasefreshcachetesttestservicecontainer', true],
        ],
    ],
    'MimeType' => [
        'requires' => ['symfony/mime'],
        'var_dir' => 'FBMimeTypeGuesserBootTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbmimetypeguesserboottestmimetype', false],
        ],
    ],
    'AnnotatedController' => [
        'requires' => ['symfony/browser-kit'],
        'var_dir' => 'FBAnnotatedControllerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbannotatedcontrollertestannotatedcontroller', false],
        ],
        'requests' => $attributeRoutes,
        'generate' => 'symfony_framework_tests_functional_test_annotated_createtransaction',
    ],
    'Psr4Routing' => [
        'requires' => ['symfony/browser-kit', 'symfony/uid'],
        'var_dir' => 'FBPsr4RoutingTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbpsr4routingtestpsr4routing', false],
        ],
        'requests' => $attributeRoutes,
        'generate' => 'symfony_framework_tests_functional_test_annotated_createtransaction',
    ],
    'RoutingConditionService' => [
        'requires' => ['symfony/browser-kit', 'symfony/expression-language'],
        'var_dir' => 'FBRoutingConditionServiceTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbroutingconditionservicetestroutingconditionservice', false],
            // testDeprecatedAttributeStillTagsTheService().
            'config_legacy.yml' => ['config_legacy.yml', 'legacy', false],
        ],
        // RoutingConditionServiceTest::provideRoutes().
        'requests' => [
            '/allowed/manually-tagged',
            '/allowed/auto-configured',
            '/allowed/auto-configured-non-aliased',
            '/denied/manually-tagged',
            '/denied/auto-configured',
            '/denied/auto-configured-non-aliased',
            '/denied/overridden',
        ],
        'context_reset' => true,
    ],
    'Session' => [
        'requires' => ['symfony/browser-kit', 'symfony/uid', 'symfony/clock'],
        'var_dir' => 'FBSessionTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbsessiontestsession', false],
            // testChangesWithoutSetAre...()'s kernels: only booted, with
            // a session of the client saved.
            'config.yml debug' => ['config.yml', 'fbsessiontestsession', true],
            'config_isolate_attributes.yml debug' => ['config_isolate_attributes.yml', 'fbsessiontestsession', true],
        ],
        'sessions' => true,
        // SubRequestsTest::testStateAfterSubRequest().
        'requests' => ['https://localhost/subrequest/en'],
    ],
    // SessionTest's native session, closed by the kernel's shutdown or by
    // the next request.
    'SessionNative' => [
        'test_case' => 'Session',
        'requires' => ['symfony/browser-kit', 'symfony/uid'],
        'var_dir' => 'FBSessionTest',
        'kernels' => [
            'config_native.yml' => ['config_native.yml', 'fbsessiontestsession', false],
        ],
        'native_sessions' => true,
    ],
    'Security' => [
        'requires' => ['symfony/browser-kit', 'symfony/security-bundle'],
        'var_dir' => 'FBSecurityTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbsecuritytestsecurity', false],
        ],
        // SecurityTest's loginUser() scenarios.
        'logins' => true,
    ],
    'CacheAttributeListener' => [
        'requires' => ['symfony/browser-kit', 'symfony/security-bundle', 'symfony/expression-language', 'symfony/console'],
        'var_dir' => 'FBCacheAttributeListenerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbcacheattributelistenertestcacheattributelistener', false],
        ],
        // The test file declares the controller, its argument and the
        // value resolver.
        'test_file' => 'CacheAttributeListenerTest.php',
        'cache_attribute' => true,
    ],
    'BundlePaths' => [
        'requires' => ['symfony/console', 'symfony/twig-bundle', 'symfony/translation', 'symfony/serializer'],
        'var_dir' => 'FBBundlePathsTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbbundlepathstestbundlepaths', false],
        ],
        'bundle_paths' => true,
        // assets:install ends with a table: its widths need intl
        // (\Normalizer, grapheme_*()), which the plain image lacks; the
        // stand-ins are exact for its ASCII cells.
        'normalizer_stand_in' => true,
    ],
    'ControllerServiceResolution' => [
        'requires' => ['symfony/browser-kit'],
        'var_dir' => 'FBSubRequestsTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbsubrequeststestcontrollerserviceresolution', false],
        ],
        // SubRequestsTest::testSubRequestControllerServicesAreResolved().
        'requests' => ['https://localhost/subrequest'],
    ],
    'CachePoolClear' => [
        'requires' => ['symfony/console'],
        'var_dir' => 'FBCachePoolClearCommandTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbcachepoolclearcommandtestcachepoolclear', false],
        ],
        // CachePoolClearCommandTest's runs but testClearFailed: the
        // command's pool names, then the input.
        'commands' => [
            'clear' => [
                [null, ['pools' => ['cache.private_pool']]],
                [null, ['pools' => ['cache.public_pool']]],
                [null, ['pools' => ['cache.pool_with_clearer']]],
                [null, ['pools' => ['cache.app_clearer']]],
                [null, ['pools' => ['unknown_pool']]],
                [['cache.app_clearer'], ['--all' => true]],
                [null, ['--all' => true]],
                [null, []],
                [['cache.app_clearer'], ['--all' => true, '--exclude' => ['cache.app_clearer']]],
            ],
        ],
    ],
    'CachePools' => [
        'requires' => ['symfony/console'],
        'var_dir' => 'FBCachePoolListCommandTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbcachepoollistcommandtestcachepools', false],
        ],
        // CachePoolListCommandTest's runs are not recorded: the table
        // they render measures its cells with symfony/string, which needs
        // intl's Normalizer, and this image has no intl.
        // CachePoolsTest::doTestCachePools() on the test container.
        'cache_pools_runs' => true,
    ],
    'CachePoolsRedis' => [
        // CachePoolsTest's Redis tests: the CachePools directory with its
        // redis configs, on ext-redis (phpredis) and a Redis server at
        // REDIS_HOST (record.sh framework-bundle-functional-kernel-redis).
        'test_case' => 'CachePools',
        'requires' => ['symfony/console'],
        'var_dir' => 'FBCachePoolsTest',
        'kernels' => [
            'redis_config.yml' => ['redis_config.yml', 'redis_cache', false],
            'redis_custom_config.yml' => ['redis_custom_config.yml', 'custom_redis_cache', false],
        ],
        'cache_pools_runs' => true,
    ],
    'CachePoolsEarlyExpiration' => [
        // CachePoolsTest::testTagAwareEarlyExpiration(): the CachePools
        // directory with its early expiration configs.
        'test_case' => 'CachePools',
        'requires' => ['symfony/console', 'symfony/messenger'],
        'var_dir' => 'FBCachePoolsTest',
        'kernels' => [
            'early_expiration_tagged.yml' => ['early_expiration_tagged.yml', 'fbcachepoolstestcachepools_tagged', false],
            'early_expiration_tagged_chain.yml' => ['early_expiration_tagged_chain.yml', 'fbcachepoolstestcachepools_tagged_chain', false],
            'early_expiration_taggable.yml' => ['early_expiration_taggable.yml', 'fbcachepoolstestcachepools_taggable', false],
            'early_expiration_taggable_chain.yml' => ['early_expiration_taggable_chain.yml', 'fbcachepoolstestcachepools_taggable_chain', false],
        ],
        'early_expiration_runs' => true,
    ],
    'RouterDebug' => [
        'requires' => ['symfony/console'],
        'var_dir' => 'FBRouterDebugCommandTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbrouterdebugcommandtestrouterdebug', false],
        ],
        // RouterDebugCommandTest's runs in the formats that render no
        // table or question (those need intl's Normalizer, see above),
        // and its completions.
        'commands' => [
            'router' => [
                [null, ['--format' => 'json']],
                [null, ['--format' => 'xml']],
                [null, ['--format' => 'md']],
                [null, ['name' => 'routerdebug_session_welcome', '--format' => 'md']],
                [null, ['name' => 'routerdebug_session_welcome', '--format' => 'json']],
                [null, ['name' => 'routerdebug', '--format' => 'json'], ['interactive' => false]],
                [null, ['name' => 'gerard'], ['interactive' => true]],
                [null, ['--sort' => 'path', '--format' => 'json']],
                [null, ['--sort' => 'name', '--format' => 'json']],
                [null, ['--sort' => 'invalid']],
                [null, ['--method' => 'get', '--format' => 'json']],
                [null, ['--show-aliases' => true, '--format' => 'xml']],
                [null, ['--show-aliases' => true, '--format' => 'json']],
                [null, ['--show-aliases' => true, '--format' => 'md']],
                [null, ['--show-controllers' => true, '--format' => 'yaml']],
            ],
        ],
        'completions' => [
            'debug:router' => [['--format', ''], ['--sort', ''], ['']],
        ],
    ],
    'ConfigDump' => [
        'requires' => ['symfony/console'],
        'var_dir' => 'FBConfigDebugCommandTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbconfigdebugcommandtestconfigdump', false],
            'config.yml debug' => ['config.yml', 'fbconfigdebugcommandtestconfigdump', true],
        ],
        // ConfigDebugCommandTest's runs that render no title, table or
        // block (those need intl's Normalizer, see above), a few more
        // names, and its completions.
        'commands' => [
            'config' => [
                [null, ['name' => 'TestBundle', '--format' => 'json']],
                [null, ['name' => 'test', '--format' => 'xml']],
                [null, ['name' => 'framework', '--format' => 'json']],
                [null, ['name' => 'framework', '--format' => 'json', '--resolve-env' => true]],
                [null, ['name' => 'FrameworkBundle', '--format' => 'json']],
                [null, ['name' => 'foo', '--format' => 'json']],
                [null, ['name' => 'foo', '--format' => 'json', '--resolve-env' => true]],
                [null, ['name' => 'test_dump', '--format' => 'json']],
                [null, ['name' => 'DefaultConfigTestBundle', '--format' => 'json']],
                [null, ['name' => 'ExtensionWithoutConfigTestBundle', '--format' => 'json']],
                [null, ['name' => 'Framework', '--format' => 'json']],
                [null, ['name' => 'FooBundle', '--format' => 'json']],
                [null, ['name' => 'tset_dump', '--format' => 'json']],
            ],
            // ConfigDumpReferenceCommandTest's runs that render no
            // block, and a few more.
            'reference' => [
                [null, ['name' => 'foo']],
                [null, ['name' => 'TestBundle']],
                [null, ['name' => 'test_dump']],
                [null, ['name' => 'test', 'path' => 'array']],
                [null, ['name' => 'framework', '--format' => 'yaml']],
                [null, ['name' => 'framework', '--format' => 'xml']],
                [null, ['name' => 'DefaultConfigTestBundle', '--format' => 'xml']],
                [null, ['name' => 'test', '--format' => 'json']],
                [null, ['name' => 'test', 'path' => 'unknown']],
                [null, ['name' => 'ExtensionWithoutConfigTestBundle']],
            ],
        ],
        'completions' => [
            'debug:config' => [[''], ['framework', ''], ['--format', '']],
            'config:dump-reference' => [[''], ['--format', '']],
        ],
    ],
    'ContainerDebug' => [
        'requires' => ['symfony/console'],
        'var_dir' => 'FBContainerDebugCommandTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbcontainerdebugcommandtestcontainerdebug', false],
            'config.yml debug' => ['config.yml', 'fbcontainerdebugcommandtestcontainerdebug', true],
            'no_dump.yml debug' => ['no_dump.yml', 'fbcontainerdebugcommandtestcontainerdebug', true],
            // DebugAutoconfigurationCommandTest's rules (only booted).
            'autoconfiguration.php debug' => ['autoconfiguration.php', 'fbdebugautoconfigurationcommandtestcontainerdebug', true],
        ],
        'reflected' => [
            'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\AutoconfiguredAttribute',
            'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\AutoconfiguredInterface',
            'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\DeprecatedAutoconfiguredInterface',
            'Symfony\\Component\\EventDispatcher\\Attribute\\AsEventListener',
        ],
        // ContainerDebugCommandTest's runs in the formats that render no
        // title, table or block (those need intl's Normalizer, see above;
        // so not interactive: the last comment is a block), a few more
        // services, and its completions.
        'commands' => [
            'container' => [
                [null, ['name' => 'original_service', '--format' => 'json'], ['interactive' => false]],
                [null, ['name' => 'original_service', '--format' => 'xml'], ['interactive' => false]],
                [null, ['name' => 'original_service', '--format' => 'md'], ['interactive' => false]],
                [null, ['name' => 'decorator_2', '--format' => 'json'], ['interactive' => false]],
                [null, ['name' => 'env', '--format' => 'json'], ['interactive' => false]],
                [null, ['name' => 'env_closure', '--format' => 'json'], ['interactive' => false]],
                [null, ['name' => 'env_closure', '--format' => 'xml'], ['interactive' => false]],
                [null, ['name' => 'deprecated', '--format' => 'json'], ['interactive' => false]],
                [null, ['name' => 'deprecated_alias', '--format' => 'md'], ['interactive' => false]],
                [null, ['name' => 'abstract_definition', '--format' => 'xml'], ['interactive' => false]],
                [null, ['name' => 'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\BackslashClass', '--format' => 'json'], ['interactive' => false]],
                [null, ['name' => '\\Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\BackslashClass', '--format' => 'md'], ['interactive' => false]],
                [null, ['name' => 'FixturesBackslashClass', '--format' => 'json'], ['interactive' => false]],
                [null, ['name' => '@public', '--format' => 'json'], ['interactive' => false]],
                [null, ['name' => 'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\ClassAliasExampleClass', '--format' => 'json'], ['interactive' => false]],
                [null, ['--parameter' => 'kernel.debug', '--format' => 'json'], ['interactive' => false]],
                [null, ['--parameter' => 'env(JSON)', '--format' => 'xml'], ['interactive' => false]],
                [null, ['--parameter' => '.unknown', '--format' => 'json'], ['interactive' => false]],
                [null, ['--tag' => 'kernel.locale_aware', '--format' => 'json'], ['interactive' => false]],
                [null, ['--tag' => 'container.excluded', '--format' => 'md', '--show-hidden' => true], ['interactive' => false]],
                [null, ['--env-vars' => true, '--format' => 'json'], ['interactive' => false]],
                [null, ['--env-var' => 'js', '--format' => 'xml'], ['interactive' => false]],
                [null, ['--env-vars' => true, '--format' => 'md'], ['interactive' => false]],
                [null, ['--tags' => true, '--tag' => 'kernel.reset'], ['interactive' => false]],
                [null, ['name' => 'public', '--parameter' => 'kernel.debug'], ['interactive' => false]],
            ],
        ],
        'completions' => [
            'debug:container' => [[''], ['--show-hidden', ''], ['--show-hidden', 'console'], ['--tags', ''], ['--tag', ''], ['--parameter', ''], ['--format', '']],
        ],
    ],
    'ContainerLint' => [
        'requires' => ['symfony/console'],
        'var_dir' => 'FBContainerLintCommandTest',
        'kernels' => [
            'config.yml debug' => ['config.yml', 'fbcontainerlintcommandtestcontainerlint', true],
            'escaped_percent.yml debug' => ['escaped_percent.yml', 'fbcontainerlintcommandtestcontainerlint', true],
            'missing_env_var.yml debug' => ['missing_env_var.yml', 'fbcontainerlintcommandtestcontainerlint', true],
        ],
        // The classes lint:container reflects (its runs end with a block,
        // which needs intl, see above).
        'reflected' => [
            'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\TaggedConsumer',
            'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\TaggedItem',
        ],
    ],
    'ConsoleArgumentResolver' => [
        'requires' => ['symfony/console', 'symfony/translation'],
        'var_dir' => 'FBConsoleArgumentResolverTest',
        // Argument's name conversion uses symfony/string (see above).
        'normalizer_stand_in' => true,
        'kernels' => [
            'config.yml' => ['config.yml', 'fbconsoleargumentresolvertestconsoleargumentresolver', false],
        ],
        // ConsoleArgumentResolverTest's runs, by test: an application of
        // the kernel in an ApplicationTester, its inputs run in turn.
        'application_runs' => [
            'testCustomArgumentResolver' => [['command' => 'app:custom-type', 'name' => 'test-value', 'count' => '10', 'status' => 'inactive', '--format' => 'xml']],
            'testAdvancedFeatures' => [['command' => 'app:advanced', 'name' => 'test-advanced']],
            'testValidatedMapInputWithValidData' => [['command' => 'app:validated-input', 'name' => 'John', '--email' => 'john@example.com']],
            'testValidatedMapInputWithInvalidData' => [['command' => 'app:validated-input', 'name' => '', '--email' => 'not-an-email']],
            'testValueResolverAutoconfiguration' => [['command' => 'app:resolver-test', 'scenario' => 'auto-tagged'], ['command' => 'app:resolver-test', 'scenario' => 'targeted']],
        ],
    ],
    'Serializer' => [
        'requires' => ['symfony/serializer', 'symfony/translation', 'symfony/property-access', 'symfony/property-info', 'symfony/uid', 'phpstan/phpdoc-parser', 'phpdocumentor/reflection-docblock'],
        'var_dir' => 'FBSerializerTest',
        // SerializerKernel and the Foo, Bar classes.
        'test_file' => 'SerializerTest.php',
        'kernel_class' => 'Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\SerializerKernel',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbserializertestserializer', false],
            'default_context.yaml' => ['default_context.yaml', 'fbserializertestserializer', false],
        ],
        // SerializerTest's calls: the deserialized object (serialize()),
        // the YAML of TranslatableBackedEnum::Get, and the default
        // contexts the tests read (null for a service the container does
        // not have).
        'serializer' => true,
    ],
    'AutowiringTypes' => [
        // debug.php (debug.event_dispatcher) needs the Stopwatch class.
        'requires' => ['symfony/stopwatch'],
        'var_dir' => 'FBAutowiringTypesTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbautowiringtypestestautowiringtypes', false],
            'config.yml debug' => ['config.yml', 'fbautowiringtypestestautowiringtypes', true],
        ],
        // The classes of AutowiredServices' dispatcher and cache pool.
        'autowired_services' => true,
    ],
    'ContainerDump' => [
        // The bundles' configured features need these packages.
        'requires' => [
            'symfony/browser-kit', 'symfony/serializer', 'symfony/translation',
            'symfony/validator', 'symfony/form', 'symfony/security-csrf',
            'symfony/property-info', 'symfony/property-access', 'symfony/asset',
        ],
        'var_dir' => 'FBContainerDumpTest',
        'kernels' => [
            'config.yml debug' => ['config.yml', 'fbcontainerdumptestcontainerdump', true],
            'config.yml' => ['config.yml', 'fbcontainerdumptestcontainerdump', false],
        ],
    ],
    'ErrorHandler' => [
        'requires' => ['symfony/browser-kit'],
        'var_dir' => 'FBErrorHandlerWebTestCase',
        'kernels' => [
            'config.yml' => ['config.yml', 'fberrorhandlerwebtestcaseerrorhandler', false],
            // ErrorRendererTest, without the web mode of the client.
            'config.yml cli' => ['config.yml', 'cli', false],
            'config.yml cli debug' => ['config.yml', 'cli_debug', true],
        ],
        'requests' => ['/_error/500.html'],
    ],
    'Profiler' => [
        // The TestBundle routes load UidController (symfony/uid).
        'requires' => ['symfony/browser-kit', 'symfony/uid'],
        'var_dir' => 'FBProfilerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbprofilertestprofiler', false],
        ],
        // testProfilerIsDisabled().
        'profiler_runs' => [['/profiler', false], ['/profiler', true], ['/profiler', false]],
    ],
    'ProfilerCollectParameter' => [
        // The TestBundle routes load UidController (symfony/uid).
        'requires' => ['symfony/browser-kit', 'symfony/uid'],
        'var_dir' => 'FBProfilerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbprofilertestprofilercollectparameter', false],
        ],
        // testProfilerCollectParameter().
        'profiler_runs' => [['/profiler', false], ['/profiler?profile=1', false], ['/profiler', false]],
    ],
    'HttpClient' => [
        // The TestBundle routes load UidController (symfony/uid).
        'requires' => ['symfony/browser-kit', 'symfony/uid', 'symfony/http-client', 'symfony/stopwatch'],
        'var_dir' => 'FBHttpClientTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbhttpclienttesthttpclient', true],
        ],
        // HttpClientTest's runs, each with a client of its own.
        'http_client_runs' => true,
    ],
    'Uid' => [
        // The TestBundle routes load UidController.
        'requires' => ['symfony/browser-kit', 'symfony/uid'],
        'var_dir' => 'FBUidTest',
        'kernels' => [
            'config_disabled.yml' => ['config_disabled.yml', 'fbuidtestuid', false],
            'config_enabled.yml' => ['config_enabled.yml', 'fbuidtestuid', false],
        ],
        // UidTest's requests, with fixed ids instead of new ones.
        'uid_runs' => true,
    ],
    'Mailer' => [
        // The TestBundle routes load UidController. MailerTest's queued
        // path needs symfony/messenger (FrameworkBundle's require-dev;
        // FullStack is not declared, as in a standalone checkout).
        'requires' => ['symfony/browser-kit', 'symfony/uid', 'symfony/mailer', 'symfony/messenger'],
        'var_dir' => 'FBMailerTest',
        // egulias/email-validator (symfony/mailer requires it) is not in
        // upstream/: Address only asks it whether an address is valid, and
        // the test's addresses are, so a stand-in that says yes is enough.
        'egulias_stand_in' => true,
        'kernels' => [
            'config.yml' => ['config.yml', 'fbmailertestmailer', false],
            'config.yml debug' => ['config.yml', 'fbmailertestmailer', true],
        ],
        // MailerTest's runs: testEnvelopeListener's envelope (no debug),
        // testMailerAssertions' events and messages (debug).
        'mailer_runs' => true,
    ],
    'Fragment' => [
        // The TestBundle routes load UidController.
        'requires' => ['symfony/browser-kit', 'symfony/uid', 'symfony/twig-bundle'],
        'var_dir' => 'FBFragmentTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbfragmenttestfragment', true],
        ],
        // FragmentTest's requests (testFragment without insulation).
        'requests' => ['/fragment_home', '/fragment_uri'],
    ],
    'ApiAttributesTest' => [
        'requires' => ['symfony/object-mapper', 'symfony/json-streamer', 'symfony/type-info', 'symfony/browser-kit', 'symfony/serializer', 'symfony/translation', 'symfony/property-access', 'symfony/property-info', 'phpstan/phpdoc-parser', 'phpdocumentor/reflection-docblock'],
        'var_dir' => 'FBApiAttributesTest',
        // The controllers and the QueryString, Filter, RequestBody and
        // Product classes.
        'test_file' => 'ApiAttributesTest.php',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbapiattributestestapiattributestest', false],
            'named_serializer.yml' => ['named_serializer.yml', 'fbapiattributestestapiattributestest', false],
        ],
        // ApiAttributesTest's data sets, each with a client of its own.
        'api_attributes_runs' => true,
    ],
    'TypeInfo' => [
        'requires' => ['symfony/type-info', 'phpstan/phpdoc-parser'],
        'var_dir' => 'FBTypeInfoTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbtypeinfotesttypeinfo', false],
        ],
        // TypeInfoTest's resolutions, as strings.
        'type_info_runs' => true,
    ],
    'ObjectMapper' => [
        // The object mapper reads private source properties and writes
        // private target properties through the property accessor, as in
        // upstream's own run (framework-bundle's require-dev has it).
        'requires' => ['symfony/object-mapper', 'symfony/property-access'],
        'var_dir' => 'FBObjectMapperTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbobjectmappertestobjectmapper', false],
        ],
        // ObjectMapperTest's mappings: what the test reads of each result.
        'object_mapper_runs' => true,
    ],
    'Scheduler' => [
        // DummySchedule's schedule keeps its state in an ArrayAdapter and
        // locks with symfony/lock; the custom receiver uses the
        // messenger Serializer (symfony/serializer); DummyCommand is a
        // console command; cron tasks need dragonmantank/cron-expression.
        'requires' => ['symfony/scheduler', 'symfony/messenger', 'symfony/lock', 'symfony/console', 'symfony/serializer', 'symfony/clock', 'dragonmantank/cron-expression'],
        'var_dir' => 'FBSchedulerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbschedulertestscheduler', false],
        ],
        // SchedulerTest's runs, each on a fresh kernel as each test has.
        'scheduler_runs' => true,
    ],
    'JsonStreamer' => [
        // The writer and the reader read the types with type-info (and
        // phpdoc-parser for the generic types).
        'requires' => ['symfony/json-streamer', 'symfony/type-info', 'phpstan/phpdoc-parser'],
        'var_dir' => 'FBJsonStreamerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbjsonstreamertestjsonstreamer', false],
            'config.yml debug' => ['config.yml', 'fbjsonstreamertestjsonstreamer', true],
        ],
        // JsonStreamerTest's write, read and cache warm-up.
        'json_streamer_runs' => true,
    ],
    'Notifier' => [
        // The TestBundle routes load UidController (symfony/uid); the
        // configuration enables the mailer (symfony/mailer) and the
        // notifier, and messenger is enabled when it is installed
        // (framework-bundle's require-dev has it), so the channels send
        // through the bus.
        'requires' => ['symfony/browser-kit', 'symfony/uid', 'symfony/notifier', 'symfony/mailer', 'symfony/messenger'],
        'var_dir' => 'FBNotificationTest',
        'egulias_stand_in' => true,
        // symfony/mercure-bundle (symfony/symfony's require-dev) is not in
        // upstream/: the kernel only needs its bundle and an extension that
        // takes the `mercure` configuration (symfony/mercure-notifier is
        // not installed either, so no notifier service uses it).
        'mercure_stand_in' => true,
        'kernels' => [
            'config.yml debug' => ['config.yml', 'fbnotificationtestnotifier', true],
        ],
        // NotificationTest's events and messages (/send_notification).
        'notifier_runs' => true,
    ],
    'ConsoleProfiler' => [
        'requires' => ['symfony/console', 'symfony/stopwatch'],
        'var_dir' => 'FBConsoleProfilerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbconsoleprofilertestconsoleprofiler', true],
        ],
        // ConsoleProfilerTest's runs: the listener each test adds.
        'console_profile_runs' => ['disabled', 'throwing', 'runs'],
    ],
    'Slugger' => [
        // The configuration enables the translator (symfony/translation);
        // the slugger service is symfony/string's AsciiSlugger.
        'requires' => ['symfony/translation', 'symfony/string'],
        'var_dir' => 'FBSluggerLocaleAwareTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbsluggerlocaleawaretestslugger', false],
        ],
    ],
    'TransDebug' => [
        'requires' => ['symfony/console', 'symfony/translation', 'nikic/php-parser'],
        'var_dir' => 'FBTranslationDebugCommandTest',
        'normalizer_stand_in' => true,
        'kernels' => [
            'config.yml' => ['config.yml', 'fbtranslationdebugcommandtesttransdebug', false],
        ],
        // testDumpAllTrans's run.
        'commands' => [
            'translation' => [
                [null, ['locale' => 'en']],
            ],
        ],
    ],
    'ConfigureContainer' => [
        'requires' => ['symfony/browser-kit', 'symfony/dom-crawler', 'symfony/webhook', 'symfony/messenger', 'symfony/http-client'],
        'var_dir' => 'FBConfigureContainerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbconfigurecontainertestconfigurecontainer', false],
        ],
        'requests' => ['/configure_container'],
        'all_services' => true,
    ],
    'ConsoleLocale' => [
        'requires' => ['symfony/console'],
        'var_dir' => 'FBConsoleLocaleTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbconsolelocaletestconsolelocale', false],
        ],
        'all_services' => true,
    ],
    'HttpClientRetry' => [
        // The TestBundle routes load UidController (symfony/uid).
        'requires' => ['symfony/browser-kit', 'symfony/uid', 'symfony/http-client', 'symfony/stopwatch'],
        'var_dir' => 'FBHttpClientTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbhttpclienttesthttpclientretry', false],
        ],
        // testScopedClientRetriesAgainstTheNextBaseUri().
        'http_client_retry_run' => true,
        'all_services' => true,
    ],
    'Messenger' => [
        'requires' => ['symfony/browser-kit', 'symfony/messenger', 'symfony/console'],
        'var_dir' => 'FBMessengerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbmessengertestmessenger', false],
            'disabled.yml' => ['disabled.yml', 'fbmessengertestmessenger', false],
        ],
        'requests' => ['/messenger/dispatch/foo', '/messenger/dispatch/bar', '/messenger'],
        'reflected' => [
            'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\ChainedMessage',
            'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\SecondMessage',
        ],
        'all_services' => true,
    ],
    'ProfilerExclusions' => [
        // The TestBundle routes load UidController (symfony/uid).
        'requires' => ['symfony/browser-kit', 'symfony/uid'],
        'var_dir' => 'FBProfilerTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbprofilertestprofilerexclusions', false],
        ],
        // testProfilerExclusions().
        'profiler_runs' => [['/session', false], ['/not-found', false], ['/profiler', false]],
        'all_services' => true,
    ],
    'RateLimiter' => [
        'requires' => ['symfony/browser-kit', 'symfony/rate-limiter', 'symfony/expression-language', 'symfony/console'],
        'var_dir' => 'FBRateLimiterTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbratelimitertestratelimiter', false],
        ],
        'requests' => ['/tickets', '/own-pool'],
        'all_services' => true,
    ],
    'Secrets' => [
        'requires' => ['symfony/console'],
        'var_dir' => 'FBSecretsTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'no_vault', false],
            'config.yml debug' => ['config.yml', 'new_vault', true],
            // With the vault that secrets_vault makes.
            'config.yml vault' => ['config.yml', 'vault', false],
        ],
        'secrets_vault' => true,
        'all_services' => true,
    ],
    'Webhook' => [
        'requires' => ['symfony/browser-kit', 'symfony/webhook', 'symfony/messenger', 'symfony/http-client', 'symfony/clock', 'symfony/console'],
        'var_dir' => 'FBWebhookTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbwebhooktestwebhook', false],
            'disabled.yml' => ['disabled.yml', 'fbwebhooktestwebhook', false],
        ],
        'requests' => ['/webhook-sender/send/order.paid', '/webhook-sender/dispatch/order.paid', '/webhook-sender/sent'],
        // testIncomingWebhooksAreSignedAsTheirRoutingEntryExpects().
        'webhook_run' => true,
        'all_services' => true,
    ],
    'Workflow' => [
        'requires' => ['symfony/browser-kit', 'symfony/workflow', 'symfony/uid'],
        'var_dir' => 'FBWorkflowTest',
        'kernels' => [
            'config.yml' => ['config.yml', 'fbworkflowtestworkflow', false],
        ],
        'requests' => ['/workflow'],
        'all_services' => true,
    ],
    'RunCommand' => [
        'requires' => ['symfony/console'],
        'var_dir' => 'FBRunCommandTest',
        // Argument's name conversion uses symfony/string (see above).
        'normalizer_stand_in' => true,
        'kernels' => [
            'config.yml' => ['config.yml', 'fbruncommandtestruncommand', false],
        ],
        // RunCommandTest's runs, as ConsoleCommandAssertionsTrait's
        // runCommand() makes them: [command name, input].
        'run_commands' => [
            ['list', []],
            ['list', ['namespace' => 'debug']],
            ['app:advanced', ['name' => 'test-advanced']],
        ],
    ],
];
$testCase = $argv[1] ?? '';
if (!isset($cases[$testCase])) {
    fwrite(STDERR, "usage: framework_bundle_functional_kernel.php <".implode('|', array_keys($cases)).">\n");
    exit(1);
}
$case = $cases[$testCase];
// A case of another case's directory.
$testCase = $case['test_case'] ?? $testCase;

$versions = upstream_install('symfony/framework-bundle', ['symfony/form', 'symfony/validator', 'symfony/security-csrf', 'symfony/yaml', ...$case['requires']]);

// symfony/cache's classmap: CacheItem's value wrapper.
if (isset($case['early_expiration_runs'])) {
    require_once '/work/upstream/symfony/cache/Traits/ValueWrapper.php';
}

$source = '/work/upstream/symfony/framework-bundle/Tests/Functional/app';
$app = '/tmp/app';
$fs = new Filesystem();
$fs->copy($source.'/AppKernel.php', $app.'/AppKernel.php');
$fs->mirror($source.'/config', $app.'/config');
$fs->mirror($source.'/'.$testCase, $app.'/'.$testCase);
// Twig's default path (%kernel.project_dir%/templates).
$fs->mirror($source.'/templates', $app.'/templates');
// Workflow's configuration loads the test bundle's classes as services.
$fs->mirror($source.'/../Bundle/TestBundle/Workflow', '/tmp/Bundle/TestBundle/Workflow');
require $app.'/AppKernel.php';
if (isset($case['normalizer_stand_in']) && !class_exists(Normalizer::class, false)) {
    eval('final class Normalizer { public const NONE = 2; public const FORM_D = 4; public const NFD = 4; public const FORM_KD = 8; public const NFKD = 8; public const FORM_C = 16; public const NFC = 16; public const FORM_KC = 32; public const NFKC = 32; public static function normalize(string $s, int $form = self::FORM_C): string { return $s; } public static function isNormalized(string $s, int $form = self::FORM_C): bool { return true; } }');
    eval('function normalizer_is_normalized(string $s, int $form = Normalizer::FORM_C): bool { return true; } function normalizer_normalize(string $s, int $form = Normalizer::FORM_C): string { return $s; } function grapheme_strlen(string $s): int { return mb_strlen($s); } function grapheme_substr(string $s, int $offset, ?int $length = null): string { return mb_substr($s, $offset, $length); } function grapheme_strpos(string $h, string $n, int $o = 0): int|false { return mb_strpos($h, $n, $o); } function grapheme_stripos(string $h, string $n, int $o = 0): int|false { return mb_stripos($h, $n, $o); }');
}
if (isset($case['egulias_stand_in'])) {
    spl_autoload_register(static function (string $class): void {
        if (str_starts_with($class, 'Egulias\\EmailValidator\\')) {
            $pos = strrpos($class, '\\');
            eval('namespace '.substr($class, 0, $pos).'; class '.substr($class, $pos + 1).' { public function isValid(...$a): bool { return true; } }');
        }
    });
}
if (isset($case['mercure_stand_in'])) {
    eval('namespace Symfony\\Bundle\\MercureBundle\\DependencyInjection; final class MercureExtension extends \\Symfony\\Component\\DependencyInjection\\Extension\\Extension { public function load(array $configs, \\Symfony\\Component\\DependencyInjection\\ContainerBuilder $container): void {} }');
    eval('namespace Symfony\\Bundle\\MercureBundle; final class MercureBundle extends \\Symfony\\Component\\HttpKernel\\Bundle\\Bundle {}');
}
// PHPUnit is not installed: the test file's test case class needs a
// parent, its other classes are what the kernel uses.
if (isset($case['test_file'])) {
    eval('namespace PHPUnit\\Framework; abstract class TestCase {}');
    require_once '/work/upstream/symfony/framework-bundle/Tests/Functional/'.$case['test_file'];
}

$varDir = $case['var_dir'];
$tmp = sys_get_temp_dir().'/'.$varDir;
$root = static fn (string $s): string => str_replace([$tmp, $app, '/tmp/Bundle', '/work/upstream'], ['ROOT/var', 'ROOT/project', 'ROOT/Bundle', 'ROOT/vendor'], $s);

$kernels = [];
try {
foreach ($case['kernels'] as $key => [$rootConfig, $environment, $debug]) {
    if (isset($case['secrets_vault']) && 'vault' === $environment) {
        $vaultDir = $app.'/Secrets/secrets/vault';
        $vault = new Symfony\Bundle\FrameworkBundle\Secrets\SodiumVault($vaultDir);
        $vault->generateKeys();
        $vault->seal('SECRETS_TEST_FOO', 'bar');
        $_SERVER['SECRETS_TEST_DECRYPTION_SECRET'] = base64_encode(include $vaultDir.'/vault.decrypt.private.php');
    }
    // WebTestCase::createClient() runs the kernel in web mode.
    if (isset($case['requests']) || isset($case['sessions']) || isset($case['native_sessions']) || isset($case['logins']) || isset($case['cache_attribute']) || isset($case['profiler_runs']) || isset($case['http_client_runs']) || isset($case['uid_runs']) || isset($case['api_attributes_runs']) || isset($case['mailer_runs']) || isset($case['notifier_runs'])) {
        $_SERVER['APP_RUNTIME_MODE'] = str_contains($key, ' cli') ? 'web=0' : 'web=1';
    }
    $kernelClass = $case['kernel_class'] ?? AppKernel::class;
    $kernel = new $kernelClass($tmp, $testCase, $rootConfig, $environment, $debug);
    $kernel->boot();
    $container = $kernel->getContainer();
    $property = static fn (string $name): array => array_keys((new ReflectionProperty(Container::class, $name))->getValue($container));
    $kernels[$key] = [
        'container_class' => (fn (): string => $this->getContainerClass())->call($kernel),
        'booted' => ['services' => $property('services'), 'privates' => $property('privates')],
        'has_test_service_container' => $container->has('test.service_container'),
    ];
    // createClient(): a request per path to the test client, each in a
    // fresh kernel (KernelBrowser reboots it between requests), then the
    // router's URL for AnnotatedController::createTransaction().
    if (isset($case['requests']) || isset($case['sessions']) || isset($case['native_sessions']) || isset($case['logins']) || isset($case['cache_attribute']) || isset($case['profiler_runs'])) {
        $client = $container->get('test.client');
        foreach ('config_legacy.yml' === $rootConfig ? ['/allowed/legacy-auto-configured'] : ('disabled.yml' === $rootConfig || str_contains($key, ' cli') ? [] : $case['requests'] ?? []) as $path) {
            $client->request('GET', $path);
            $response = $client->getResponse();
            $kernels[$key]['responses'][$path] = [$response->getStatusCode(), $response->getContent()];
        }
        // ProfilerTest's requests (without insulation): [path, whether
        // enableProfiler() comes first]; per request the status, the
        // profile's class (or what getProfile() gave) and its collectors.
        foreach ($case['profiler_runs'] ?? [] as [$path, $enable]) {
            if ($enable) {
                $client->enableProfiler();
            }
            $client->request('GET', $path);
            $profile = $client->getProfile();
            $kernels[$key]['profiler_runs'][] = [
                $path,
                $client->getResponse()->getStatusCode(),
                is_object($profile) ? get_class($profile) : $profile,
                is_object($profile) ? array_keys($profile->getCollectors()) : null,
            ];
        }
        // The router context of the context tests: the client does not
        // reboot the kernel between these requests.
        if (isset($case['context_reset']) && 'config.yml' === $rootConfig) {
            $client->disableReboot();
            $client->request('GET', '/allowed/manually-tagged');
            $context = $client->getContainer()->get('router')->getContext();
            $context->setParameter('tenant', 'acme');
            $client->request('GET', '/allowed/manually-tagged');
            $reset = ['parameters' => [$client->getResponse()->getStatusCode(), $context->getParameters()]];
            foreach (['http://localhost:8080', 'https://localhost:8443', 'http://localhost'] as $base) {
                $client->request('GET', $base.'/allowed/manually-tagged');
                $reset['ports'][$base] = [$client->getResponse()->getStatusCode(), $context->getHttpPort(), $context->getHttpsPort()];
            }
            $kernels[$key]['context_reset'] = $reset;
        }
        // SessionTest's requests (without insulation), each test with
        // its own client(s); a response is [status, content,
        // cache-control].
        if (isset($case['sessions']) && $debug) {
            $session = $client->getSession();
            $session->set('foo', 'bar');
            $session->save();
        } elseif (isset($case['sessions'])) {
            $newClient = static function () use ($tmp, $testCase, $rootConfig, $environment, $debug) {
                $kernel = new AppKernel($tmp, $testCase, $rootConfig, $environment, $debug);
                $kernel->boot();

                return $kernel->getContainer()->get('test.client');
            };
            $get = static function ($client, string $path): array {
                $client->request('GET', $path);
                $response = $client->getResponse();

                return [$path, $response->getStatusCode(), $response->getContent(), $response->headers->get('cache-control')];
            };
            $welcome = [];
            $client = $newClient();
            foreach (['/session', '/session/drak', '/session', '/session_logout', '/session'] as $path) {
                $welcome[] = $get($client, $path);
            }
            $session = $client->getSession();
            $session->set('name', 'drak');
            $session->save();
            $session = $client->getSession();
            $session->set('foo', 'bar');
            $session->save();
            $welcome[] = $get($client, '/session');

            $client = $newClient();
            $flash = [$get($client, '/session_setflash/Hello%20world.')];
            $client->followRedirect();
            $response = $client->getResponse();
            $flash[] = ['followRedirect', $response->getStatusCode(), $response->getContent(), $response->headers->get('cache-control')];
            $flash[] = $get($client, '/session_showflash');

            $client1 = $newClient();
            $client2 = $newClient();
            $twoClients = [];
            foreach ([[1, '/session'], [1, '/session/client1'], [2, '/session'], [2, '/session/client2'], [1, '/session'], [2, '/session'], [1, '/session_logout'], [1, '/session'], [2, '/session']] as [$n, $path]) {
                $twoClients[] = [$n, ...$get(1 === $n ? $client1 : $client2, $path)];
            }

            $kernels[$key]['sessions'] = [
                'welcome' => $welcome,
                'flash' => $flash,
                'two_clients' => $twoClients,
                'cacheable' => [$get($newClient(), '/cacheable')],
            ];
        }
        if (isset($case['native_sessions'])) {
            $client->request('GET', '/session/drak');
            $native = [$client->getSession()->get('name'), session_status()];
            $client->request('GET', '/cacheable');
            $native[] = session_status();
            $client->getSession()?->get('name');
            $client->request('GET', '/session/drak');
            $client->getSession()->get('name');
            $native[] = session_status();
            // KernelTestCase::ensureKernelShutdown().
            $nativeContainer = $client->getKernel()->getContainer();
            $nativeContainer->get('services_resetter');
            $client->getKernel()->shutdown();
            $nativeContainer->reset();
            $native[] = session_status();
            $kernels[$key]['native_sessions'] = $native;
        }
        // SecurityTest's scenarios, each with a client of its own; a
        // response is [path, status, content, location].
        if (isset($case['logins'])) {
            $newClient = static function () use ($tmp, $testCase, $rootConfig, $environment, $debug) {
                $kernel = new AppKernel($tmp, $testCase, $rootConfig, $environment, $debug);
                $kernel->boot();

                return $kernel->getContainer()->get('test.client');
            };
            $get = static function ($client, string $path): array {
                $client->request('GET', $path);
                $response = $client->getResponse();

                return [$path, $response->getStatusCode(), $response->getContent(), $response->headers->get('location')];
            };
            $user = static fn (string $name, array $roles = []) => new Symfony\Component\Security\Core\User\InMemoryUser($name, 'the-password', $roles);
            $logins = [];
            // testLoginUser(): getUsers().
            foreach ([['the-username', ['ROLE_FOO'], null], ['the-username', ['ROLE_FOO'], 'main'], ['other-username', ['ROLE_FOO'], 'custom'], ['stateless-username', ['ROLE_FOO'], 'stateless'], ['no-role-username', [], null]] as [$username, $roles, $firewall]) {
                $client = $newClient();
                null === $firewall ? $client->loginUser($user($username, $roles)) : $client->loginUser($user($username, $roles), $firewall);
                $logins['login_user'][] = [$username, $roles, $firewall, $get($client, '/'.($firewall ?? 'main').'/user_profile')];
            }
            $client = $newClient();
            $client->loginUser($user('the-username', ['ROLE_FOO']));
            $logins['multiple_requests'] = [$get($client, '/main/user_profile'), $get($client, '/main/user_profile')];
            $client = $newClient();
            $logins['in_between'][] = $get($client, '/main/user_profile');
            $client->loginUser($user('the-username', ['ROLE_FOO']));
            $logins['in_between'][] = $get($client, '/main/user_profile');
            $client = $newClient();
            $client->loginUser($user('the-username', ['ROLE_FOO']));
            $logins['multiple_times'][] = $get($client, '/main/user_profile');
            $client->loginUser($user('no-role-username'));
            $logins['multiple_times'][] = $get($client, '/main/user_profile');
            $kernels[$key]['logins'] = $logins;
        }
        // CacheAttributeListenerTest: anonymous, then logged in, each
        // without and with the post's ETag; a response is [status,
        // content, location, etag, cache-control].
        if (isset($case['cache_attribute'])) {
            $etag = sprintf('"%s"', hash('sha256', '12345'));
            foreach ([['/', false], ['/', true], ['/cache-first', false], ['/cache-first', true]] as [$uri, $loggedIn]) {
                foreach ([null, $etag] as $ifNoneMatch) {
                    $kernel = new AppKernel($tmp, $testCase, $rootConfig, $environment, $debug);
                    $kernel->boot();
                    $client = $kernel->getContainer()->get('test.client');
                    if ($loggedIn) {
                        $client->loginUser(new Symfony\Component\Security\Core\User\InMemoryUser('the-username', 'the-password', ['ROLE_USER']));
                    }
                    $client->request('GET', $uri, [], [], null === $ifNoneMatch ? [] : ['HTTP_IF_NONE_MATCH' => $ifNoneMatch]);
                    $response = $client->getResponse();
                    $kernels[$key]['cache_attribute'][$uri][] = [$loggedIn, $ifNoneMatch, $response->getStatusCode(), $response->getContent(), $response->headers->get('location'), $response->headers->get('etag'), $response->headers->get('cache-control')];
                }
            }
        }
        if (isset($case['generate'])) {
            $kernels[$key]['generated'] = $client->getContainer()->get('router')->generate($case['generate']);
        }
    }
    // The commands, as the tests create them on the booted kernel (the
    // cache pool commands) or get them from the application (the
    // others): each run's status code and display, or its exception.
    foreach ($case['commands'] ?? [] as $name => $runs) {
        foreach ($runs as $run) {
            [$poolNames, $input] = $run;
            $application = new Symfony\Bundle\FrameworkBundle\Console\Application($kernel);
            if ('router' === $name || 'config' === $name || 'container' === $name || 'translation' === $name) {
                $command = $application->get('debug:'.$name);
            } elseif ('reference' === $name) {
                $command = $application->get('config:dump-reference');
            } else {
                $command = 'clear' === $name
                    ? new Symfony\Bundle\FrameworkBundle\Command\CachePoolClearCommand($container->get('test.service_container')->get('cache.global_clearer'), $poolNames)
                    : new Symfony\Bundle\FrameworkBundle\Command\CachePoolListCommand($poolNames);
                $application->addCommand($command);
                $command = $application->find('cache:pool:'.$name);
            }
            $tester = new Symfony\Component\Console\Tester\CommandTester($command);
            try {
                $tester->execute($input, ['decorated' => false] + ($run[2] ?? []));
                $run = ['status' => $tester->getStatusCode(), 'display' => $root($tester->getDisplay())];
            } catch (Throwable $e) {
                $run = ['exception' => [$e::class, $e->getMessage()]];
            }
            $kernels[$key]['commands'][$name][] = $run;
        }
    }
    // An ApplicationTester's runs of a FrameworkBundle application of the
    // booted kernel (without auto exit), with today's date.
    foreach ($case['application_runs'] ?? [] as $test => $inputs) {
        $application = new Symfony\Bundle\FrameworkBundle\Console\Application($kernel);
        $application->setAutoExit(false);
        $tester = new Symfony\Component\Console\Tester\ApplicationTester($application);
        foreach ($inputs as $input) {
            $status = $tester->run($input);
            $kernels[$key]['application_runs'][$test][] = [
                'input' => $input,
                'status' => $status,
                'display' => $root($tester->getDisplay()),
                'date' => date('Y-m-d'),
            ];
        }
    }
    // AutowiringTypesTest: what AutowiredServices received.
    if (isset($case['autowired_services'])) {
        $services = $container->get('test.service_container')->get('test.autowiring_types.autowired_services');
        $kernels[$key]['autowired_services'] = [
            'dispatcher' => get_class($services->getDispatcher()),
            'cache_pool' => get_class($services->getCachePool()),
        ];
    }
    // SerializerTest: what each test reads of the test container.
    if (isset($case['serializer'])) {
        $test = $container->get('test.service_container');
        $defaultContext = static function (object $object): array {
            return (new ReflectionObject($object))->getProperty('defaultContext')->getValue($object);
        };
        $run = static function (callable $call): array {
            try {
                return ['value' => $call()];
            } catch (Throwable $e) {
                return ['exception' => [get_class($e), $e->getMessage()]];
            }
        };
        $serializer = [];
        if ('config.yml' === $rootConfig) {
            $serializer['deserialize'] = $run(static fn () => serialize($test->get('serializer.alias')->deserialize('{"bars": [{"id": 1}, {"id": 2}]}', Symfony\Bundle\FrameworkBundle\Tests\Functional\Foo::class, 'json')));
            $serializer['translatable_enum_yaml'] = $run(static fn () => $test->get('serializer.alias')->serialize(Symfony\Bundle\FrameworkBundle\Tests\Fixtures\TranslatableBackedEnum::Get, 'yaml'));
        } else {
            foreach ($test->getParameter('serializer_test.normalizers_and_encoders') as $id) {
                $serializer['default_contexts'][] = [$id, $test->has($id) ? $run(static fn () => $defaultContext($test->get($id))) : null];
            }
            $serializer['property_tagged_api'] = $run(static fn () => (new ReflectionProperty($test->get('serializer.normalizer.property.tagged.api.alias'), 'defaultContext'))->getValue($test->get('serializer.normalizer.property.tagged.api.alias')));
            foreach (['api', 'minimal'] as $name) {
                $serializer['autowired_nested'][$name] = $run(static function () use ($test, $name) {
                    $normalizer = $test->get('serializer.normalizer.autowired_nested.'.$name.'.alias')->normalizer;

                    return [get_class($normalizer), (new ReflectionProperty($normalizer, 'defaultContext'))->getValue($normalizer)];
                });
            }
        }
        $kernels[$key]['serializer'] = $serializer;
    }
    // ConsoleCommandAssertionsTrait::runCommand(): an application of the
    // container's kernel with its argument resolver, then the command's
    // CommandTester::run(), on the test container (getContainer()).
    foreach ($case['run_commands'] ?? [] as [$name, $input]) {
        $test = $container->get('test.service_container');
        $application = new Symfony\Bundle\FrameworkBundle\Console\Application($test->get('kernel'));
        if ($test->has('console.argument_resolver')) {
            $application->setArgumentResolver($test->get('console.argument_resolver'));
        }
        $result = (new Symfony\Component\Console\Tester\CommandTester($application->find($name)))->run($input);
        $kernels[$key]['run_commands'][] = [
            'name' => $name,
            'input' => $input,
            'status' => $result->statusCode,
            'output' => $root($result->getOutput()),
            'error_output' => $root($result->getErrorOutput()),
            'display' => $root($result->getDisplay()),
        ];
    }
    // ConsoleProfilerTest: each test in a kernel of its own (setUp()
    // boots it), the app:profiled command run with --profile, then the
    // profile the profiler finds.
    foreach ($case['console_profile_runs'] ?? [] as $run) {
        $runKernel = new $kernelClass($tmp, $testCase, $rootConfig, $environment, $debug);
        $runKernel->boot();
        $test = $runKernel->getContainer()->get('test.service_container');
        $test->get('public_profiler')->purge();
        $command = new Symfony\Component\Console\Command\Command('app:profiled');
        $command->addArgument('name', Symfony\Component\Console\Input\InputArgument::REQUIRED);
        // The test's closure is made in the test class: TraceableCommand
        // reads its scope class.
        if (!class_exists('Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ConsoleProfilerTest', false)) {
            eval('namespace Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional; final class ConsoleProfilerTest { public static function code(): \\Closure { return static fn (): int => \\Symfony\\Component\\Console\\Command\\Command::SUCCESS; } }');
        }
        $command->setCode(Symfony\Bundle\FrameworkBundle\Tests\Functional\ConsoleProfilerTest::code());
        $application = new Symfony\Bundle\FrameworkBundle\Console\Application($runKernel);
        $application->setAutoExit(false);
        $application->setCatchExceptions(false);
        $application->addCommand($command);
        if ('disabled' === $run) {
            $test->get('event_dispatcher')->addListener(Symfony\Component\Console\ConsoleEvents::COMMAND, static fn (Symfony\Component\Console\Event\ConsoleCommandEvent $event) => $event->disableCommand());
        } elseif ('throwing' === $run) {
            $test->get('event_dispatcher')->addListener(Symfony\Component\Console\ConsoleEvents::COMMAND, static fn () => throw new RuntimeException('Access denied.'));
        }
        $exitCode = $error = null;
        try {
            $exitCode = $application->run(new Symfony\Component\Console\Input\ArrayInput(['command' => 'app:profiled', 'name' => 'Fabien', '--profile' => true]), new Symfony\Component\Console\Output\NullOutput());
        } catch (RuntimeException $e) {
            $error = $e->getMessage();
        }
        $profiler = $test->get('public_profiler');
        $tokens = $profiler->find('', '', 2, '', '', '');
        $profile = $profiler->loadProfile($tokens[0]['token']);
        $url = $profile->getUrl();
        $kernels[$key]['console_profile_runs'][] = [
            'run' => $run,
            'exit_code' => $exitCode,
            'error' => $error,
            'tokens' => count($tokens),
            // The URL after the console binary (argv[0]).
            'url_input' => substr($url, strpos($url, ' ') + 1),
            'method' => $profile->getMethod(),
            'ip' => $profile->getIp(),
            'status_code' => $profile->getStatusCode(),
            'collectors' => array_keys($profile->getCollectors()),
            'name' => $profile->getCollector('command')->getArguments()['name']->getValue(),
            'has_exception' => $profile->getCollector('exception')->hasException(),
        ];
        $runKernel->shutdown();
    }
    // HttpClientTest: the profiled call of /http_client_call (the traces
    // of each client, as HttpClientAssertionsTrait reads them, and the
    // requests TransportDecorator saw), the mocked /http_client_mock and
    // the transport chains of collectTransportChain().
    if (isset($case['http_client_runs'])) {
        $chain = static function (object $client): array {
            $chain = [];
            while (true) {
                $chain[] = $client::class;
                $inner = null;
                for ($r = new ReflectionObject($client); $r; $r = $r->getParentClass()) {
                    foreach ($r->getProperties() as $property) {
                        if ($property->isStatic() || !$property->isInitialized($client)) {
                            continue;
                        }
                        $value = $property->getValue($client);
                        if ($value instanceof Symfony\Contracts\HttpClient\HttpClientInterface) {
                            $inner = $value;
                            break 2;
                        }
                    }
                }
                if (null === $inner) {
                    return $chain;
                }
                $client = $inner;
            }
        };
        $value = static fn ($v) => $v instanceof Symfony\Component\VarDumper\Cloner\Data ? $v->getValue(true) : $v;
        $decorator = Symfony\Bundle\FrameworkBundle\Tests\Functional\Bundle\TestBundle\Tests\TransportDecorator::class;
        $decorator::$requests = [];
        $runKernel = new $kernelClass($tmp, $testCase, $rootConfig, $environment, $debug);
        $runKernel->boot();
        $client = $runKernel->getContainer()->get('test.client');
        $client->enableProfiler();
        $client->request('GET', '/http_client_call');
        $clients = [];
        foreach ($client->getProfile()->getCollector('http_client')->getClients() as $id => $data) {
            foreach ($data['traces'] as $trace) {
                $clients[$id][] = [
                    'method' => $trace['method'],
                    'url' => $trace['url'],
                    'info_url' => $trace['info']['url'] ?? null,
                    'body' => $value($trace['options']['body'] ?? null),
                    'json' => $value($trace['options']['json'] ?? null),
                    'headers' => $value($trace['options']['headers'] ?? null),
                ];
            }
            $clients[$id] ??= [];
        }
        $test = $client->getContainer()->get('test.service_container');
        $kernels[$key]['http_client_runs'] = [
            'call' => [
                'status' => $client->getResponse()->getStatusCode(),
                'transport_requests' => $decorator::$requests,
                'clients' => $clients,
            ],
            'chains' => [
                'http_client' => $chain($test->get('http_client')),
                'test.not_mocked.http_client' => $chain($test->get('test.not_mocked.http_client')),
                'symfony.http_client' => $chain($test->get('symfony.http_client')),
            ],
        ];
        $runKernel->shutdown();

        $runKernel = new $kernelClass($tmp, $testCase, $rootConfig, $environment, $debug);
        $runKernel->boot();
        $client = $runKernel->getContainer()->get('test.client');
        $client->getContainer()->get('test.service_container')->set(Symfony\Contracts\HttpClient\HttpClientInterface::class, new Symfony\Component\HttpClient\MockHttpClient(new Symfony\Component\HttpClient\Response\MockResponse('Request Mocked successfully!')));
        $client->request('GET', '/http_client_mock');
        $kernels[$key]['http_client_runs']['mock'] = [$client->getResponse()->getStatusCode(), $client->getResponse()->getContent()];
        $runKernel->shutdown();
    }
    // UidTest: with catchExceptions(false) the exception of the disabled
    // resolver, else per request [path, status, content]. The ids are
    // fixed: the test makes new ones.
    if (isset($case['uid_runs'])) {
        $uuidV1 = new Symfony\Component\Uid\UuidV1('a9cbf4d0-0b1e-11ef-9262-0242ac120002');
        $uuidV4 = new Symfony\Component\Uid\UuidV4('1d6d0a3c-7b3f-4d8e-9b1a-2f3c4d5e6f70');
        $uuidV6 = new Symfony\Component\Uid\UuidV6('1ef0b1e9-cbf4-6d00-9262-0242ac120002');
        $ulid = new Symfony\Component\Uid\Ulid('01J9Q8ZK3V5N6M7P8R9S0T1W2X');
        $runKernel = new $kernelClass($tmp, $testCase, $rootConfig, $environment, $debug);
        $runKernel->boot();
        $client = $runKernel->getContainer()->get('test.client');
        if ('config_disabled.yml' === $key) {
            $client->catchExceptions(false);
            try {
                $client->request('GET', '/1/uuid-v1/'.$uuidV1);
                $kernels[$key]['uid_runs'] = ['no exception', $client->getResponse()->getStatusCode()];
            } catch (Throwable $e) {
                $kernels[$key]['uid_runs'] = [$e::class, $e->getMessage()];
            }
        } else {
            foreach ([
                '/1/uuid-v1/'.$uuidV1,
                '/1/uuid-v1/'.$uuidV1->toBase58(),
                '/1/uuid-v1/'.$uuidV1->toRfc4122(),
                '/1/uuid-v1/'.$uuidV4,
                '/2/ulid/'.$ulid->toBase58(),
                '/2/ulid/'.$ulid,
                '/2/ulid/'.$ulid->toRfc4122(),
                '/3/uuid-v1/'.$uuidV1->toBase32(),
                '/3/uuid-v1/'.$uuidV1,
                '/3/uuid-v1/'.$uuidV1->toBase58(),
                '/3/uuid-v1/'.$uuidV6->toBase32(),
                '/4/uuid-v1/'.$uuidV1.'/custom-uid/'.$ulid->toRfc4122(),
                '/4/uuid-v1/'.$uuidV1->toBase58().'/custom-uid/'.$ulid->toBase58(),
                '/4/uuid-v1/'.$uuidV4.'/custom-uid/'.$ulid,
            ] as $path) {
                $client->request('GET', $path);
                $response = $client->getResponse();
                $kernels[$key]['uid_runs'][] = [$path, $response->getStatusCode(), 200 === $response->getStatusCode() ? $response->getContent() : null];
            }
        }
        $runKernel->shutdown();
    }
    // MailerTest: testEnvelopeListener's envelope (a transport of its
    // own over the container's event dispatcher and logger), and
    // testMailerAssertions' events (/send_email) and their messages.
    if (isset($case['mailer_runs'])) {
        if (!$debug) {
            eval('namespace Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional; final class RecordingTransport extends \\Symfony\\Component\\Mailer\\Transport\\AbstractTransport { public ?\\Symfony\\Component\\Mailer\\Envelope $envelope = null; public function __toString(): string { return "dummy://local"; } protected function doSend(\\Symfony\\Component\\Mailer\\SentMessage $message): void { $this->envelope = $message->getEnvelope(); } }');
            $transport = new Symfony\Bundle\FrameworkBundle\Tests\Functional\RecordingTransport($container->get('test.service_container')->get(Symfony\Component\EventDispatcher\EventDispatcherInterface::class), $container->get('test.service_container')->get('logger'));
            (new Symfony\Component\Mailer\Mailer($transport))->send((new Symfony\Component\Mime\Email())->subject('Test subject')->text('Hello world')->from('from@example.org')->to('to@example.org'));
            $kernels[$key]['mailer_runs'] = [
                'recipients' => array_map(static fn ($a) => $a->toString(), $transport->envelope->getRecipients()),
                'sender' => $transport->envelope->getSender()->toString(),
            ];
        } else {
            $runKernel = new $kernelClass($tmp, $testCase, $rootConfig, $environment, $debug);
            $runKernel->boot();
            $client = $runKernel->getContainer()->get('test.client');
            $client->request('GET', '/send_email');
            $events = $client->getContainer()->get('mailer.message_logger_listener')->getEvents();
            $addresses = static fn ($email, string $name): array => $email->getHeaders()->has($name) ? array_map(static fn ($a) => $a->toString(), $email->getHeaders()->get($name)->getAddresses()) : [];
            $kernels[$key]['mailer_runs'] = [
                'status' => $client->getResponse()->getStatusCode(),
                'transports' => $events->getTransports(),
                'events' => array_map(static fn ($e) => ['queued' => $e->isQueued(), 'transport' => $e->getTransport(), 'message_class' => $e->getMessage()::class], $events->getEvents()),
                'messages' => array_map(static fn ($m) => [
                    'class' => $m::class,
                    'subject' => $m->getSubject(),
                    'to_header' => $m->getHeaders()->get('To')?->getBodyAsString(),
                    'to' => $addresses($m, 'To'),
                    'reply_to' => $addresses($m, 'Reply-To'),
                    'cc' => $addresses($m, 'Cc'),
                    'text' => $m->getTextBody(),
                    'html' => $m->getHtmlBody(),
                    'attachments' => array_map(static fn ($a) => $a->getFilename(), $m->getAttachments()),
                ], $events->getMessages()),
            ];
            $runKernel->shutdown();
        }
    }
    // NotificationTest: the events and messages of /send_notification.
    if (isset($case['notifier_runs'])) {
        $runKernel = new $kernelClass($tmp, $testCase, $rootConfig, $environment, $debug);
        $runKernel->boot();
        $client = $runKernel->getContainer()->get('test.client');
        $client->request('GET', '/send_notification');
        $events = $client->getContainer()->get('notifier.notification_logger_listener')->getEvents();
        $kernels[$key]['notifier_runs'] = [
            'status' => $client->getResponse()->getStatusCode(),
            'transports' => $events->getTransports(),
            'events' => array_map(static fn ($e) => ['queued' => $e->isQueued(), 'message_class' => $e->getMessage()::class], $events->getEvents()),
            'messages' => array_map(static fn ($m) => ['class' => $m::class, 'subject' => $m->getSubject(), 'transport' => $m->getTransport()], $events->getMessages()),
        ];
        $runKernel->shutdown();
    }
    // TypeInfoTest: what type_info.resolver gives for Dummy's properties
    // and the type strings.
    // SchedulerTest: per test what the transports give (the messages'
    // classes, or the calls the fixtures recorded), each test on a fresh
    // kernel.
    if (isset($case['scheduler_runs'])) {
        $fixtures = 'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\';
        $fresh = static function () use ($kernelClass, $tmp, $testCase, $rootConfig, $environment, $debug) {
            $runKernel = new $kernelClass($tmp, $testCase, $rootConfig, $environment, $debug);
            $runKernel->boot();

            return $runKernel->getContainer()->get('test.service_container');
        };
        $runs = [];
        // testScheduler
        $test = $fresh();
        $foo = new ($fixtures.'FooMessage')();
        $bar = new ($fixtures.'BarMessage')();
        ($fixtures.'DummySchedule')::$recurringMessages = [
            Symfony\Component\Scheduler\RecurringMessage::every('5 minutes', $foo, new DateTimeImmutable('2020-01-01T00:00:00Z')),
            Symfony\Component\Scheduler\RecurringMessage::every('5 minutes', $bar, new DateTimeImmutable('2020-01-01T00:01:00Z')),
        ];
        $test->set('clock', $clock = new Symfony\Component\Clock\MockClock('2020-01-01T00:09:59Z'));
        $cron = $test->get('receivers')->get('scheduler_dummy');
        $runs['scheduler'] = ['has' => $test->get('receivers')->has('scheduler_dummy'), 'class' => $cron::class];
        foreach ([0.0, 1.0, 1.0, 60.0, 600.0] as $sleep) {
            if (0 < $sleep) {
                $clock->sleep($sleep);
            }
            $messages = [];
            foreach ($cron->get() as $k => $envelope) {
                $messages[] = [$k, $envelope->getMessage() === $foo ? 'foo' : ($envelope->getMessage() === $bar ? 'bar' : get_class($envelope->getMessage()))];
            }
            $runs['scheduler']['fetches'][] = $messages;
        }
        // testAutoconfiguredScheduler, testAutoconfiguredSchedulerCommand
        foreach ([['dummy_task', 'DummyTask', [0, 1, 5, 5, 3595]], ['dummy_command', 'DummyCommand', [0, 1]]] as [$schedule, $fixture, $sleeps]) {
            $test = $fresh();
            $test->set('clock', $clock = new Symfony\Component\Clock\MockClock('2023-10-26T08:59:59Z'));
            $cron = $test->get('receivers')->get('scheduler_'.$schedule);
            $bus = $test->get(Symfony\Component\Messenger\MessageBusInterface::class);
            $run = ['has' => $test->get('receivers')->has('scheduler_'.$schedule), 'class' => $cron::class];
            foreach ($sleeps as $sleep) {
                ($fixtures.$fixture)::$calls = [];
                $clock->sleep($sleep);
                foreach ($cron->get() as $message) {
                    $bus->dispatch($message->with(new Symfony\Component\Messenger\Stamp\ReceivedStamp('scheduler_'.$schedule)));
                }
                $run['calls'][] = ($fixtures.$fixture)::$calls;
            }
            $runs[$schedule] = $run;
        }
        // testSchedulerWithCustomTransport
        $test = $fresh();
        $test->set('clock', new Symfony\Component\Clock\MockClock('2023-10-26T08:59:59Z'));
        $runs['custom_receiver'] = [
            'has' => $test->get('receivers')->has('scheduler_custom_receiver'),
            'same' => $test->get('scheduler_custom_receiver') === $test->get('receivers')->get('scheduler_custom_receiver'),
        ];
        $kernels[$key]['scheduler_runs'] = $runs;
    }
    // JsonStreamerTest: what the writer writes, what the reader reads
    // (the object's class and properties) and, in debug, the files the
    // cache warmer writes.
    if (isset($case['json_streamer_runs'])) {
        $app = 'Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\app\\JsonStreamer\\';
        $test = $container->get('test.service_container');
        $type = Symfony\Component\TypeInfo\Type::object($app.'Dto\\Dummy');
        $runs = [];
        if (!$debug) {
            $dummy = new ($app.'Dto\\Dummy')();
            $dummy->height = new ($app.'Height')(10, 'meters');
            $runs['write'] = (string) $test->get('json_streamer.stream_writer.alias')->write($dummy, $type);
            $read = $test->get('json_streamer.stream_reader.alias')->read('{"@name": "DUMMY", "range": "0..1", "height": "10 meters"}', $type);
            $runs['read'] = [
                'class' => $read::class,
                'name' => $read->name,
                'range' => $read->range,
                'height' => [$read->height::class, $read->height->value, $read->height->unit],
            ];
        } else {
            $dir = sprintf('%s/json_streamer/stream_writer/', $container->getParameter('kernel.cache_dir'));
            $fs->remove($dir);
            $test->get('json_streamer.cache_warmer.streamer.alias')->warmUp($container->getParameter('kernel.cache_dir'));
            $names = array_map('basename', glob($dir.'/*'));
            sort($names);
            $runs['warm_up'] = [
                'exists' => file_exists($dir),
                'files' => $names,
                'php' => count(glob($dir.'/*.php')),
                'meta' => count(glob($dir.'/*.php.meta')),
                'meta_json' => count(glob($dir.'/*.php.meta.json')),
            ];
        }
        $kernels[$key]['json_streamer_runs'] = $runs;
    }
    if (isset($case['object_mapper_runs'])) {
        $fixtures = 'Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\ObjectMapper\\';
        $objectMapper = $container->get('test.service_container')->get('object_mapper.alias');
        $mapped = $objectMapper->map(new ($fixtures.'ObjectToBeMapped')());
        $source = new ($fixtures.'CollectionSource')([
            new ($fixtures.'CollectionSourceItem')('foo'),
            new ($fixtures.'CollectionSourceItem')('bar'),
        ]);
        $collection = $objectMapper->map($source);
        $kernels[$key]['object_mapper_runs'] = [
            'a' => $mapped->a,
            'class' => $collection::class,
            'items' => array_map(static fn ($item) => [$item::class, $item->getName()], $collection->items),
        ];
    }
    if (isset($case['type_info_runs'])) {
        $resolver = $container->get('test.service_container')->get('type_info.resolver');
        $dummy = Symfony\Bundle\FrameworkBundle\Tests\Functional\app\TypeInfo\Dummy::class;
        $kernels[$key]['type_info_runs'] = [
            'name' => (string) $resolver->resolve(new ReflectionProperty($dummy, 'name')),
            'int' => (string) $resolver->resolve('int'),
            'customAlias' => (string) $resolver->resolve(new ReflectionProperty($dummy, 'customAlias')),
            'CustomAlias' => (string) $resolver->resolve('CustomAlias'),
        ];
    }
    // ApiAttributesTest: per data set the request the test makes and
    // the response (status, content, the headers testSerialize reads).
    // The response assertions are closures: the content is recorded.
    if (isset($case['api_attributes_runs'])) {
        $test = Symfony\Bundle\FrameworkBundle\Tests\Functional\ApiAttributesTest::class;
        $run = static function (string $method, string $uri, array $parameters, array $server, ?string $content) use ($kernelClass, $tmp, $testCase, $rootConfig, $environment, $debug): array {
            $runKernel = new $kernelClass($tmp, $testCase, $rootConfig, $environment, $debug);
            $runKernel->boot();
            $client = $runKernel->getContainer()->get('test.client');
            $client->request($method, $uri, $parameters, [], $server, $content);
            $response = $client->getResponse();
            $result = ['response' => [
                'status' => $response->getStatusCode(),
                'content' => false === ($text = $response->getContent()) ? $client->getInternalResponse()->getContent() : $text,
                'content_type' => $response->headers->get('Content-Type'),
                'x_custom_header' => $response->headers->get('X-Custom-Header'),
            ]];
            $runKernel->shutdown();

            return $result;
        };
        // testSerializeStream(), testVoidReturnTypeController() and
        // testMapRequestPayloadAndSerializeUseTheConfiguredSerializers().
        if ('config.yml' === $rootConfig) {
            foreach ($test::serializeStreamProvider() as $name => $set) {
                $kernels[$key]['api_attributes_runs']['serialize_stream'][] = ['name' => $name] + $set + $run('GET', $set['uri'], [], [], null);
            }
            $kernels[$key]['api_attributes_runs']['void'] = $run('GET', '/void-return-type-controller.json', [], [], null);
        }
        foreach ($test::configuredSerializersProvider() as $name => [$config, $payload]) {
            if ($rootConfig === $config) {
                $kernels[$key]['api_attributes_runs']['configured_serializers'] = $run('POST', '/map-request-payload-and-serialize-controller-result', [], ['CONTENT_TYPE' => 'application/json'], $payload);
            }
        }
        foreach ('config.yml' === $rootConfig ? $test::mapQueryStringProvider() : [] as $name => $set) {
            $kernels[$key]['api_attributes_runs']['map_query_string'][] = ['name' => $name] + $set + $run('GET', $set['uri'], $set['query'], [], null);
        }
        $accept = ['json' => 'application/json', 'xml' => 'text/xml', 'dummy' => 'application/dummy'];
        foreach ('config.yml' === $rootConfig ? $test::mapRequestPayloadProvider() : [] as $name => $set) {
            unset($set['responseAssertion']);
            $header = $accept[$set['format']];
            $kernels[$key]['api_attributes_runs']['map_request_payload'][] = ['name' => $name] + $set + $run('POST', $set['uri'], $set['parameters'], ['HTTP_ACCEPT' => $header, 'CONTENT_TYPE' => $header], $set['content']);
        }
        foreach ('config.yml' === $rootConfig ? $test::serializeProvider() : [] as $name => $set) {
            $kernels[$key]['api_attributes_runs']['serialize'][] = ['name' => $name] + $set + $run('GET', $set['uri'], [], [], null);
        }
    }
    // CachePoolsTest::doTestCachePools(): the pools' classes, the hits
    // and whether the tag-aware pools share their pools, as the test
    // asserts them.
    if (isset($case['cache_pools_runs'])) {
        $testContainer = $container->get('test.service_container');
        $prefix = "\0".Symfony\Component\Cache\Adapter\TagAwareAdapter::class."\0";
        $pool1 = $testContainer->get('cache.pool1');
        $pool1->deleteItem('foobar');
        $hits = [$pool1->getItem('foobar')->isHit()];
        $item = $pool1->getItem('foobar');
        $item->set('baz');
        $pool1->save($item);
        $item = $pool1->getItem('foobar');
        $hits[] = $item->isHit();
        $pool2 = $testContainer->get('cache.pool2');
        $pool2->save($item);
        $hits[] = $pool2->getItem('foobar')->isHit();
        $pool4 = (array) $testContainer->get('cache.pool4');
        $pool5 = (array) $testContainer->get('cache.pool5');
        $pool6 = (array) $testContainer->get('cache.pool6');
        $kernels[$key]['cache_pools_runs'] = [
            'classes' => array_map(static fn (string $id): string => get_debug_type($testContainer->get($id)), ['cache.pool1' => 'cache.pool1', 'cache.pool2' => 'cache.pool2', 'cache.pool4' => 'cache.pool4', 'cache.pool5' => 'cache.pool5', 'cache.pool6' => 'cache.pool6', 'cache.pool7' => 'cache.pool7']),
            'hits' => $hits,
            'pool4_tags_is_its_pool' => $pool4[$prefix.'pool'] === ($pool4[$prefix.'tags'] ?? $pool4['tags']),
            'pool5_tags_is_pool2' => $pool2 === ($pool5[$prefix.'tags'] ?? $pool5['tags']),
            'pool6_tags_is_pool4_pool' => $pool4[$prefix.'pool'] === ($pool6[$prefix.'tags'] ?? $pool6['tags']),
        ];
    }
    if (str_contains($key, ' cli')) {
        $kernels[$key]['error_renderer'] = get_class($container->get('test.service_container')->get('error_renderer.default'));
    }
    // CachePoolsTest::testTagAwareEarlyExpiration(): the values, the
    // computations and the message.
    if (isset($case['early_expiration_runs'])) {
        $test = $container->get('test.service_container');
        $consumer = $test->get(Symfony\Bundle\FrameworkBundle\Tests\Fixtures\Cache\EarlyExpirationConsumer::class);
        $pool = $consumer->cacheEarlyExpiration;
        $computation = $consumer->computation;
        $transport = $test->get('messenger.transport.async');
        $pool->clear();
        $run = ['first' => $pool->get('key', $computation), 'early' => $pool->get('key', $computation, \INF), 'calls' => $computation->calls, 'sent' => count($transport->getSent())];
        $envelope = $transport->get()[0];
        $run['message'] = [get_class($envelope->getMessage()), $envelope->getMessage()->getPool()];
        $test->get('cache.bus')->dispatch($envelope->with(new Symfony\Component\Messenger\Stamp\ReceivedStamp('async')));
        $run['consumed'] = [$pool->get('key', $computation, 0), $computation->calls];
        $pool->invalidateTags(['group']);
        $run['invalidated'] = [$pool->hasItem('key'), $pool->get('key', $computation, 0), $computation->calls];
        $kernels[$key]['early_expiration'] = $run;
    }
    // The completions of a command, as CommandCompletionTester gives them.
    foreach ($case['completions'] ?? [] as $name => $inputs) {
        $application = new Symfony\Bundle\FrameworkBundle\Console\Application($kernel);
        $tester = new Symfony\Component\Console\Tester\CommandCompletionTester($application->get($name));
        foreach ($inputs as $input) {
            $kernels[$key]['completions'][$name][] = $tester->complete($input);
        }
    }
    if (class_exists(MimeTypes::class)) {
        $kernels[$key]['guessed_mime_type'] = MimeTypes::getDefault()->guessMimeType(__FILE__);
    }
    // BundlePathsTest: what assets:install installs, the bundles' Twig
    // paths and templates, their translations, validation and
    // serialization mapping.
    if (isset($case['bundle_paths'])) {
        $test = $container->get('test.service_container');
        $projectDir = sys_get_temp_dir().'/sf_bundle_paths';
        $fs = new Filesystem();
        $fs->remove($projectDir);
        $fs->mkdir($projectDir.'/public');
        $command = (new Symfony\Bundle\FrameworkBundle\Console\Application($kernel))->addCommand(new Symfony\Bundle\FrameworkBundle\Command\AssetsInstallCommand($fs, $projectDir));
        $tester = new Symfony\Component\Console\Tester\CommandTester($command);
        $status = $tester->execute(['target' => $projectDir.'/public']);
        $installed = [];
        foreach ((new Symfony\Component\Finder\Finder())->in($projectDir.'/public')->sort(static fn ($a, $b) => strcmp($a->getRelativePathname(), $b->getRelativePathname())) as $file) {
            $installed[] = [$file->getRelativePathname(), is_link($file->getPathname()) ? 'link' : ($file->isDir() ? 'dir' : 'file')];
        }
        $fs->remove($projectDir);
        $twig = $test->get('twig.alias');
        $translator = $test->get('translator.alias');
        $validator = $test->get('validator.alias');
        $serializer = $test->get('serializer.alias');
        $people = [
            'Legacy' => Symfony\Bundle\FrameworkBundle\Tests\Functional\Bundle\LegacyBundle\Entity\LegacyPerson::class,
            'Modern' => Symfony\Bundle\FrameworkBundle\Tests\Functional\Bundle\ModernBundle\src\Entity\ModernPerson::class,
        ];
        $paths = [];
        foreach ($people as $bundle => $class) {
            $violations = $validator->validate(new $class('john', 5));
            $paths[$bundle] = [
                'twig_paths' => array_map($root, $twig->getLoader()->getPaths($bundle)),
                'render' => $twig->render('@'.$bundle.'/index.html.twig'),
                'trans' => $translator->trans('ok_label', [], strtolower($bundle)),
                'has_metadata' => $validator->hasMetadataFor($class),
                'violations' => array_map(static fn ($v) => [$v->getPropertyPath(), $v->getMessage()], iterator_to_array($violations)),
                'normalized' => $serializer->normalize(new $class('john', 5), 'json'),
            ];
        }
        $kernels[$key]['bundle_paths'] = [
            'assets_install' => ['status' => $status, 'display' => $root($tester->getDisplay()), 'installed' => $installed],
            'bundles_metadata' => array_map(static fn (array $m) => array_map($root, $m), $container->getParameter('kernel.bundles_metadata')),
            'bundles' => $paths,
        ];
    }
    // What the tests use, so that PHP declares their classes: the test
    // container and the services they get, then ensureKernelShutdown().
    if ('TestServiceContainer' === $testCase && $container->has('test.service_container')) {
        $test = $container->get('test.service_container');
        foreach (['PublicService', 'ResettableService'] as $service) {
            $test->get('Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\TestServiceContainer\\'.$service);
        }
    }
    // CachePoolListCommandTest's createCommandTester() (its runs are not
    // recorded): the application registers the container's commands.
    if ('CachePools' === $testCase && !isset($case['early_expiration_runs'])) {
        (new Symfony\Bundle\FrameworkBundle\Console\Application($kernel))
            ->addCommand(new Symfony\Bundle\FrameworkBundle\Command\CachePoolListCommand([]));
    }
    if (isset($case['http_client_retry_run'])) {
        $container->get('test.rotating.http_client')->request('GET', '/posts/1')->getStatusCode();
        $kernels[$key]['http_client_retry_run'] = Symfony\Bundle\FrameworkBundle\Tests\Functional\Bundle\TestBundle\Tests\TransportDecorator::$requests;
    }
    if (isset($case['webhook_run']) && 'config.yml' === $rootConfig) {
        $client = $kernel->getContainer()->get('test.client');
        $client->sendWebhook('payments', 'payment.succeeded', ['amount' => 42]);
        $kernels[$key]['webhook_run'] = $client->getResponse()->getStatusCode();
    }
    // The client boots the kernel again: its container now (the runs of
    // the native sessions leave it shut down).
    if (!isset($case['native_sessions'])) {
        $container = $kernel->getContainer();
    }
    // Every service of the container, so that PHP declares its class; a
    // service that cannot be made here is left out.
    if (isset($case['all_services']) && $container->has('test.service_container')) {
        $test = $container->get('test.service_container');
        $locator = (new ReflectionProperty($test, 'privateServicesLocatorId'))->getValue($test);
        $ids = [...$container->getServiceIds(), ...array_keys($container->get($locator)->getProvidedServices())];
        $level = error_reporting(E_ALL & ~E_USER_DEPRECATED);
        foreach ($ids as $id) {
            try {
                $test->get($id);
            } catch (Throwable $e) {
                fwrite(STDERR, $id.': '.$e->getMessage()."\n");
            }
        }
        error_reporting($level);
    }
    foreach ($case['reflected'] ?? [] as $class) {
        class_exists($class);
    }
    $container->get('services_resetter');
    $kernel->shutdown();
}
} catch (Throwable $e) {
    // Not the kernel's error page.
    fwrite(STDERR, $e."\n");
    exit(1);
}

echo json_encode([
    'versions' => $versions,
    'extensions' => get_loaded_extensions(),
    'classes' => array_values(array_filter(
        declared_classes($root),
        // ValueWrapper's name is not UTF-8.
        static fn (array $class): bool => !str_starts_with($class['file'] ?? '', 'ROOT/var/') && mb_check_encoding($class['name'], 'UTF-8'),
    )),
    'functions' => get_defined_functions()['internal'],
    'kernels' => $kernels,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
