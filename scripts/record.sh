#!/usr/bin/env bash
# Record test vectors from the PHP oracle (oracle/, Docker) into the crates.
#
#   scripts/record.sh routing      crates/routing/tests/data/matcher.json and route.json
#   scripts/record.sh routing-route crates/routing/tests/data/route.json (Route, RouteCompiler, RouteCollection)
#   scripts/record.sh routing-request-context crates/routing/tests/data/request_context.json
#   scripts/record.sh routing-from-request crates/routing/tests/data/from_request.json (fromRequest(), matchRequest(); reads http-foundation's request.json)
#   scripts/record.sh routing-url-generator crates/routing/tests/data/url_generator.json (UrlGenerator)
#   scripts/record.sh routing-url-matcher crates/routing/tests/data/url_matcher.json (UrlMatcher and RedirectableUrlMatcher)
#   scripts/record.sh routing-compiled-url-generator crates/routing/tests/data/compiled_url_generator.json (CompiledUrlGenerator and its dumper)
#   scripts/record.sh routing-compiled-url-matcher crates/routing/tests/data/compiled_url_matcher.json (CompiledUrlMatcher and its dumper)
#   scripts/record.sh routing-find-class crates/routing/tests/data/find_class.tsv (AttributeFileLoader::findClass() of every upstream PHP file)
#   scripts/record.sh doctrine-bridge-fixtures crates/doctrine-bridge/tests/data/fixtures.json (reflection of the doctrine-bridge test fixtures)
#   scripts/record.sh doctrine-bridge-property-info-fixtures crates/doctrine-bridge/tests/data/property_info_fixtures.json (the DoctrineExtractorTest fixtures)
#   scripts/record.sh doctrine-orm-key-management-fixtures crates/doctrine-orm-key-management/tests/data/fixtures.json (reflection of its test fixtures)
#   scripts/record.sh key-management-fixtures crates/key-management/tests/data/fixtures.json (reflection of its entity fixtures)
#   scripts/record.sh routing-attribute-fixtures crates/routing/tests/data/attribute_fixtures.json (how PHP reflects the attribute loader fixtures)
#   scripts/record.sh multipart    crates/http-foundation/tests/data/multipart_vectors.json
#   scripts/record.sh request-vars crates/http-foundation/tests/data/{query,cookie,content_type}_vectors.json
#   scripts/record.sh second-app-w1 oracle/apps/easyadmin-demo/w1.json (second app, W1)
#   scripts/record.sh converter-fixture oracle/apps/converter-fixture/responses.json (M1-D fixture)
#   scripts/record.sh event-dispatcher  crates/event-dispatcher/tests/data/edges.txt
#   scripts/record.sh event-dispatcher-di crates/event-dispatcher/tests/data/di_passes.json (RegisterListenersPass, AddEventAliasesPass)
#   scripts/record.sh objects-by-name crates/{cache,config,event-dispatcher,filesystem,mailer,messenger,mime,password-hasher,routing,security-bundle,string,translation,twig-bridge,validator,workflow}/tests/data/objects_by_name.json (PHP code that uses cache pools, password hashers, translators and validators, dispatches events, sends messages and uses workflows)
#   scripts/record.sh own-router   crates/framework-bundle/tests/data/own_router.json (an application's own router, and the controller services by name)
#   scripts/record.sh stopwatch    crates/stopwatch/tests/data/php.json
#   scripts/record.sh http-client-test-server crates/http-client-contracts/tests/data/test_server.json (php -S on the contracts' test server)
#   scripts/record.sh http-client-native-wrapper crates/http-client/tests/data/native_wrapper.json (PHP's http:// stream wrapper)
#   scripts/record.sh tls-trust    crates/mailer/tests/data/tls_trust.json (which servers PHP's ssl:// streams and ext-ldap trust; http-client and ldap read it too)
#   scripts/record.sh http-client-user-stream crates/http-client/tests/data/user_stream.json (PHP's stream functions on a user stream wrapper)
#   scripts/record.sh http-client-plain-fopen crates/http-client/tests/data/plain_fopen.json (fopen() of an http:// URL with no context; a user wrapper's meta data)
#   scripts/record.sh http-client-filter-ip crates/http-client/tests/data/filter_ip.json (filter_var() FILTER_VALIDATE_IP with family and range flags)
#   scripts/record.sh property-info-fixtures crates/property-info/tests/data/fixtures.json (how PHP reflects the test fixtures)
#   scripts/record.sh type-info-fixtures crates/type-info/tests/data/fixtures.json (how PHP reflects the test fixtures)
#   scripts/record.sh validator-fixtures crates/validator/tests/data/fixtures.json (how PHP reflects the test fixtures)
#   scripts/record.sh validator-filter-domain crates/validator/tests/data/filter_domain.json (filter_var() FILTER_VALIDATE_DOMAIN)
#   scripts/record.sh validator-filter-ip crates/validator/tests/data/filter_ip.json (filter_var() FILTER_VALIDATE_IP with family and range flags)
#   scripts/record.sh validator-filter-mac crates/validator/tests/data/filter_mac.json (filter_var() FILTER_VALIDATE_MAC)
#   scripts/record.sh validator-getimagesize crates/validator/tests/data/getimagesize.json (getimagesize() on image headers)
#   scripts/record.sh validator-mb-detect-encoding crates/validator/tests/data/mb_detect_encoding.json (mb_detect_encoding() strict)
#   scripts/record.sh validator-serialize crates/validator/tests/data/serialize.json (serialize() of metadata and constraints)
#   scripts/record.sh validator-spoofchecker crates/validator/tests/data/spoofchecker.json (Spoofchecker for NoSuspiciousCharacters)
#   scripts/record.sh validator-strip-whitespace crates/validator/tests/data/strip_whitespace.json (php_strip_whitespace())
#   scripts/record.sh validator-word-parts crates/validator/tests/data/word_parts.json (IntlBreakIterator word parts)
#   scripts/record.sh validator-depth crates/validator/tests/data/depth.json (needs upstream/; `Valid` through 511 nested objects, and through 3,000 arrays that the program made)
#   scripts/record.sh json-path-crawls crates/json-path/tests/data/crawls.json (the crawls and tokenize() calls of upstream's JsonCrawlerTest, CustomFunctionTest and JsonPathTokenizerTest)
#   scripts/record.sh webhook-fixtures crates/<bridge>/tests/data/webhook_fixtures[_<version>].json (the remote events of every pinned mailer or notifier bridge's Tests/Webhook[/<version>]/Fixtures/*.php)
#   scripts/record.sh var-exporter crates/var-exporter/tests/data/export.json (VarExporter::export() without objects)
#   scripts/record.sh tui-char-classes crates/tui/tests/data/char_classes.tsv (mb_strwidth() and the PCRE classes symfony/tui uses, per code point; then scripts/gen-tui-tables.py)
#   scripts/record.sh tui-screen-buffer crates/tui/tests/data/screen_buffer.json (ScreenBuffer and ScreenBufferHtmlRenderer on terminal output; needs intl)
#   scripts/record.sh tui-cell-buffer crates/tui/tests/data/cell_buffer.json (CellBuffer::writeAnsiLines() and toLines() on generated SGR and wide-character input)
#   scripts/record.sh tui-key-parser crates/tui/tests/data/key_parser.json (KeyParser on terminal input, with the Kitty protocol off and on)
#   scripts/record.sh var-exporter-objects crates/var-exporter/tests/data/objects.json (VarExporter::export() with objects)
#   scripts/record.sh twig-bundle-form-services crates/twig-bundle/tests/data/form_services.json (a form rendered by the form services)
#   scripts/record.sh browser-kit-cookie-dates crates/browser-kit/tests/data/cookie_dates.json (how Cookie reads expires dates)
#   scripts/record.sh error-handler-html-renderer crates/error-handler/tests/data/html_renderer.json (HtmlErrorRenderer pages, FileLinkFormatter links)
#   scripts/record.sh asset-mapper crates/asset-mapper/tests/data/providers.json (the AssetMapper tests' data providers)
#   scripts/record.sh asset-mapper-renderer crates/asset-mapper/tests/data/renderer.json (ImportMapRenderer output)
#   scripts/record.sh asset-mapper-serialized crates/asset-mapper/tests/data/serialized_assets.json (serialize() of MappedAsset)
#   scripts/record.sh asset-mapper-downloader crates/asset-mapper/tests/data/downloader.json (installed.php, var_export())
#   scripts/record.sh asset-mapper-npm-constraints crates/asset-mapper/tests/data/npm_constraints.json (ImportMapVersionChecker::convertNpmConstraint())
#   scripts/record.sh asset-mapper-version-problems crates/asset-mapper/tests/data/version_problems.json (importmap:require/update with ImportMapVersionChecker)
#   scripts/record.sh asset-mapper-commands crates/asset-mapper/tests/data/commands.json (the commands' output)
#   scripts/record.sh asset-mapper-import-map-install crates/asset-mapper/tests/data/import_map_install.json (needs upstream/)
#   scripts/record.sh asset-mapper-dev-server crates/asset-mapper/tests/data/dev_server.json (AssetMapperDevServerSubscriber)
#   scripts/record.sh asset-mapper-compile-debug crates/asset-mapper/tests/data/compile_debug.json (asset-map:compile, debug:asset-map)
#   scripts/record.sh dom-xpath    crates/dom-xpath/tests/data/xpath.json (DOMXPath::evaluate() on loadHTML() documents)
#   scripts/record.sh dom-crawler-html5 crates/dom-crawler/tests/data/html5.json (Crawler::parseHtml5() trees and saveHTML())
#   scripts/record.sh dom-crawler-encodings crates/dom-crawler/tests/data/encodings.json (the encodings Crawler::parseHtml5() reads)
#   scripts/record.sh php-html5    crates/php-html5/tests/data/trees.json (Dom\HTMLDocument trees, as html-sanitizer reads them)
#   scripts/record.sh dom-crawler-charsets crates/dom-crawler/tests/data/charsets.json (<meta> charsets addContent() keeps)
#   scripts/record.sh clock        crates/clock/tests/data/php.json (dates, zones, DatePoint, MockClock)
#   scripts/record.sh messenger-signing crates/messenger/tests/data/signing.json (SigningSerializer signatures and verdicts)
#   scripts/record.sh var-dumper-traces crates/var-dumper/tests/data/traces.json (TraceStub, FrameStub and ArgsStub dumps)
#   scripts/record.sh var-dumper-html crates/var-dumper/tests/data/html_dumper.json (HtmlDumper dumps, header included)
#   scripts/record.sh dom-cdata crates/translation/tests/data/cdata.json (saveXML() of CDATA sections; console reads it too)
#   scripts/record.sh var-dumper-dom crates/var-dumper/tests/data/dom_dumps.json (CliDumper dumps of DOM objects)
#   scripts/record.sh var-dumper-intl crates/var-dumper/tests/data/intl_dumps.json (CliDumper dumps of intl objects, php-icu78)
#   scripts/record.sh messenger-error-details crates/messenger/tests/data/error_details.json (serialized ErrorDetailsStamps and ValidationStamps)
#   scripts/record.sh messenger-serializer-classes crates/messenger/tests/data/serializer_classes.json (stamp declarations the Serializer reflects on)
#   scripts/record.sh cache        crates/cache/tests/data/php.json (CacheItem::expiresAfter() of DateIntervals)
#   scripts/record.sh cache-php-array-adapter crates/cache/tests/data/php_array_adapter.json (PhpArrayAdapter::warmUp() files, hash('xxh128'))
#   scripts/record.sh cache-sodium crates/cache/tests/data/sodium.json (sodium_crypto_box_seal() of serialize()d values)
#   scripts/record.sh cache-memcached crates/cache/tests/data/memcached.json (ext-memcached options, results, stored bytes, key routing; needs
#                  an image with ext-memcached (CACHE_MEMCACHED_IMAGE) and a memcached server at MEMCACHED_HOST)
#   scripts/record.sh cache-couchbase crates/cache/tests/data/couchbase.json (ext-couchbase stored bytes, results, exceptions; needs an
#                  image with ext-couchbase 3 (CACHE_COUCHBASE_IMAGE) and Couchbase Server at COUCHBASE_HOST with a "cache" bucket)
#   scripts/record.sh cache-php-files-adapter crates/cache/tests/data/php_files_adapter.json (PhpFilesAdapter files, ValueWrapper export)
#   scripts/record.sh translation-translator crates/translation/tests/data/translator.json, Resources/data/parents.json
#   scripts/record.sh intl-data    crates/intl/Resources/data/<type>/<locale>.json (symfony/intl's data as JSON)
#   scripts/record.sh intl         crates/intl/tests/data/intl.json (the php-icu78 service: ICU 78.3)
#   scripts/record.sh yaml         crates/yaml/tests/data/*.json (lint:yaml included)
#   scripts/record.sh yaml-unreadable crates/yaml/tests/data/unreadable_file.json (unprivileged oracle)
#   scripts/record.sh dotenv       crates/dotenv/tests/data/*.json (commands included)
#   scripts/record.sh config       crates/config/tests/data/definition.json, builder.json, dumpers.json, xml_utils.json, loaders.json
#   scripts/record.sh config-xml-utils crates/config/tests/data/xml_utils.json
#   scripts/record.sh config-loaders crates/config/tests/data/loaders.json
#   scripts/record.sh config-definition-loader crates/config/tests/data/definition_loader.json
#   scripts/record.sh di-abstract-extension crates/dependency-injection/tests/data/abstract_extension.json
#   scripts/record.sh di-kernel-bundle crates/dependency-injection/tests/data/kernel_bundle.json
#   scripts/record.sh di-hash crates/dependency-injection/tests/data/hash.json
#   scripts/record.sh di-interface-order crates/dependency-injection/tests/data/interface_order.json (the order of getInterfaceNames())
#   scripts/record.sh monolog-server-log-command crates/monolog-bridge/tests/data/server_log_command.json (server:log on ServerLogHandler lines; monolog from the demo's vendor/)
#   scripts/record.sh service-contracts-attributes crates/service-contracts/tests/data/attributes.json (Required and SubscribedService objects)
#   scripts/record.sh di-service-subscriber-trait crates/dependency-injection/tests/data/service_subscriber_trait.json (the deprecated ServiceSubscriberTrait)
#   scripts/record.sh di-attributes crates/dependency-injection/tests/data/attributes.json (the objects the DI attribute classes build)
#   scripts/record.sh console-di crates/console-dependency-injection/tests/data/di_passes.json
#   scripts/record.sh console-di-locators crates/console-dependency-injection/tests/data/argument_locators.json
#   scripts/record.sh console-bundle crates/console-dependency-injection/tests/data/console_bundle.json
#   scripts/record.sh framework-bundle-passes crates/framework-bundle/tests/data/passes.json
#   scripts/record.sh framework-bundle-configuration crates/framework-bundle/tests/data/configuration.json
#   scripts/record.sh framework-bundle-services crates/framework-bundle/tests/data/services.json
#   scripts/record.sh framework-bundle-extension-test-case crates/framework-bundle/tests/data/extension_test_case.json (FrameworkExtensionTestCase run in PHP, Fixtures/php, classes)
#   scripts/record.sh framework-bundle-sodium-vault crates/framework-bundle/tests/data/sodium_vault.json (the files of a SodiumVault PHP wrote)
#   scripts/record.sh twig-bundle-services crates/twig-bundle/tests/data/services.json
#   scripts/record.sh twig-bundle-extension crates/twig-bundle/tests/data/extension.json
#   scripts/record.sh security-bundle-extension crates/security-bundle/tests/data/extension.json (MainConfiguration and SecurityExtension::load(); twig/twig from $TWIG_RS, default ../twigphp--Twig-rs)
#   scripts/record.sh security-bundle-passes crates/security-bundle/tests/data/passes.json (the classes of the compiler-pass tests' compiled containers; twig/twig as above)
#   scripts/record.sh security-bundle-session-domain crates/security-bundle/tests/data/session_domain.json (AddSessionDomainConstraintPassTest's containers: packages, classes, redirects)
#   scripts/record.sh security-bundle-factory-order crates/security-bundle/tests/data/factory_order.json (the order in which the authenticator factories add their services)
#   scripts/record.sh security-http-jws crates/security-http/tests/data/jws.json (web-token/jwt-library's signature algorithms: signatures, verifications and refusals; needs JOSE_VENDOR_DIR)
#   scripts/record.sh security-http-jwe crates/security-http/tests/data/jwe.json (web-token/jwt-library's compact JWE: tokens, decryptions, Concat KDF; JOSE_VENDOR_DIR = a `composer require web-token/jwt-library:4.3.1` directory)
#   scripts/record.sh twig-bridge-handler crates/twig-bridge/tests/data/handler_profiler.json (UndefinedCallableHandler, ProfilerExtension)
#   scripts/record.sh twig-bridge-notification-email crates/twig-bridge/tests/data/notification_email_bodies.json (the rendered templates of NotificationEmail; Twig packages from $TWIG_RS, default ../twigphp--Twig-rs)
#   scripts/record.sh twig-bridge-translation crates/twig-bridge/tests/data/translation.json (TranslationExtension without a translator; twig/twig from $TWIG_RS, default ../twigphp--Twig-rs)
#   scripts/record.sh framework-bundle-extension crates/framework-bundle/tests/data/extension.json
#   scripts/record.sh framework-bundle-kernel crates/framework-bundle/tests/data/kernel.json (a micro kernel's compiled container, with the class metadata)
#   scripts/record.sh framework-bundle-held-services crates/framework-bundle/tests/data/held_services.json (services used after their kernel and container are dropped, shut down or reset; needs upstream/)
#   scripts/record.sh framework-bundle-cache-warmup crates/framework-bundle/tests/data/cache_warmup.json (cache:warmup on a booted micro kernel)
#   scripts/record.sh framework-bundle-test-kernel crates/framework-bundle/tests/data/test_kernel.json (asset-mapper's test kernel: compiled container, booted services)
#   scripts/record.sh framework-bundle-form-validation crates/framework-bundle/tests/data/form_validation.json (a kernel with forms and validation submits forms)
#   scripts/record.sh framework-bundle-security crates/framework-bundle/tests/data/security.json (a kernel with SecurityBundle answers public and secured requests)
#   scripts/record.sh security-core-signature crates/security-core/tests/data/signature.json (SignatureHasher::computeSignatureHash() hashes)
#   scripts/record.sh framework-bundle-functional-kernel crates/framework-bundle/tests/data/functional/*.json (FrameworkBundle's functional AppKernel, one file per test case)
#   scripts/record.sh twig-bundle-functional-kernel crates/twig-bundle/tests/data/functional.json (TwigBundle's functional kernels)
#   scripts/record.sh web-profiler-bundle-functional-kernel crates/web-profiler-bundle/tests/data/functional.json (WebProfilerBundle's functional kernel)
#   scripts/record.sh security-bundle-functional-kernel crates/security-bundle/tests/data/functional/*.json (SecurityBundle's functional AppKernel, one file per test class; AccessTokenTest and the Oidc tests need JOSE_VENDOR_DIR)
#   scripts/record.sh framework-bundle-functional-kernel-redis crates/framework-bundle/tests/data/functional/CachePoolsRedis.json (CachePoolsTest's Redis configs; PHPREDIS_SRC, a Redis server)
#   scripts/record.sh di-services-bundle crates/dependency-injection/tests/data/services_bundle.json
#   scripts/record.sh http-kernel-bundle crates/http-kernel/tests/data/bundle.json
#   scripts/record.sh framework-bundle-routing-files crates/framework-bundle/tests/data/routing_files.json (needs upstream/)
#   scripts/record.sh runtime-console-application-runner crates/runtime/tests/data/console_application_runner.json (needs upstream/)
#   scripts/record.sh twig-bundle-lint-command crates/twig-bundle/tests/data/lint_command.json (needs upstream/)
#   scripts/record.sh framework-bundle-http-cache crates/framework-bundle/tests/data/http_cache.json (needs upstream/)
#   scripts/record.sh debug-bundle-boot crates/debug-bundle/tests/data/boot.json (needs upstream/)
#   scripts/record.sh debug-bundle-server-dump-placeholder crates/debug-bundle/tests/data/server_dump_placeholder.json (needs upstream/)
#   scripts/record.sh error-handler-logs-view crates/error-handler/tests/data/logs_view.json (HtmlErrorRenderer logs tab; needs upstream/)
#   scripts/record.sh doctrine-bridge-entity-factory crates/doctrine-bridge/tests/data/entity_factory.json (needs upstream/)
#   scripts/record.sh security-http-login-link-notification crates/security-http/tests/data/login_link_notification.json (needs upstream/ and egulias/email-validator: EGULIAS_DIR)
#   scripts/record.sh http-kernel-virtual-request-stack crates/http-kernel/tests/data/virtual_request_stack.json (needs upstream/)
#   scripts/record.sh di-create-service crates/dependency-injection/tests/data/create_service.json
#   scripts/record.sh config-cache crates/config/tests/data/cache.json (Filesystem calls included)
#   scripts/record.sh translation-xliff crates/translation/tests/data/xliff.json
#   scripts/record.sh translation-xliff-lint crates/translation/tests/data/xliff_lint_command.json (lint:xliff outputs)
#   scripts/record.sh translation-catalogue crates/translation/tests/data/catalogue.json
#   scripts/record.sh translation-qt crates/translation/tests/data/qt.json
#   scripts/record.sh string       crates/string/tests/data/{unicode,wordwrap,encodings,preg,builtins,case,inflector,lazy,*_test}.*, crates/string/data/iconv_translit.tsv
#   scripts/record.sh icu-transliterator crates/icu-transliterator/tests/data/oracle.json (ext-intl's Transliterator on the oracle's ICU 72.1)
#   scripts/record.sh emoji        crates/emoji/data/*.tsv (symfony/emoji's maps) and crates/emoji/tests/data/oracle.json (EmojiTransliterator on ICU 72.1)
#   scripts/record.sh css-selector crates/css-selector/tests/data/php.json
#   scripts/record.sh options-resolver crates/options-resolver/tests/data/*.json
#   scripts/record.sh finder       crates/finder/tests/data/{providers,php}.json
#   scripts/record.sh http-foundation crates/http-foundation/tests/data/{bags,header_utils,cookie,header_bags,server_bag,ip_utils,accept_header}.json
#   scripts/record.sh http-foundation-files crates/http-foundation/tests/data/files.json (UploadedFile, FileBag)
#   scripts/record.sh http-foundation-request crates/http-foundation/tests/data/request{,_object}.json (Request)
#   scripts/record.sh http-foundation-response crates/http-foundation/tests/data/response{,_object}.json (Response)
#   scripts/record.sh http-foundation-streamed-response crates/http-foundation/tests/data/streamed_response.json (StreamedResponse)
#   scripts/record.sh http-foundation-event-stream crates/http-foundation/tests/data/event_stream.json (EventStreamResponse, ServerEvent)
#   scripts/record.sh http-foundation-streamed-json crates/http-foundation/tests/data/streamed_json.json (StreamedJsonResponse)
#   scripts/record.sh http-foundation-binary-file crates/http-foundation/tests/data/binary_file.json (BinaryFileResponse)
#   scripts/record.sh http-foundation-request-matchers crates/http-foundation/tests/data/request_matchers.json (RequestMatcher, ChainRequestMatcher)
#   scripts/record.sh http-foundation-session crates/http-foundation/tests/data/session.json (Session, bags, mock storages)
#   scripts/record.sh http-foundation-session-handlers crates/http-foundation/tests/data/session_handlers.json (Strict, Marshalling, Migrating handlers)
#   scripts/record.sh http-foundation-native-session crates/http-foundation/tests/data/native_session.json (PHP's session extension, NativeSessionStorage, PhpBridgeSessionStorage)
#   scripts/record.sh http-foundation-request-session crates/http-foundation/tests/data/request_session.json (Request's and RequestStack's session methods)
#   scripts/record.sh http-foundation-json-redirect crates/http-foundation/tests/data/json_redirect.json (JsonResponse, RedirectResponse)
#   scripts/record.sh http-kernel-lifecycle crates/http-kernel/tests/data/lifecycle.json (HttpKernel)
#   scripts/record.sh http-kernel-http-cache-methods crates/http-kernel/tests/data/http_cache_methods.json (a subclass of HttpCache)
#   scripts/record.sh http-kernel-router-listener crates/http-kernel/tests/data/router_listener.json (RouterListener)
#   scripts/record.sh http-kernel-argument-resolver crates/http-kernel/tests/data/argument_resolver.json (ArgumentResolver)
#   scripts/record.sh http-kernel-controller-resolver crates/http-kernel/tests/data/controller_resolver.json (ControllerResolver)
#   scripts/record.sh http-kernel-container-controller-resolver crates/http-kernel/tests/data/container_controller_resolver.json (ContainerControllerResolver)
#   scripts/record.sh http-kernel-response-listener crates/http-kernel/tests/data/response_listener.json (ResponseListener)
#   scripts/record.sh http-kernel-events crates/http-kernel/tests/data/event_object.json (the kernel events by method name)
#   scripts/record.sh http-kernel-flatten-exception crates/http-kernel/tests/data/flatten_exception.json (FlattenException by method name)
#   scripts/record.sh security-application-authenticator crates/security-http/tests/data/application_authenticator.json (an authenticator, a token, an exception and a response of an application)
#   scripts/record.sh security-events crates/security-http/tests/data/event_object.json (the security events and the passport by method name)
#   scripts/record.sh twig-template-wrapper crates/twig-bridge/tests/data/template_wrapper.json (the methods of a loaded template)
#   scripts/record.sh http-kernel-object-controllers crates/http-kernel/tests/data/object_controllers.json
#   scripts/record.sh expression-language-properties crates/expression-language/tests/data/properties.json
#   scripts/record.sh property-path-object crates/property-access/tests/data/property_path_object.json
#   scripts/record.sh twig-php-extension crates/twig-bridge/tests/data/php_extension.json (templates that call an application's own extension class)
#   scripts/record.sh form-request-handlers crates/form/tests/data/request_handlers.json (an application's request handler for forms, and form types that no extension knows)
#   scripts/record.sh form-objects crates/form/tests/data/objects.json (an application's form types, extensions, transformers, mappers and subscribers)
#   scripts/record.sh form-error-iterator crates/form/tests/data/error_iterator.json (the methods of FormErrorIterator by name)
#   scripts/record.sh twig-loader-objects crates/twig-bridge/tests/data/loader_objects.json (an application's template loader, a chain of loaders)
#   scripts/record.sh serializer-objects crates/serializer/tests/data/objects.json (an application's normalizers and encoders)
#   scripts/record.sh web-link-objects crates/web-link/tests/data/objects.json (the methods of the links and of their provider)
#   scripts/record.sh validator-violation-objects crates/validator/tests/data/violation_objects.json (the methods of a violation and of a list of violations)
#   scripts/record.sh serializer-exception-objects crates/serializer/tests/data/exception_objects.json (the exceptions that PHP code makes, throws and collects)
#   scripts/record.sh serializer-mapping-objects crates/serializer/tests/data/mapping_objects.json (an application's mapping loader and metadata factory)
#   scripts/record.sh type-info-by-name crates/type-info/tests/data/by_name.json (the methods of the types)
#   scripts/record.sh asset-objects crates/asset/tests/data/objects.json (an application's packages, version strategies and contexts)
#   scripts/record.sh http-kernel-expression-functions crates/http-kernel/tests/data/expression_functions.json (an application's expression functions)
#   scripts/record.sh http-kernel-thrown crates/http-kernel/tests/data/thrown.json (an application's exceptions)
#   scripts/record.sh runtime-fpm  crates/http-foundation/tests/data/sapi.json (PHP-FPM: superglobals, header() and output; oracle/fpm.Dockerfile)
#   scripts/record.sh http-kernel-welcome crates/http-kernel/resources/welcome.html (RouterListener's welcome page)
#   scripts/record.sh mime-fileinfo-text crates/mime/tests/data/fileinfo_text.tsv (finfo on short texts)
#   scripts/record.sh mime-fileinfo crates/mime/tests/data/fileinfo.json (FileinfoMimeTypeGuesser, needs upstream/)
#   scripts/record.sh mime-quoted-printable crates/mime/tests/data/quoted_printable_encode.json (quoted_printable_encode())
#   scripts/record.sh mime-phrase crates/mime/tests/data/phrase.json (AbstractHeader::PHRASE_PATTERN)
#   scripts/record.sh mime-serialize crates/mime/tests/data/serialize.json (serialize() of parts and messages)
#   scripts/record.sh mime-strip-tags crates/mime/tests/data/strip_tags.json (strip_tags())
#   scripts/record.sh workflow-dumpers crates/workflow/tests/data/dumpers.json (needs upstream/; the assertions of the dumper tests)
#   scripts/record.sh expression-language crates/expression-language/tests/data/php.json (needs upstream/)
#   scripts/record.sh expression-language-serialized crates/expression-language/tests/data/serialized.json (needs upstream/; SerializedParsedExpression::getNodes())
#   scripts/record.sh expression-language-constants crates/expression-language/tests/data/constants.json (needs upstream/; ConstantFunctionProvider)
#   scripts/record.sh password-hasher crates/password-hasher/tests/data/php.json (needs upstream/; verifies tests/data/rust_hashes.json)
#   scripts/record.sh http-foundation-releases oracle/out/{ip,header}_utils_<tag>.json (earlier releases, advisory checks)
#   scripts/record.sh di-parameter-bag crates/dependency-injection/tests/data/parameter_bag.json (ParameterBag)
#   scripts/record.sh serializer-csv crates/serializer/tests/data/csv.json (fgetcsv() and fputcsv() with an empty escape)
#   scripts/record.sh serializer-mime crates/serializer/tests/data/mime.json (MimeMessageNormalizer on symfony/mime values)
#   scripts/record.sh serializer-fixtures crates/serializer/tests/data/fixtures.json (the test classes as PHP reflects them, plain method bodies as statements)
#   scripts/record.sh serializer-depth crates/serializer/tests/data/depth.json (needs upstream/; deserialize() and serialize() of deeply nested objects, in JSON and XML, on each side of the decoders' limits; arrays that the program made, as CSV)
#   scripts/record.sh scheduler-cron crates/scheduler/tests/data/cron.json (needs upstream/; next run dates of dragonmantank/cron-expression, as symfony/scheduler's CronExpressionTrigger asks for them)
#   scripts/record.sh json-schema-fixtures crates/json-schema/tests/data/fixtures.json (how PHP reflects symfony/json-schema's test classes)
#   scripts/record.sh json-streamer-fixtures crates/json-streamer/tests/data/fixtures.json (symfony/json-streamer's test classes, same recorder as serializer-fixtures)
#   scripts/record.sh json-streamer-generated crates/json-streamer/tests/data/generated.json (stream reader files that the tests only require)
#   scripts/record.sh object-mapper-fixtures crates/object-mapper/tests/data/fixtures.json (symfony/object-mapper's test classes as PHP reflects them, attribute objects with their private properties)
#   scripts/record.sh di-env-var-processor crates/dependency-injection/tests/data/env_var_processor.json (EnvVarProcessor)
#   scripts/record.sh di-dumpers   crates/dependency-injection/tests/data/dumpers.json (XmlDumper, YamlDumper, GraphvizDumper; needs upstream/)
#   scripts/record.sh di-yaml-windows-file crates/dependency-injection/tests/data/yaml_windows_file.yml
#   scripts/record.sh twig-trial   spikes/twig-trial/demo/tests/data/php.json (Twig trial; not in "all")
#   scripts/record.sh di-trial     spikes/di-trial/demo/data/container.xml (the demo's compiled container), demo/tests/data/php_classes.json
#   scripts/record.sh all
#
# The oracle loads the pinned packages from ../symfony-demo/vendor
# (verify with scripts/fetch-upstream.sh --verify ../symfony-demo/vendor).
# After recording, `git diff` shows whether PHP's answers changed.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
export MSYS_NO_PATHCONV=1

# The oracle mounts the moved packages from upstream/ (oracle/compose.yaml):
# refuse to record from a checkout that is not at its pinned commit.
check_moved_pins() {
    local moved package commit head
    moved=$(sed -n 's/^# moved: \(.*\) (.*$/\1/p' parity/packages.tsv)
    for package in $moved; do
        commit=$(awk -F'\t' -v p="$package" '$1 == p { print $3 }' parity/packages.tsv)
        head=$(git -C "upstream/$package" rev-parse HEAD 2>/dev/null || echo missing)
        if [[ "$head" != "$commit" ]]; then
            echo "upstream/$package is at $head, pinned at $commit: run scripts/fetch-upstream.sh $package" >&2
            exit 1
        fi
    done
}

oracle() { check_moved_pins; docker compose -f oracle/compose.yaml run --rm -T php "$@"; }

routing() {
    local out=crates/routing/tests/data/matcher.json tmp
    mkdir -p oracle/out
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/routing_matcher.php > "$tmp"
    local count
    count=$(python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))))' "$tmp")
    if [[ "$count" != 90 ]]; then
        echo "expected 90 routing cases, got $count" >&2; rm -f "$tmp"; exit 1
    fi
    mv "$tmp" "$out"
    echo "$count Symfony Routing cases written to $out"
}

routing_route() {
    local out=crates/routing/tests/data/route.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/routing_route.php > "$tmp"
    mv "$tmp" "$out"
    echo "Route, RouteCompiler and RouteCollection answers written to $out"
}

routing_request_context() {
    local out=crates/routing/tests/data/request_context.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/routing_request_context.php > "$tmp"
    mv "$tmp" "$out"
    echo "RequestContext answers written to $out"
}

routing_from_request() {
    local out=crates/routing/tests/data/from_request.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/routing_from_request.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["cases"]), "recorded requests,", len(d["edges"]), "edge requests")' "$tmp"
    mv "$tmp" "$out"
    echo "fromRequest() and matchRequest() answers written to $out"
}

routing_url_generator() {
    local out=crates/routing/tests/data/url_generator.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/routing_url_generator.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["generate"]), "generate() calls,", len(d["relative"]), "getRelativePath() calls")' "$tmp"
    mv "$tmp" "$out"
    echo "UrlGenerator answers written to $out"
}

routing_url_matcher() {
    local out=crates/routing/tests/data/url_matcher.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/routing_url_matcher.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d), "collections,", sum(len(c[1]) for c in d), "requests")' "$tmp"
    mv "$tmp" "$out"
    echo "UrlMatcher answers written to $out"
}

routing_compiled_url_generator() {
    local out=crates/routing/tests/data/compiled_url_generator.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/routing_compiled_url_generator.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "dumped collections")' "$tmp"
    mv "$tmp" "$out"
    echo "CompiledUrlGenerator answers written to $out"
}

routing_compiled_url_matcher() {
    local out=crates/routing/tests/data/compiled_url_matcher.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/routing_compiled_url_matcher.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "compiled collections")' "$tmp"
    mv "$tmp" "$out"
    echo "CompiledUrlMatcher answers written to $out"
}

routing_attribute_fixtures() {
    local out=crates/routing/tests/data/attribute_fixtures.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/routing_attribute_fixtures.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "classes")' "$tmp"
    mv "$tmp" "$out"
    echo "routing attribute fixture reflection written to $out"
}

doctrine_bridge_fixtures() {
    local out=${1:-crates/doctrine-bridge/tests/data/fixtures.json} dir=${2:-Fixtures} tmp
    local package=${3:-symfony/doctrine-bridge} namespace=${4:-Symfony\\Bridge\\Doctrine\\Tests}
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work -e FIXTURES_DIR="$dir" \
        -e FIXTURES_PACKAGE="$package" -e FIXTURES_NAMESPACE="$namespace" php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/doctrine_bridge_fixtures.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))["classes"]), "classes")' "$tmp"
    mv "$tmp" "$out"
    echo "$package fixture reflection written to $out"
}

routing_find_class() {
    local out=crates/routing/tests/data/find_class.tsv tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/routing_find_class.php > "$tmp"
    wc -l < "$tmp"
    mv "$tmp" "$out"
    echo "findClass() results written to $out"
}

multipart() { python oracle/recorders/multipart.py; }

request_vars() { python oracle/recorders/request_vars.py; }

second_app_w1() {
    [[ -d oracle/out/apps/easyadmin-demo/vendor ]] || scripts/second-app.sh install
    # the recorder calls scripts/second-app.sh with this same bash
    SECOND_APP_BASH=$(cygpath -w "$BASH" 2>/dev/null || printf '%s' "$BASH") \
        python oracle/recorders/second_app_w1.py
}

converter_fixture() { python oracle/recorders/converter_fixture.py; }

di_trial() {
    local out=spikes/di-trial/demo/data/container.xml tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    # /demo is read-only; the php-kernel service puts a tmpfs on /demo/var
    # for the kernel's cache.
    check_moved_pins
    docker compose -f oracle/compose.yaml run --rm -T php-kernel \
        oracle/recorders/di_container.php > "$tmp"
    mv "$tmp" "$out"
    echo "$(grep -c '<service ' "$out") service definitions written to $out"
    out=spikes/di-trial/demo/tests/data/php_classes.json
    mkdir -p "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    check_moved_pins
    docker compose -f oracle/compose.yaml run --rm -T php-kernel \
        oracle/recorders/di_container.php classes > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "public service types written to $out"
}

event_dispatcher() {
    local out=crates/event-dispatcher/tests/data/edges.txt tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/event_dispatcher_edges.php > "$tmp"
    mv "$tmp" "$out"
    echo "$(wc -l < "$out") EventDispatcher lines written to $out"
}

event_dispatcher_di() {
    local out=crates/event-dispatcher/tests/data/di_passes.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/event_dispatcher_di.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "RegisterListenersPass vectors written to $out"
}

# The contracts' test server: `php -S` on upstream's index.php, on the
# plain PHP image (it loads no other package).
http_client_test_server() {
    local out=crates/http-client-contracts/tests/data/test_server.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/http_client_test_server.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["answers"]), "answers,", len(d["status_lines"]), "status lines")' "$tmp"
    mv "$tmp" "$out"
    echo "Test server answers written to $out"
}

# DOMXPath::evaluate() on HTML documents, on the plain PHP image (it
# loads no package).
dom_xpath() {
    local out=crates/dom-xpath/tests/data/xpath.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/dom_xpath.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "DOMXPath answers written to $out"
}

# Crawler::parseHtml5() on the plain PHP image (it loads Crawler.php
# only).
dom_crawler_charsets() {
    local out=crates/dom-crawler/tests/data/charsets.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/dom_crawler_charsets.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "charsets")' "$tmp"
    mv "$tmp" "$out"
    echo "Charsets written to $out"
}

dom_crawler_html5() {
    local out=crates/dom-crawler/tests/data/html5.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/dom_crawler_html5.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "documents")' "$tmp"
    mv "$tmp" "$out"
    echo "HTML5 trees written to $out"
}

dom_crawler_encodings() {
    local out=crates/dom-crawler/tests/data/encodings.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/dom_crawler_encodings.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "documents")' "$tmp"
    mv "$tmp" "$out"
    echo "Encodings written to $out"
}

php_html5() {
    local out=crates/php-html5/tests/data/trees.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/php_html5.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "Dom\\HTMLDocument trees written to $out"
}

http_client_native_wrapper() {
    local out=crates/http-client/tests/data/native_wrapper.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/http_client_native_wrapper.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "http:// stream wrapper vectors written to $out"
}

tls_trust() {
    local out=crates/mailer/tests/data/tls_trust.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm --add-host server.test:127.0.0.1 -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        sh -c '(apt-get update && apt-get install -y libldap2-dev && docker-php-ext-install ldap) > /tmp/log 2>&1 || cat /tmp/log >&2
               php oracle/recorders/tls_trust.php' > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "TLS trust vectors written to $out"
}

http_client_plain_fopen() {
    local out=crates/http-client/tests/data/plain_fopen.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/http_client_plain_fopen.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "plain fopen() http:// vectors written to $out"
}

http_client_filter_ip() {
    local out=crates/http-client/tests/data/filter_ip.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/http_client_filter_ip.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "filter_var IP vectors written to $out"
}

http_client_user_stream() {
    local out=crates/http-client/tests/data/user_stream.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/http_client_user_stream.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "user stream wrapper vectors written to $out"
}

webhook_fixtures() {
    local package name dir out tmp version
    mkdir -p oracle/out
    for package in $(awk -F'\t' '$1 ~ /^symfony\/.*-(mailer|notifier)$/ { print $1 }' parity/packages.tsv); do
        name=${package#symfony/}
        [[ -d crates/$name ]] || continue
        # Tests/Webhook/Fixtures, or one Fixtures dir per API version
        # (Tests/Webhook/v1/Fixtures -> webhook_fixtures_v1.json).
        for dir in upstream/$package/Tests/Webhook/Fixtures upstream/$package/Tests/Webhook/*/Fixtures; do
            [[ -d $dir ]] || continue
            version=${dir%/Fixtures}
            version=${version##*/}
            if [[ $version == Webhook ]]; then
                out=crates/$name/tests/data/webhook_fixtures.json
            else
                out=crates/$name/tests/data/webhook_fixtures_$version.json
            fi
            mkdir -p "$(dirname "$out")"
            tmp=$(mktemp -p oracle/out)
            oracle oracle/recorders/webhook_fixtures.php "$dir" > "$tmp"
            python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
            mv "$tmp" "$out"
            echo "$package webhook fixtures written to $out"
        done
    done
}

json_path_crawls() {
    local out=crates/json-path/tests/data/crawls.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle -d memory_limit=4G oracle/recorders/json_path_crawler.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "json-path crawls written to $out"
}

tui_char_classes() {
    local out=crates/tui/tests/data/char_classes.tsv tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/tui_char_classes.php > "$tmp"
    mv "$tmp" "$out"
    python scripts/gen-tui-tables.py
    echo "tui char classes written to $out"
}

tui_screen_buffer() {
    local out=crates/tui/tests/data/screen_buffer.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/tui_screen_buffer.php > "$tmp"
    python -c "import json,sys; json.load(open(sys.argv[1]))" "$tmp"
    mv "$tmp" "$out"
    echo "tui screen buffer vectors written to $out"
}

tui_cell_buffer() {
    local out=crates/tui/tests/data/cell_buffer.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/tui_cell_buffer.php > "$tmp"
    python -c "import json,sys; json.load(open(sys.argv[1]))" "$tmp"
    mv "$tmp" "$out"
    echo "tui cell buffer vectors written to $out"
}

tui_key_parser() {
    local out=crates/tui/tests/data/key_parser.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/tui_key_parser.php > "$tmp"
    python -c "import json,sys; json.load(open(sys.argv[1]))" "$tmp"
    mv "$tmp" "$out"
    echo "tui key parser vectors written to $out"
}

var_exporter() {
    local out=crates/var-exporter/tests/data/export.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/var_exporter.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "VarExporter vectors written to $out"
}

var_exporter_objects() {
    local out=crates/var-exporter/tests/data/objects.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/var_exporter_objects.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "VarExporter object vectors written to $out"
}

browser_kit_cookie_dates() {
    local out=crates/browser-kit/tests/data/cookie_dates.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/browser_kit_cookie_dates.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "BrowserKit cookie date vectors written to $out"
}

error_handler_html_renderer() {
    local out=crates/error-handler/tests/data/html_renderer.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/error_handler_html_renderer.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "HtmlErrorRenderer vectors written to $out"
}

property_info_fixtures() {
    local out=crates/property-info/tests/data/fixtures.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/property_info_fixtures.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "property-info fixture reflection written to $out"
}

type_info_fixtures() {
    local out=crates/type-info/tests/data/fixtures.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/type_info_fixtures.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "type-info fixture reflection written to $out"
}

validator_fixtures() {
    local out=crates/validator/tests/data/fixtures.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_fixtures.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "validator fixture reflection written to $out"
}

validator_filter_domain() {
    local out=crates/validator/tests/data/filter_domain.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_filter_domain.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "filter_var() FILTER_VALIDATE_DOMAIN answers written to $out"
}

validator_filter_ip() {
    local out=crates/validator/tests/data/filter_ip.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_filter_ip.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "filter_var() FILTER_VALIDATE_IP answers written to $out"
}

validator_filter_mac() {
    local out=crates/validator/tests/data/filter_mac.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_filter_mac.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "filter_var() FILTER_VALIDATE_MAC answers written to $out"
}

validator_getimagesize() {
    local out=crates/validator/tests/data/getimagesize.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_getimagesize.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "getimagesize() answers written to $out"
}

validator_mb_detect_encoding() {
    local out=crates/validator/tests/data/mb_detect_encoding.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_mb_detect_encoding.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "mb_detect_encoding() answers written to $out"
}

validator_serialize() {
    local out=crates/validator/tests/data/serialize.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_serialize.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "serialize() strings written to $out"
}

validator_spoofchecker() {
    local out=crates/validator/tests/data/spoofchecker.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_spoofchecker.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Spoofchecker answers written to $out"
}

validator_strip_whitespace() {
    local out=crates/validator/tests/data/strip_whitespace.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_strip_whitespace.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "php_strip_whitespace() answers written to $out"
}

validator_word_parts() {
    local out=crates/validator/tests/data/word_parts.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker compose -f oracle/compose.yaml run --rm -T php-icu78 oracle/recorders/validator_word_parts.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "IntlBreakIterator word parts written to $out"
}

asset_mapper() {
    local out=crates/asset-mapper/tests/data/providers.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_providers.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "AssetMapper providers written to $out"
}

asset_mapper_renderer() {
    local out=crates/asset-mapper/tests/data/renderer.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_renderer.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "AssetMapper renderer output written to $out"
}

asset_mapper_downloader() {
    local out=crates/asset-mapper/tests/data/downloader.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_downloader.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "RemotePackageDownloader installed.php written to $out"
}

asset_mapper_serialized() {
    local out=crates/asset-mapper/tests/data/serialized_assets.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_serialized.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "MappedAsset serialize() output written to $out"
}

asset_mapper_npm_constraints() {
    local out=crates/asset-mapper/tests/data/npm_constraints.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_npm_constraints.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "convertNpmConstraint() results written to $out"
}

asset_mapper_version_problems() {
    local out=crates/asset-mapper/tests/data/version_problems.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_version_problems.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "importmap:require/update version problems written to $out"
}

asset_mapper_commands() {
    local out=crates/asset-mapper/tests/data/commands.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_commands.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "AssetMapper command output written to $out"
}

asset_mapper_import_map_install() {
    local out=crates/asset-mapper/tests/data/import_map_install.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_import_map_install.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "importmap:install output written to $out"
}

asset_mapper_dev_server() {
    local out=crates/asset-mapper/tests/data/dev_server.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_dev_server.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "AssetMapperDevServerSubscriber results written to $out"
}

asset_mapper_compile_debug() {
    local out=crates/asset-mapper/tests/data/compile_debug.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_mapper_compile_debug.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "asset-map:compile and debug:asset-map output written to $out"
}

stopwatch() {
    local out=crates/stopwatch/tests/data/php.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/stopwatch.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Stopwatch vectors written to $out"
}



http_foundation_request() {
    local out=crates/http-foundation/tests/data/request.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_request.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["cases"]), "Request cases")' "$tmp"
    mv "$tmp" "$out"
    echo "Request vectors written to $out"
    out=crates/http-foundation/tests/data/request_object.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_request_object.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Request as an object written to $out"
}


http_foundation_response() {
    local out=crates/http-foundation/tests/data/response.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_response.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "Response scripts,", len(d["close"]), "closeOutputBuffers() calls,", len(d["protocols"]), "protocol pairs")' "$tmp"
    mv "$tmp" "$out"
    echo "Response vectors written to $out"
    out=crates/http-foundation/tests/data/response_object.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_response_object.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Response as an object written to $out"
}

http_foundation_streamed_response() {
    local out=crates/http-foundation/tests/data/streamed_response.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_streamed_response.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "StreamedResponse scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "StreamedResponse vectors written to $out"
}

http_foundation_event_stream() {
    local out=crates/http-foundation/tests/data/event_stream.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_event_stream.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "EventStreamResponse scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "EventStreamResponse vectors written to $out"
}

http_foundation_streamed_json() {
    local out=crates/http-foundation/tests/data/streamed_json.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_streamed_json.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "StreamedJsonResponse scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "StreamedJsonResponse vectors written to $out"
}

http_foundation_binary_file() {
    local out=crates/http-foundation/tests/data/binary_file.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_binary_file.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "BinaryFileResponse scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "BinaryFileResponse vectors written to $out"
}

http_foundation_request_matchers() {
    local out=crates/http-foundation/tests/data/request_matchers.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_request_matchers.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "RequestMatcher scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "RequestMatcher vectors written to $out"
}

http_foundation_native_session() {
    local out=crates/http-foundation/tests/data/native_session.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_native_session.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scenarios"]), "native session scenarios")' "$tmp"
    mv "$tmp" "$out"
    echo "Native session vectors written to $out"
}

http_foundation_session_handlers() {
    local out=crates/http-foundation/tests/data/session_handlers.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_session_handlers.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "session handler scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "Session handler vectors written to $out"
}

http_foundation_session() {
    local out=crates/http-foundation/tests/data/session.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_session.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "Session scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "Session vectors written to $out"
}

http_foundation_request_session() {
    local out=crates/http-foundation/tests/data/request_session.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_request_session.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "Request session scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "Request session vectors written to $out"
}

http_foundation_json_redirect() {
    local out=crates/http-foundation/tests/data/json_redirect.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_json_redirect.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["json"]), "JsonResponse scripts,", len(d["callbacks"]), "callback names,", len(d["redirect"]), "RedirectResponse cases")' "$tmp"
    mv "$tmp" "$out"
    echo "JsonResponse and RedirectResponse vectors written to $out"
}

http_kernel_lifecycle() {
    local out=crates/http-kernel/tests/data/lifecycle.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_lifecycle.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "HttpKernel scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "HttpKernel vectors written to $out"
}

http_kernel_http_cache_methods() {
    local out=crates/http-kernel/tests/data/http_cache_methods.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_http_cache_methods.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d), "HttpCache subclasses")' "$tmp"
    mv "$tmp" "$out"
    echo "HttpCache method vectors written to $out"
}

http_kernel_router_listener() {
    local out=crates/http-kernel/tests/data/router_listener.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_router_listener.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "RouterListener scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "RouterListener vectors written to $out"
}

http_kernel_response_listener() {
    local out=crates/http-kernel/tests/data/response_listener.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_response_listener.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "ResponseListener scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "ResponseListener vectors written to $out"
}

http_kernel_flatten_exception() {
    local out=crates/http-kernel/tests/data/flatten_exception.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_flatten_exception.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "FlattenException as an object written to $out"
}

security_events() {
    local out=crates/security-http/tests/data/event_object.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/security_event_object.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Security events as objects written to $out"
}

security_application_authenticator() {
    local out=crates/security-http/tests/data/application_authenticator.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/security_application_authenticator.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "The authenticator of an application written to $out"
}

http_kernel_events() {
    local out=crates/http-kernel/tests/data/event_object.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_event_object.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Kernel events as objects written to $out"
}

form_request_handlers() {
    local out=crates/form/tests/data/request_handlers.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/form_request_handlers.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Request handlers of an application written to $out"
}

form_objects() {
    local out=crates/form/tests/data/objects.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/form_objects.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Form types of an application written to $out"
}

form_error_iterator() {
    local out=crates/form/tests/data/error_iterator.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/form_error_iterator.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Calls of FormErrorIterator written to $out"
}

type_info_by_name() {
    local out=crates/type-info/tests/data/by_name.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/type_info_by_name.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "The methods of the types written to $out"
}

web_link_objects() {
    local out=crates/web-link/tests/data/objects.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/web_link_objects.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "The methods of the links written to $out"
}

validator_violation_objects() {
    local out=crates/validator/tests/data/violation_objects.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/validator_violation_objects.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "The methods of the violations written to $out"
}

serializer_exception_objects() {
    local out=crates/serializer/tests/data/exception_objects.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/serializer_exception_objects.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "The exceptions that PHP code makes written to $out"
}

serializer_mapping_objects() {
    local out=crates/serializer/tests/data/mapping_objects.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/serializer_mapping_objects.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "The mapping classes of an application written to $out"
}

serializer_objects() {
    local out=crates/serializer/tests/data/objects.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/serializer_objects.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Normalizers and encoders of an application written to $out"
}

twig_loader_objects() {
    local out=crates/twig-bridge/tests/data/loader_objects.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/twig_loader_objects.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Template loaders of an application written to $out"
}

asset_objects() {
    local out=crates/asset/tests/data/objects.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/asset_objects.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Asset objects of an application written to $out"
}

http_kernel_expression_functions() {
    local out=crates/http-kernel/tests/data/expression_functions.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_expression_functions.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Expression functions of an application written to $out"
}

http_kernel_thrown() {
    local out=crates/http-kernel/tests/data/thrown.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_thrown.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Exceptions of an application written to $out"
}

twig_template_wrapper() {
    local out=crates/twig-bridge/tests/data/template_wrapper.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/twig_template_wrapper.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Methods of a loaded template written to $out"
}

http_kernel_object_controllers() {
    local out=crates/http-kernel/tests/data/object_controllers.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_object_controllers.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Controllers that are objects of an application written to $out"
}

expression_language_properties() {
    local out=crates/expression-language/tests/data/properties.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/expression_language_properties.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Properties that expressions read written to $out"
}

property_path_object() {
    local out=crates/property-access/tests/data/property_path_object.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/property_path_object.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Methods of a property path written to $out"
}

own_router() {
    local out=crates/framework-bundle/tests/data/own_router.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/own_router.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "The router of an application written to $out"
}

twig_php_extension() {
    local out=crates/twig-bridge/tests/data/php_extension.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/twig_php_extension.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Templates with an own extension written to $out"
}

runtime_fpm() {
    local out=crates/http-foundation/tests/data/sapi.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker compose -f oracle/compose.yaml run --rm -T php-fpm oracle/recorders/runtime_fpm.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["requests"]), "requests,", len(d["scripts"]), "output scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "PHP-FPM vectors written to $out"
}

http_kernel_argument_resolver() {
    local out=crates/http-kernel/tests/data/argument_resolver.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_argument_resolver.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "ArgumentResolver scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "ArgumentResolver vectors written to $out"
}

http_kernel_controller_resolver() {
    local out=crates/http-kernel/tests/data/controller_resolver.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_controller_resolver.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "ControllerResolver scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "ControllerResolver vectors written to $out"
}

http_kernel_container_controller_resolver() {
    local out=crates/http-kernel/tests/data/container_controller_resolver.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    check_moved_pins
    docker compose -f oracle/compose.yaml run --rm -T -e CR_MODE=container php         oracle/recorders/http_kernel_controller_resolver.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["scripts"]), "ContainerControllerResolver scripts")' "$tmp"
    mv "$tmp" "$out"
    echo "ContainerControllerResolver vectors written to $out"
}

http_kernel_welcome() {
    local out=crates/http-kernel/resources/welcome.html tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_welcome.php > "$tmp"
    mv "$tmp" "$out"
    echo "Welcome page written to $out"
}

yaml_unreadable() {
    local out=crates/yaml/tests/data/unreadable_file.json tmp
    mkdir -p oracle/out
    tmp=$(mktemp -p oracle/out)
    # PHP's root process can read chmod(0200) files. This case must run
    # without that privilege; repository mounts remain read-only.
    docker compose -f oracle/compose.yaml run --rm -T --user 1000:1000 \
        --env USER=check php oracle/recorders/yaml_unreadable.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["unreadable"][0] == "throws"; assert d["readable"] == d["restored"]' "$tmp"
    mv "$tmp" "$out"
    echo "Unprivileged Parser::parseFile() answers written to $out"
}

intl_data() {
    local out=crates/intl/Resources/data tmp
    mkdir -p oracle/out
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/intl_data.php /work/upstream/symfony/intl/Resources/data > "$tmp"
    python - "$tmp" "$out" <<'PY'
import json, os, shutil, sys
data = json.load(open(sys.argv[1], encoding='utf-8'))
out = sys.argv[2]
for kind in {key.split('/')[0] for key in data}:
    shutil.rmtree(os.path.join(out, kind), ignore_errors=True)
for key, bundle in data.items():
    path = os.path.join(out, key + '.json')
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(bundle, f, ensure_ascii=False, indent=1)
        f.write('\n')
for name in ('version.txt', 'git-info.txt'):
    shutil.copyfile(os.path.join('upstream/symfony/intl/Resources/data', name), os.path.join(out, name))
print(len(data), 'bundles written to', out)
PY
    rm -f "$tmp"
}

intl() {
    local out=crates/intl/tests/data/intl.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    check_moved_pins
    docker compose -f oracle/compose.yaml run --rm -T php-icu78 oracle/recorders/intl.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print("ICU", d["icu"] + ",", len(d["calls"]), "calls")' "$tmp"
    mv "$tmp" "$out"
    echo "written to $out"
}

yaml() {
    local name out tmp
    mkdir -p oracle/out crates/yaml/tests/data
    for name in escaping timestamps; do
        out=crates/yaml/tests/data/$name.json
        tmp=$(mktemp -p oracle/out)
        oracle "oracle/recorders/yaml_$name.php" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
        mv "$tmp" "$out"
        echo "Yaml $name vectors written to $out"
    done
    out=crates/yaml/tests/data/lint_command.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/yaml_lint.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "Yaml lint:yaml outputs written to $out"
    for class in InlineTest; do
        name=$(echo "$class" | sed 's/Test$//' | tr '[:upper:]' '[:lower:]')
        out=crates/yaml/tests/data/${name}_test.json
        tmp=$(mktemp -p oracle/out)
        oracle oracle/recorders/yaml_test_providers.php "$class" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
        mv "$tmp" "$out"
        echo "Yaml $class providers written to $out"
    done
    # YamlTestSuiteTest needs the suite: scripts/fetch-upstream.sh
    for class in ParserTest DumperTest YamlTest YamlTestSuiteTest; do
        name=$(echo "$class" | sed -E 's/([a-z])([A-Z])/\1_\2/g' | tr '[:upper:]' '[:lower:]')
        out=crates/yaml/tests/data/${name}.json
        tmp=$(mktemp -p oracle/out)
        oracle oracle/recorders/yaml_test_calls.php "$class" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
        mv "$tmp" "$out"
        echo "Yaml $class calls written to $out"
    done
    yaml_unreadable
}

dotenv() {
    local out tmp
    mkdir -p oracle/out crates/dotenv/tests/data
    out=crates/dotenv/tests/data/dotenv_test.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/test_providers.php symfony/dotenv DotenvTest > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Dotenv DotenvTest providers written to $out"
    out=crates/dotenv/tests/data/parse.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/dotenv_parse.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Dotenv parse vectors written to $out"
    out=crates/dotenv/tests/data/commands.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/dotenv_commands.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "Dotenv command outputs written to $out"
}

config() {
    local out=crates/config/tests/data/definition.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/config_definition.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Config Definition vectors written to $out"
    out=crates/config/tests/data/builder.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/config_builder.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Config Builder vectors written to $out"
    out=crates/config/tests/data/dumpers.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/config_dumpers.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "Config dumper vectors written to $out"
    config_xml_utils
    config_loaders
    config_definition_loader
}

config_loaders() {
    local out=crates/config/tests/data/loaders.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/config_loaders.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "Config loader and resource vectors written to $out"
}

config_definition_loader() {
    local out=crates/config/tests/data/definition_loader.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/config_definition_loader.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "Config definition loader vectors written to $out"
}

config_xml_utils() {
    local out=crates/config/tests/data/xml_utils.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/config_xml_utils.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "Config XmlUtils vectors written to $out"
}

translation_xliff() {
    local out=crates/translation/tests/data/xliff.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/translation_xliff.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))["cases"]), "load() cases")' "$tmp"
    mv "$tmp" "$out"
    echo "Translation XLIFF vectors written to $out"
}

translation_xliff_lint() {
    local out=crates/translation/tests/data/xliff_lint_command.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/translation_xliff_lint.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))["cases"]), "lint:xliff runs")' "$tmp"
    mv "$tmp" "$out"
    echo "lint:xliff outputs written to $out"
}

config_cache() {
    local out=crates/config/tests/data/cache.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/config_cache.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["write"]), "writes,", len(d["fresh"]), "isFresh() calls,", len(d["filesystem"]), "Filesystem calls")' "$tmp"
    mv "$tmp" "$out"
    echo "Config cache vectors written to $out"
}

translation_catalogue() {
    local out=crates/translation/tests/data/catalogue.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/translation_catalogue.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))["cases"]), "catalogue cases")' "$tmp"
    mv "$tmp" "$out"
    echo "Translation catalogue vectors written to $out"
    out=crates/translation/tests/data/catalogue_no_intl.json
    tmp=$(mktemp -p oracle/out)
    oracle -n oracle/recorders/translation_catalogue.php --without-intl > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); assert not d["intl"]; print(len(d["cases"]), "catalogue cases without intl")' "$tmp"
    mv "$tmp" "$out"
    echo "Translation catalogue vectors without intl written to $out"
}

translation_qt() {
    local out=crates/translation/tests/data/qt.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/translation_qt.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["cases"]), "load() cases,", len(d["evaluate"]), "evaluate() cases")' "$tmp"
    mv "$tmp" "$out"
    echo "Translation Qt vectors written to $out"
}


icu_transliterator() {
    local out=crates/icu-transliterator/tests/data/oracle.json tmp
    mkdir -p oracle/out
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/icu_transliterator.php > "$tmp"
    python -c 'import json,sys; d = json.load(open(sys.argv[1], encoding="utf-8")); assert d["versions"]["icu"] == "72.1"' "$tmp"
    mv "$tmp" "$out"
    echo "Transliterator cases written to $out"
}

emoji() {
    local out=crates/emoji/tests/data/oracle.json tmp
    mkdir -p oracle/out crates/emoji/data crates/emoji/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle -d memory_limit=-1 oracle/recorders/emoji_data.php > "$tmp"
    python - "$tmp" crates/emoji/data <<'PY'
import os, sys
src, dest = sys.argv[1], sys.argv[2]
for name in os.listdir(dest):
    if name.endswith('.tsv'):
        os.remove(os.path.join(dest, name))
out = None
with open(src, encoding='utf-8', newline='') as f:
    for line in f:
        if line.startswith('== '):
            if out:
                out.close()
            out = open(os.path.join(dest, line[3:].rstrip('\n') + '.tsv'), 'w', encoding='utf-8', newline='')
        else:
            out.write(line)
out.close()
print(len([n for n in os.listdir(dest) if n.endswith('.tsv')]), 'emoji maps written to', dest)
PY
    rm -f "$tmp"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/emoji_transliterator.php > "$tmp"
    python -c 'import json,sys; d = json.load(open(sys.argv[1], encoding="utf-8")); assert d["versions"]["icu"] == "72.1"' "$tmp"
    mv "$tmp" "$out"
    echo "EmojiTransliterator cases written to $out"
}

string() {
    local out tmp name
    mkdir -p oracle/out crates/string/tests/data
    for name in unicode wordwrap encodings preg; do
        out=crates/string/tests/data/$name.json
        tmp=$(mktemp -p oracle/out)
        oracle "oracle/recorders/string_$name.php" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
        mv "$tmp" "$out"
        echo "String $name vectors written to $out"
    done
    out=crates/string/tests/data/builtins.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/string_builtins.php > "$tmp" 2>/dev/null
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "String built-in calls written to $out"
    out=crates/string/data/iconv_translit.tsv
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/string_iconv_translit.php > "$tmp"
    grep -q '^# glibc ' "$tmp"
    mv "$tmp" "$out"
    echo "iconv ASCII//TRANSLIT answers written to $out"
    out=crates/string/tests/data/case.tsv
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/string_case.php > "$tmp"
    grep -q '^# PHP ' "$tmp"
    mv "$tmp" "$out"
    echo "String case mappings written to $out"
    python scripts/gen-string-tables.py
    local class file
    for class in ByteStringTest CodePointStringTest UnicodeStringTest; do
        file=$(printf '%s' "$class" | sed 's/\([a-z]\)\([A-Z]\)/\1_\2/g' | tr 'A-Z' 'a-z')
        out=crates/string/tests/data/$file.json
        tmp=$(mktemp -p oracle/out)
        oracle oracle/recorders/test_providers.php symfony/string "$class" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
        mv "$tmp" "$out"
        echo "String $class providers written to $out"
    done
    for class in EnglishInflectorTest FrenchInflectorTest SpanishInflectorTest; do
        file=$(printf '%s' "$class" | sed 's/\([a-z]\)\([A-Z]\)/\1_\2/g' | tr 'A-Z' 'a-z')
        out=crates/string/tests/data/$file.json
        tmp=$(mktemp -p oracle/out)
        oracle oracle/recorders/test_providers.php symfony/string "Inflector/$class" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
        mv "$tmp" "$out"
        echo "String $class providers written to $out"
    done
    for name in inflector lazy; do
        out=crates/string/tests/data/$name.json
        tmp=$(mktemp -p oracle/out)
        oracle "oracle/recorders/string_$name.php" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
        mv "$tmp" "$out"
        echo "String $name vectors written to $out"
    done
}

console() {
    local out=crates/console/tests/data/strip_tags.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/console_strip_tags.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Console strip_tags vectors written to $out"
    out=crates/console/tests/data/builtins.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/console_builtins.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Console built-in and find() vectors written to $out"
    out=crates/console/tests/data/table_test.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/test_providers.php symfony/console Helper/TableTest > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Console TableTest providers written to $out"
    out=crates/console/tests/data/table_vectors.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/console_table.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "Console Table vectors written to $out"
}

css_selector() {
    local out=crates/css-selector/tests/data/php.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/css_selector.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "CssSelector providers and vectors written to $out"
}

options_resolver() {
    local out tmp
    mkdir -p oracle/out crates/options-resolver/tests/data
    out=crates/options-resolver/tests/data/options_resolver_test.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/test_providers.php symfony/options-resolver OptionsResolverTest > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "OptionsResolver OptionsResolverTest providers written to $out"
    out=crates/options-resolver/tests/data/edges.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/options_resolver_edges.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "OptionsResolver edge cases written to $out"
    out=crates/options-resolver/tests/data/object.json
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/options_resolver_object.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "OptionsResolver as an object written to $out"
}

finder() {
    local name out tmp
    mkdir -p oracle/out crates/finder/tests/data
    for name in providers vectors objects; do
        out=$name; [[ $name == vectors ]] && out=php
        out=crates/finder/tests/data/$out.json
        tmp=$(mktemp -p oracle/out)
        oracle "oracle/recorders/finder_$name.php" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
        mv "$tmp" "$out"
        echo "Finder $name written to $out"
    done
}



# IpUtils (isPrivateIp(), checkIp()) and HeaderUtils (makeDisposition())
# answers of earlier releases: before GHSA-38cx-cq6f-5755's fix (v8.0.8,
# v8.0.13) and around the v8.1.11 move. Written to oracle/out/ for checking
# advisory verdicts and the move's differences; nothing is committed.
http_foundation_releases() {
    local tag dir
    mkdir -p oracle/out
    for tag in v8.0.8 v8.0.13 v8.1.10 v8.1.11; do
        dir=$(mktemp -d -p oracle/out)
        git -C "$dir" init -q
        git -C "$dir" fetch -q --depth 1 https://github.com/symfony/http-foundation.git "refs/tags/$tag"
        git -C "$dir" show FETCH_HEAD:IpUtils.php > "oracle/out/IpUtils-$tag.php"
        git -C "$dir" show FETCH_HEAD:HeaderUtils.php > "oracle/out/HeaderUtils-$tag.php"
        rm -rf "$dir"
        oracle oracle/recorders/http_foundation_ip_utils.php "/work/oracle/out/IpUtils-$tag.php" > "oracle/out/ip_utils_$tag.json"
        oracle oracle/recorders/http_foundation_header_utils.php "/work/oracle/out/HeaderUtils-$tag.php" > "oracle/out/header_utils_$tag.json"
        echo "IpUtils and HeaderUtils $tag answers written to oracle/out/{ip,header}_utils_$tag.json"
    done
}

http_foundation() {
    local name out tmp
    mkdir -p oracle/out crates/http-foundation/tests/data
    for name in bags header_utils cookie header_bags server_bag ip_utils accept_header; do
        out=crates/http-foundation/tests/data/$name.json
        tmp=$(mktemp -p oracle/out)
        oracle "oracle/recorders/http_foundation_$name.php" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
        mv "$tmp" "$out"
        echo "HttpFoundation $name vectors written to $out"
    done
}

http_foundation_files() {
    local out=crates/http-foundation/tests/data/files.json tmp
    mkdir -p oracle/out
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_foundation_files.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "HttpFoundation file vectors written to $out"
}

mime_fileinfo() {
    local out=crates/mime/tests/data/fileinfo.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/mime_fileinfo.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "FileinfoMimeTypeGuesser answers written to $out"
}

mime_fileinfo_text() {
    local out=crates/mime/tests/data/fileinfo_text.tsv tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/mime_fileinfo_text.php > "$tmp"
    mv "$tmp" "$out"
    echo "Answers of finfo to short texts written to $out"
}

mime_quoted_printable() {
    local out=crates/mime/tests/data/quoted_printable_encode.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/mime_quoted_printable.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "quoted_printable_encode() answers written to $out"
}

# AbstractHeader::PHRASE_PATTERN (php-pcre has no `(?1)`, so the port
# matches it by hand): loads only upstream/symfony/mime.
mime_phrase() {
    local out=crates/mime/tests/data/phrase.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/mime_phrase.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "PHRASE_PATTERN answers written to $out"
}

# The dispatcher, a message bus and a workflow as PHP code uses them.
objects_by_name() {
    local crate out tmp
    mkdir -p oracle/out
    for crate in cache config event-dispatcher filesystem mailer messenger mime password-hasher routing security-bundle string translation twig-bridge validator workflow; do
        out=crates/$crate/tests/data/objects_by_name.json
        tmp=$(mktemp -p oracle/out)
        oracle oracle/recorders/objects_by_name.php "$crate" > "$tmp"
        python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "cases")' "$tmp"
        mv "$tmp" "$out"
        echo "calls by name written to $out"
    done
}

# The assertions of symfony/workflow's dumper tests: loads upstream/symfony/workflow.
workflow_dumpers() {
    local out=crates/workflow/tests/data/dumpers.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/workflow_dumpers.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "dumper test assertions written to $out"
}

# strip_tags() (DefaultHtmlToTextConverter): loads no package.
mime_strip_tags() {
    local out=crates/mime/tests/data/strip_tags.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/mime_strip_tags.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "strip_tags() answers written to $out"
}

# serialize() of the mime parts and messages: loads upstream/symfony/mime,
# upstream/doctrine/lexer and the demo's egulias/email-validator.
mime_serialize() {
    local out=crates/mime/tests/data/serialize.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/mime_serialize.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1]))["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "serialize() answers written to $out"
}

# PasswordHasher loads only upstream/symfony/password-hasher, so it runs on
# the oracle image's base (same PHP, sodium 1.0.18 and libargon2) without
# the symfony/demo mount.
password_hasher() {
    local out=crates/password-hasher/tests/data/php.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/password_hasher.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1])); print(len(d["digest"]) + len(d["pbkdf2"]) + len(d["crypt"]), "digest, PBKDF2 and crypt() vectors,", len(d.get("rust_hashes", [])), "Rust hashes verified")' "$tmp"
    mv "$tmp" "$out"
    echo "PasswordHasher answers written to $out"
}

twig_trial() {
    local out=spikes/twig-trial/demo/tests/data/php.json tmp
    mkdir -p oracle/out
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/twig_trial.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["cases"]), "post cases,", len(d["snippets"]), "snippets")' "$tmp"
    mv "$tmp" "$out"
    echo "Twig trial output written to $out"
}


di_parameter_bag() {
    local out=crates/dependency-injection/tests/data/parameter_bag.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_parameter_bag.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "ParameterBag vectors written to $out"
}

serializer_fixtures() {
    local out=crates/serializer/tests/data/fixtures.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/serializer_fixtures.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "classes")' "$tmp"
    mv "$tmp" "$out"
    echo "serializer test classes written to $out"
}

serializer_depth() {
    local out=crates/serializer/tests/data/depth.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    # serialize() of the 256 Php74Full objects needs 129 MB.
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr -d memory_limit=512M oracle/recorders/serializer_depth.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "Serializer answers for deeply nested objects written to $out"
}

validator_depth() {
    local out=crates/validator/tests/data/depth.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/validator_depth.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))["cases"]), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "Validator answers for deeply nested objects written to $out"
}

json_schema_fixtures() {
    local out=crates/json-schema/tests/data/fixtures.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/json_schema_fixtures.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "classes")' "$tmp"
    mv "$tmp" "$out"
    echo "json-schema test classes written to $out"
}

json_streamer_fixtures() {
    local out=crates/json-streamer/tests/data/fixtures.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/serializer_fixtures.php symfony/json-streamer > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "classes")' "$tmp"
    mv "$tmp" "$out"
    echo "json-streamer test classes written to $out"
}

json_streamer_generated() {
    local out=crates/json-streamer/tests/data/generated.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/json_streamer_generated.php > "$tmp"
    mv "$tmp" "$out"
    echo "json-streamer generated files written to $out"
}

object_mapper_fixtures() {
    local out=crates/object-mapper/tests/data/fixtures.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/object_mapper_fixtures.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "classes")' "$tmp"
    mv "$tmp" "$out"
    echo "object-mapper test classes written to $out"
}

scheduler_cron() {
    local out=crates/scheduler/tests/data/cron.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/scheduler_cron.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "cron next run dates written to $out"
}

serializer_mime() {
    local out=crates/serializer/tests/data/mime.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/serializer_mime.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "MimeMessageNormalizer vectors written to $out"
}

serializer_csv() {
    local out=crates/serializer/tests/data/csv.json tmp
    mkdir -p oracle/out crates/serializer/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/serializer_csv.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["read"]), "reads,", len(d["write"]), "writes")' "$tmp"
    mv "$tmp" "$out"
    echo "fgetcsv()/fputcsv() vectors written to $out"
}

di_env_var_processor() {
    local out=crates/dependency-injection/tests/data/env_var_processor.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_env_var_processor.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "EnvVarProcessor vectors written to $out"
}

di_dumpers() {
    local out=crates/dependency-injection/tests/data/dumpers.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_dumpers.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "dumps")' "$tmp"
    mv "$tmp" "$out"
    echo "Dumper vectors written to $out"
}

di_abstract_extension() {
    local out=crates/dependency-injection/tests/data/abstract_extension.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_abstract_extension.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "scenarios")' "$tmp"
    mv "$tmp" "$out"
    echo "AbstractExtension vectors written to $out"
}

di_kernel_bundle() {
    local out=crates/dependency-injection/tests/data/kernel_bundle.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_kernel_bundle.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "Kernel bundle vectors written to $out"
}

monolog_server_log_command() {
    local out=crates/monolog-bridge/tests/data/server_log_command.json tmp
    mkdir -p oracle/out crates/monolog-bridge/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/monolog_server_log_command.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "server:log outputs written to $out"
}

service_contracts_attributes() {
    local out=crates/service-contracts/tests/data/attributes.json tmp
    mkdir -p oracle/out crates/service-contracts/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/service_contracts_attributes.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "service-contracts attribute objects written to $out"
}

di_service_subscriber_trait() {
    local out=crates/dependency-injection/tests/data/service_subscriber_trait.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_service_subscriber_trait.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "ServiceSubscriberTrait vectors written to $out"
}

di_attributes() {
    local out=crates/dependency-injection/tests/data/attributes.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_attributes.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "DI attribute objects written to $out"
}

di_hash() {
    local out=crates/dependency-injection/tests/data/hash.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_hash.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "ContainerBuilder::hash() vectors written to $out"
}

di_interface_order() {
    local out=crates/dependency-injection/tests/data/interface_order.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_interface_order.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "getInterfaceNames() vectors written to $out"
}

console_pcntl() {
    local out=crates/console/tests/data/pcntl.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    # The plain PHP image has no pcntl: build it in the throwaway container.
    docker run --rm -v "$PWD:/app:ro" -w /app php:8.4.27-cli-bookworm \
        sh -c 'docker-php-ext-install pcntl > /dev/null 2>&1 && php oracle/recorders/console_pcntl.php' > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["constants"]), "constants,", len(d["names"]), "names")' "$tmp"
    mv "$tmp" "$out"
    echo "pcntl constants and SignalMap names written to $out"
}

console_di() {
    local out=crates/console-dependency-injection/tests/data/di_passes.json tmp
    mkdir -p oracle/out crates/console-dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/console_di.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "console DI pass vectors written to $out"
}

console_di_locators() {
    local out=crates/console-dependency-injection/tests/data/argument_locators.json tmp
    mkdir -p oracle/out crates/console-dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/console_di_locators.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "console argument locator vectors written to $out"
}

console_bundle() {
    local out=crates/console-dependency-injection/tests/data/console_bundle.json tmp
    mkdir -p oracle/out crates/console-dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/console_bundle.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "ConsoleBundle vectors written to $out"
}

framework_bundle_passes() {
    local out=crates/framework-bundle/tests/data/passes.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/framework_bundle_passes.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkBundle compiler pass vectors written to $out"
}

framework_bundle_configuration() {
    local out=crates/framework-bundle/tests/data/configuration.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/framework_bundle_configuration.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkBundle Configuration vectors written to $out"
}

framework_bundle_kernel() {
    local out=crates/framework-bundle/tests/data/kernel.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/framework_bundle_kernel.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkBundle kernel vectors written to $out"
}

framework_bundle_held_services() {
    local out=crates/framework-bundle/tests/data/held_services.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr -d memory_limit=1G oracle/recorders/framework_bundle_held_services.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "held services' output written to $out"
}

framework_bundle_cache_warmup() {
    local out=crates/framework-bundle/tests/data/cache_warmup.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$root:/work:ro" -w /work php:8.4.27-cli-bookworm \
        php -d display_errors=stderr oracle/recorders/framework_bundle_cache_warmup.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "cache:warmup output written to $out"
}

framework_bundle_test_kernel() {
    local out=crates/framework-bundle/tests/data/test_kernel.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/framework_bundle_test_kernel.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkBundle test kernel vectors written to $out"
}

framework_bundle_form_validation() {
    local out=crates/framework-bundle/tests/data/form_validation.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    # The form's core types need intl: the php-icu78 image.
    docker run --rm -v "$PWD":/work:ro -w /work \
        php2rust-oracle:8.4.27-icu78.3 oracle/recorders/framework_bundle_form_validation.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkBundle form validation vectors written to $out"
}

framework_bundle_security() {
    local out=crates/framework-bundle/tests/data/security.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/framework_bundle_security.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkBundle security vectors written to $out"
}

security_core_signature() {
    local out=crates/security-core/tests/data/signature.json tmp
    mkdir -p oracle/out crates/security-core/tests/data
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/security_core_signature.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "security-core signature vectors written to $out"
}

framework_bundle_functional_kernel() {
    local dir=crates/framework-bundle/tests/data/functional tmp case
    mkdir -p oracle/out "$dir"
    # FUNCTIONAL_CASES: only these test cases.
    for case in ${FUNCTIONAL_CASES:-TestServiceContainer MimeType AnnotatedController Psr4Routing RoutingConditionService Session SessionNative Security CacheAttributeListener ControllerServiceResolution CachePoolClear CachePools CachePoolsEarlyExpiration RouterDebug ConfigDump ContainerDebug ContainerLint BundlePaths RunCommand ConsoleArgumentResolver Serializer AutowiringTypes ContainerDump ErrorHandler Profiler ProfilerCollectParameter ConsoleProfiler HttpClient Uid TypeInfo Fragment ApiAttributesTest Mailer ObjectMapper Scheduler JsonStreamer Notifier TransDebug Slugger}; do
        tmp=$(mktemp -p oracle/out)
        docker run --rm -v "$PWD":/work:ro -w /work \
            php:8.4.27-cli-bookworm php oracle/recorders/framework_bundle_functional_kernel.php "$case" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
        mv "$tmp" "$dir/$case.json"
        echo "FrameworkBundle functional kernel vectors written to $dir/$case.json"
    done
}

# CachePoolsTest's Redis tests: phpredis (PHPREDIS_SRC, a checkout of
# phpredis 6.3.0) is built in the container from a read-only copy, and a
# Redis server answers at REDIS_HOST (default 127.0.0.1:6379).
framework_bundle_functional_kernel_redis() {
    local dir=crates/framework-bundle/tests/data/functional tmp
    : "${PHPREDIS_SRC:?set PHPREDIS_SRC to a phpredis 6.3.0 checkout}"
    mkdir -p oracle/out "$dir"
    tmp=$(mktemp -p oracle/out)
    docker run --rm --network host -e REDIS_HOST="${REDIS_HOST:-127.0.0.1:6379}" \
        -v "$PWD":/work:ro -v "$PHPREDIS_SRC":/phpredis:ro -w /work \
        php:8.4.27-cli-bookworm sh -c 'cp -r /phpredis /tmp/phpredis && cd /tmp/phpredis && phpize >/dev/null && ./configure -q >/dev/null && make -s >/dev/null 2>&1 && cd /work && php -d extension=/tmp/phpredis/modules/redis.so oracle/recorders/framework_bundle_functional_kernel.php CachePoolsRedis' > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$dir/CachePoolsRedis.json"
    echo "FrameworkBundle functional kernel vectors written to $dir/CachePoolsRedis.json"
}

framework_bundle_extension() {
    local out=crates/framework-bundle/tests/data/extension.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/framework_bundle_extension.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkExtension vectors written to $out"
}

framework_bundle_extension_test_case() {
    local out=crates/framework-bundle/tests/data/extension_test_case.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/framework_bundle_extension_test_case.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkExtensionTestCase vectors written to $out"
}

translation_translator() {
    local out=crates/translation/tests/data/translator.json
    local parents=crates/translation/Resources/data/parents.json tmp
    mkdir -p oracle/out crates/translation/tests/data crates/translation/Resources/data
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/translation_translator.php > "$tmp"
    python - "$tmp" "$out" "$parents" <<'PY'
import json, sys
data = json.load(open(sys.argv[1], encoding='utf-8'))
parents = data.pop('parents')
for path, value in ((sys.argv[2], data), (sys.argv[3], parents)):
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(value, f, ensure_ascii=False, indent=4)
        f.write('\n')
PY
    rm -f "$tmp"
    echo "Translator caches written to $out, locale parents to $parents"
}

framework_bundle_sodium_vault() {
    local out=crates/framework-bundle/tests/data/sodium_vault.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/framework_bundle_sodium_vault.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "SodiumVault files written to $out"
}

framework_bundle_services() {
    local out=crates/framework-bundle/tests/data/services.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/framework_bundle_services.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkBundle service files written to $out"
}

twig_bundle_services() {
    local out=crates/twig-bundle/tests/data/services.json tmp
    mkdir -p oracle/out crates/twig-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/framework_bundle_services.php twig-bundle > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "TwigBundle service files written to $out"
}

twig_bridge_handler() {
    local out=crates/twig-bridge/tests/data/handler_profiler.json tmp
    mkdir -p oracle/out crates/twig-bridge/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/twig_bridge_handler_profiler.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "TwigBridge UndefinedCallableHandler and ProfilerExtension vectors written to $out"
}

twig_bridge_notification_email() {
    local out=crates/twig-bridge/tests/data/notification_email_bodies.json tmp
    local twig=${TWIG_RS:-../twigphp--Twig-rs}/upstream
    mkdir -p oracle/out upstream/twig/twig
    tmp=$(mktemp -p oracle/out)
    # The PHP image of the twig checkout: twig/inky-extra needs the extension xsl.
    docker run --rm -v "$PWD":/work:ro -v "$(cd "$twig" && pwd)":/twig-rs:ro \
        -v "$(cd "$twig/twig/twig" && pwd)":/work/upstream/twig/twig:ro -w /work \
        --entrypoint php php2rust-twig-oracle:8.4.27 oracle/recorders/twig_bridge_notification_email.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "The bodies of NotificationEmail written to $out"
}

twig_bridge_translation() {
    local out=crates/twig-bridge/tests/data/translation.json tmp
    local twig=${TWIG_RS:-../twigphp--Twig-rs}/upstream/twig/twig
    mkdir -p oracle/out crates/twig-bridge/tests/data upstream/twig/twig
    tmp=$(mktemp -p oracle/out)
    # upstream_install() finds twig/twig under upstream/: mount it there.
    docker run --rm -v "$PWD":/work:ro -v "$(cd "$twig" && pwd)":/work/upstream/twig/twig:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/twig_bridge_translation.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "TwigBridge TranslationExtension vectors written to $out"
}

twig_bundle_form_services() {
    local out=crates/twig-bundle/tests/data/form_services.json tmp
    local twig=${TWIG_RS:-../twigphp--Twig-rs}/upstream/twig/twig
    mkdir -p oracle/out crates/twig-bundle/tests/data upstream/twig/twig
    tmp=$(mktemp -p oracle/out)
    # upstream_install() finds twig/twig under upstream/: mount it there.
    # The form's core types need intl: the php-icu78 image.
    docker run --rm -v "$PWD":/work:ro -v "$(cd "$twig" && pwd)":/work/upstream/twig/twig:ro -w /work \
        php2rust-oracle:8.4.27-icu78.3 oracle/recorders/twig_bundle_form_services.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "TwigBundle form services output written to $out"
}

security_bundle_extension() {
    local out=crates/security-bundle/tests/data/extension.json tmp
    local twig=${TWIG_RS:-../twigphp--Twig-rs}/upstream/twig/twig
    mkdir -p oracle/out crates/security-bundle/tests/data upstream/twig/twig
    tmp=$(mktemp -p oracle/out)
    # upstream_install() finds twig/twig under upstream/: mount it there
    # (symfony/twig-bridge, a require-dev, extends its classes).
    docker run --rm -v "$PWD":/work:ro -v "$(cd "$twig" && pwd)":/work/upstream/twig/twig:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/security_bundle_extension.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "SecurityBundle MainConfiguration and SecurityExtension vectors written to $out"
}

security_bundle_passes() {
    local out=crates/security-bundle/tests/data/passes.json tmp
    local twig=${TWIG_RS:-../twigphp--Twig-rs}/upstream/twig/twig
    mkdir -p oracle/out crates/security-bundle/tests/data upstream/twig/twig
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD":/work:ro -v "$(cd "$twig" && pwd)":/work/upstream/twig/twig:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/security_bundle_passes.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "SecurityBundle compiler-pass classes written to $out"
}

security_bundle_session_domain() {
    local out=crates/security-bundle/tests/data/session_domain.json tmp
    mkdir -p oracle/out crates/security-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/security_bundle_session_domain.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "AddSessionDomainConstraintPassTest's containers written to $out"
}

security_bundle_factory_order() {
    local out=crates/security-bundle/tests/data/factory_order.json tmp
    mkdir -p oracle/out crates/security-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/security_bundle_factory_order.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "Order of the authenticator factories' services written to $out"
}

security_http_jwe() {
    local out=crates/security-http/tests/data/jwe.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "${JOSE_VENDOR_DIR:?a composer require web-token/jwt-library:4.3.1 directory}:/jose:ro" \
        -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/security_http_jwe.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); assert d["version"] == "4.3.1", d["version"]; print(len(d["tokens"]), "tokens,", len(d["decrypt"]), "decryptions")' "$tmp"
    mv "$tmp" "$out"
    echo "JWE vectors written to $out"
}

security_http_jws() {
    local out=crates/security-http/tests/data/jws.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "${JOSE_VENDOR_DIR:?a composer require web-token/jwt-library:4.3.1 directory}:/jose:ro" \
        -v "$PWD":/work:ro -w /work \
        php:8.4.27-cli-bookworm php oracle/recorders/security_http_jws.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); assert d["version"] == "4.3.1", d["version"]; print(len(d["signatures"]), "signatures,", len(d["verify"]), "verifications")' "$tmp"
    mv "$tmp" "$out"
    echo "JWS vectors written to $out"
}

security_bundle_functional_kernel() {
    local dir=crates/security-bundle/tests/data/functional tmp case
    mkdir -p oracle/out "$dir"
    for case in ${FUNCTIONAL_CASES:-MissingUserProviderTest AutowiringTypesTest EventAliasTest FirewallEntryPointTest LogoutTest RememberMeCookieTest JsonLoginTest LoginLinkAuthenticationTest PreAuthenticatedTest RememberMeTest AuthenticatorTest SecurityTest AccessTokenTest FormLoginTest AuthenticationCommencingTest SecurityRoutingIntegrationTest LocalizedRoutesAsPathTest SwitchUserTest CsrfFormLoginTest JsonLoginLdapTest ExpressionLanguageProviderTest IsGrantedTest OidcLoginRouteLoaderTest OidcBackChannelLogoutTest}; do
        tmp=$(mktemp -p oracle/out)
        # The OIDC tests need web-token/jwt-library, as security-http-jws.
        local jose=()
        case $case in
            AccessTokenTest|Oidc*) jose=(-v "${JOSE_VENDOR_DIR:?a composer require web-token/jwt-library:4.3.1 directory}:/jose:ro") ;;
        esac
        docker run --rm "${jose[@]}" -v "$PWD":/work:ro -w /work \
            php:8.4.27-cli-bookworm php -d memory_limit=1G oracle/recorders/security_bundle_functional_kernel.php "$case" > "$tmp"
        python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
        mv "$tmp" "$dir/$case.json"
        echo "SecurityBundle functional kernel vectors written to $dir/$case.json"
    done
}

twig_bundle_functional_kernel() {
    local out=crates/twig-bundle/tests/data/functional.json tmp
    mkdir -p oracle/out crates/twig-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/twig_bundle_functional_kernel.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "TwigBundle functional kernel vectors written to $out"
}

web_profiler_bundle_functional_kernel() {
    local out=crates/web-profiler-bundle/tests/data/functional.json tmp
    mkdir -p oracle/out crates/web-profiler-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/web_profiler_bundle_functional_kernel.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "WebProfilerBundle functional kernel vectors written to $out"
}

twig_bundle_extension() {
    local out=crates/twig-bundle/tests/data/extension.json tmp
    mkdir -p oracle/out crates/twig-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/twig_bundle_extension.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "TwigBundle Configuration and TwigExtension vectors written to $out"
}

di_services_bundle() {
    local out=crates/dependency-injection/tests/data/services_bundle.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_services_bundle.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "ServicesBundle vectors written to $out"
}

http_kernel_bundle() {
    local out=crates/http-kernel/tests/data/bundle.json tmp
    mkdir -p oracle/out crates/http-kernel/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_bundle.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "http-kernel bundle vectors written to $out"
}

framework_bundle_routing_files() {
    local out=crates/framework-bundle/tests/data/routing_files.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/framework_bundle_routing_files.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkBundle routing file vectors written to $out"
}

runtime_console_application_runner() {
    local out=crates/runtime/tests/data/console_application_runner.json tmp
    mkdir -p oracle/out crates/runtime/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/runtime_console_application_runner.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "ConsoleApplicationRunner vectors written to $out"
}

doctrine_bridge_entity_factory() {
    local out=crates/doctrine-bridge/tests/data/entity_factory.json tmp
    mkdir -p oracle/out crates/doctrine-bridge/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/doctrine_bridge_entity_factory.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "EntityFactory vectors written to $out"
}

security_http_login_link_notification() {
    local out=crates/security-http/tests/data/login_link_notification.json tmp
    mkdir -p oracle/out crates/security-http/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/security_http_login_link_notification.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "LoginLinkNotification vectors written to $out"
}

error_handler_logs_view() {
    local out=crates/error-handler/tests/data/logs_view.json tmp
    mkdir -p oracle/out crates/error-handler/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/error_handler_logs_view.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "HtmlErrorRenderer logs tab vectors written to $out"
}

framework_bundle_http_cache() {
    local out=crates/framework-bundle/tests/data/http_cache.json tmp
    mkdir -p oracle/out crates/framework-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/framework_bundle_http_cache.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "FrameworkBundle HttpCache vectors written to $out"
}

debug_bundle_boot() {
    local out=crates/debug-bundle/tests/data/boot.json tmp
    mkdir -p oracle/out crates/debug-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/debug_bundle_boot.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "DebugBundle boot vectors written to $out"
}

debug_bundle_server_dump_placeholder() {
    local out=crates/debug-bundle/tests/data/server_dump_placeholder.json tmp
    mkdir -p oracle/out crates/debug-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/debug_bundle_server_dump_placeholder.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "DebugBundle ServerDumpPlaceholderCommand vectors written to $out"
}

twig_bundle_lint_command() {
    local out=crates/twig-bundle/tests/data/lint_command.json tmp
    mkdir -p oracle/out crates/twig-bundle/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/twig_bundle_lint_command.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "TwigBundle LintCommand vectors written to $out"
}

http_kernel_virtual_request_stack() {
    local out=crates/http-kernel/tests/data/virtual_request_stack.json tmp
    mkdir -p oracle/out crates/http-kernel/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/http_kernel_virtual_request_stack.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "VirtualRequestStack vectors written to $out"
}

di_create_service() {
    local out=crates/dependency-injection/tests/data/create_service.json tmp
    mkdir -p oracle/out crates/dependency-injection/tests/data
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_create_service.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))' "$tmp"
    mv "$tmp" "$out"
    echo "createService vectors written to $out"
}

di_yaml_windows_file() {
    local out=crates/dependency-injection/tests/data/yaml_windows_file.yml tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/di_yaml_windows_file.php > "$tmp"
    mv "$tmp" "$out"
    echo "Windows-path YAML fixture written to $out"
}




messenger_signing() {
    local out=crates/messenger/tests/data/signing.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/messenger_signing.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["encode"]), "encode cases,", len(d["decode"]), "decode cases")' "$tmp"
    mv "$tmp" "$out"
    echo "SigningSerializer vectors written to $out"
}

var_dumper_traces() {
    local out=crates/var-dumper/tests/data/traces.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/var_dumper_traces.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "var-dumper trace dumps written to $out"
}

var_dumper_html() {
    local out=crates/var-dumper/tests/data/html_dumper.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD:/app:ro" -w /app php:8.4.27-cli-bookworm php oracle/recorders/var_dumper_html.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "var-dumper HTML dumps written to $out"
}

var_dumper_intl() {
    local out=crates/var-dumper/tests/data/intl_dumps.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker compose -f oracle/compose.yaml run --rm -T php-icu78 oracle/recorders/var_dumper_intl.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "var-dumper intl dumps written to $out"
}

dom_cdata() {
    local out=crates/translation/tests/data/cdata.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD:/app:ro" -w /app php:8.4.27-cli-bookworm php oracle/recorders/dom_cdata.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "CDATA sections written to $out"
}

var_dumper_dom() {
    local out=crates/var-dumper/tests/data/dom_dumps.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm -v "$PWD:/app:ro" -w /app php:8.4.27-cli-bookworm php oracle/recorders/var_dumper_dom.php > "$tmp"
    python -c 'import json,sys; print(len(json.load(open(sys.argv[1], encoding="utf-8"))), "cases")' "$tmp"
    mv "$tmp" "$out"
    echo "var-dumper DOM dumps written to $out"
}

messenger_serializer_classes() {
    local out=crates/messenger/tests/data/serializer_classes.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/messenger_serializer_classes.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d), "classes")' "$tmp"
    mv "$tmp" "$out"
    echo "Serializer class declarations written to $out"
}

messenger_error_details() {
    local out=crates/messenger/tests/data/error_details.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/messenger_error_details.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["stamps"]), "stamps")' "$tmp"
    mv "$tmp" "$out"
    echo "ErrorDetailsStamp vectors written to $out"
}

clock() {
    local out=crates/clock/tests/data/php.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/clock.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["modify"]), "modify cases,", len(d["datepoint"]), "DatePoint cases")' "$tmp"
    mv "$tmp" "$out"
    echo "Clock vectors written to $out"
}

cache() {
    local out=crates/cache/tests/data/php.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/cache.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["intervals"]), "interval cases")' "$tmp"
    mv "$tmp" "$out"
    echo "Cache vectors written to $out"
}

cache_php_array_adapter() {
    local out=crates/cache/tests/data/php_array_adapter.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/cache_php_array_adapter.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["cases"]), "warmUp() files")' "$tmp"
    mv "$tmp" "$out"
    echo "PhpArrayAdapter vectors written to $out"
}

cache_sodium() {
    local out=crates/cache/tests/data/sodium.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/cache_sodium.php > "$tmp"
    mv "$tmp" "$out"
    echo "Sodium sealed boxes written to $out"
}

cache_memcached() {
    local out=crates/cache/tests/data/memcached.json tmp
    local image=${CACHE_MEMCACHED_IMAGE:-php2rust-cache-oracle:8.4.27-phpredis6.3.0-apcu5.1.28-memcached3.4.0}
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm --network host -e MEMCACHED_HOST="${MEMCACHED_HOST:-127.0.0.1}" \
        -v "${CACHE_VENDOR_DIR:?the symfony/cache checkout with its composer vendor}:/demo:ro" \
        -v "$PWD:/work:ro" -w /work "$image" php oracle/recorders/cache_memcached.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["connections"]), "connections,", len(d["stored"]), "stored values")' "$tmp"
    mv "$tmp" "$out"
    echo "Memcached vectors written to $out"
}

cache_couchbase() {
    local out=crates/cache/tests/data/couchbase.json tmp
    local image=${CACHE_COUCHBASE_IMAGE:-php2rust-cache-oracle:8.4.27-phpredis6.3.0-apcu5.1.28-memcached3.4.0-couchbase3.2.2}
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    docker run --rm --network host -e COUCHBASE_HOST="${COUCHBASE_HOST:-127.0.0.1}" \
        -e COUCHBASE_USER="${COUCHBASE_USER:-Administrator}" -e COUCHBASE_PASS="${COUCHBASE_PASS:-111111@}" \
        -v "${CACHE_VENDOR_DIR:?the symfony/cache checkout with its composer vendor}:/demo:ro" \
        -v "$PWD:/work:ro" -w /work "$image" \
        php -d couchbase.log_level=FATAL -d display_errors=stderr oracle/recorders/cache_couchbase.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["stored"]), "stored values,", len(d["errors"]), "errors,", len(d["connections"]), "connections")' "$tmp"
    mv "$tmp" "$out"
    echo "Couchbase vectors written to $out"
}

cache_php_files_adapter() {
    local out=crates/cache/tests/data/php_files_adapter.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/cache_php_files_adapter.php > "$tmp"
    python -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print(len(d["files"]["default"]), "files,", len(d["wrappers"]), "wrappers")' "$tmp"
    mv "$tmp" "$out"
    echo "PhpFilesAdapter vectors written to $out"
}

expression_language_serialized() {
    local out=crates/expression-language/tests/data/serialized.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/expression_language_serialized.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "SerializedParsedExpression vectors written to $out"
}

expression_language_constants() {
    local out=crates/expression-language/tests/data/constants.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/expression_language_constants.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "ConstantFunctionProvider vectors written to $out"
}

expression_language() {
    local out=crates/expression-language/tests/data/php.json tmp
    mkdir -p oracle/out "$(dirname "$out")"
    tmp=$(mktemp -p oracle/out)
    oracle oracle/recorders/expression_language.php > "$tmp"
    python -c 'import json,sys; json.load(open(sys.argv[1]))' "$tmp"
    mv "$tmp" "$out"
    echo "ExpressionLanguage vectors written to $out"
}



case "${1:-}" in
    routing) routing; routing_route; routing_request_context ;;
    routing-request-context) routing_request_context ;;
    routing-from-request) routing_from_request ;;
    routing-url-generator) routing_url_generator ;;
    routing-url-matcher) routing_url_matcher ;;
    routing-compiled-url-generator) routing_compiled_url_generator ;;
    routing-compiled-url-matcher) routing_compiled_url_matcher ;;
    routing-attribute-fixtures) routing_attribute_fixtures ;;
    routing-find-class) routing_find_class ;;
    doctrine-bridge-fixtures) doctrine_bridge_fixtures ;;
    doctrine-bridge-property-info-fixtures)
        doctrine_bridge_fixtures crates/doctrine-bridge/tests/data/property_info_fixtures.json PropertyInfo/Fixtures ;;
    doctrine-orm-key-management-fixtures)
        doctrine_bridge_fixtures crates/doctrine-orm-key-management/tests/data/fixtures.json Fixtures \
            symfony/doctrine-orm-key-management 'Symfony\Component\KeyManagement\Bridge\DoctrineOrm\Tests' ;;
    key-management-fixtures)
        doctrine_bridge_fixtures crates/key-management/tests/data/fixtures.json Fixtures/Entity \
            symfony/key-management 'Symfony\Component\KeyManagement\Tests' ;;
    routing-route) routing_route ;;
    multipart) multipart ;;
    request-vars) request_vars ;;
    second-app-w1) second_app_w1 ;;
    converter-fixture) converter_fixture ;;
    di-trial) di_trial ;;
    event-dispatcher) event_dispatcher ;;
    event-dispatcher-di) event_dispatcher_di ;;
    stopwatch) stopwatch ;;
    http-client-test-server) http_client_test_server ;;
    http-client-native-wrapper) http_client_native_wrapper ;;
    http-client-user-stream) http_client_user_stream ;;
    http-client-plain-fopen) http_client_plain_fopen ;;
    tls-trust) tls_trust ;;
    http-client-filter-ip) http_client_filter_ip ;;
    property-info-fixtures) property_info_fixtures ;;
    type-info-fixtures) type_info_fixtures ;;
    validator-fixtures) validator_fixtures ;;
    validator-filter-domain) validator_filter_domain ;;
    validator-filter-ip) validator_filter_ip ;;
    validator-filter-mac) validator_filter_mac ;;
    validator-getimagesize) validator_getimagesize ;;
    validator-mb-detect-encoding) validator_mb_detect_encoding ;;
    validator-serialize) validator_serialize ;;
    validator-spoofchecker) validator_spoofchecker ;;
    validator-strip-whitespace) validator_strip_whitespace ;;
    validator-word-parts) validator_word_parts ;;
    validator-depth) validator_depth ;;
    json-path-crawls) json_path_crawls ;;
    webhook-fixtures) webhook_fixtures ;;
    var-exporter) var_exporter ;;
    tui-char-classes) tui_char_classes ;;
    tui-screen-buffer) tui_screen_buffer ;;
    tui-cell-buffer) tui_cell_buffer ;;
    tui-key-parser) tui_key_parser ;;
    var-exporter-objects) var_exporter_objects ;;
    browser-kit-cookie-dates) browser_kit_cookie_dates ;;
    twig-bundle-form-services) twig_bundle_form_services ;;
    error-handler-html-renderer) error_handler_html_renderer ;;
    asset-mapper) asset_mapper ;;
    asset-mapper-renderer) asset_mapper_renderer ;;
    asset-mapper-serialized) asset_mapper_serialized ;;
    asset-mapper-downloader) asset_mapper_downloader ;;
    asset-mapper-npm-constraints) asset_mapper_npm_constraints ;;
    asset-mapper-version-problems) asset_mapper_version_problems ;;
    asset-mapper-commands) asset_mapper_commands ;;
    asset-mapper-import-map-install) asset_mapper_import_map_install ;;
    asset-mapper-dev-server) asset_mapper_dev_server ;;
    asset-mapper-compile-debug) asset_mapper_compile_debug ;;
    dom-xpath) dom_xpath ;;
    dom-crawler-html5) dom_crawler_html5 ;;
    dom-crawler-encodings) dom_crawler_encodings ;;
    php-html5) php_html5 ;;
    dom-crawler-charsets) dom_crawler_charsets ;;
    clock) clock ;;
    messenger-signing) messenger_signing ;;
    var-dumper-traces) var_dumper_traces ;;
    var-dumper-html) var_dumper_html ;;
    dom-cdata) dom_cdata ;;
    var-dumper-dom) var_dumper_dom ;;
    var-dumper-intl) var_dumper_intl ;;
    messenger-error-details) messenger_error_details ;;
    messenger-serializer-classes) messenger_serializer_classes ;;
    cache) cache ;;
    cache-php-array-adapter) cache_php_array_adapter ;;
    cache-php-files-adapter) cache_php_files_adapter ;;
    cache-sodium) cache_sodium ;;
    cache-memcached) cache_memcached ;;
    cache-couchbase) cache_couchbase ;;
    translation-translator) translation_translator ;;
    intl-data) intl_data ;;
    intl) intl ;;
    yaml) yaml ;;
    yaml-unreadable) yaml_unreadable ;;
    dotenv) dotenv ;;
    config) config ;;
    config-xml-utils) config_xml_utils ;;
    config-loaders) config_loaders ;;
    config-definition-loader) config_definition_loader ;;
    di-abstract-extension) di_abstract_extension ;;
    di-kernel-bundle) di_kernel_bundle ;;
    di-services-bundle) di_services_bundle ;;
    console-pcntl) console_pcntl ;;
    console-di) console_di ;;
    console-di-locators) console_di_locators ;;
    console-bundle) console_bundle ;;
    framework-bundle-passes) framework_bundle_passes ;;
    framework-bundle-configuration) framework_bundle_configuration ;;
    framework-bundle-services) framework_bundle_services ;;
    framework-bundle-extension) framework_bundle_extension ;;
    framework-bundle-kernel) framework_bundle_kernel ;;
    framework-bundle-held-services) framework_bundle_held_services ;;
    framework-bundle-cache-warmup) framework_bundle_cache_warmup ;;
    framework-bundle-test-kernel) framework_bundle_test_kernel ;;
    framework-bundle-form-validation) framework_bundle_form_validation ;;
    framework-bundle-security) framework_bundle_security ;;
    security-core-signature) security_core_signature ;;
    framework-bundle-functional-kernel) framework_bundle_functional_kernel ;;
    framework-bundle-functional-kernel-redis) framework_bundle_functional_kernel_redis ;;
    framework-bundle-extension-test-case) framework_bundle_extension_test_case ;;
    framework-bundle-sodium-vault) framework_bundle_sodium_vault ;;
    twig-bundle-services) twig_bundle_services ;;
    twig-bundle-extension) twig_bundle_extension ;;
    twig-bundle-functional-kernel) twig_bundle_functional_kernel ;;
    web-profiler-bundle-functional-kernel) web_profiler_bundle_functional_kernel ;;
    security-bundle-extension) security_bundle_extension ;;
    security-bundle-passes) security_bundle_passes ;;
    security-bundle-session-domain) security_bundle_session_domain ;;
    security-bundle-factory-order) security_bundle_factory_order ;;
    security-http-jwe) security_http_jwe ;;
    security-http-jws) security_http_jws ;;
    security-bundle-functional-kernel) security_bundle_functional_kernel ;;
    twig-bridge-handler) twig_bridge_handler ;;
    twig-bridge-notification-email) twig_bridge_notification_email ;;
    twig-bridge-translation) twig_bridge_translation ;;
    monolog-server-log-command) monolog_server_log_command ;;
    service-contracts-attributes) service_contracts_attributes ;;
    di-service-subscriber-trait) di_service_subscriber_trait ;;
    di-attributes) di_attributes ;;
    di-hash) di_hash ;;
    di-interface-order) di_interface_order ;;
    http-kernel-bundle) http_kernel_bundle ;;
    http-kernel-virtual-request-stack) http_kernel_virtual_request_stack ;;
    framework-bundle-routing-files) framework_bundle_routing_files ;;
    runtime-console-application-runner) runtime_console_application_runner ;;
    twig-bundle-lint-command) twig_bundle_lint_command ;;
    debug-bundle-boot) debug_bundle_boot ;;
    framework-bundle-http-cache) framework_bundle_http_cache ;;
    debug-bundle-server-dump-placeholder) debug_bundle_server_dump_placeholder ;;
    error-handler-logs-view) error_handler_logs_view ;;
    doctrine-bridge-entity-factory) doctrine_bridge_entity_factory ;;
    security-http-login-link-notification) security_http_login_link_notification ;;
    di-create-service) di_create_service ;;
    translation-xliff) translation_xliff ;;
    translation-xliff-lint) translation_xliff_lint ;;
    translation-catalogue) translation_catalogue ;;
    translation-qt) translation_qt ;;
    config-cache) config_cache ;;
    string) string ;;
    console) console ;;
    css-selector) css_selector ;;
    options-resolver) options_resolver ;;
    finder) finder ;;
    http-foundation) http_foundation ;;
    http-foundation-files) http_foundation_files ;;
    http-foundation-request) http_foundation_request ;;
    http-foundation-response) http_foundation_response ;;
    http-foundation-streamed-response) http_foundation_streamed_response ;;
    http-foundation-event-stream) http_foundation_event_stream ;;
    http-foundation-streamed-json) http_foundation_streamed_json ;;
    http-foundation-binary-file) http_foundation_binary_file ;;
    http-foundation-request-matchers) http_foundation_request_matchers ;;
    http-foundation-session) http_foundation_session ;;
    http-foundation-session-handlers) http_foundation_session_handlers ;;
    http-foundation-native-session) http_foundation_native_session ;;
    http-foundation-request-session) http_foundation_request_session ;;
    http-foundation-json-redirect) http_foundation_json_redirect ;;
    http-kernel-lifecycle) http_kernel_lifecycle ;;
    http-kernel-http-cache-methods) http_kernel_http_cache_methods ;;
    http-kernel-router-listener) http_kernel_router_listener ;;
    http-kernel-welcome) http_kernel_welcome ;;
    http-kernel-response-listener) http_kernel_response_listener ;;
    http-kernel-events) http_kernel_events ;;
    security-application-authenticator) security_application_authenticator ;;
    security-events) security_events ;;
    http-kernel-flatten-exception) http_kernel_flatten_exception ;;
    form-objects) form_objects ;;
    form-error-iterator) form_error_iterator ;;
    form-request-handlers) form_request_handlers ;;
    serializer-objects) serializer_objects ;;
    web-link-objects) web_link_objects ;;
    validator-violation-objects) validator_violation_objects ;;
    serializer-exception-objects) serializer_exception_objects ;;
    serializer-mapping-objects) serializer_mapping_objects ;;
    type-info-by-name) type_info_by_name ;;
    twig-loader-objects) twig_loader_objects ;;
    asset-objects) asset_objects ;;
    http-kernel-expression-functions) http_kernel_expression_functions ;;
    http-kernel-thrown) http_kernel_thrown ;;
    http-kernel-object-controllers) http_kernel_object_controllers ;;
    expression-language-properties) expression_language_properties ;;
    property-path-object) property_path_object ;;
    twig-php-extension) twig_php_extension ;;
    twig-template-wrapper) twig_template_wrapper ;;
    runtime-fpm) runtime_fpm ;;
    http-kernel-argument-resolver) http_kernel_argument_resolver ;;
    http-kernel-controller-resolver) http_kernel_controller_resolver ;;
    http-kernel-container-controller-resolver) http_kernel_container_controller_resolver ;;
    mime-fileinfo) mime_fileinfo ;;
    mime-fileinfo-text) mime_fileinfo_text ;;
    mime-quoted-printable) mime_quoted_printable ;;
    mime-phrase) mime_phrase ;;
    mime-serialize) mime_serialize ;;
    mime-strip-tags) mime_strip_tags ;;
    objects-by-name) objects_by_name ;;
    own-router) own_router ;;
    workflow-dumpers) workflow_dumpers ;;
    expression-language) expression_language ;;
    expression-language-serialized) expression_language_serialized ;;
    expression-language-constants) expression_language_constants ;;
    password-hasher) password_hasher ;;
    http-foundation-releases) http_foundation_releases ;;
    di-parameter-bag) di_parameter_bag ;;
    serializer-csv) serializer_csv ;;
    serializer-mime) serializer_mime ;;
    serializer-fixtures) serializer_fixtures ;;
    serializer-depth) serializer_depth ;;
    json-schema-fixtures) json_schema_fixtures ;;
    json-streamer-fixtures) json_streamer_fixtures ;;
    json-streamer-generated) json_streamer_generated ;;
    object-mapper-fixtures) object_mapper_fixtures ;;
    scheduler-cron) scheduler_cron ;;
    di-env-var-processor) di_env_var_processor ;;
    di-dumpers) di_dumpers ;;
    di-yaml-windows-file) di_yaml_windows_file ;;
    twig-trial) twig_trial ;;
    icu-transliterator) icu_transliterator ;;
    emoji) emoji ;;
    all) routing; routing_route; routing_request_context; routing_url_generator; routing_url_matcher; routing_compiled_url_generator; multipart; request_vars; event_dispatcher; stopwatch; clock; intl_data; intl; yaml; dotenv; config; string; console; css_selector; options_resolver; finder; http_foundation; http_foundation_files; http_foundation_request; http_foundation_response; http_foundation_streamed_response; http_foundation_event_stream; http_foundation_streamed_json; http_foundation_binary_file; http_foundation_request_matchers; http_foundation_session; http_foundation_session_handlers; http_foundation_native_session; http_foundation_request_session; http_foundation_json_redirect; http_kernel_lifecycle; http_kernel_http_cache_methods; http_kernel_router_listener; http_kernel_welcome; http_kernel_argument_resolver; http_kernel_controller_resolver; http_kernel_container_controller_resolver; http_kernel_response_listener; runtime_fpm; routing_from_request; mime_fileinfo; mime_fileinfo_text; password_hasher; expression_language; expression_language_serialized; translation_xliff; translation_qt; config_cache; di_parameter_bag; di_env_var_processor; di_dumpers; di_yaml_windows_file; di_abstract_extension; di_kernel_bundle; http_kernel_bundle; http_kernel_virtual_request_stack; framework_bundle_routing_files; runtime_console_application_runner; twig_bundle_lint_command; debug_bundle_server_dump_placeholder; debug_bundle_boot; asset_mapper_import_map_install; framework_bundle_http_cache; error_handler_logs_view; security_http_login_link_notification; doctrine_bridge_entity_factory; di_create_service ;;
    *) echo "usage: scripts/record.sh intl-data|intl|routing|routing-route|routing-request-context|routing-from-request|routing-url-generator|routing-url-matcher|routing-compiled-url-generator|routing-compiled-url-matcher|multipart|request-vars|second-app-w1|converter-fixture|di-trial|event-dispatcher|objects-by-name|stopwatch|http-client-test-server|http-client-native-wrapper|http-client-user-stream|http-client-plain-fopen|tls-trust|http-client-filter-ip|clock|cache|yaml|yaml-unreadable|dotenv|config|config-xml-utils|config-loaders|config-definition-loader|string|console|console-pcntl|css-selector|options-resolver|finder|http-foundation|http-foundation-files|http-foundation-request|http-foundation-response|http-foundation-streamed-response|http-foundation-event-stream|http-foundation-streamed-json|http-foundation-binary-file|http-foundation-request-matchers|http-foundation-session|http-foundation-session-handlers|http-foundation-native-session|http-foundation-request-session|http-foundation-json-redirect|http-kernel-lifecycle|http-kernel-http-cache-methods|http-kernel-router-listener|http-kernel-welcome|http-kernel-argument-resolver|http-kernel-controller-resolver|http-kernel-container-controller-resolver|http-kernel-response-listener|http-kernel-events|security-application-authenticator|security-events|http-kernel-flatten-exception|form-objects|form-error-iterator|form-request-handlers|serializer-objects|web-link-objects|validator-violation-objects|serializer-exception-objects|serializer-mapping-objects|type-info-by-name|twig-loader-objects|asset-objects|http-kernel-expression-functions|http-kernel-thrown|http-kernel-object-controllers|expression-language-properties|property-path-object|twig-php-extension|twig-template-wrapper|mime-fileinfo|mime-fileinfo-text|mime-quoted-printable|mime-phrase|mime-serialize|mime-strip-tags|password-hasher|expression-language|expression-language-serialized|expression-language-constants|http-foundation-releases|translation-xliff|translation-qt|config-cache|twig-trial|di-parameter-bag|di-env-var-processor|di-dumpers|di-abstract-extension|di-kernel-bundle|http-kernel-bundle|http-kernel-virtual-request-stack|framework-bundle-routing-files|runtime-console-application-runner|twig-bundle-lint-command|debug-bundle-server-dump-placeholder|debug-bundle-boot|asset-mapper-import-map-install|framework-bundle-http-cache|error-handler-logs-view|security-http-login-link-notification|doctrine-bridge-entity-factory|http-kernel-virtual-request-stack|di-create-service|di-yaml-windows-file|emoji|own-router|all" >&2; exit 2 ;;
esac
