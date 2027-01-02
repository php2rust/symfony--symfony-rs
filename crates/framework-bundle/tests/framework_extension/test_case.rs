//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\FrameworkExtensionTestCase.php:
//! its test methods, each run by `php_framework_extension_test.rs` and
//! `yaml_framework_extension_test.rs` on their loader's fixtures. Names
//! and assertions are PHPUnit's; `assertEquals()` is PHP's `==`
//! (`loose_equals`) and `assertSame()` is `===` (`Value`'s equality).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/FrameworkExtensionTestCase.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};

/// `InvalidConfigurationException::class`.
pub const INVALID_CONFIGURATION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_framework_bundle::dependency_injection::FrameworkExtension;
use symfony_asset::bundle::AssetBundle;
use symfony_dependency_injection::Parameter;
use symfony_dependency_injection::argument::{
    EnvClosureArgument, IteratorArgument, ServiceClosureArgument,
};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, Reflector, Visibility,
};
use symfony_dependency_injection::compiler::{AddBehaviorDescribingTagsPass, Pass, PassType};
use symfony_dependency_injection::container_builder::{EnvFormat, GlobalsEnvVarResolver};
use symfony_dependency_injection::kernel::BundleInterface;
use symfony_expression_language::expression::Expression;
use symfony_http_client::contracts::{HttpClientInterface, ResponseInterface};
use symfony_http_client::dependency_injection::services::{
    HttpClientObject, MOCK_RESPONSE, ResponseObject, SharedClient,
};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::{Controller, ControllerResult, ResponseHandle};
use symfony_http_kernel::dependency_injection::LoggerPass;
use symfony_http_kernel::event::{ControllerArgumentsEvent, ControllerEvent, ExpressionEvaluator};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};
use symfony_property_access::property_accessor;

use crate::harness::{
    Case, FromFile, class_exists, class_file, class_metadata, create_container,
    create_container_from_closure, dir, extension_of, platform, try_create_container_from_closure,
};

/// `assertEquals($expected, $actual)`.
#[track_caller]
pub fn assert_equals(expected: impl Into<Value>, actual: impl Into<Value>) {
    let (expected, actual) = (expected.into(), actual.into());
    assert!(
        loose_equals(&expected, &actual),
        "Failed asserting that {actual:?} matches expected {expected:?}."
    );
}

/// `assertSame($expected, $actual)`.
#[track_caller]
pub fn assert_same(expected: impl Into<Value>, actual: impl Into<Value>) {
    assert_eq!(expected.into(), actual.into());
}

/// `$container->getDefinition($id)`.
#[track_caller]
pub fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container
        .get_definition(id)
        .unwrap_or_else(|e| panic!("{id}: {}", e.message()))
}

/// `$definition->getArgument($index)`.
#[track_caller]
pub fn argument(
    definition: &Definition,
    index: impl Into<symfony_dependency_injection::definition::Index>,
) -> Value {
    definition.argument(index).expect("argument")
}

/// `$container->getParameter($name)`.
#[track_caller]
pub fn parameter(container: &ContainerBuilder, name: &str) -> Value {
    container.get_parameter(name).expect("parameter")
}

/// `new Reference($id, ContainerInterface::NULL_ON_INVALID_REFERENCE)`.
pub fn null_reference(id: &str) -> Value {
    Value::from(Reference::with_behavior(id, InvalidBehavior::Null))
}

/// `$array[$key]` (null when it is not set).
#[track_caller]
pub fn at(array: &Value, key: impl Into<Key>) -> Value {
    let key = key.into();
    match array {
        Value::Array(a) => a.get(&key).cloned().unwrap_or(Value::Null),
        other => panic!("{other:?} is not an array (reading {key:?})"),
    }
}

/// An int value.
#[track_caller]
pub fn int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        other => panic!("{other:?} is not an int"),
    }
}

/// `\count($array)`.
#[track_caller]
pub fn count(array: &Value) -> usize {
    match array {
        Value::Array(a) => a.len(),
        other => panic!("{other:?} is not countable"),
    }
}

/// `array_keys($array)`.
#[track_caller]
pub fn keys(array: &Value) -> Vec<Value> {
    match array {
        Value::Array(a) => a
            .keys()
            .map(|k| match k {
                Key::Int(i) => Value::Int(*i),
                Key::Str(s) => Value::String(s.clone()),
            })
            .collect(),
        other => panic!("{other:?} is not an array"),
    }
}

/// `(string) $reference` of a reference, an alias or a string.
#[track_caller]
pub fn id_of(value: &Value) -> String {
    if let Some(reference) = Reference::from_value(value) {
        return reference.id().to_owned();
    }
    match value {
        Value::String(s) => s.to_string_lossy().into_owned(),
        other => panic!("{other:?} is not a reference"),
    }
}

/// An inline definition (`assertInstanceOf(Definition::class, ...)`).
#[track_caller]
pub fn inline(value: &Value) -> Definition {
    Definition::from_value(value).unwrap_or_else(|| panic!("{value:?} is not a Definition"))
}

/// `assertArrayHasKey($key, $array)`.
#[track_caller]
pub fn assert_has_key(key: impl Into<Key>, array: &Value) {
    let key = key.into();
    match array {
        Value::Array(a) => assert!(
            a.contains_key(&key),
            "Failed asserting that an array has the key {key:?}."
        ),
        other => panic!("{other:?} is not an array"),
    }
}

/// What the test expects an exception to be: its class (or an ancestor)
/// and a part of its message.
#[track_caller]
pub fn assert_throws<T>(
    result: symfony_dependency_injection::Result<T>,
    class: &str,
    message: Option<&str>,
) {
    let Err(e) = result else {
        panic!("Failed asserting that exception of type \"{class}\" is thrown.");
    };
    assert!(
        e.instance_of(class),
        "{} is not a {class}: {}",
        e.class(),
        e.message()
    );
    if let Some(message) = message {
        assert!(
            e.message().contains(message),
            "Failed asserting that exception message '{}' contains '{message}'.",
            e.message()
        );
    }
}

pub fn testFormCsrfProtection(t: &Case) {
    let container = t.create_container_from_file("full");

    let def = definition(&container, "form.type_extension.csrf");

    assert_same(
        true,
        parameter(&container, "form.type_extension.csrf.enabled"),
    );
    assert_equals("%form.type_extension.csrf.enabled%", argument(&def, 1_i64));
    assert_equals(
        "_csrf",
        parameter(&container, "form.type_extension.csrf.field_name"),
    );
    assert_equals(
        "%form.type_extension.csrf.field_name%",
        argument(&def, 2_i64),
    );
}

pub fn testFormCsrfProtectionWithCsrfDisabled(t: &Case) {
    assert_throws(
        t.try_create_container_from_file("form_csrf_disabled", FromFile::default()),
        "LogicException",
        Some("To use form CSRF protection, \"framework.csrf_protection\" must be enabled."),
    );
}

pub fn testRequestAndSessionValueResolversRunBeforeEntityValueResolver(t: &Case) {
    let container = t.create_container_from_file("full");

    // DoctrineBundle ships EntityValueResolver at priority 110. Lower priorities trigger an
    // entity-manager bootstrap on every Request/Session controller argument before the
    // dedicated resolver is asked, costing tens of ms per request.
    let entity_value_resolver_priority = 110;

    let request_tag = Value::Array(
        definition(&container, "argument_resolver.request")
            .tag("controller.argument_value_resolver"),
    );
    assert!(int(&at(&at(&request_tag, 0), "priority")) > entity_value_resolver_priority);

    let session_tag = Value::Array(
        definition(&container, "argument_resolver.session")
            .tag("controller.argument_value_resolver"),
    );
    assert!(int(&at(&at(&session_tag, 0), "priority")) > entity_value_resolver_priority);
}

pub fn testCsrfProtectionNeedsSessionToBeEnabled(t: &Case) {
    assert_throws(
        t.try_create_container_from_file("csrf_needs_session", FromFile::default()),
        "LogicException",
        Some("CSRF protection needs sessions to be enabled."),
    );
}

pub fn testCsrfProtectionForFormsEnablesCsrfProtectionAutomatically(t: &Case) {
    let container = t.create_container_from_file("csrf");

    assert!(container.has_definition("security.csrf.token_manager"));
}

pub fn testFormsCsrfIsEnabledByDefault(t: &Case) {
    // class_exists(FullStack::class) is false in the recorded install.
    let container = t.create_container_from_file("form_default_csrf");

    assert!(container.has_definition("security.csrf.token_manager"));
    assert!(container.has_parameter("form.type_extension.csrf.enabled"));
    assert_same(
        true,
        parameter(&container, "form.type_extension.csrf.enabled"),
    );
}

pub fn testHttpMethodOverride(t: &Case) {
    let container = t.create_container_from_file("full");

    assert_same(false, parameter(&container, "kernel.http_method_override"));
}

pub fn testAllowedHttpMethodOverride(t: &Case) {
    let container = t.create_container_from_file("full");

    assert_same(
        Value::Null,
        parameter(&container, "kernel.allowed_http_method_override"),
    );
}

pub fn testAllowedHttpMethodOverrideWithSpecificMethods(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.load_from_extension(
            "framework",
            Some(php_array![
                "http_method_override" => true,
                "allowed_http_method_override" => php_array!["PUT", "DELETE"],
                "secret" => "s3cr3t",
            ]),
        )?;
        Ok(())
    });

    assert_same(true, parameter(&container, "kernel.http_method_override"));
    assert_equals(
        php_array!["PUT", "DELETE"],
        parameter(&container, "kernel.allowed_http_method_override"),
    );
}

pub fn testTrustXSendfileTypeHeader(t: &Case) {
    let container = t.create_container_from_file("full");

    assert_same(
        true,
        parameter(&container, "kernel.trust_x_sendfile_type_header"),
    );
}

pub fn testEsi(t: &Case) {
    let container = t.create_container_from_file("full");

    assert!(
        container.has_definition("esi"),
        "->registerEsiConfiguration() loads esi.xml"
    );
    assert!(
        container.has_definition("fragment.renderer.esi"),
        "The ESI fragment renderer is registered"
    );
}

pub fn testEsiDisabled(t: &Case) {
    let container = t.create_container_from_file("esi_disabled");

    assert!(
        !container.has_definition("fragment.renderer.esi"),
        "The ESI fragment renderer is not registered"
    );
    assert!(!container.has_definition("esi"));
}

pub fn testFragmentsAndHinclude(t: &Case) {
    let container = expect_deprecation(
        "Since symfony/framework-bundle 8.2: Setting the \"framework.fragments.hinclude_default_template\" configuration option is deprecated. It will be removed in version 9.0.",
        || t.create_container_from_file("fragments_and_hinclude"),
    );
    assert!(container.has("fragment.uri_generator"));
    assert!(
        container
            .has_alias("Symfony\\Component\\HttpKernel\\Fragment\\FragmentUriGeneratorInterface")
    );
    assert!(container.has_parameter("fragment.renderer.hinclude.global_template"));
    assert_same(
        "global_hinclude_template",
        argument(&definition(&container, "fragment.renderer.hinclude"), 2_i64),
    );
}

pub fn testSsi(t: &Case) {
    let container = t.create_container_from_file("full");

    assert!(
        container.has_definition("ssi"),
        "->registerSsiConfiguration() loads ssi.xml"
    );
    assert!(
        container.has_definition("fragment.renderer.ssi"),
        "The SSI fragment renderer is registered"
    );
}

pub fn testSsiDisabled(t: &Case) {
    let container = t.create_container_from_file("ssi_disabled");

    assert!(
        !container.has_definition("fragment.renderer.ssi"),
        "The SSI fragment renderer is not registered"
    );
    assert!(!container.has_definition("ssi"));
}

pub fn testEsiAndSsiWithoutFragments(t: &Case) {
    let container = t.create_container_from_file("esi_and_ssi_without_fragments");

    assert!(
        !container.has_definition("fragment.renderer.hinclude"),
        "The HInclude fragment renderer is not registered"
    );
    assert!(
        container.has_definition("fragment.renderer.esi"),
        "The ESI fragment renderer is registered"
    );
    assert!(
        container.has_definition("fragment.renderer.ssi"),
        "The SSI fragment renderer is registered"
    );
}

pub fn testEnabledProfiler(t: &Case) {
    let container = t.create_container_from_file("profiler");

    assert!(
        container.has_definition("profiler"),
        "->registerProfilerConfiguration() loads profiling.xml"
    );
    assert!(
        container.has_definition("data_collector.config"),
        "->registerProfilerConfiguration() loads collectors.xml"
    );
    assert!(container.has_definition(".data_collector.command"));
}

pub fn testDisabledProfiler(t: &Case) {
    let container = t.create_container_from_file("full");

    assert!(
        !container.has_definition("profiler"),
        "->registerProfilerConfiguration() does not load profiling.xml"
    );
    assert!(
        !container.has_definition("data_collector.config"),
        "->registerProfilerConfiguration() does not load collectors.xml"
    );
}

pub fn testProfilerWithoutConsole(t: &Case) {
    // new class extends FrameworkExtension { protected function hasConsole(): bool { return false; } ... }
    let extension = FrameworkExtension::new(platform()).with_has_console(false);

    let mut container = t
        .try_create_container_from_file(
            "profiler",
            FromFile {
                compile: false,
                extension: Some(Arc::new(extension)),
                ..FromFile::default()
            },
        )
        .unwrap();
    container.compile(false).unwrap();

    assert!(!container.has_definition(".data_collector.command"));
}

pub fn testEnabledPhpErrorsConfig(t: &Case) {
    let container = t.create_container_from_file("php_errors_enabled");

    let definition = definition(&container, "debug.error_handler_configurator");
    assert_equals(null_reference("logger"), argument(&definition, 0_i64));
    assert_same(Value::Null, argument(&definition, 1_i64));
    assert_same(-1, parameter(&container, "debug.error_handler.throw_at"));
}

pub fn testDisabledPhpErrorsConfig(t: &Case) {
    let container = t.create_container_from_file("php_errors_disabled");

    let definition = definition(&container, "debug.error_handler_configurator");
    assert_same(Value::Null, argument(&definition, 0_i64));
    assert_same(Value::Null, argument(&definition, 1_i64));
    assert_same(0, parameter(&container, "debug.error_handler.throw_at"));
}

pub fn testPhpErrorsWithLogLevel(t: &Case) {
    let container = t.create_container_from_file("php_errors_log_level");

    let definition = definition(&container, "debug.error_handler_configurator");
    assert_equals(null_reference("logger"), argument(&definition, 0_i64));
    assert_same(8, argument(&definition, 1_i64));
}

pub fn testPhpErrorsWithLogLevels(t: &Case) {
    let container = t.create_container_from_file("php_errors_log_levels");

    let definition = definition(&container, "debug.error_handler_configurator");
    assert_equals(null_reference("logger"), argument(&definition, 0_i64));
    // [\E_NOTICE => LogLevel::ERROR, \E_WARNING => LogLevel::ERROR]
    assert_same(
        php_array![8 => "error", 2 => "error"],
        argument(&definition, 1_i64),
    );
}

/// `assertEqualsCanonicalizing()` of two arrays: their values sorted,
/// then `==`.
#[track_caller]
fn assert_equals_canonicalizing(expected: Value, actual: Value) {
    fn sorted(value: Value) -> Vec<String> {
        let Value::Array(a) = value else {
            panic!("{value:?} is not an array");
        };
        let mut values: Vec<String> = a.values().map(|v| format!("{v:?}")).collect();
        values.sort();
        values
    }
    assert_eq!(sorted(expected), sorted(actual));
}

pub fn testExceptionsConfig(t: &Case) {
    const NS: &str = "Symfony\\Component\\HttpKernel\\Exception\\";
    let container = t.create_container_from_file("exceptions");

    let configuration = argument(&definition(&container, "exception_listener"), 3_i64);

    assert_same(
        Value::Array(PhpArray::list(
            [
                "BadRequestHttpException",
                "NotFoundHttpException",
                "ConflictHttpException",
                "ServiceUnavailableHttpException",
            ]
            .map(|c| Value::from(format!("{NS}{c}"))),
        )),
        Value::Array(PhpArray::list(keys(&configuration))),
    );

    assert_equals_canonicalizing(
        php_array!["log_channel" => Value::Null, "log_level" => "info", "status_code" => 422]
            .into(),
        at(
            &configuration,
            format!("{NS}BadRequestHttpException").as_str(),
        ),
    );

    assert_equals_canonicalizing(
        php_array!["log_channel" => Value::Null, "log_level" => "info", "status_code" => Value::Null].into(),
        at(&configuration, format!("{NS}NotFoundHttpException").as_str()),
    );

    assert_equals_canonicalizing(
        php_array!["log_channel" => Value::Null, "log_level" => "info", "status_code" => Value::Null].into(),
        at(&configuration, format!("{NS}ConflictHttpException").as_str()),
    );

    assert_equals_canonicalizing(
        php_array!["log_channel" => Value::Null, "log_level" => Value::Null, "status_code" => 500]
            .into(),
        at(
            &configuration,
            format!("{NS}ServiceUnavailableHttpException").as_str(),
        ),
    );
}

pub fn testSession(t: &Case) {
    let container = t.create_container_from_file("full");

    assert_equals("fr", parameter(&container, "kernel.default_locale"));
    assert_eq!(
        "session.storage.factory.native",
        container.get_alias("session.storage.factory").unwrap().id()
    );
    assert_eq!(
        "session.handler.native_file",
        container.get_alias("session.handler").unwrap().id()
    );

    let options = parameter(&container, "session.storage.options");
    assert_equals("_SYMFONY", at(&options, "name"));
    assert_equals(86400, at(&options, "cookie_lifetime"));
    assert_equals("/", at(&options, "cookie_path"));
    assert_equals("example.com", at(&options, "cookie_domain"));
    assert_same(true, at(&options, "cookie_secure"));
    assert_same(false, at(&options, "cookie_httponly"));
    assert_same(true, at(&options, "use_cookies"));
    assert_equals(108, at(&options, "gc_divisor"));
    assert_equals(1, at(&options, "gc_probability"));
    assert_equals(90000, at(&options, "gc_maxlifetime"));

    assert_equals(
        "/path/to/sessions",
        parameter(&container, "session.save_path"),
    );
}

pub fn testNullSessionHandler(t: &Case) {
    let container = t.create_container_from_file("session");

    assert_same(Value::Null, parameter(&container, "session.save_path"));
    assert_eq!(
        "session.handler.native",
        container.get_alias("session.handler").unwrap().id()
    );

    let expected = php_array![
        "session_factory",
        "logger",
        "session_collector",
        "request_stack"
    ];
    let locator = ServiceLocatorArgument::from_value(&argument(
        &definition(&container, "session_listener"),
        0_i64,
    ))
    .expect("a ServiceLocatorArgument");
    assert_equals(
        expected,
        Value::Array(PhpArray::list(keys(&Value::Array(locator.values())))),
    );
    assert_same(
        false,
        argument(
            &definition(&container, "session.storage.factory.native"),
            3_i64,
        ),
    );
}

pub fn testRequest(t: &Case) {
    let container = t.create_container_from_file("full");

    assert!(
        container.has_definition("request.add_request_formats_listener"),
        "->registerRequestConfiguration() loads request.xml"
    );
    let listener_def = definition(&container, "request.add_request_formats_listener");
    assert_equals(
        php_array![
            "csv" => php_array!["text/csv", "text/plain"],
            "pdf" => php_array!["application/pdf"],
        ],
        argument(&listener_def, 0_i64),
    );
}

pub fn testEmptyRequestFormats(t: &Case) {
    let container = t.create_container_from_file("request");

    assert!(
        !container.has_definition("request.add_request_formats_listener"),
        "->registerRequestConfiguration() does not load request.xml when no request formats are defined"
    );
}

pub fn testCacheAttributeListenerUsesACachedExpressionLanguage(t: &Case) {
    let container = t.create_container_from_file("default_config");

    assert_equals(
        null_reference("controller.expression_language"),
        argument(
            &definition(&container, "controller.cache_attribute_listener"),
            0_i64,
        ),
    );
    assert_equals(
        null_reference("cache.controller_expression_language"),
        argument(
            &definition(&container, "controller.expression_language"),
            0_i64,
        ),
    );
    assert!(definition(&container, "controller.expression_language").is_lazy());
}

/// `$container->getDefinition($id)->getTag($name)[0]`.
#[track_caller]
fn first_tag(container: &ContainerBuilder, id: &str, name: &str) -> Value {
    at(&Value::Array(definition(container, id).tag(name)), 0)
}

/// `new Reference($id)`.
pub fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

/// `in_array($needle, $haystack)` as `assertContains()` checks it.
#[track_caller]
fn assert_contains(needle: &str, haystack: &[String], message: &str) {
    assert!(
        haystack.iter().any(|f| f == needle),
        "{message}: {needle} is not in {haystack:?}"
    );
}

/// `\dirname((new \ReflectionClass($class))->getFileName())`.
#[track_caller]
fn class_dir(class: &str) -> String {
    let file = class_file(class).unwrap_or_else(|| panic!("{class} has no file"));
    file.rsplit_once('/')
        .map_or_else(String::new, |(dir, _)| dir.to_owned())
}

/// `realpath($path)` (the path itself when it does not exist).
fn realpath(path: &str) -> String {
    symfony_finder::fs::realpath(path.as_bytes()).map_or_else(
        || path.to_owned(),
        |p| String::from_utf8(p).expect("UTF-8 path"),
    )
}

/// `$container->getDefinition($id)->getMethodCalls()`, as `[name, args]` pairs.
#[track_caller]
fn method_calls(container: &ContainerBuilder, id: &str) -> Value {
    Value::Array(definition(container, id).method_calls())
}

#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept in its order"
)]
pub fn testTranslator(t: &Case) {
    let container = t.create_container_from_file_and(
        "legacy_translator",
        PhpArray::new(),
        vec![extension_of(
            &symfony_translation::bundle::TranslationBundle::bundle(),
        )],
    );
    assert!(
        container.has_definition("translator.default"),
        "->registerTranslatorConfiguration() loads translation.php"
    );
    assert_equals(
        "translator.default",
        container.get_alias("translator").unwrap().id(),
    );
    let options = argument(&definition(&container, "translator.default"), 4_i64);

    assert_has_key("cache_dir", &options);
    let cache_dir = parameter(&container, "kernel.cache_dir")
        .to_php_string()
        .unwrap();
    assert_same(
        format!("{}/translations", cache_dir.to_string_lossy()),
        at(&options, "cache_dir"),
    );

    let Value::Array(en) = at(&at(&options, "resource_files"), "en") else {
        panic!("no en resource files");
    };
    let files: Vec<String> = en.iter().map(|(_, f)| realpath(&id_of(f))).collect();
    assert_contains(
        &format!(
            "{}/Resources/translations/validators.en.xlf",
            class_dir("Symfony\\Component\\Validator\\Validation")
        ),
        &files,
        "->registerTranslatorConfiguration() finds Validator translation resources",
    );
    assert_contains(
        &format!(
            "{}/Resources/translations/validators.en.xlf",
            class_dir("Symfony\\Component\\Form\\Form")
        ),
        &files,
        "->registerTranslatorConfiguration() finds Form translation resources",
    );
    assert_contains(
        &format!(
            "{}/Resources/translations/security.en.xlf",
            class_dir("Symfony\\Component\\Security\\Core\\AuthenticationEvents")
        ),
        &files,
        "->registerTranslatorConfiguration() finds Security translation resources",
    );
    let tests = dir().unwrap();
    assert_contains(
        &format!("{tests}/Fixtures/translations/test_paths.en.yml"),
        &files,
        "->registerTranslatorConfiguration() finds translation resources in custom paths",
    );
    assert_contains(
        &format!("{tests}/translations/test_default.en.xlf"),
        &files,
        "->registerTranslatorConfiguration() finds translation resources in default path",
    );
    assert_contains(
        &format!("{tests}/Fixtures/translations/domain.with.dots.en.yml"),
        &files,
        "->registerTranslatorConfiguration() finds translation resources with dots in domain",
    );
    let overriding = format!("{tests}/translations/security.en.yaml");
    assert_contains(&overriding, &files, "");

    let position_overriding_translation_file =
        files.iter().position(|f| *f == realpath(&overriding));
    // Upstream looks in the monorepo, then in FrameworkBundle's vendor/;
    // here security-core is checked out beside framework-bundle.
    let core = realpath(&format!(
        "{tests}/../../../security-core/Resources/translations/security.en.xlf"
    ));
    assert_contains(&core, &files, "");
    let position_core_translation_file = files.iter().position(|f| *f == core);

    assert!(position_overriding_translation_file > position_core_translation_file);

    let calls = method_calls(&container, "translator.default");
    assert_equals(php_array!["fr"], at(&at(&at(&calls, 1), 1), 0));

    let Value::Array(scanned) = at(&options, "scanned_directories") else {
        panic!("no scanned_directories");
    };
    let non_existing_directories = scanned
        .iter()
        .filter(|(_, d)| !std::path::Path::new(&id_of(d)).exists())
        .count();
    assert!(
        non_existing_directories > 0,
        "FrameworkBundle should pass non existing directories to Translator"
    );

    assert_same(
        "Fixtures/translations",
        at(&at(&at(&options, "cache_vary"), "scanned_directories"), 3),
    );

    assert_same(
        php_array![
            format!("{tests}/Fixtures/translations"),
            format!("{tests}/translations"),
        ],
        container
            .get_parameter_bag()
            .resolve_value(
                &argument(
                    &definition(
                        &container,
                        "console.command.translation_xliff_update_sources",
                    ),
                    3_i64,
                ),
                &[],
            )
            .unwrap(),
    );
}

pub fn testTranslatorProvidersMergedEnabledLocales(t: &Case) {
    let container = t.create_container_from_file_and(
        "legacy_translator_providers",
        PhpArray::new(),
        vec![extension_of(
            &symfony_translation::bundle::TranslationBundle::bundle(),
        )],
    );
    let locales = php_array!["es", "en", "fr", "de", "pl"];
    assert_same(
        locales.clone(),
        argument(
            &definition(&container, "console.command.translation_pull"),
            5_i64,
        ),
    );
    assert_same(
        locales,
        argument(
            &definition(&container, "console.command.translation_push"),
            3_i64,
        ),
    );
}

pub fn testTranslatorMultipleFallbacks(t: &Case) {
    let container = t.create_container_from_file_and(
        "legacy_translator_fallbacks",
        PhpArray::new(),
        vec![extension_of(
            &symfony_translation::bundle::TranslationBundle::bundle(),
        )],
    );

    let calls = method_calls(&container, "translator.default");
    assert_equals(php_array!["en", "fr"], at(&at(&at(&calls, 1), 1), 0));
}

pub fn testTranslatorCacheDirDisabled(t: &Case) {
    let container = t.create_container_from_file_and(
        "legacy_translator_cache_dir_disabled",
        PhpArray::new(),
        vec![extension_of(
            &symfony_translation::bundle::TranslationBundle::bundle(),
        )],
    );
    let options = argument(&definition(&container, "translator.default"), 4_i64);
    assert_same(Value::Null, at(&options, "cache_dir"));
}

pub fn testTranslatorGlobals(t: &Case) {
    let container = t.create_container_from_file_and(
        "legacy_translator_globals",
        PhpArray::new(),
        vec![extension_of(
            &symfony_translation::bundle::TranslationBundle::bundle(),
        )],
    );

    let calls = method_calls(&container, "translator.default");

    assert_eq!(5, count(&calls));
    assert_same(
        php_array![
            "addGlobalParameter",
            php_array!["%%app_name%%", "My application"]
        ],
        at(&calls, 2),
    );
    assert_same(
        php_array!["addGlobalParameter", php_array!["{app_version}", "1.2.3"]],
        at(&calls, 3),
    );
    let call = at(&calls, 4);
    assert_same("addGlobalParameter", at(&call, 0));
    assert_same("{url}", at(&at(&call, 1), 0));
    let message = inline(&at(&at(&call, 1), 1));
    assert_eq!(
        Some("Symfony\\Component\\Translation\\TranslatableMessage".to_owned()),
        message.class()
    );
    assert_equals(
        php_array!["url", php_array!["scheme" => "https://"], "global"],
        message.arguments(),
    );
}

pub fn testTranslatorWithoutGlobals(t: &Case) {
    let container = t.create_container_from_file_and(
        "legacy_translator_without_globals",
        PhpArray::new(),
        vec![extension_of(
            &symfony_translation::bundle::TranslationBundle::bundle(),
        )],
    );

    let calls = method_calls(&container, "translator.default");

    assert_eq!(2, count(&calls));
}

pub fn testFileLinkFormat(_t: &Case) {
    // The xdebug.file_link_format skip does not apply: there is no Xdebug.
    let container = expect_deprecation(
        "Since symfony/framework-bundle 8.2: Setting the \"framework.ide\" configuration option is deprecated, use the \"SYMFONY_IDE\" env var instead.",
        || {
            create_container_from_closure(|container| {
                container.load_from_extension(
                    "framework",
                    Some(php_array![
                        "http_method_override" => false,
                        "handle_all_throwables" => true,
                        "php_errors" => php_array!["log" => true],
                        "ide" => "file%%link%%format",
                    ]),
                )?;
                Ok(())
            })
        },
    );

    assert_equals(
        "file%link%format",
        parameter(&container, "debug.file_link_format"),
    );
}

/// `assertStringEndsWith($suffix, $string)`.
#[track_caller]
fn assert_ends_with(suffix: &str, string: &Value) {
    let string = id_of(string);
    assert!(
        string.ends_with(suffix),
        "Failed asserting that '{string}' ends with '{suffix}'."
    );
}

/// `(new \ReflectionClass(Form::class))->getAttributes(Traverse::class)` is empty.
fn form_has_no_traverse() -> bool {
    !class_metadata("Symfony\\Component\\Form\\Form")
        .expect("Form")
        .attributes
        .iter()
        .any(|a| a.class == "Symfony\\Component\\Validator\\Constraints\\Traverse")
}

/// The XML and YAML mapping checks of the two bundle path tests.
#[track_caller]
fn assert_bundle_validation_mappings(calls: &Value, bundle: &str) {
    let Value::Array(xml) = at(&at(&at(calls, 4), 1), 0) else {
        panic!("no XML mappings");
    };
    let mut xml_mappings: Vec<Value> = xml.iter().map(|(_, v)| v.clone()).collect();

    if form_has_no_traverse() {
        // Testing symfony/framework-bundle with deps=high
        assert_ends_with(
            "symfony/form/Resources/config/validation.xml",
            &xml_mappings[0],
        );
        xml_mappings.remove(0);
    }
    assert_eq!(2, xml_mappings.len());
    assert_ends_with(
        &format!("{bundle}/Resources/config/validation.xml"),
        &xml_mappings[0],
    );

    let yaml_mappings = at(&at(&at(calls, 5), 1), 0);
    assert_eq!(1, count(&yaml_mappings));
    assert_ends_with(
        &format!("{bundle}/Resources/config/validation.yml"),
        &at(&yaml_mappings, 0),
    );
}

pub fn testValidationPaths(t: &Case) {
    let tests = dir().unwrap();
    let container = t.create_container_from_file_and(
        "legacy_validation_attributes",
        php_array![
            "kernel.bundles" => php_array!["TestBundle" => "Symfony\\Bundle\\FrameworkBundle\\Tests\\TestBundle"],
            "kernel.bundles_metadata" => php_array!["TestBundle" => php_array![
                "namespace" => "Symfony\\Bundle\\FrameworkBundle\\Tests",
                "path" => format!("{tests}/Fixtures/TestBundle"),
            ]],
        ],
        vec![extension_of(&symfony_validator::bundle::ValidationBundle::bundle())],
    );

    let calls = method_calls(&container, "validator.builder");

    assert_eq!(11, count(&calls));
    assert_same("addXmlMappings", at(&at(&calls, 4), 0));
    assert_same("addYamlMappings", at(&at(&calls, 5), 0));
    assert_same("addMappedClasses", at(&at(&calls, 6), 0));
    assert_same("enableAttributeMapping", at(&at(&calls, 7), 0));
    assert_same("addMethodMapping", at(&at(&calls, 8), 0));
    assert_same(php_array!["loadValidatorMetadata"], at(&at(&calls, 8), 1));
    assert_same("setMappingCache", at(&at(&calls, 9), 0));
    assert_equals(
        php_array![reference("validator.mapping.cache.adapter")],
        at(&at(&calls, 9), 1),
    );
    assert_same("setSharedMetadataKey", at(&at(&calls, 10), 0));
    let key = at(&at(&at(&calls, 10), 1), 0);
    assert_eq!(
        "container.build_id",
        Parameter::from_value(&key).expect("a parameter").id()
    );

    assert_bundle_validation_mappings(&calls, "TestBundle");
}

pub fn testValidationPathsUsingCustomBundlePath(t: &Case) {
    let tests = dir().unwrap();
    let container = t.create_container_from_file_and(
        "legacy_validation_attributes",
        php_array![
            "kernel.bundles" => php_array!["CustomPathBundle" => "Symfony\\Bundle\\FrameworkBundle\\Tests\\CustomPathBundle"],
            "kernel.bundles_metadata" => php_array!["TestBundle" => php_array![
                "namespace" => "Symfony\\Bundle\\FrameworkBundle\\Tests",
                "path" => format!("{tests}/Fixtures/CustomPathBundle"),
            ]],
        ],
        vec![extension_of(&symfony_validator::bundle::ValidationBundle::bundle())],
    );

    let calls = method_calls(&container, "validator.builder");
    assert_bundle_validation_mappings(&calls, "CustomPathBundle");
}

pub fn testValidationTranslationDomain(t: &Case) {
    let container = t.create_container_from_file_and(
        "legacy_validation_translation_domain",
        PhpArray::new(),
        vec![extension_of(
            &symfony_validator::bundle::ValidationBundle::bundle(),
        )],
    );

    assert_same(
        "messages",
        parameter(&container, "validator.translation_domain"),
    );
}

pub fn testValidationMapping(t: &Case) {
    let container = t.create_container_from_file_and(
        "legacy_validation_mapping",
        PhpArray::new(),
        vec![extension_of(
            &symfony_validator::bundle::ValidationBundle::bundle(),
        )],
    );

    let calls = method_calls(&container, "validator.builder");

    assert_same("addXmlMappings", at(&at(&calls, 4), 0));

    assert_same("addYamlMappings", at(&at(&calls, 5), 0));
    let yaml = at(&at(&at(&calls, 5), 1), 0);
    assert_eq!(3, count(&yaml));
    assert!(id_of(&at(&yaml, 0)).contains("foo.yml"));
    assert!(id_of(&at(&yaml, 1)).contains("validation.yml"));
    assert!(id_of(&at(&yaml, 2)).contains("validation.yaml"));
}

pub fn testFormsCanBeEnabledWithoutCsrfProtection(t: &Case) {
    let container = t.create_container_from_file("form_no_csrf");

    assert_same(
        false,
        parameter(&container, "form.type_extension.csrf.enabled"),
    );
}

pub fn testFormsCanBeEnabledWithoutValidation(_t: &Case) {
    for validation in [true, false] {
        let container = create_container_from_closure(move |container| {
            container.register_extension(extension_of(
                &symfony_validator::bundle::ValidationBundle::bundle(),
            ));
            container.load_from_extension(
                "framework",
                Some(php_array![
                    "form" => php_array!["csrf_protection" => false],
                    "validation" => validation,
                ]),
            )?;
            Ok(())
        });

        assert!(container.has_definition("form.factory"));
        assert_eq!(
            validation,
            container.has_definition("form.type_extension.form.validator")
        );
        assert_eq!(
            validation,
            container.has_definition("form.type_guesser.validator")
        );
    }
}

pub fn testFormCsrfFieldAttr(t: &Case) {
    let container = t.create_container_from_file("form_csrf_field_attr");

    let expected = php_array!["data-foo" => "bar", "data-bar" => "baz"];
    assert_same(
        expected,
        parameter(&container, "form.type_extension.csrf.field_attr"),
    );
}

pub fn testStopwatchEnabledWithDebugModeEnabled(t: &Case) {
    let container = t.create_container_from_file_with(
        "default_config",
        php_array!["kernel.container_class" => "foo", "kernel.debug" => true],
    );

    assert!(container.has("debug.stopwatch"));
}

pub fn testStopwatchEnabledWithDebugModeDisabled(t: &Case) {
    let container = t.create_container_from_file_with(
        "default_config",
        php_array!["kernel.container_class" => "foo"],
    );

    assert!(container.has("debug.stopwatch"));
}

pub fn testRegisterSerializerExtractor(t: &Case) {
    let container = t.create_container_from_file_and(
        "legacy_serializer",
        PhpArray::new(),
        vec![extension_of(
            &symfony_serializer::bundle::SerializerBundle::bundle(),
        )],
    );

    let serializer_extractor_definition =
        definition(&container, "property_info.serializer_extractor");

    assert_equals(
        "serializer.mapping.class_metadata_factory",
        id_of(&argument(&serializer_extractor_definition, 0_i64)),
    );
    assert!(serializer_extractor_definition.is_private());
    let tag = Value::Array(serializer_extractor_definition.tag("property_info.list_extractor"));
    assert_equals(php_array!["priority" => -999], at(&tag, 0));
}

/// `['kernel.debug' => $debug, 'kernel.container_class' => __CLASS__]`.
fn debug_data(debug: bool) -> PhpArray {
    php_array![
        "kernel.debug" => debug,
        "kernel.container_class" => "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\FrameworkExtensionTestCase",
    ]
}

pub fn testSerializerMapping(t: &Case) {
    let tests = dir().unwrap();
    let container = t.create_container_from_file_and(
        "serializer_mapping_without_attributes",
        php_array!["kernel.bundles_metadata" => php_array!["TestBundle" => php_array![
            "namespace" => "Symfony\\Bundle\\FrameworkBundle\\Tests",
            "path" => format!("{tests}/Fixtures/TestBundle"),
        ]]],
        vec![extension_of(
            &symfony_serializer::bundle::SerializerBundle::bundle(),
        )],
    );
    let project_dir = id_of(&parameter(&container, "kernel.project_dir"));
    let config_dir = format!("{tests}/Fixtures/TestBundle/Resources/config");
    let expected_loaders: Vec<(&str, String)> = vec![
        (XML, format!("{config_dir}/serialization.xml")),
        (YAML, format!("{config_dir}/serialization.yml")),
        (YAML, format!("{project_dir}/config/serializer/foo.yml")),
        (
            XML,
            format!("{config_dir}/serializer_mapping/files/foo.xml"),
        ),
        (
            YAML,
            format!("{config_dir}/serializer_mapping/files/foo.yml"),
        ),
        (
            YAML,
            format!("{config_dir}/serializer_mapping/serialization.yml"),
        ),
        (
            YAML,
            format!("{config_dir}/serializer_mapping/serialization.yaml"),
        ),
    ];

    let loaders = argument(
        &definition(&container, "serializer.mapping.chain_loader"),
        0_i64,
    );
    assert_eq!(expected_loaders.len() + 1, count(&loaders));
    assert_equals(
        reference("serializer.mapping.attribute_loader"),
        at(&loaders, 0),
    );
    for (i, (class, file)) in expected_loaders.iter().enumerate() {
        let loader = inline(&at(&loaders, i64::try_from(i).unwrap() + 1));
        assert_eq!(Some((*class).to_owned()), loader.class(), "loader {i}");
        assert_equals(php_array![file.as_str()], loader.arguments());
    }
}

pub fn testCacheDefaultRedisProvider(t: &Case) {
    let container = t.create_container_from_file("cache");

    let redis_url = "redis://localhost";
    let provider_id = format!(
        ".cache_connection.{}",
        ContainerBuilder::hash(&Value::from(redis_url))
    );

    assert!(container.has_definition(&provider_id));

    let url = argument(&definition(&container, &provider_id), 0_i64);

    assert_same(redis_url, url);
}

pub fn testCacheDefaultValkeyProvider(t: &Case) {
    let container = t.create_container_from_file("cache");

    for id in ["cache.adapter.valkey", "cache.adapter.valkey_tag_aware"] {
        assert!(
            container.has_definition(id),
            "\"{id}\" should be a service, not an alias."
        );
        let tag = Value::Array(definition(&container, id).tag("cache.pool"));
        assert_same(
            "cache.default_valkey_provider",
            at(&at(&tag, 0), "provider"),
        );
    }

    let valkey_url = "valkey://valkey-host";
    let provider_id = format!(
        ".cache_connection.{}",
        ContainerBuilder::hash(&Value::from(valkey_url))
    );

    assert!(container.has_definition(&provider_id));
    assert_same(
        valkey_url,
        argument(&definition(&container, &provider_id), 0_i64),
    );
}

/// `assertCachePoolServiceDefinitionIsCreated()`.
#[track_caller]
fn assert_cache_pool_service_definition_is_created(
    container: &ContainerBuilder,
    id: &str,
    adapter: &str,
    default_lifetime: impl Into<Value>,
) {
    assert!(
        container.has(id),
        "Service definition \"{id}\" for cache pool of type \"{adapter}\" is registered"
    );

    let pool_definition = definition(container, id);

    assert!(
        pool_definition.parent().is_some(),
        "Cache pool \"{id}\" is based on an abstract cache pool."
    );

    assert!(
        pool_definition.has_tag("cache.pool"),
        "Service definition \"{id}\" is tagged with the \"cache.pool\" tag."
    );
    assert!(
        !pool_definition.is_abstract(),
        "Service definition \"{id}\" is not abstract."
    );

    let tag = at(&Value::Array(pool_definition.tag("cache.pool")), 0);
    assert_has_key("default_lifetime", &tag);
    assert_same(default_lifetime, at(&tag, "default_lifetime"));

    let mut parent_definition = pool_definition;
    while let Some(parent_id) = parent_definition.parent() {
        parent_definition = container.find_definition(&parent_id).unwrap();
    }

    let class = match adapter {
        "cache.adapter.apcu" => "Symfony\\Component\\Cache\\Adapter\\ApcuAdapter",
        "cache.app" | "cache.adapter.filesystem" => {
            "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter"
        }
        "cache.adapter.psr6" => "Symfony\\Component\\Cache\\Adapter\\ProxyAdapter",
        "cache.adapter.redis" => "Symfony\\Component\\Cache\\Adapter\\RedisAdapter",
        "cache.adapter.array" => "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter",
        other => panic!("Unresolved adapter: {other}"),
    };
    assert_eq!(Some(class.to_owned()), parent_definition.class());
}

#[expect(clippy::too_many_lines, reason = "one upstream test method")]
pub fn testCachePoolServices(t: &Case) {
    let mut container = t
        .try_create_container_from_file(
            "cache",
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap();
    container
        .set_parameter("cache.prefix.seed", "test")
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(symfony_cache::dependency_injection::CachePoolPass),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.foo",
        "cache.adapter.apcu",
        30,
    );
    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.baz",
        "cache.adapter.filesystem",
        7,
    );
    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.foobar",
        "cache.adapter.psr6",
        10,
    );
    assert_cache_pool_service_definition_is_created(&container, "cache.def", "cache.app", "PT11S");
    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.expr",
        "cache.app",
        "13 seconds",
    );

    let chain = definition(&container, "cache.chain");

    assert_eq!(
        Some("Symfony\\Component\\Cache\\Adapter\\ChainAdapter".to_owned()),
        chain.class()
    );

    assert_equals(
        php_array![
            php_array![
                reference(".cache.chain.chained.0"),
                reference(".cache.chain.chained.1"),
                reference(".cache.chain.chained.2"),
            ],
            12,
        ],
        chain.arguments(),
    );

    let expected_seed = argument(&definition(&container, ".cache.chain.chained.1"), 0_i64);
    // `ContainerConfigurator::extension()` has a third parameter since 7.x.
    let extension_parameters = class_metadata(
        "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ContainerConfigurator",
    )
    .and_then(|c| c.declared_method("extension").map(|m| m.parameters.len()))
    .expect("ContainerConfigurator::extension()");
    let connection = if extension_parameters > 2 {
        "U5HliuY"
    } else {
        "kYdiLgf"
    };
    let expected = [
        (
            ".cache.chain.chained.0",
            "cache.adapter.array",
            php_array!["index_0" => 12],
        ),
        (
            ".cache.chain.chained.1",
            "cache.adapter.filesystem",
            php_array!["index_0" => expected_seed.clone(), "index_1" => 12],
        ),
        (
            ".cache.chain.chained.2",
            "cache.adapter.redis",
            php_array![
                "index_0" => reference(&format!(".cache_connection.{connection}")),
                "index_1" => expected_seed,
                "index_2" => 12,
            ],
        ),
    ];
    for (id, parent, arguments) in expected {
        let adapter = definition(&container, id);
        assert_eq!(Some(parent.to_owned()), adapter.parent());
        assert_equals(arguments, adapter.arguments());
        assert!(!adapter.is_public());
        assert!(adapter.is_shared());
        assert_same(
            php_array!["kernel.reset" => php_array![
                php_array!["method" => "reset", "on_shutdown" => "flag"],
            ]],
            adapter.tags(),
        );
    }

    // Test "tags: true" wrapping logic
    let tag_aware_definition = definition(&container, "cache.ccc");
    assert_eq!(
        Some("Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter".to_owned()),
        tag_aware_definition.class()
    );
    assert_cache_pool_service_definition_is_created(
        &container,
        &id_of(&argument(&tag_aware_definition, 0_i64)),
        "cache.adapter.array",
        410,
    );

    assert_equals(
        php_array![php_array![
            "setLogger",
            php_array![Value::from(Reference::with_behavior(
                "logger",
                InvalidBehavior::Ignore
            ))],
        ]],
        tag_aware_definition.method_calls(),
    );
    assert_same(
        php_array![php_array!["channel" => "cache"]],
        tag_aware_definition.tag("monolog.logger"),
    );
}

/// `RedisTagAwareAdapter::class`.
const REDIS_TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\RedisTagAwareAdapter";

pub fn testRedisTagAwareAdapter(t: &Case) {
    assert_tag_aware_aliases(
        &t.create_container_from_file("cache"),
        "cacheRedisTagAware",
        REDIS_TAG_AWARE_ADAPTER,
    );
}

/// The aliases of the pools that `$prefix` names, each on an adapter of
/// `$class`.
#[track_caller]
fn assert_tag_aware_aliases(container: &ContainerBuilder, prefix: &str, class: &str) {
    let mut aliases_for_arguments = vec![];
    for name in ["Foo", "Foo2", "Bar", "Bar2", "Baz", "Baz2"] {
        for interface in [
            "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
            "Symfony\\Contracts\\Cache\\CacheInterface",
            "Psr\\Cache\\CacheItemPoolInterface",
        ] {
            aliases_for_arguments.push(format!("{interface} ${prefix}{name}"));
        }
    }

    for alias_for_argument_str in aliases_for_arguments {
        let alias_for_argument = container
            .get_alias(&alias_for_argument_str)
            .unwrap_or_else(|_| panic!("No alias found for '{alias_for_argument_str}'"));

        let def = definition(container, &alias_for_argument.id());
        let parent = def
            .parent()
            .unwrap_or_else(|| panic!("No definition found for '{alias_for_argument_str}'"));

        let mut def_parent = definition(container, &parent);
        if let Some(parent) = def_parent.parent() {
            def_parent = definition(container, &parent);
        }

        assert_eq!(
            Some(class.to_owned()),
            def_parent.class(),
            "'{alias_for_argument_str}' is not {class}"
        );
    }
}

/// `appRedisTagAwareConfigProvider()`.
const APP_REDIS_TAG_AWARE_CONFIGS: [&str; 2] = [
    "cache_app_redis_tag_aware",
    "cache_app_redis_tag_aware_pool",
];

pub fn testAppRedisTagAwareAdapter(t: &Case) {
    for config_file in APP_REDIS_TAG_AWARE_CONFIGS {
        let container = t.create_container_from_file(config_file);

        for alias in [
            "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
            "Symfony\\Contracts\\Cache\\CacheInterface",
            "Psr\\Cache\\CacheItemPoolInterface",
        ] {
            let mut def = container.find_definition(alias).unwrap();
            while let Some(parent) = def.parent() {
                def = definition(&container, &parent);
            }

            assert_eq!(
                Some(REDIS_TAG_AWARE_ADAPTER.to_owned()),
                def.class(),
                "{config_file}"
            );
        }
    }
}

pub fn testCacheTaggableTagAppliedToPools(t: &Case) {
    let container = t.create_container_from_file("cache");

    for (id, expected_pool) in [
        ("cache.app.taggable", "cache.app"),
        ("cache.redis_tag_aware.bar", "cache.redis_tag_aware.bar"),
        (".cache.foobar.taggable", "cache.foobar"),
    ] {
        assert!(container.has_definition(id));

        let def = definition(&container, id);

        assert!(def.has_tag("cache.taggable"));
        assert_same(
            expected_pool,
            at(&at(&Value::Array(def.tag("cache.taggable")), 0), "pool"),
        );
    }
}

pub fn testCacheTaggableTagAppliedToRedisAwareAppPool(t: &Case) {
    for config_file in APP_REDIS_TAG_AWARE_CONFIGS {
        let container = t.create_container_from_file(config_file);

        let def = definition(&container, "cache.app");

        assert!(def.has_tag("cache.taggable"));
        assert_same(
            "cache.app",
            at(&at(&Value::Array(def.tag("cache.taggable")), 0), "pool"),
        );
    }
}

pub fn testCachePoolInvalidateTagsCommandRegistered(t: &Case) {
    let container = t.create_container_from_file("cache");
    assert!(container.has_definition("console.command.cache_pool_invalidate_tags"));

    let locator = ServiceLocatorArgument::from_value(&argument(
        &definition(&container, "console.command.cache_pool_invalidate_tags"),
        0_i64,
    ))
    .expect("ServiceLocatorArgument");

    let iterator = locator
        .tagged_iterator_argument()
        .filter(IteratorArgument::is_tagged)
        .expect("TaggedIteratorArgument");

    assert_eq!(Some("cache.taggable".to_owned()), iterator.tag());
    assert_eq!(Some("pool".to_owned()), iterator.index_attribute());
    assert!(iterator.needs_indexes());
}

pub fn testCachePoolClearerIsRegisteredInDebugWithoutTheProfiler(t: &Case) {
    let container = t.create_container_from_file_with("default_config", debug_data(true));

    assert!(!container.has_definition("data_collector.cache"));
    assert!(container.has_definition("cache_pool_clearer.cache_warmer"));
}

pub fn testCachePoolClearerIsNotRegisteredWithoutDebug(t: &Case) {
    let container = t.create_container_from_file_with("default_config", debug_data(false));

    assert!(!container.has_definition("cache_pool_clearer.cache_warmer"));
}

pub fn testSessionCookieSecureAuto(t: &Case) {
    let container = t.create_container_from_file("session_cookie_secure_auto");

    let expected = php_array![
        "session_factory",
        "logger",
        "session_collector",
        "request_stack"
    ];
    let locator = ServiceLocatorArgument::from_value(&argument(
        &definition(&container, "session_listener"),
        0_i64,
    ))
    .expect("ServiceLocatorArgument");
    assert_equals(
        expected,
        PhpArray::list(keys(&Value::Array(locator.values()))),
    );
}

pub fn testRobotsTagListenerIsRegisteredInDebugMode(_t: &Case) {
    let extension = || FrameworkExtension::new(platform());

    let mut container = create_container(&php_array!["kernel.debug" => true]);
    extension().load(&[], &mut container).unwrap();
    assert!(
        container.has("disallow_search_engine_index_response_listener"),
        "DisallowRobotsIndexingListener should be registered"
    );

    let definition = definition(&container, "disallow_search_engine_index_response_listener");
    assert!(
        definition.has_tag("kernel.event_subscriber"),
        "DisallowRobotsIndexingListener should have the correct tag"
    );

    let mut container = create_container(&php_array!["kernel.debug" => true]);
    extension()
        .load(
            &[php_array!["disallow_search_engine_index" => false].into()],
            &mut container,
        )
        .unwrap();
    assert!(
        !container.has("disallow_search_engine_index_response_listener"),
        "DisallowRobotsIndexingListener should not be registered when explicitly disabled"
    );

    let mut container = create_container(&php_array!["kernel.debug" => false]);
    extension().load(&[], &mut container).unwrap();
    assert!(
        !container.has("disallow_search_engine_index_response_listener"),
        "DisallowRobotsIndexingListener should NOT be registered"
    );
}

/// `HttpClientInterface::class`.
const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";

pub fn testHttpClientDefaultOptions(t: &Case) {
    let container = t.create_container_from_file("http_client_default_options");
    assert!(
        container.has_definition("http_client.transport"),
        "->registerHttpClientConfiguration() loads http_client.xml"
    );

    let default_options = php_array![
        "headers" => php_array![],
        "resolve" => php_array![],
        "extra" => php_array![],
    ];
    assert_same(
        php_array![default_options, 4, 0],
        definition(&container, "http_client.transport").arguments(),
    );

    assert!(definition(&container, "http_client").has_tag("kernel.reset"));

    assert!(
        container.has_definition("foo"),
        "should have the \"foo\" service."
    );
    let definition = definition(&container, "foo");
    assert_eq!(Some(HTTP_CLIENT_INTERFACE.to_owned()), definition.class());
    assert!(definition.has_tag("http_client.client"));
}

pub fn testScopedHttpClientWithoutQueryOption(t: &Case) {
    let container = t.create_container_from_file("http_client_scoped_without_query_option");

    assert!(
        container.has_definition("foo"),
        "should have the \"foo\" service."
    );
    assert_eq!(
        Some(HTTP_CLIENT_INTERFACE.to_owned()),
        definition(&container, "foo").class()
    );
}

pub fn testHttpClientOverrideDefaultOptions(t: &Case) {
    let container = t.create_container_from_file("http_client_override_default_options");

    let transport = definition(&container, "http_client.transport");
    assert_same(
        php_array!["foo" => "bar"],
        at(&argument(&transport, 0_i64), "headers"),
    );
    assert_same(
        php_array!["foo" => "bar"],
        at(&argument(&transport, 0_i64), "extra"),
    );
    assert_same(4, argument(&transport, 1_i64));
    assert_same(
        "http://example.com",
        argument(&definition(&container, "foo.scoping"), 1_i64),
    );

    let expected = php_array![
        "headers" => php_array!["bar" => "baz"],
        "extra" => php_array!["bar" => "baz"],
        "max_connect_duration" => 0.5,
        "query" => php_array![],
        "resolve" => php_array![],
    ];
    assert_equals(
        expected,
        argument(&definition(&container, "foo.scoping"), 2_i64),
    );
}

/// `$definition->getDecoratedService()[0]`.
#[track_caller]
fn decorated_id(definition: &Definition) -> String {
    definition
        .decorated_service()
        .expect("decorated service")
        .id
}

/// `assertInstanceOf(Reference::class, $value)` and its id.
#[track_caller]
fn reference_id(value: &Value) -> String {
    Reference::from_value(value)
        .unwrap_or_else(|| panic!("{value:?} is not a Reference"))
        .id()
        .to_owned()
}

pub fn testCachingHttpClient(t: &Case) {
    if !class_exists("Symfony\\Component\\HttpClient\\Exception\\ChunkCacheItemNotFoundException") {
        assert_throws(
            t.try_create_container_from_file("http_client_caching", FromFile::default()),
            "LogicException",
            None,
        );
        return;
    }

    let container = t.create_container_from_file("http_client_caching");

    assert!(container.has_definition("http_client.caching"));
    let definition_ = definition(&container, "http_client.caching");
    assert_eq!(Some(CACHING_HTTP_CLIENT.to_owned()), definition_.class());
    assert_same("http_client", decorated_id(&definition_));
    let arguments = Value::Array(definition_.arguments());
    assert_eq!(5, count(&arguments));
    assert_same(".inner", reference_id(&at(&arguments, 0)));
    assert_same("foo", reference_id(&at(&arguments, 1)));
    assert_has_key("headers", &at(&arguments, 2));
    assert_same(
        php_array!["X-powered" => "PHP"],
        at(&at(&arguments, 2), "headers"),
    );
    assert_same(false, at(&arguments, 3));
    assert_same(2, at(&arguments, 4));

    assert!(container.has_definition("bar.caching"));
    let definition_ = definition(&container, "bar.caching");
    assert_eq!(Some(CACHING_HTTP_CLIENT.to_owned()), definition_.class());
    let arguments = Value::Array(definition_.arguments());
    assert_same(".inner", reference_id(&at(&arguments, 0)));
    assert_same("baz", reference_id(&at(&arguments, 1)));
    assert_same(php_array![], at(&arguments, 2));
    let scoped_client = definition(&container, "bar.scoping");

    assert_same(".inner", id_of(&argument(&scoped_client, 0_i64)));
    assert_same("bar", decorated_id(&scoped_client));
}

pub fn testHttpClientRetry(t: &Case) {
    let container = t.create_container_from_file("http_client_retry");

    let strategy = definition(&container, "http_client.retry_strategy");
    assert_same(
        php_array![0 => 429, 500 => php_array!["GET", "HEAD"]],
        argument(&strategy, 0_i64),
    );
    assert_same(100, argument(&strategy, 1_i64));
    assert_same(2, argument(&strategy, 2_i64));
    assert_same(0, argument(&strategy, 3_i64));
    assert_same(0.3, argument(&strategy, 4_i64));
    assert_same(
        2,
        argument(&definition(&container, "http_client.retryable"), 2_i64),
    );

    assert_eq!(
        Some("Symfony\\Component\\HttpClient\\RetryableHttpClient".to_owned()),
        definition(&container, "foo.retryable").class()
    );
    assert_same(
        4,
        argument(&definition(&container, "foo.retry_strategy"), 2_i64),
    );
}

pub fn testHttpClientWithQueryParameterKey(t: &Case) {
    let container = t.create_container_from_file("http_client_xml_key");

    let options = argument(&definition(&container, "foo.scoping"), 2_i64);
    assert_same(php_array!["key" => "foo"], at(&options, "query"));
    assert_same(php_array!["host" => "127.0.0.1"], at(&options, "resolve"));
}

pub fn testHttpClientFullDefaultOptions(t: &Case) {
    let container = t.create_container_from_file("http_client_full_default_options");

    let default_options = argument(&definition(&container, "http_client.transport"), 0_i64);

    assert_same(
        php_array!["X-powered" => "PHP"],
        at(&default_options, "headers"),
    );
    assert_same(2, at(&default_options, "max_redirects"));
    // (float) $defaultOptions['http_version']
    let http_version = at(&default_options, "http_version");
    let version = match &http_version {
        Value::Float(f) => *f,
        Value::Int(i) => f64::from(i32::try_from(*i).unwrap()),
        other => id_of(other).parse().expect("a numeric http_version"),
    };
    assert_eq!(2.0, version);
    assert_same(
        php_array!["localhost" => "127.0.0.1"],
        at(&default_options, "resolve"),
    );
    assert_same("proxy.org", at(&default_options, "proxy"));
    assert_same(3.5, at(&default_options, "timeout"));
    assert_same(10.1, at(&default_options, "max_duration"));
    assert_same(1.5, at(&default_options, "max_connect_duration"));
    assert_same("127.0.0.1", at(&default_options, "bindto"));
    assert_same(true, at(&default_options, "verify_peer"));
    assert_same(true, at(&default_options, "verify_host"));
    assert_same("/etc/ssl/cafile", at(&default_options, "cafile"));
    assert_same("/etc/ssl", at(&default_options, "capath"));
    assert_same("/etc/ssl/cert.pem", at(&default_options, "local_cert"));
    assert_same("/etc/ssl/private_key.pem", at(&default_options, "local_pk"));
    assert_same("password123456", at(&default_options, "passphrase"));
    assert_same(
        "RC4-SHA:TLS13-AES-128-GCM-SHA256",
        at(&default_options, "ciphers"),
    );
    assert_same(
        php_array![
            "pin-sha256" => php_array!["14s5erg62v1v8471g2revg48r7==", "jsda84hjtyd4821bgfesd215bsfg5412="],
            "md5" => "sdhtb481248721thbr=",
        ],
        at(&default_options, "peer_fingerprint"),
    );
    assert_same(
        php_array!["foo" => php_array!["bar" => "baz"]],
        at(&default_options, "extra"),
    );
}

pub fn testHttpClientRateLimiter(t: &Case) {
    const THROTTLING: &str = "Symfony\\Component\\HttpClient\\ThrottlingHttpClient";
    if !class_exists(THROTTLING) {
        assert_throws(
            t.try_create_container_from_file("http_client_rate_limiter", FromFile::default()),
            "LogicException",
            None,
        );
        return;
    }

    let container = t.create_container_from_file("http_client_rate_limiter");

    for (id, decorated, limiter) in [
        (
            "http_client.throttling",
            "http_client",
            "http_client.throttling.limiter",
        ),
        ("foo.throttling", "foo", "foo.throttling.limiter"),
    ] {
        assert!(container.has_definition(id));
        let definition = definition(&container, id);
        assert_eq!(Some(THROTTLING.to_owned()), definition.class());
        assert_same(decorated, decorated_id(&definition));
        let arguments = Value::Array(definition.arguments());
        assert_eq!(2, count(&arguments));
        assert_same(".inner", reference_id(&at(&arguments, 0)));
        assert_same(limiter, reference_id(&at(&arguments, 1)));
    }
}

pub fn testRateLimiterAttributeListener(t: &Case) {
    let container = t.create_container_from_file("http_client_rate_limiter");

    assert!(container.has_definition("rate_limiter.attribute_listener"));
    let definition = definition(&container, "rate_limiter.attribute_listener");
    assert_eq!(
        Some(
            "Symfony\\Component\\HttpKernel\\EventListener\\RateLimitAttributeListener".to_owned()
        ),
        definition.class()
    );
    assert!(definition.has_tag("kernel.event_subscriber"));
}

pub fn testLoggerListenerRegistration(_t: &Case) {
    // provideLoggerListenerRegistration()
    let profiler = || php_array!["profiler" => php_array!["enabled" => true]];
    let service_id = "mailer.message_logger_listener";
    let mut profiler_and_test = profiler();
    profiler_and_test.insert("test", Value::Bool(true));
    for (extra_config, expected_registered, expected_gated) in [
        // Nothing consumes the retained messages, so the listener is dropped.
        (php_array![], false, false),
        // The profiler consumes them, but only while it is collecting.
        (profiler(), true, true),
        // The assertions read the listener directly, so it must always collect.
        (php_array!["test" => true], true, false),
        (profiler_and_test.clone(), true, false),
    ] {
        let container = create_container_from_closure(move |container| {
            let mut config = php_array![
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
                "secret" => "s3cr3t",
                "mailer" => php_array!["dsn" => "smtp://null"],
            ];
            for (key, value) in extra_config.iter() {
                config.insert(key.clone(), value.clone());
            }
            container.load_from_extension("framework", Some(config))?;
            Ok(())
        });

        assert_eq!(
            expected_registered,
            container.has_definition(service_id),
            "{service_id}"
        );

        if !expected_registered {
            continue;
        }

        let arguments = Value::Array(definition(&container, service_id).arguments());

        if expected_gated {
            assert_equals(
                null_reference("profiler.is_disabled_state_checker"),
                at(&arguments, 0),
            );
        } else {
            assert_same(php_array![], arguments);
        }
    }
}

/// `$container->getDefinition($id)->getArgument(0)`, asserted to hold one
/// reference, and that reference's id.
#[track_caller]
fn transport_of(container: &ContainerBuilder, id: &str) -> String {
    let arguments = argument(&definition(container, id), 0_i64);
    reference_id(&at(&arguments, 0))
}

pub fn testHttpClientNoMock(t: &Case) {
    let container = t.create_container_from_file("http_client_scoped_without_query_option");

    let arguments = argument(&definition(&container, "foo"), 0_i64);

    assert_eq!(1, count(&arguments));
    assert_same("http_client.transport", reference_id(&at(&arguments, 0)));
}

pub fn testHttpClientMockResponseFactory(t: &Case) {
    let container = t.create_container_from_file("http_client_mock_response_factory");

    assert!(container.has_definition(".http_client.mock_transport.my_factory"));
    assert!(container.has_definition(".http_client.mock_transport.my_other_factory"));

    // opted-out clients point at the undecorated real transport, renamed by the mock decoration
    assert_same(
        "http_client.transport.real",
        transport_of(&container, "notMocked"),
    );

    // "mocked" inherits the top-level factory, which decorates "http_client.transport" in place
    assert_same("http_client.transport", transport_of(&container, "mocked"));

    assert_same(
        ".http_client.mock_transport.my_other_factory",
        transport_of(&container, "mocked_custom_factory"),
    );
}

pub fn testHttpClientUseMockClientButOverrideInScopedClientsAndEnableFactories(t: &Case) {
    let container = t.create_container_from_file("http_client_mock");

    assert!(container.has_definition("http_client.mock_transport"));
    assert!(container.has_definition(".http_client.mock_transport.my_response_factory"));

    // opted-out clients point at the undecorated real transport, renamed by the mock decoration
    assert_same(
        "http_client.transport.real",
        transport_of(&container, "notMocked"),
    );

    // "mocked" inherits the top-level boolean factory, which decorates "http_client.transport" in place
    assert_same("http_client.transport", transport_of(&container, "mocked"));

    assert_same(
        ".http_client.mock_transport.my_response_factory",
        transport_of(&container, "mocked_with_factory"),
    );
}

/// The root client's transport checks and the mock's decoration.
#[track_caller]
fn assert_root_client_mocked(container: &ContainerBuilder, mock: &str) {
    let arguments = argument(&definition(container, "http_client"), 0_i64);
    assert_eq!(1, count(&arguments));
    assert_same("http_client.transport", reference_id(&at(&arguments, 0)));

    let decorated_service = definition(container, mock)
        .decorated_service()
        .expect("decorated service");
    assert_same("http_client.transport", decorated_service.id);
    assert_eq!(
        Some("http_client.transport.real".to_owned()),
        decorated_service.renamed_id
    );
    assert_eq!(i64::MAX, decorated_service.priority);
}

pub fn testHttpClientRootClientMockedFromTopLevelFactory(t: &Case) {
    let container = t.create_container_from_file("http_client_mock_response_factory");

    // The root client keeps using "http_client.transport"; the mock decorates it in place so decorators
    // registered on "http_client.transport" are preserved.
    assert_root_client_mocked(&container, ".http_client.mock_transport.my_factory");
}

pub fn testHttpClientRootClientMockedFromBooleanTopLevel(t: &Case) {
    let container = t.create_container_from_file("http_client_mock");

    assert_root_client_mocked(&container, "http_client.mock_transport");
}

pub fn testHttpClientMockResponseFactoryKeepsTransportDecoratable(t: &Case) {
    let container = t.create_container_from_file("http_client_mock_response_factory");

    // "http_client" keeps using "http_client.transport", so decorators registered on it stay in the chain.
    assert_same(
        "http_client.transport",
        id_of(&at(
            &argument(&definition(&container, "http_client"), 0_i64),
            0,
        )),
    );

    // The mock is wired as the innermost decorator of "http_client.transport", not as its replacement, so
    // decorators registered with any priority keep wrapping it.
    let decorated_service = definition(&container, ".http_client.mock_transport.my_factory")
        .decorated_service()
        .expect("The mock transport must decorate \"http_client.transport\".");
    assert_same("http_client.transport", decorated_service.id);
    assert_eq!(i64::MAX, decorated_service.priority);
}

pub fn testHttpClientRootClientNotMockedByDefault(t: &Case) {
    let container = t.create_container_from_file("http_client_scoped_without_query_option");

    let arguments = argument(&definition(&container, "http_client"), 0_i64);
    assert_eq!(1, count(&arguments));
    assert_same("http_client.transport", reference_id(&at(&arguments, 0)));
}

pub fn testRegisterParameterCollectingBehaviorDescribingTags(t: &Case) {
    let default_tags: Vec<Value> = class_metadata(
        "Symfony\\Component\\DependencyInjection\\Compiler\\AddBehaviorDescribingTagsPass",
    )
    .and_then(|c| {
        c.constants
            .iter()
            .find(|(name, _)| name == "DEFAULT_TAGS")
            .map(|(_, value)| value.clone())
    })
    .and_then(|value| match value {
        Value::Array(tags) => Some(tags.iter().map(|(_, t)| t.clone()).collect()),
        _ => None,
    })
    .unwrap_or_default();

    if !default_tags.contains(&Value::from("proxy")) {
        // markTestSkipped('Requires symfony/dependency-injection registering "proxy" ...')
        return;
    }

    let mut container = t
        .try_create_container_from_file(
            "default_config",
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap();
    let tags = |tags: &[&str]| tags.iter().map(|t| (*t).to_owned()).collect();
    container
        .add_compiler_pass(
            Pass::new(AddBehaviorDescribingTagsPass::new(tags(&[
                "container.do_not_inline",
                "container.service_locator",
                "container.service_subscriber",
                "kernel.event_subscriber",
                "kernel.event_listener",
                "kernel.reset",
            ]))),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(AddBehaviorDescribingTagsPass::new(tags(&[
                "kernel.locale_aware",
            ]))),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    assert!(container.has_parameter("container.behavior_describing_tags"));
    let mut expected = default_tags;
    for tag in [
        "kernel.event_subscriber",
        "kernel.event_listener",
        "kernel.reset",
        "kernel.locale_aware",
    ] {
        expected.push(tag.into());
    }
    assert_equals(
        PhpArray::list(expected),
        parameter(&container, "container.behavior_describing_tags"),
    );
}

pub fn testTrustedProxiesWithPrivateRanges(t: &Case) {
    let container = t.create_container_from_file("trusted_proxies_private_ranges");

    assert_same(
        PhpArray::list(
            symfony_http_foundation::ip_utils::PRIVATE_RANGES
                .iter()
                .map(|s| Value::from(*s)),
        ),
        parameter(&container, "kernel.trusted_proxies"),
    );
}

pub fn testAssetMapperWithoutAssets(t: &Case) {
    let container = t.create_container_from_file("asset_mapper_without_assets");

    assert!(container.has("asset_mapper"));
    assert_same(
        php_array![php_array!["method" => "reset", "on_invalid" => "ignore"]],
        definition(&container, "asset_mapper.cached_mapped_asset_factory").tag("kernel.reset"),
    );
    assert!(!container.has("asset_mapper.asset_package"));
    assert!(!container.has("assets.packages"));
    assert!(!container.has("assets._default_package"));
}

/// The framework config of the asset mapper tests.
fn asset_mapper_config(server: bool) -> PhpArray {
    php_array![
        "http_method_override" => false,
        "handle_all_throwables" => true,
        "php_errors" => php_array!["log" => true],
        "assets" => Value::Null,
        "asset_mapper" => php_array![
            "server" => server,
            "public_prefix" => "/assets_path/",
            "metadata_dir" => "%kernel.share_dir%/assets",
            "paths" => php_array!["assets/"],
        ],
    ]
}

pub fn testAssetMapperDevServerPrefix(_t: &Case) {
    // #[TestWith([true, '/assets_path/'])] #[TestWith([false, null])]
    for (server, expected_prefix) in [(true, Value::from("/assets_path/")), (false, Value::Null)] {
        let container = create_container_from_closure(move |container| {
            container.register_extension(extension_of(&AssetBundle::bundle()));
            container.load_from_extension("framework", Some(asset_mapper_config(server)))?;
            Ok(())
        });

        assert_same(
            expected_prefix,
            argument(&definition(&container, "asset_mapper.asset_package"), 3_i64),
        );
    }
}

/// The framework config of the secrets tests.
fn secrets_config(decryption_env_var: &str) -> PhpArray {
    php_array![
        "secrets" => php_array![
            "enabled" => true,
            "vault_directory" => "%kernel.project_dir%/config/secrets/%kernel.environment%",
            "decryption_env_var" => decryption_env_var,
        ],
    ]
}

pub fn testSecretsDecryptionEnvVarWithDot(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.load_from_extension("framework", Some(secrets_config("dynamic.var")))?;
        Ok(())
    });
    assert!(container.has_definition("secrets.vault"));
}

pub fn testSecretsDecryptionEnvVarWithInvalidCharacters(_t: &Case) {
    assert_throws(
        try_create_container_from_closure(
            |container| {
                container.load_from_extension("framework", Some(secrets_config("invalid@var")))?;
                Ok(())
            },
            &PhpArray::new(),
            true,
        ),
        "InvalidArgumentException",
        Some(
            "Invalid value \"invalid@var\" set as \"decryption_env_var\": only \"word\" and dot characters are allowed.",
        ),
    );
}

pub fn testEventDispatcherService(t: &Case) {
    let mut container = create_container(&php_array![
        "kernel.charset" => "UTF-8",
        "kernel.secret" => "secret",
    ]);
    container.register_extension(Arc::new(FrameworkExtension::new(platform())));
    container
        .get_compiler_pass_config()
        .set_before_optimization_passes(vec![Pass::new(LoggerPass::new())]);
    let mut container = t.load_from_file(container, "default_config").unwrap();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_property("dispatcher", Reference::new("event_dispatcher"));
    container.compile(false).unwrap();
    let Some(Value::Object(service)) = container.get("foo", InvalidBehavior::Exception).unwrap()
    else {
        panic!("foo is not an object");
    };
    let dispatcher = service
        .properties()
        .get(&Key::from("dispatcher"))
        .cloned()
        .unwrap_or(Value::Null);
    let Value::Object(dispatcher) = dispatcher else {
        panic!("the dispatcher is not an object: {dispatcher:?}");
    };
    let class = dispatcher.class().to_owned();
    // assertInstanceOf(EventDispatcherInterface::class, ...): the class
    // or one of its ancestors implements the interface.
    let implements = |class: &str| {
        let mut current = class_metadata(class);
        while let Some(metadata) = current {
            if metadata
                .interfaces
                .iter()
                .any(|i| i == "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface")
            {
                return true;
            }
            current = metadata.parent.as_deref().and_then(class_metadata);
        }
        false
    };
    assert!(
        dispatcher.instance_of("Symfony\\Component\\EventDispatcher\\EventDispatcherInterface")
            || implements(&class),
        "{class} is not an EventDispatcherInterface"
    );
}

/// A class name the tests compare.
const XML: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\XmlFileLoader";

/// A class name the tests compare.
const YAML: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\YamlFileLoader";

/// A class name the tests compare.
const CACHING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\CachingHttpClient";

/// A compiled container shared as a booted kernel's is, so its services
/// can be created (the validator resolves closures through it).
type Shared = Arc<std::sync::Mutex<symfony_dependency_injection::ContainerBuilder>>;

thread_local! {
    /// `DefinitionValidator::$called`: per thread, as each test runs on
    /// its own thread.
    static DEFINITION_VALIDATOR_CALLED: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// `framework_base() + $config`: `http_method_override`,
/// `handle_all_throwables` and `php_errors` as upstream's tests set them.
fn framework_config(key: &str, value: PhpArray) -> PhpArray {
    php_array![
        "http_method_override" => false,
        "handle_all_throwables" => true,
        "php_errors" => php_array!["log" => true],
        key => value,
    ]
}

pub fn testSessionDefaultSavePathUsesShareDir(_t: &Case) {
    let container = try_create_container_from_closure(
        |container| {
            container.load_from_extension(
                "framework",
                Some(framework_config(
                    "session",
                    php_array!["handler_id" => "session.handler.native_file"],
                )),
            )?;
            Ok(())
        },
        &php_array!["kernel.cache_dir" => "/cache", "kernel.share_dir" => "/share"],
        true,
    )
    .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));

    assert_same(
        "/share/sessions",
        parameter(&container, "session.save_path"),
    );
}

pub fn testSessionListenerInTestMode(_t: &Case) {
    let mut container = create_container(&PhpArray::new());
    FrameworkExtension::new(platform())
        .load(
            &[php_array![
                "test" => true,
                "session" => php_array!["storage_factory_id" => "session.storage.factory.mock_file"],
            ]
            .into()],
            &mut container,
        )
        .unwrap();

    assert_eq!(
        "test.session.listener",
        container.get_alias("session_listener").unwrap().id()
    );

    let listener = container.find_definition("session_listener").unwrap();
    let locator =
        ServiceLocatorArgument::from_value(&argument(&listener, 0_i64)).expect("a service locator");
    assert_equals(
        php_array![
            "session_factory",
            "logger",
            "session_collector",
            "request_stack",
        ],
        PhpArray::list(keys(&Value::Array(locator.values()))),
    );
    assert_same(
        php_array![php_array!["method" => "reset"]],
        Value::Array(listener.tag("kernel.reset")),
    );
}

/// `static function (string $method, string $url, array $options)`: the
/// `mock_response_factory` of the caching tests.
fn response_factory(respond: impl Fn(&Value, &PhpArray) -> Value + Send + Sync + 'static) -> Value {
    symfony_dependency_injection::closure::Closure::object(move |arguments: &[Value]| {
        let options = arguments[2].as_array().cloned().unwrap_or_default();
        Ok(respond(&arguments[1], &options))
    })
}

/// The compiled container of the caching tests: the `http_client` config,
/// the cache pool `pool` and the public aliases, with the mocked response
/// factory `respond`.
fn caching_container(
    config: PhpArray,
    pool: &str,
    aliases: &[(&str, &str)],
    respond: impl Fn(&Value, &PhpArray) -> Value + Send + Sync + 'static,
) -> Shared {
    let mut container =
        create_container(&php_array!["kernel.charset" => "UTF-8", "kernel.secret" => "secret"]);
    container.register_extension(Arc::new(FrameworkExtension::new(platform())));
    container
        .get_compiler_pass_config()
        .set_before_optimization_passes(vec![Pass::new(LoggerPass::new())]);
    container
        .load_from_extension("framework", Some(framework_config("http_client", config)))
        .unwrap();
    container
        .register("mock_response_factory", None)
        .unwrap()
        .set_synthetic(true);
    let adapter = Definition::new(
        Some("Symfony\\Component\\Cache\\Adapter\\ArrayAdapter"),
        PhpArray::new(),
    );
    container
        .register(
            pool,
            Some("Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter"),
        )
        .unwrap()
        .set_arguments(php_array![adapter]);
    for (alias, id) in aliases {
        container.set_alias(alias, *id).unwrap().set_public(true);
    }
    container.compile(false).unwrap();
    container
        .set("mock_response_factory", Some(response_factory(respond)))
        .unwrap();
    let shared = Arc::new(std::sync::Mutex::new(container));
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .set_shared(Arc::downgrade(&shared));
    shared
}

/// `$container->get($id)`, an HTTP client.
fn http_client(container: &Shared, id: &str) -> SharedClient {
    let client = container
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(id, InvalidBehavior::Exception)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
        .unwrap();
    HttpClientObject::of(&client).expect("an HTTP client")
}

pub fn testHttpClientsSharingACachePoolHaveTheirOwnNamespaceInIt(_t: &Case) {
    let caching = || php_array!["cache_pool" => "shared.cache"];
    let tenant = |key: &str| {
        php_array![
            "base_uri" => "https://api.example.com/",
            "headers" => php_array!["X-Api-Key" => key],
            "caching" => caching(),
        ]
    };
    let request_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = Arc::clone(&request_count);
    let container = caching_container(
        php_array![
            "mock_response_factory" => "mock_response_factory",
            "default_options" => php_array!["caching" => caching()],
            "scoped_clients" => php_array![
                "tenant_a" => tenant("A"),
                "tenant_b" => tenant("B"),
                "App\\Client" => tenant("C"),
            ],
        ],
        "shared.cache",
        &[
            ("test.default", "http_client"),
            ("test.tenant_a", "tenant_a"),
            ("test.tenant_b", "tenant_b"),
            ("test.tenant_c", "App\\Client"),
        ],
        move |_, options| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let key = options
                .get(&Key::from("normalized_headers"))
                .and_then(Value::as_array)
                .and_then(|headers| headers.get(&Key::from("x-api-key")))
                .map_or_else(|| "nobody".to_owned(), |values| id_of(&at(values, 0)));
            let response: Arc<dyn ResponseInterface> = MockResponse::new(
                format!("invoices of {key}").as_str(),
                php_array!["response_headers" => php_array!["Cache-Control" => "max-age=60"]],
            );
            ResponseObject::value(MOCK_RESPONSE, response)
        },
    );

    for (expected, id, url) in [
        ("invoices of X-Api-Key: A", "test.tenant_a", "invoices"),
        ("invoices of X-Api-Key: B", "test.tenant_b", "invoices"),
        ("invoices of X-Api-Key: C", "test.tenant_c", "invoices"),
        (
            "invoices of nobody",
            "test.default",
            "https://api.example.com/invoices",
        ),
        ("invoices of X-Api-Key: A", "test.tenant_a", "invoices"),
        (
            "invoices of nobody",
            "test.default",
            "https://api.example.com/invoices",
        ),
    ] {
        let response = http_client(&container, id)
            .request("GET", url.as_bytes(), PhpArray::new())
            .unwrap();
        assert_eq!(
            expected,
            response.get_content(true).unwrap().to_string_lossy(),
            "{id}"
        );
    }
    assert_eq!(4, request_count.load(std::sync::atomic::Ordering::SeqCst));
}

pub fn testScopedHttpClientWithCachingSendsTheOptionsOfTheScopeOnlyToUrlsInTheScope(_t: &Case) {
    let requests: Arc<std::sync::Mutex<Vec<Value>>> = Arc::default();
    let log = Arc::clone(&requests);
    let container = caching_container(
        php_array![
            "mock_response_factory" => "mock_response_factory",
            "scoped_clients" => php_array![
                "foo" => php_array![
                    "base_uri" => "https://foo.example.com/api/",
                    "auth_basic" => "user:pass",
                    "headers" => php_array!["X-Api-Key" => "SECRET"],
                    "caching" => php_array!["cache_pool" => "foo.cache"],
                ],
            ],
        ],
        "foo.cache",
        &[("test.foo", "foo")],
        move |url, options| {
            let mut headers: Vec<String> = options
                .get(&Key::from("headers"))
                .and_then(Value::as_array)
                .map_or_default(|headers| headers.values().map(id_of).collect());
            headers.sort_unstable();
            let headers = PhpArray::list(headers.iter().map(|h| Value::from(h.as_str())));
            log.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(Value::Array(php_array![url.clone(), headers]));
            let response: Arc<dyn ResponseInterface> = MockResponse::new("", PhpArray::new());
            ResponseObject::value(MOCK_RESPONSE, response)
        },
    );

    let client = http_client(&container, "test.foo");
    for url in [
        "users",
        "https://foo.example.com/api/groups",
        "https://foo.example.com/admin",
        "https://evil.example.com/",
        "//evil.example.com/path",
    ] {
        client
            .request("GET", url.as_bytes(), PhpArray::new())
            .and_then(|response| response.get_status_code())
            .unwrap();
    }

    let scoped = || {
        php_array![
            "Accept: */*",
            "Authorization: Basic dXNlcjpwYXNz",
            "X-Api-Key: SECRET",
        ]
    };
    let plain = || php_array!["Accept: */*"];
    let requests = requests
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert_same(
        php_array![
            php_array!["https://foo.example.com/api/users", scoped()],
            php_array!["https://foo.example.com/api/groups", scoped()],
            php_array!["https://foo.example.com/admin", plain()],
            php_array!["https://evil.example.com/", plain()],
            php_array!["https://evil.example.com/path", plain()],
        ],
        PhpArray::list(requests),
    );
}

pub fn testNamesWithDashes(t: &Case) {
    let container = t.create_container_from_file_and(
        "names_with_dashes",
        PhpArray::new(),
        vec![
            extension_of(&symfony_workflow::bundle::WorkflowBundle::bundle()),
            extension_of(&symfony_html_sanitizer::bundle::HtmlSanitizerBundle::bundle()),
        ],
    );

    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.my-pool",
        "cache.adapter.array",
        30,
    );
    assert_same(
        "my-limiter",
        at(
            &argument(&definition(&container, "limiter.my-limiter"), 0_i64),
            "id",
        ),
    );
    assert_same(
        php_array!["allowSafeElements", php_array![], true],
        at(
            &method_calls(&container, "html_sanitizer.config.my-sanitizer"),
            0,
        ),
    );
    assert_same(
        php_array!["draft", "in-review"],
        argument(
            &definition(&container, "workflow.my-workflow.definition"),
            0_i64,
        ),
    );
    assert_same(
        "to-review",
        argument(
            &definition(&container, ".workflow.my-workflow.transition.0"),
            0_i64,
        ),
    );
}

/// The parameters of the tests of a forwarded configuration.
fn forwarded_data() -> PhpArray {
    php_array![
        "kernel.charset" => "UTF-8",
        "kernel.secret" => "secret",
        "kernel.runtime_environment" => "test",
    ]
}

/// The container of a forwarding test: `createContainer()`,
/// `FrameworkExtension` and `$extensions` registered, `$file` loaded and
/// compiled; `without_passes` empties every list of passes first.
fn forwarded(
    t: &Case,
    file: &str,
    extensions: Vec<Arc<dyn ExtensionInterface>>,
    without_passes: bool,
) -> ContainerBuilder {
    let mut container = create_container(&forwarded_data());
    container.register_extension(Arc::new(FrameworkExtension::new(platform())));
    for extension in extensions {
        container.register_extension(extension);
    }
    let mut container = t
        .load_from_file(container, file)
        .unwrap_or_else(|e| panic!("{file}: {}: {}", e.class(), e.message()));
    if without_passes {
        let config = container.get_compiler_pass_config();
        config.set_before_optimization_passes(Vec::new());
        config.set_optimization_passes(Vec::new());
        config.set_before_removing_passes(Vec::new());
        config.set_removing_passes(Vec::new());
        config.set_after_removing_passes(Vec::new());
    }
    container
        .compile(false)
        .unwrap_or_else(|e| panic!("{file}: {}: {}", e.class(), e.message()));
    container
}

/// `createContainer($data)` with `(new FrameworkExtension())->load([$config],
/// $container)`.
fn loaded(data: &PhpArray, configs: &[PhpArray]) -> ContainerBuilder {
    let mut container = create_container(data);
    let configs: Vec<Value> = configs.iter().cloned().map(Value::Array).collect();
    FrameworkExtension::new(platform())
        .load(&configs, &mut container)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));
    container
}

/// `createContainerFromFile($file, [], true, false)`, `$service`
/// registered, then compiled.
fn compiled_with(t: &Case, file: &str, service: &str) -> ContainerBuilder {
    let mut container = uncompiled(t, file);
    container.register(service, None).unwrap();
    container.compile(false).unwrap();
    container
}

/// `createContainerFromFile($file, [], true, false)`.
fn uncompiled(t: &Case, file: &str) -> ContainerBuilder {
    t.try_create_container_from_file(
        file,
        FromFile {
            compile: false,
            ..FromFile::default()
        },
    )
    .unwrap_or_else(|e| panic!("{file}: {}: {}", e.class(), e.message()))
}

/// `new ServiceClosureArgument($reference)`.
fn service_closure(reference: impl Into<Value>) -> Value {
    ServiceClosureArgument::new(reference.into()).to_value()
}

/// The id of the alias `$id`.
#[track_caller]
fn alias(container: &ContainerBuilder, id: &str) -> String {
    container.get_alias(id).expect("alias").id()
}

/// `expectUserDeprecationMessage($message)` around `$run`.
fn expect_deprecation<T>(message: &str, run: impl FnOnce() -> T) -> T {
    let (result, seen) = symfony_deprecation_contracts::collect(run);
    assert!(
        seen.iter().any(|d| d.message == message.as_bytes()),
        "\"{message}\" was not triggered: {seen:?}"
    );
    result
}

/// `$_ENV[$name] = $value` for the container that `$config` configures.
fn container_with_env(
    name: &'static str,
    value: &'static str,
    config: PhpArray,
    data: &PhpArray,
) -> ContainerBuilder {
    try_create_container_from_closure(
        move |container| {
            let mut globals = symfony_dotenv::Globals::default();
            globals.env.insert(name, Value::from(value));
            container.set_env_var_resolver(Arc::new(GlobalsEnvVarResolver(Arc::new(Mutex::new(
                globals,
            )))));
            container.load_from_extension("framework", Some(config.clone()))?;
            Ok(())
        },
        data,
        true,
    )
    .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
}

pub fn testPropertyAccessConfigurationIsForwardedToPropertyAccessBundle(t: &Case) {
    let container = forwarded(
        t,
        "legacy_property_access",
        vec![extension_of(
            &symfony_property_access::bundle::PropertyAccessBundle::bundle(),
        )],
        false,
    );

    let def = definition(&container, "test_property_accessor");
    assert_same(
        property_accessor::MAGIC_GET | property_accessor::MAGIC_CALL,
        argument(&def, 0_i64),
    );
    assert_same(
        property_accessor::THROW_ON_INVALID_INDEX,
        argument(&def, 1_i64),
    );
    assert_same(true, argument(&def, 5_i64));
}

pub fn testControllerExpressionLanguageListsTheVariablesOfControllerEvents(t: &Case) {
    /// The language that keeps the names of the variables it is given.
    #[derive(Default)]
    struct Variables(Mutex<Option<Vec<Value>>>);
    impl ExpressionEvaluator for Variables {
        fn evaluate(
            &self,
            _expression: &Expression,
            values: &PhpArray,
        ) -> std::result::Result<Value, Throwable> {
            *self.0.lock().unwrap() = Some(values.keys().map(Key::to_value).collect());
            Ok(Value::Null)
        }
    }

    /// `createStub(HttpKernelInterface::class)`.
    struct KernelStub;
    impl HttpKernelInterface for KernelStub {
        fn handle(
            &self,
            _request: &RequestHandle,
            _type: i64,
            _catch: bool,
        ) -> std::result::Result<ResponseHandle, Throwable> {
            unreachable!("the stub handles no request")
        }
    }

    let container = t.create_container_from_file("default_config");
    let tags = Value::Array(
        definition(&container, "controller.expression_language")
            .tag("expression_language.compiled"),
    );

    let expression_language = Variables::default();
    let kernel: KernelRef = Arc::new(KernelStub);
    let request: RequestHandle = Handle::new(Request::default());
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)));
    let event = ControllerArgumentsEvent::new(
        Arc::clone(&kernel),
        ControllerEvent::new(
            kernel,
            controller,
            request.clone(),
            Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
        ),
        Vec::new(),
        request,
        Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
    );
    event
        .evaluate(&Expression::object("true"), Some(&expression_language))
        .unwrap();

    let variables = expression_language.0.lock().unwrap().take().unwrap();
    assert_same(PhpArray::list(variables), at(&at(&tags, 0), "variables"));
    let Value::Array(second) = at(&tags, 1) else {
        panic!("a second tag");
    };
    assert!(!second.contains_key(&Key::from("variables")));
}

pub fn testControllerExpressionLanguageListsEveryExpressionPropertyOfHttpKernelAttributes(
    t: &Case,
) {
    const EXPRESSION: &str = "Symfony\\Component\\ExpressionLanguage\\Expression";
    const NAMESPACE: &str = "Symfony\\Component\\HttpKernel\\Attribute\\";

    let container = t.create_container_from_file("default_config");

    let mut listed = Vec::new();
    let tags = definition(&container, "controller.expression_language")
        .tag("expression_language.compiled");
    for tag in tags.values() {
        for option in ["attributes", "string_expressions"] {
            let Value::Array(attributes) = at(tag, option) else {
                continue;
            };
            for (class, properties) in attributes.iter() {
                let Value::Array(properties) = properties else {
                    panic!("a list of properties");
                };
                for property in properties.values() {
                    listed.push(format!(
                        "{}::${}",
                        id_of(&class.to_value()),
                        id_of(property)
                    ));
                }
            }
        }
    }

    // The files of the attributes' directory, as PHP's glob() gives them.
    let lock = class_file("Symfony\\Component\\HttpKernel\\Attribute\\Lock").expect("Lock.php");
    let directory = std::path::Path::new(&lock).parent().expect("a directory");
    let mut expression_properties = Vec::new();
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "php") {
            continue;
        }
        let class = format!("{NAMESPACE}{}", path.file_stem().unwrap().to_string_lossy());
        let metadata = class_metadata(&class).unwrap_or_else(|| panic!("{class} is not recorded"));
        for property in &metadata.properties {
            let is_expression = property
                .type_
                .as_deref()
                .is_some_and(|ty| ty.split(['?', '|']).any(|ty| ty == EXPRESSION));
            if property.visibility == Visibility::Public && is_expression {
                expression_properties.push(format!("{class}::${}", property.name));
            }
        }
    }

    assert_ne!(0, expression_properties.len());
    expression_properties.retain(|property| !listed.contains(property));
    assert_eq!(Vec::<String>::new(), expression_properties);
}

pub fn testFragmentsWithoutHincludeDefaultTemplate(t: &Case) {
    let container = t.create_container_from_file("fragments_without_hinclude_template");

    assert!(container.has_definition("fragment.renderer.hinclude"));
    assert!(container.has_parameter("fragment.renderer.hinclude.global_template"));
    assert_same(
        Value::Null,
        argument(&definition(&container, "fragment.renderer.hinclude"), 2_i64),
    );
}

pub fn testUriSignerSecretDefaultsToTheKernelSecret(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.load_from_extension("framework", Some(php_array!["secret" => "s3cr3t"]))?;
        Ok(())
    });

    let secret = argument(&definition(&container, "uri_signer"), 0_i64);
    assert_eq!(
        "kernel.secret",
        Parameter::from_value(&secret).expect("a parameter").id()
    );
}

pub fn testUriSignerSecrets(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.load_from_extension(
            "framework",
            Some(php_array![
                "secret" => "s3cr3t",
                "uri_signer" => php_array!["secret" => php_array!["n3w", "s3cr3t"]],
            ]),
        )?;
        Ok(())
    });

    assert_same(
        php_array!["n3w", "s3cr3t"],
        argument(&definition(&container, "uri_signer"), 0_i64),
    );
}

pub fn testTheEnvVarOfTheTestOptionIsResolvedWhenTheContainerIsCompiled(_t: &Case) {
    for (env, enabled) in [("true", true), ("false", false)] {
        let container = container_with_env(
            "FRAMEWORK_TEST",
            env,
            php_array![
                "secret" => "s3cr3t",
                "session" => true,
                "test" => "%env(bool:FRAMEWORK_TEST)%",
            ],
            &PhpArray::new(),
        );

        assert_eq!(enabled, container.has_definition("test.service_container"));
        assert_eq!(
            if enabled {
                "session.storage.factory.mock_file"
            } else {
                "session.storage.factory.native"
            },
            alias(&container, "session.storage.factory")
        );
    }
}

pub fn testHincludeGlobalTemplateParameterIsDeprecated(t: &Case) {
    expect_deprecation(
        "Since symfony/framework-bundle 8.2: The \"fragment.renderer.hinclude.global_template\" parameter is deprecated. It will be removed in version 9.0.",
        || {
            let container = t.create_container_from_file("fragments_without_hinclude_template");
            container
                .get_parameter("fragment.renderer.hinclude.global_template")
                .unwrap();
        },
    );
}

pub fn testProfilerExclusions(t: &Case) {
    let container = t.create_container_from_file("profiler_exclusions");

    let definition = definition(&container, "profiler_listener");

    assert_same(php_array!["^/\\.well-known/"], argument(&definition, 6_i64));
    assert_same(
        php_array![
            404 => PhpArray::new(),
            400 => php_array!["^/foo", "^/bar"],
        ],
        argument(&definition, 7_i64),
    );
}

pub fn testWorkflowsConfigurationIsForwardedToWorkflowBundle(t: &Case) {
    let container = forwarded(
        t,
        "legacy_workflows",
        vec![extension_of(
            &symfony_workflow::bundle::WorkflowBundle::bundle(),
        )],
        false,
    );

    let workflow = definition(&container, "test_workflow");
    assert_eq!(
        Some("Symfony\\Component\\Workflow\\Workflow".to_owned()),
        workflow.class()
    );
    assert_same(
        "article",
        at(&at(&Value::Array(workflow.tag("workflow")), 0), "name"),
    );
}

pub fn testWebLinkConfigurationIsForwardedToWebLinkBundle(t: &Case) {
    let container = forwarded(
        t,
        "legacy_web_link",
        vec![extension_of(
            &symfony_web_link::bundle::WebLinkBundle::bundle(),
        )],
        false,
    );

    assert_eq!(
        Some("Symfony\\Component\\WebLink\\EventListener\\AddLinkHeaderListener".to_owned()),
        definition(&container, "test_add_link_header_listener").class()
    );
}

pub fn testRemoteEventConfigurationIsForwardedToRemoteEventBundle(t: &Case) {
    // provideRemoteEventConfigurationFixtures(): underscored, hyphenated
    for file in ["legacy_remote_event", "legacy_hyphenated_remote_event"] {
        let container = forwarded(
            t,
            file,
            vec![extension_of(
                &symfony_remote_event::bundle::RemoteEventBundle::bundle(),
            )],
            false,
        );

        assert_eq!(
            Some(
                "Symfony\\Component\\RemoteEvent\\Messenger\\ConsumeRemoteEventHandler".to_owned()
            ),
            definition(&container, "test_remote_event_handler").class(),
            "{file}"
        );
    }
}

pub fn testNotifierConfigurationIsForwardedToNotifierBundle(t: &Case) {
    let container = forwarded(
        t,
        "legacy_notifier",
        vec![extension_of(
            &symfony_notifier::bundle::NotifierBundle::bundle(),
        )],
        true,
    );

    assert_same(
        php_array!["twilio" => "null"],
        argument(&definition(&container, "texter.transports"), 0_i64),
    );
}

pub fn testRouterConfigurationIsForwardedToRouterBundle(t: &Case) {
    let container = forwarded(
        t,
        "legacy_router",
        vec![extension_of(
            &symfony_routing::bundle::RouterBundle::bundle(),
        )],
        true,
    );

    assert_same(
        format!(
            "{}/config/routing.xml",
            id_of(&parameter(&container, "kernel.project_dir"))
        ),
        parameter(&container, "router.resource"),
    );
}

pub fn testAssetsConfigurationIsForwardedToAssetBundle(t: &Case) {
    let container = forwarded(
        t,
        "legacy_assets",
        vec![extension_of(&symfony_asset::bundle::AssetBundle::bundle())],
        true,
    );

    let version = id_of(&argument(
        &definition(&container, "assets._default_package"),
        1_i64,
    ));
    assert_same("v1", argument(&definition(&container, &version), 0_i64));
}

pub fn testMailerConfigurationIsForwardedToMailerBundle(t: &Case) {
    let container = forwarded(t, "legacy_mailer", Vec::new(), true);

    assert_same(
        php_array!["main" => "smtp://example.com"],
        argument(&definition(&container, "mailer.transports"), 0_i64),
    );
}

pub fn testWebhookConfigurationIsForwardedToWebhookBundle(t: &Case) {
    let container = forwarded(t, "legacy_webhook", Vec::new(), true);

    assert_same(
        "sha512",
        argument(&definition(&container, "webhook.signer"), 0_i64),
    );
}

pub fn testSemaphoreConfigurationIsForwardedToSemaphoreBundle(t: &Case) {
    let container = forwarded(
        t,
        "legacy_semaphore",
        vec![extension_of(
            &symfony_semaphore::bundle::SemaphoreBundle::bundle(),
        )],
        true,
    );

    assert!(container.has_definition("semaphore.default.factory"));
    let store_def = definition(
        &container,
        &id_of(&argument(
            &definition(&container, "semaphore.default.factory"),
            0_i64,
        )),
    );
    assert_same(
        php_array![
            "Symfony\\Component\\Semaphore\\Store\\StoreFactory",
            "createStore",
        ],
        store_def.factory(),
    );
    assert_same("redis://localhost", argument(&store_def, 0_i64));
}

pub fn testMessengerConfigurationIsForwardedToMessengerBundle(t: &Case) {
    let container = forwarded(t, "legacy_messenger", Vec::new(), true);

    assert!(container.has_definition("messenger.transport.async"));
    assert_same(
        "in-memory://",
        argument(&definition(&container, "messenger.transport.async"), 0_i64),
    );
    assert_eq!(
        "messenger.bus.default",
        alias(&container, "messenger.default_bus")
    );
}

pub fn testHtmlSanitizerConfigurationIsForwardedToHtmlSanitizerBundle(t: &Case) {
    let container = forwarded(
        t,
        "legacy_html_sanitizer",
        vec![extension_of(
            &symfony_html_sanitizer::bundle::HtmlSanitizerBundle::bundle(),
        )],
        false,
    );

    let sanitizer = definition(&container, "test_html_sanitizer");
    assert_eq!(
        Some("Symfony\\Component\\HtmlSanitizer\\HtmlSanitizer".to_owned()),
        sanitizer.class()
    );
    assert_same(
        "custom",
        at(
            &at(&Value::Array(sanitizer.tag("html_sanitizer")), 0),
            "sanitizer",
        ),
    );
}

pub fn testTypeInfoConfigurationIsForwardedToTypeInfoBundle(t: &Case) {
    let container = forwarded(
        t,
        "legacy_type_info",
        vec![extension_of(
            &symfony_type_info::bundle::TypeInfoBundle::bundle(),
        )],
        false,
    );

    assert_same(
        php_array!["CustomAlias" => "int"],
        argument(
            &definition(&container, "test_type_info_context_factory"),
            1_i64,
        ),
    );
}

pub fn testUidConfigurationIsForwardedToUidBundle(t: &Case) {
    let mut container = create_container(&forwarded_data());
    container.register_extension(Arc::new(FrameworkExtension::new(platform())));
    let bundle = symfony_uid::bundle::UidBundle::bundle();
    bundle.build(&mut container).unwrap();
    container.register_extension(extension_of(&bundle));
    let mut container = t.load_from_file(container, "legacy_uid").unwrap();
    container
        .compile(false)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));

    let factory = definition(&container, "test_uuid_factory");
    assert_eq!(
        Some("Symfony\\Component\\Uid\\Factory\\UuidFactory".to_owned()),
        factory.class()
    );
    assert_same(6, argument(&factory, 0_i64));
    assert_same(
        "73902feb-9b95-4fe5-9c6f-b3e6d29e77b5",
        argument(&factory, 5_i64),
    );

    assert_eq!(
        Some("Symfony\\Component\\Uid\\Uuid47Transformer".to_owned()),
        definition(&container, "test_uuid47_transformer").class()
    );
}

pub fn testLockConfigurationIsForwardedToLockBundle(t: &Case) {
    let container = t.create_container_from_file("legacy_lock");

    assert!(container.has_definition("lock.default.factory"));
    assert_eq!(
        ".lock.flock.store",
        id_of(&argument(
            &definition(&container, "lock.default.factory"),
            0_i64
        ))
    );
    assert_eq!("lock.default.factory", alias(&container, "lock.factory"));
}

pub fn testLockAttributeListener(t: &Case) {
    let container = t.create_container_from_file("legacy_lock");

    assert!(container.has_definition("lock.attribute_listener"));
    let listener = definition(&container, "lock.attribute_listener");
    assert_eq!(
        Some("Symfony\\Component\\HttpKernel\\EventListener\\LockAttributeListener".to_owned()),
        listener.class()
    );
    assert!(listener.has_tag("kernel.event_subscriber"));
    assert_same(
        php_array![php_array!["method" => "reset"]],
        listener.tag("kernel.reset"),
    );

    let locator = ServiceLocatorArgument::from_value(&argument(&listener, 0_i64))
        .expect("a ServiceLocatorArgument");
    let iterator = locator
        .tagged_iterator_argument()
        .expect("a TaggedIteratorArgument");
    assert_eq!(Some("lock.factory".to_owned()), iterator.tag());
    assert_eq!(Some("name".to_owned()), iterator.index_attribute());
    assert_equals(reference("request_stack"), argument(&listener, 1_i64));
    assert_equals(
        null_reference("controller.expression_language"),
        argument(&listener, 2_i64),
    );
    let tags = Value::Array(
        definition(&container, "controller.expression_language")
            .tag("expression_language.compiled"),
    );
    assert_same(
        php_array!["key"],
        at(
            &at(&at(&tags, 0), "attributes"),
            "Symfony\\Component\\HttpKernel\\Attribute\\Lock",
        ),
    );
    assert_same(
        php_array![php_array!["name" => "default"]],
        definition(&container, "lock.default.factory").tag("lock.factory"),
    );
}

pub fn testLockAttributeListenerIsRemovedWhenLockIsDisabled(t: &Case) {
    let container = t.create_container_from_file("legacy_lock_disabled");

    assert!(!container.has_definition("lock.attribute_listener"));
    assert!(!container.has_definition("argument_resolver.lock"));
}

pub fn testLockValueResolver(t: &Case) {
    const CLASS: &str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\LockValueResolver";

    let container = t.create_container_from_file("legacy_lock");

    let resolver = definition(&container, "argument_resolver.lock");
    assert_eq!(Some(CLASS.to_owned()), resolver.class());
    assert_equals(
        php_array![reference("lock.attribute_listener")],
        resolver.arguments(),
    );
    assert_same(
        php_array![php_array!["priority" => 100, "name" => CLASS]],
        resolver.tag("controller.argument_value_resolver"),
    );
    assert!(resolver.has_tag("kernel.event_subscriber"));
}

pub fn testPhpErrorsThrowFollowsDebugByDefault(_t: &Case) {
    for debug in [true, false] {
        let container = loaded(&php_array!["kernel.debug" => debug], &[]);

        assert_same(
            if debug { -1 } else { 0 },
            parameter(&container, "debug.error_handler.throw_at"),
        );
    }
}

pub fn testNullPhpErrorsSettingsFollowDebug(_t: &Case) {
    for debug in [true, false] {
        let container = loaded(
            &php_array!["kernel.debug" => debug],
            &[php_array![
                "php_errors" => php_array!["log" => Value::Null, "throw" => Value::Null],
            ]],
        );

        assert_equals(
            if debug {
                null_reference("logger")
            } else {
                Value::Null
            },
            argument(
                &definition(&container, "debug.error_handler_configurator"),
                0_i64,
            ),
        );
        assert_same(
            if debug { -1 } else { 0 },
            parameter(&container, "debug.error_handler.throw_at"),
        );
    }
}

pub fn testIdeFollowsDebugByDefault(_t: &Case) {
    for debug in [true, false] {
        let container = loaded(&php_array!["kernel.debug" => debug], &[]);

        assert_same(
            if debug {
                Value::from("%env(default::SYMFONY_IDE)%")
            } else {
                Value::Null
            },
            parameter(&container, "debug.file_link_format"),
        );
    }
}

pub fn testDebugHandlersListenerResolvesTheRuntimeModeFromEnvOnDemand(_t: &Case) {
    const WEB_MODE: &str = "%env(bool:default::key:web:default:kernel.runtime_mode:)%";

    let mut container = loaded(&php_array!["kernel.runtime_mode.web" => WEB_MODE], &[]);

    let web_mode = argument(
        &definition(&container, "debug.debug_handlers_listener"),
        1_i64,
    );
    let web_mode = EnvClosureArgument::from_value(&web_mode).expect("an EnvClosureArgument");
    assert_same(
        WEB_MODE,
        container
            .resolve_env_placeholders(Value::from(web_mode.value()), &EnvFormat::Placeholder, None)
            .unwrap(),
    );
}

pub fn testDebugHandlersListenerGetsAStaticRuntimeModeAsParameter(_t: &Case) {
    let container = loaded(&php_array!["kernel.runtime_mode.web" => true], &[]);

    assert_same(
        "%kernel.runtime_mode.web%",
        argument(
            &definition(&container, "debug.debug_handlers_listener"),
            1_i64,
        ),
    );
}

pub fn testDebugHandlersListenerIsReset(_t: &Case) {
    let container = loaded(&PhpArray::new(), &[]);

    assert_same(
        php_array![php_array!["method" => "reset"]],
        definition(&container, "debug.debug_handlers_listener").tag("kernel.reset"),
    );
}

pub fn testSessionStorageFactoryFollowsTestByDefault(_t: &Case) {
    for test in [true, false] {
        let container = loaded(
            &PhpArray::new(),
            &[php_array!["test" => test, "session" => true]],
        );

        assert_eq!(
            if test {
                "session.storage.factory.mock_file"
            } else {
                "session.storage.factory.native"
            },
            alias(&container, "session.storage.factory")
        );
    }

    let container = loaded(
        &PhpArray::new(),
        &[php_array![
            "test" => true,
            "session" => php_array!["storage_factory_id" => "session.storage.factory.native"],
        ]],
    );

    assert_eq!(
        "session.storage.factory.native",
        alias(&container, "session.storage.factory")
    );
}

/// The serializers of the request payload resolver and of the listener
/// that serializes the controllers' results.
fn assert_serializers(
    container: &ContainerBuilder,
    request: impl Into<Value>,
    response: impl Into<Value>,
) {
    assert_equals(
        request,
        argument(
            &definition(container, "argument_resolver.request_payload"),
            0_i64,
        ),
    );
    assert_equals(
        service_closure(response),
        argument(
            &definition(container, "serialize_controller_result_listener"),
            0_i64,
        ),
    );
}

pub fn testRequestAndResponseSerializersDefaultToTheSerializerService(t: &Case) {
    let container = compiled_with(t, "default_config", "serializer");

    assert_serializers(
        &container,
        reference("serializer"),
        null_reference("serializer"),
    );
}

pub fn testRequestAndResponseSerializers(t: &Case) {
    let container = compiled_with(t, "request_response_serializer", "serializer");

    assert_serializers(
        &container,
        reference("serializer.request"),
        reference("serializer.response"),
    );
}

pub fn testEmptySerializerIdsAreNotIgnored(_t: &Case) {
    let mut container = try_create_container_from_closure(
        |container| {
            container.load_from_extension(
                "framework",
                Some(php_array![
                    "http_method_override" => false,
                    "handle_all_throwables" => true,
                    "php_errors" => php_array!["log" => true],
                    "request" => php_array!["serializer" => ""],
                    "response" => php_array!["serializer" => ""],
                ]),
            )?;
            Ok(())
        },
        &PhpArray::new(),
        false,
    )
    .unwrap();
    container.register("serializer", None).unwrap();
    container.compile(false).unwrap();

    assert_serializers(&container, reference(""), reference(""));
}

/// Whether the types of the controllers' results are cached.
fn assert_type_cache(expected: bool, container: &ContainerBuilder) {
    for id in [
        "serialize_controller_result_listener.cache_warmer",
        "serialize_controller_result_listener.type_cache",
        "cache.serialize_controller_result",
    ] {
        assert_eq!(expected, container.has_definition(id), "{id}");
    }
}

pub fn testSerializeControllerResultTypeCacheIsDisabledInDebug(_t: &Case) {
    for debug in [true, false] {
        let container = loaded(&php_array!["kernel.debug" => debug], &[]);

        assert_type_cache(!debug, &container);
    }
}

pub fn testSerializeControllerResultTypeCacheRequiresTheJsonStreamer(_t: &Case) {
    for json_streamer in [true, false] {
        let container = create_container_from_closure(move |container| {
            container.load_from_extension(
                "framework",
                Some(php_array![
                    "http_method_override" => false,
                    "handle_all_throwables" => true,
                    "php_errors" => php_array!["log" => true],
                ]),
            )?;

            if json_streamer {
                container.register("json_streamer.stream_writer", None)?;
            }
            Ok(())
        });

        assert_type_cache(json_streamer, &container);
    }
}

pub fn testRequestSerializerWithoutTheSerializerService(t: &Case) {
    let container = compiled_with(t, "request_serializer_without_serializer", "app.serializer");

    let resolver = definition(&container, "argument_resolver.request_payload");
    assert!(!container.has("serializer"));
    assert!(!resolver.has_errors());
    assert!(resolver.has_tag("kernel.event_subscriber"));
    assert_equals(reference("app.serializer"), argument(&resolver, 0_i64));
}

/// The definition that the one configurator of the attribute `class`
/// makes of `new ChildDefinition('')`.
fn configured_by_attribute(container: &ContainerBuilder, class: &str) -> Definition {
    let configurators = container
        .get_attribute_autoconfigurators()
        .get(class)
        .cloned()
        .unwrap_or_default();
    assert_eq!(1, configurators.len(), "{class}");

    let definition = Definition::child("");
    let attribute = AttributeMetadata {
        class: class.to_owned(),
        arguments: PhpArray::new(),
    };
    let reflector = Reflector::Class(Arc::new(ClassMetadata::class("stdClass")));
    configurators[0](&definition, &attribute, &reflector).unwrap();
    definition
}

pub fn testFormDataClassAttributeAutoconfiguration(t: &Case) {
    let mut container = uncompiled(t, "full");
    container.compile(false).unwrap();

    let definition = configured_by_attribute(
        &container,
        "Symfony\\Component\\Form\\Attribute\\AsFormType",
    );

    assert_same(
        php_array![PhpArray::new()],
        definition.tag("form.data_class"),
    );
    assert_eq!(1, definition.tag("container.excluded").len());
}

pub fn testFormTypeGuesserReadingTheDeclaredTypeOfProperties(t: &Case) {
    let container = t.create_container_from_file("full");

    let guesser = definition(&container, "form.type_guesser.type_info");

    assert_eq!(
        Some("Symfony\\Component\\Form\\TypeInfoFormTypeGuesser".to_owned()),
        guesser.class()
    );
    assert!(guesser.has_tag("form.type_guesser"));
    assert_equals(
        null_reference("form.type_guesser.type_info.cache"),
        argument(&guesser, 1_i64),
    );

    let cache = definition(&container, "form.type_guesser.type_info.cache");
    assert_same(
        php_array![
            "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter",
            "create",
        ],
        cache.factory(),
    );
    assert_equals(reference("cache.form"), argument(&cache, 1_i64));
    assert!(container.has_definition("cache.form"));

    let warmer = definition(&container, "form.type_guesser.type_info.cache_warmer");
    assert_eq!(
        Some(
            "Symfony\\Component\\Form\\CacheWarmer\\TypeInfoFormTypeGuesserCacheWarmer".to_owned()
        ),
        warmer.class()
    );
    assert!(warmer.has_tag("kernel.cache_warmer"));
    assert_same(argument(&cache, 0_i64), argument(&warmer, 1_i64));
}

pub fn testFormTypeGuesserReadingTheDeclaredTypeOfPropertiesIsNotCachedInDebug(t: &Case) {
    let container = t.create_container_from_file_with("full", php_array!["kernel.debug" => true]);

    assert!(!container.has_definition("form.type_guesser.type_info.cache_warmer"));
    assert!(!container.has_definition("form.type_guesser.type_info.cache"));
    assert!(!container.has_definition("cache.form"));
}

pub fn testDoctrineMappedClassAttributesAreForwardedToTheTag(t: &Case) {
    let mut container = uncompiled(t, "default_config");
    container.compile(false).unwrap();

    for attribute in [
        "Doctrine\\ORM\\Mapping\\Entity",
        "Doctrine\\ORM\\Mapping\\MappedSuperclass",
    ] {
        let definition = configured_by_attribute(&container, attribute);

        assert_eq!(1, definition.tag("container.excluded").len());
        assert_same(
            php_array![PhpArray::new()],
            definition.tag("doctrine.orm.entity"),
        );
    }
}

pub fn testPropertyInfoConfigurationIsForwardedToPropertyInfoBundle(t: &Case) {
    let container = t.create_container_from_file("legacy_property_info");

    assert!(container.has("property_info"));
    assert!(!container.has("property_info.constructor_extractor"));
}

pub fn testCacheConfigurationIsForwardedToCacheBundle(t: &Case) {
    let container = t.create_container_from_file("legacy_cache");

    assert_same("my-app", parameter(&container, "cache.prefix.seed"));
    assert_eq!(
        Some("cache.adapter.array".to_owned()),
        definition(&container, "cache.app").parent()
    );
    assert_eq!("cache.app", alias(&container, "test_cache_app"));
}

pub fn testTheSectionPoolsAreRegisteredAlongsideTheirSection(t: &Case) {
    // provideSectionCachePools()
    for (file, id) in [
        ("full", "cache.property_info"),
        (
            "section_cache_pools",
            "cache.messenger.restart_workers_signal",
        ),
        ("section_cache_pools", "cache.scheduler"),
        ("asset_mapper_without_assets", "cache.asset_mapper"),
    ] {
        assert!(t.create_container_from_file(file).has(id), "{file}: {id}");
        assert!(
            !t.create_container_from_file("cache_pools_without_sections")
                .has(id),
            "{id}"
        );
    }
}

/// `[AbstractAdapter::class, $method]`.
fn abstract_adapter(method: &str) -> PhpArray {
    php_array![
        "Symfony\\Component\\Cache\\Adapter\\AbstractAdapter",
        method
    ]
}

pub fn testCacheDefaultProviderDeducesTheAdapterFromTheDsn(t: &Case) {
    let container = t.create_container_from_file("cache_default_provider");

    let pool = definition(&container, "cache.app");
    assert_same(abstract_adapter("createAdapter"), pool.factory());
    let connection_id = id_of(&argument(&pool, 0_i64));
    assert!(connection_id.starts_with(".cache_connection."));

    let connection = definition(&container, &connection_id);
    assert_same(abstract_adapter("createConnection"), connection.factory());
    assert!(id_of(&argument(&connection, 0_i64)).contains("APP_CACHE_DSN"));

    // cache.system keeps its own adapter, the DSN only applies to cache.app
    assert_same(
        Value::Null,
        definition(&container, "cache.system").factory(),
    );
}

pub fn testCachePoolProviderWithoutAdapterDeducesTheAdapterFromTheDsn(t: &Case) {
    let container = t.create_container_from_file("cache_default_provider");

    let pool = definition(&container, "my_pool");
    assert_same(abstract_adapter("createAdapter"), pool.factory());

    let connection = definition(&container, &id_of(&argument(&pool, 0_i64)));
    assert_same("memcached://localhost", argument(&connection, 0_i64));
}

pub fn testCacheDefaultMongodbProvider(t: &Case) {
    let container = t.create_container_from_file("cache_mongodb");

    for id in ["cache.adapter.mongodb", "cache.adapter.mongodb_tag_aware"] {
        assert!(
            container.has_definition(id),
            "\"{id}\" should be a service, not an alias."
        );
        assert_same(
            "cache.default_mongodb_provider",
            at(&first_tag(&container, id, "cache.pool"), "provider"),
        );
    }

    let dsn = "mongodb://localhost:27017/db?collection=cache";
    let provider_id = format!(
        ".cache_connection.{}",
        ContainerBuilder::hash(&Value::from(dsn))
    );

    assert!(container.has_definition(&provider_id));

    let connection = definition(&container, &provider_id);
    assert_same(abstract_adapter("createConnection"), connection.factory());
    assert_same(dsn, argument(&connection, 0_i64));
}

pub fn testCacheMongodbPoolDeducesTheAdapterFromTheDsn(t: &Case) {
    let container = t.create_container_from_file("cache_mongodb");

    let pool = definition(&container, "my_mongodb_pool");
    assert_same(abstract_adapter("createAdapter"), pool.factory());

    let connection = definition(&container, &id_of(&argument(&pool, 0_i64)));
    assert_same(
        "mongodb://localhost:27017/db?collection=pool",
        argument(&connection, 0_i64),
    );
}

pub fn testPdoTagAwareAdapter(t: &Case) {
    let container = t.create_container_from_file("cache_pdo_tag_aware");

    assert_tag_aware_aliases(
        &container,
        "cachePdoTagAware",
        "Symfony\\Component\\Cache\\Adapter\\PdoTagAwareAdapter",
    );
}

pub fn testNullRobotsTagSettingFollowsDebug(_t: &Case) {
    for debug in [true, false] {
        let container = loaded(
            &php_array!["kernel.debug" => debug],
            &[php_array!["disallow_search_engine_index" => Value::Null]],
        );

        assert_eq!(
            debug,
            container.has("disallow_search_engine_index_response_listener")
        );
    }
}

pub fn testTheEnvVarOfTheRobotsTagOptionIsResolvedWhenTheContainerIsCompiled(_t: &Case) {
    for (env, enabled) in [("true", true), ("false", false)] {
        let container = container_with_env(
            "FRAMEWORK_DISALLOW_SEARCH_ENGINE_INDEX",
            env,
            php_array![
                "disallow_search_engine_index" => "%env(bool:FRAMEWORK_DISALLOW_SEARCH_ENGINE_INDEX)%",
            ],
            &php_array!["kernel.debug" => !enabled],
        );

        assert_eq!(
            enabled,
            container.has("disallow_search_engine_index_response_listener")
        );
    }
}

pub fn testSessionCookieSecureResolvesEnvVars(_t: &Case) {
    let container = try_create_container_from_closure(
        |container| {
            container.load_from_extension(
                "framework",
                Some(php_array![
                    "session" => php_array!["cookie_secure" => "%env(SESSION_COOKIE_SECURE)%"],
                ]),
            )?;
            Ok(())
        },
        &php_array!["env(SESSION_COOKIE_SECURE)" => "auto"],
        true,
    )
    .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));

    assert_same(
        true,
        argument(
            &definition(&container, "session.storage.factory.native"),
            3_i64,
        ),
    );
    assert_same(
        true,
        argument(
            &definition(&container, "session.storage.factory.php_bridge"),
            2_i64,
        ),
    );
    assert_same(
        "auto",
        at(
            &parameter(&container, "session.storage.options"),
            "cookie_secure",
        ),
    );
}

pub fn testRateLimitValueResolver(t: &Case) {
    const CLASS: &str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RateLimitValueResolver";

    let container = t.create_container_from_file("http_client_rate_limiter");

    let resolver = definition(&container, "argument_resolver.rate_limit");
    assert_eq!(Some(CLASS.to_owned()), resolver.class());
    assert_same(
        php_array![php_array!["priority" => 100, "name" => CLASS]],
        resolver.tag("controller.argument_value_resolver"),
    );
    assert!(resolver.has_tag("kernel.event_subscriber"));
}

pub fn testRateLimiterAttributeListenerIsRemovedWhenRateLimiterIsDisabled(t: &Case) {
    let container = t.create_container_from_file("rate_limiter_disabled");

    assert!(!container.has_definition("rate_limiter.attribute_listener"));
    assert!(!container.has_definition("argument_resolver.rate_limit"));
}

pub fn testControllerExpressionLanguageRegistersTheSecurityProvider(t: &Case) {
    let container = t.create_container_from_file("full");

    assert_equals(
        php_array![php_array![
            "registerProvider",
            php_array![Value::from(Reference::with_behavior(
                "security.expression_language_provider",
                InvalidBehavior::Ignore
            ))],
        ]],
        method_calls(&container, "controller.expression_language"),
    );
}

pub fn testAssetMapperMinimumReleaseAge(t: &Case) {
    let container = t.create_container_from_file("asset_mapper_minimum_release_age");

    assert_same(
        604_800,
        argument(
            &definition(&container, "asset_mapper.importmap.update_checker"),
            3_i64,
        ),
    );
}

pub fn testAssetMapperImportmapEntries(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.register_extension(extension_of(&symfony_asset::bundle::AssetBundle::bundle()));
        container.load_from_extension(
            "framework",
            Some(php_array![
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
                "assets" => Value::Null,
                "asset_mapper" => php_array![
                    "paths" => php_array!["assets/"],
                    "metadata_dir" => "%kernel.share_dir%/assets",
                    "importmap_entries" => "reachable",
                    "importmap_polyfill" => "my-polyfill",
                ],
            ]),
        )?;
        Ok(())
    });

    assert_same(
        "reachable",
        argument(
            &definition(&container, "asset_mapper.importmap.generator"),
            4_i64,
        ),
    );
    // the polyfill name is configured on the renderer only, and handed over at render time
    assert_same(
        "my-polyfill",
        argument(
            &definition(&container, "asset_mapper.importmap.renderer"),
            3_i64,
        ),
    );
}

pub fn testAssetMapperMetadataDirIsConfigurable(t: &Case) {
    let container = t.create_container_from_file("asset_mapper_metadata_dir");

    assert_same(
        format!(
            "{}/var/assets",
            id_of(&parameter(&container, "kernel.project_dir"))
        ),
        argument(
            &definition(
                &container,
                "asset_mapper.compiled_asset_mapper_config_reader",
            ),
            0_i64,
        ),
    );
}

pub fn testAssetMapperMetadataDirFallsBackToThePublicAssetsDirectory(t: &Case) {
    let container = t.create_container_from_file("asset_mapper_default_metadata_dir");

    assert_ends_with(
        "/assets",
        &argument(
            &definition(
                &container,
                "asset_mapper.compiled_asset_mapper_config_reader",
            ),
            0_i64,
        ),
    );
}

pub fn testJsonStreamerConfigurationIsForwardedToJsonStreamerBundle(t: &Case) {
    let container = t.create_container_from_file("legacy_json_streamer");

    assert!(container.has("test_json_streamer_stream_writer"));
    assert_same(
        php_array!["include_null_properties" => true],
        parameter(&container, ".json_streamer.default_options"),
    );
}

/// The `$configDir` of the schema resolver of `lint:yaml`.
fn yaml_schema_config_dir(container: &ContainerBuilder) -> Value {
    let resolver = argument(&definition(container, "console.command.yaml_lint"), 0_i64);
    argument(&inline(&resolver), 0_i64)
}

pub fn testYamlLintCommandUsesTheKernelConfigDir(t: &Case) {
    let container = t.create_container_from_file_with(
        "default_config",
        php_array![".kernel.config_dir" => "/project/config"],
    );

    assert_same("/project/config", yaml_schema_config_dir(&container));
}

pub fn testYamlLintCommandWithoutKernelConfigDir(t: &Case) {
    let container = t.create_container_from_file("default_config");

    // Without a config directory, the generated schema.json is never applied.
    assert_same(Value::Null, yaml_schema_config_dir(&container));
}
