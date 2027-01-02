//! Port of Symfony\Bundle\TwigBundle\Tests\DependencyInjection\TwigExtensionTest.php.
//!
//! The `php` fixtures are PHP files that call `loadFromExtension()`: their
//! arrays are written here. The `yml` fixtures are read from upstream's
//! checkout with `YamlFileLoader`, as are the `AcmeBundle` and template
//! directories the loader paths point at; the tests are skipped when
//! `upstream/` is not fetched.
//!
//! The class registry is an install with symfony/form, symfony/translation,
//! symfony/mailer and symfony/validator, so the tests' `class_exists()`
//! branches all run.
//!
//! Not ported: `testStopwatchExtensionAvailability` (it instantiates Twig's
//! stopwatch extension) and `testRuntimeLoader` (it needs `SafeClassPass`
//! and `RuntimeLoaderPass`).
//!
//! Upstream: symfony/twig-bundle Tests/DependencyInjection/TwigExtensionTest.php

use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_twig_bundle::dependency_injection::TwigExtension;
use php2rs_rustfony_twig_bundle::dependency_injection::compiler::{
    RuntimeLoaderPass, SafeClassPass,
};
use php2rs_rustfony_twig_bundle::register_classes;
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::loader::{YamlFileLoader, shared};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, ParameterBag, Reference,
};

const ENVIRONMENT: &str = "Twig\\Environment";
const BODY_RENDERER: &str = "Symfony\\Bridge\\Twig\\Mime\\BodyRenderer";
const HTML_TO_TEXT_CONVERTER: &str =
    "?Symfony\\Component\\Mime\\HtmlToTextConverter\\HtmlToTextConverterInterface";
const LOCALE_SWITCHER: &str = "?Symfony\\Component\\Translation\\LocaleSwitcher";
const ESCAPER_RUNTIME: &str = "Twig\\Runtime\\EscaperRuntime";
const FORM_RENDERER: &str = "Symfony\\Component\\Form\\FormRenderer";
const HTML_ERROR_RENDERER: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer";

/// The `full` fixture's `pi` global.
#[expect(clippy::approx_constant, reason = "upstream's fixture value")]
const PI_FIXTURE: f64 = 3.14;

/// `__DIR__`: upstream's `Tests/DependencyInjection`, `None` when
/// `upstream/` is not fetched.
fn dir() -> Option<String> {
    let manifest = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
    let workspace = manifest.strip_suffix("/crates/twig-bundle")?;
    let dir = format!("{workspace}/upstream/symfony/twig-bundle/Tests/DependencyInjection");
    if std::path::Path::new(&dir).is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: upstream/symfony/twig-bundle is not fetched");
        None
    }
}

fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    for class in [
        "Symfony\\Component\\Form\\Form",
        "Symfony\\Component\\Translation\\Translator",
        "Symfony\\Component\\Translation\\LocaleSwitcher",
        "Symfony\\Component\\Mailer\\Mailer",
        "Symfony\\Component\\Validator\\Constraint",
    ] {
        registry.add_class(ClassMetadata::class(class));
    }
    registry.add_class(ClassMetadata::interface(
        "Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
    ));
    register_classes(&mut registry);
    Arc::new(registry)
}

/// `createContainer($buildDir, $projectDir)`, with the extension
/// registered.
fn create_container(
    dir: &str,
    build_dir: Option<&str>,
    project_dir: Option<&str>,
) -> ContainerBuilder {
    let project_dir = project_dir.unwrap_or(dir);
    let parameters = php_array![
        "kernel.cache_dir" => dir,
        "kernel.build_dir" => build_dir.unwrap_or(dir),
        "kernel.project_dir" => project_dir.replace('%', "%%"),
        "kernel.charset" => "UTF-8",
        "kernel.debug" => false,
        "kernel.bundles" => php_array![
            "AcmeBundle" => "Symfony\\Bundle\\TwigBundle\\Tests\\DependencyInjection\\AcmeBundle\\AcmeBundle",
        ],
        "kernel.bundles_metadata" => php_array![
            "AcmeBundle" => php_array![
                "namespace" => "Symfony\\Bundle\\TwigBundle\\Tests\\DependencyInjection\\AcmeBundle",
                "path" => format!("{dir}/AcmeBundle"),
            ],
        ],
    ];
    let mut container =
        ContainerBuilder::with_parameter_bag(ParameterBag::new(&parameters).expect("parameters"));
    container.set_class_registry(classes());
    container.register_extension(Arc::new(TwigExtension::new()));
    container
}

/// The tree's `docUrl()` asks Composer for the bundle's version: in
/// upstream's test run the bundle is the root package.
fn set_version() {
    symfony_config::composer::set_installed_versions([("symfony/twig-bundle", Some("8.1.9.0"))]);
}

/// `compileContainer($container)`.
fn compile_container(container: &mut ContainerBuilder) {
    set_version();
    let config = container.get_compiler_pass_config();
    config.set_optimization_passes(Vec::new());
    config.set_removing_passes(Vec::new());
    config.set_after_removing_passes(Vec::new());
    container.compile(false).expect("compile");
}

/// The `php` fixtures' `loadFromExtension('twig', ...)` values.
fn php_fixture(file: &str) -> Option<PhpArray> {
    match file {
        "customTemplateEscapingGuesser" => Some(php_array![
            "autoescape_service" => "my_project.some_bundle.template_escaping_guesser",
            "autoescape_service_method" => "guess",
        ]),
        "empty" => None,
        "extra" => Some(php_array!["paths" => php_array!["namespaced_path3" => "namespace3"]]),
        "formats" => Some(php_array![
            "date" => php_array![
                "format" => "Y-m-d",
                "interval_format" => "%d",
                "timezone" => "Europe/Berlin",
            ],
            "number_format" => php_array![
                "decimals" => 2,
                "decimal_point" => ",",
                "thousands_separator" => ".",
            ],
        ]),
        "full" => Some(php_array![
            "form_themes" => php_array!["MyBundle::form.html.twig"],
            "globals" => php_array![
                "foo" => "@bar",
                "baz" => "@@qux",
                "pi" => PI_FIXTURE,
                "bad" => php_array!["key" => "foo"],
            ],
            "auto_reload" => false,
            "charset" => "ISO-8859-1",
            "debug" => true,
            "strict_variables" => true,
            "default_path" => "%kernel.project_dir%/Fixtures/templates",
            "paths" => {
                let mut paths = PhpArray::list([Value::from("path1"), Value::from("path2")]);
                paths.insert("namespaced_path1", Value::from("namespace1"));
                paths.insert("namespaced_path2", Value::from("namespace2"));
                paths
            },
        ]),
        "mailer" => Some(php_array![
            "mailer" => php_array!["html_to_text_converter" => "my_converter"],
        ]),
        "no-cache" => Some(php_array!["cache" => false]),
        "path-cache" => Some(php_array!["cache" => "random-path"]),
        "prod-cache" => Some(php_array!["cache" => true, "auto_reload" => false]),
        other => panic!("no fixture {other}"),
    }
}

/// `loadFromFile($container, $file, $format)`.
fn load_from_file(
    dir: &str,
    container: ContainerBuilder,
    file: &str,
    format: &str,
) -> ContainerBuilder {
    match format {
        "php" => {
            let mut container = container;
            container
                .load_from_extension("twig", php_fixture(file))
                .expect("loadFromExtension");
            container
        }
        "yml" => {
            let shared = shared(container);
            let loader = YamlFileLoader::new(
                shared.clone(),
                Arc::new(FileLocator::new([format!("{dir}/Fixtures/yml")])),
                None,
                false,
            );
            loader
                .load(&Value::from(format!("{file}.yml")), None)
                .expect("load");
            drop(loader);
            Arc::try_unwrap(shared)
                .unwrap_or_else(|_| panic!("the only reference"))
                .into_inner()
                .unwrap_or_else(PoisonError::into_inner)
        }
        other => panic!("no format {other}"),
    }
}

fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container.get_definition(id).expect("definition")
}

/// `$container->getDefinition('twig')->getArgument(1)[$key]`.
fn option(container: &ContainerBuilder, key: &str) -> Option<Value> {
    let options = definition(container, "twig").argument(1).expect("options");
    options
        .as_array()
        .expect("options array")
        .get(&Key::from(key))
        .cloned()
}

/// `$definition->getMethodCalls()` as `[method, arguments]` pairs.
fn calls(definition: &Definition) -> Vec<(String, PhpArray)> {
    definition
        .method_calls()
        .values()
        .map(|call| {
            let call = call.as_array().expect("call");
            let method = call
                .get(&Key::Int(0))
                .and_then(Value::as_string)
                .expect("method")
                .to_string_lossy()
                .into_owned();
            let arguments = call
                .get(&Key::Int(1))
                .and_then(Value::as_array)
                .cloned()
                .expect("arguments");
            (method, arguments)
        })
        .collect()
}

fn arg(arguments: &PhpArray, i: i64) -> Value {
    arguments.get(&Key::Int(i)).cloned().expect("argument")
}

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

fn contains(list: &Value, needle: &str) -> bool {
    list.as_array()
        .is_some_and(|l| l.values().any(|v| phpunit_equals(v, &Value::from(needle))))
}

const FORMATS: &[&str] = &["php", "yml"];

/// `getFormatsAndBuildDir()`: the build directory relative to `__DIR__`.
const FORMATS_AND_BUILD_DIR: &[(&str, Option<&str>)] = &[
    ("php", None),
    ("php", Some("/build")),
    ("yml", None),
    ("yml", Some("/build")),
];

#[test]
fn testLoadEmptyConfiguration() {
    let Some(dir) = dir() else { return };
    let mut container = create_container(&dir, None, None);
    container.load_from_extension("twig", None).expect("load");
    compile_container(&mut container);

    assert_eq!(
        Some(ENVIRONMENT.to_owned()),
        definition(&container, "twig").class(),
        "->load() loads the twig.php file"
    );

    assert!(
        contains(
            &container
                .get_parameter("twig.form.resources")
                .expect("resources"),
            "form_div_layout.html.twig"
        ),
        "->load() includes default template for form resources"
    );

    // Twig options
    assert_eq!(
        Some(Value::from("%kernel.cache_dir%/twig")),
        option(&container, "cache")
    );
    assert_eq!(
        Some(Value::from("%kernel.charset%")),
        option(&container, "charset")
    );
    assert_eq!(
        Some(Value::from("%kernel.debug%")),
        option(&container, "debug")
    );

    // class_exists(Mailer::class)
    assert_eq!(
        2,
        definition(&container, "twig.mime_body_renderer")
            .arguments()
            .len()
    );

    // interface_exists(ValidatorInterface::class)
    assert!(container.has_definition("twig.validator"));
}

#[test]
fn testLoadFullConfiguration() {
    let Some(dir) = dir() else { return };
    for &(format, build_dir) in FORMATS_AND_BUILD_DIR {
        let build_dir = build_dir.map(|b| format!("{dir}{b}"));
        let container = create_container(&dir, build_dir.as_deref(), None);
        let mut container = load_from_file(&dir, container, "full", format);
        compile_container(&mut container);

        assert_eq!(
            Some(ENVIRONMENT.to_owned()),
            definition(&container, "twig").class()
        );

        // Form resources
        let resources = container
            .get_parameter("twig.form.resources")
            .expect("resources");
        assert!(contains(&resources, "form_div_layout.html.twig"));
        assert!(contains(&resources, "MyBundle::form.html.twig"));

        // Globals
        let calls = calls(&definition(&container, "twig"));
        assert_eq!(Value::from("app"), arg(&calls[0].1, 0));
        assert!(phpunit_equals(
            &reference("twig.app_variable"),
            &arg(&calls[0].1, 1)
        ));
        assert_eq!(Value::from("foo"), arg(&calls[2].1, 0));
        assert!(phpunit_equals(&reference("bar"), &arg(&calls[2].1, 1)));
        assert_eq!(Value::from("baz"), arg(&calls[3].1, 0));
        assert_eq!(Value::from("@qux"), arg(&calls[3].1, 1));
        assert_eq!(Value::from("pi"), arg(&calls[4].1, 0));
        assert!(phpunit_equals(
            &Value::Float(PI_FIXTURE),
            &arg(&calls[4].1, 1)
        ));
        assert_eq!(Value::from("bad"), arg(&calls[5].1, 0));
        assert!(phpunit_equals(
            &Value::Array(php_array!["key" => "foo"]),
            &arg(&calls[5].1, 1)
        ));

        // Twig options
        assert_eq!(Some(Value::Bool(false)), option(&container, "auto_reload"));
        assert_eq!(Some(Value::from("name")), option(&container, "autoescape"));
        assert_eq!(None, option(&container, "base_template_class"));
        assert_eq!(
            Some(Value::from("ISO-8859-1")),
            option(&container, "charset")
        );
        assert_eq!(Some(Value::Bool(true)), option(&container, "debug"));
        assert_eq!(
            Some(Value::Bool(true)),
            option(&container, "strict_variables")
        );
        let expected = if build_dir.is_some() {
            reference("twig.template_cache.chain")
        } else {
            Value::from("%kernel.cache_dir%/twig")
        };
        assert!(
            phpunit_equals(&expected, &option(&container, "cache").expect("cache")),
            "{format} {build_dir:?}"
        );
    }
}

#[test]
fn testLoadNoCacheConfiguration() {
    let Some(dir) = dir() else { return };
    for &(format, build_dir) in FORMATS_AND_BUILD_DIR {
        let build_dir = build_dir.map(|b| format!("{dir}{b}"));
        let container = create_container(&dir, build_dir.as_deref(), None);
        let mut container = load_from_file(&dir, container, "no-cache", format);
        compile_container(&mut container);

        assert_eq!(
            Some(ENVIRONMENT.to_owned()),
            definition(&container, "twig").class()
        );
        assert_eq!(Some(Value::Bool(false)), option(&container, "cache"));
    }
}

#[test]
fn testLoadPathCacheConfiguration() {
    let Some(dir) = dir() else { return };
    for &(format, build_dir) in FORMATS_AND_BUILD_DIR {
        let build_dir = build_dir.map(|b| format!("{dir}{b}"));
        let container = create_container(&dir, build_dir.as_deref(), None);
        let mut container = load_from_file(&dir, container, "path-cache", format);
        compile_container(&mut container);

        assert_eq!(
            Some(ENVIRONMENT.to_owned()),
            definition(&container, "twig").class()
        );
        assert_eq!(
            Some(Value::from("random-path")),
            option(&container, "cache")
        );
    }
}

#[test]
fn testLoadProdCacheConfiguration() {
    let Some(dir) = dir() else { return };
    for &(format, build_dir) in FORMATS_AND_BUILD_DIR {
        let build_dir = build_dir.map(|b| format!("{dir}{b}"));
        let container = create_container(&dir, build_dir.as_deref(), None);
        let mut container = load_from_file(&dir, container, "prod-cache", format);
        compile_container(&mut container);

        assert_eq!(
            Some(ENVIRONMENT.to_owned()),
            definition(&container, "twig").class()
        );
        let expected = if build_dir.is_some() {
            reference("twig.template_cache.chain")
        } else {
            Value::from("%kernel.cache_dir%/twig")
        };
        assert!(phpunit_equals(
            &expected,
            &option(&container, "cache").expect("cache")
        ));
    }
}

#[test]
fn testLoadCustomTemplateEscapingGuesserConfiguration() {
    let Some(dir) = dir() else { return };
    for format in FORMATS {
        let container = create_container(&dir, None, None);
        let mut container =
            load_from_file(&dir, container, "customTemplateEscapingGuesser", format);
        compile_container(&mut container);

        let expected = Value::Array(PhpArray::list([
            reference("my_project.some_bundle.template_escaping_guesser"),
            Value::from("guess"),
        ]));
        assert!(phpunit_equals(
            &expected,
            &option(&container, "autoescape").expect("autoescape")
        ));
    }
}

#[test]
fn testLoadDefaultTemplateEscapingGuesserConfiguration() {
    let Some(dir) = dir() else { return };
    for format in FORMATS {
        let container = create_container(&dir, None, None);
        let mut container = load_from_file(&dir, container, "empty", format);
        compile_container(&mut container);

        assert_eq!(Some(Value::from("name")), option(&container, "autoescape"));
    }
}

#[test]
fn testLoadCustomDateFormats() {
    let Some(dir) = dir() else { return };
    for format in FORMATS {
        let container = create_container(&dir, None, None);
        let mut container = load_from_file(&dir, container, "formats", format);
        compile_container(&mut container);

        let environment_configurator = definition(&container, "twig.configurator.environment");
        let argument = |i: i64| environment_configurator.argument(i).expect("argument");

        assert!(Value::from("Y-m-d").identical(&argument(0)));
        assert!(Value::from("%d").identical(&argument(1)));
        assert!(Value::from("Europe/Berlin").identical(&argument(2)));
        assert!(Value::Int(2).identical(&argument(3)));
        assert!(Value::from(",").identical(&argument(4)));
        assert!(Value::from(".").identical(&argument(5)));
    }
}

#[test]
fn testGlobalsWithDifferentTypesAndValues() {
    let Some(dir) = dir() else { return };
    let globals = php_array![
        "array" => PhpArray::new(),
        "false" => false,
        "float" => 2.0,
        "integer" => 3,
        "null" => Value::Null,
        "object" => Value::new_object(GenericObject::new("stdClass", PhpArray::new())),
        "string" => "foo",
        "true" => true,
    ];

    let mut container = create_container(&dir, None, None);
    container
        .load_from_extension("twig", Some(php_array!["globals" => globals.clone()]))
        .expect("load");
    compile_container(&mut container);

    let calls = calls(&definition(&container, "twig"));
    let mut expected = globals.iter();
    for (_, arguments) in calls.iter().skip(2) {
        let (key, value) = expected.next().expect("a global");
        assert_eq!(key.to_value(), arg(arguments, 0));
        assert!(value.identical(&arg(arguments, 1)), "{key:?}");
    }
}

#[test]
fn testTwigLoaderPaths() {
    let Some(dir) = dir() else { return };
    for format in FORMATS {
        let container = create_container(&dir, None, None);
        let container = load_from_file(&dir, container, "full", format);
        let mut container = load_from_file(&dir, container, "extra", format);
        compile_container(&mut container);

        let paths: Vec<Vec<Value>> =
            calls(&definition(&container, "twig.loader.native_filesystem"))
                .into_iter()
                .filter(|(method, arguments)| {
                    method == "addPath"
                        && !arg(arguments, 0)
                            .as_string()
                            .is_some_and(|p| p.to_string_lossy().contains("Form"))
                })
                .map(|(_, arguments)| arguments.values().cloned().collect())
                .collect();

        let path = |p: &str| Value::from(p);
        let expected: Vec<Vec<Value>> = vec![
            vec![path("path1")],
            vec![path("path2")],
            vec![path("namespaced_path1"), path("namespace1")],
            vec![path("namespaced_path2"), path("namespace2")],
            vec![path("namespaced_path3"), path("namespace3")],
            vec![
                path(&format!("{dir}/Fixtures/templates/bundles/AcmeBundle")),
                path("Acme"),
                Value::Bool(false),
            ],
            vec![
                path(&format!("{dir}/AcmeBundle/Resources/views")),
                path("Acme"),
                Value::Bool(false),
            ],
            vec![
                path(&format!("{dir}/AcmeBundle/Resources/views")),
                path("!Acme"),
                Value::Bool(false),
            ],
            vec![
                path(&format!("{dir}/Fixtures/templates")),
                path("__main__"),
                Value::Bool(false),
            ],
        ];
        assert_eq!(expected, paths, "{format}");
    }
}

#[test]
fn testCustomHtmlToTextConverterService() {
    let Some(dir) = dir() else { return };
    for format in FORMATS {
        let container = create_container(&dir, None, None);
        let mut container = load_from_file(&dir, container, "mailer", format);
        compile_container(&mut container);

        let body_renderer = definition(&container, "twig.mime_body_renderer");
        assert_eq!(3, body_renderer.arguments().len());
        assert!(phpunit_equals(
            &reference("my_converter"),
            &body_renderer.argument("$converter").expect("$converter")
        ));
    }
}

#[test]
fn testDefaultPathContainingAPercentSign() {
    let Some(dir) = dir() else { return };
    // two percent signs are required: "%2Fother%" is what the parameter bag reads as a reference
    let temp = std::env::temp_dir().to_string_lossy().replace('\\', "/");
    let project_dir = format!("{temp}/sf_twig_my%2Fother%2Fbranch_{}", std::process::id());
    std::fs::create_dir_all(format!("{project_dir}/templates")).expect("templates");

    let mut container = create_container(&dir, None, Some(&project_dir));
    container
        .load_from_extension(
            "twig",
            Some(php_array!["default_path" => "%kernel.project_dir%/templates"]),
        )
        .expect("load");
    compile_container(&mut container);

    let paths: Vec<String> = calls(&definition(&container, "twig.loader.native_filesystem"))
        .into_iter()
        .filter(|(method, arguments)| {
            method == "addPath"
                && (arguments.len() == 1 || arg(arguments, 1) == Value::from("__main__"))
        })
        .map(|(_, arguments)| {
            arg(&arguments, 0)
                .as_string()
                .expect("path")
                .to_string_lossy()
                .replace("%%", "%")
        })
        .collect();

    let _ = std::fs::remove_dir_all(&project_dir);
    assert!(
        paths.contains(&format!("{project_dir}/templates")),
        "{paths:?}"
    );
}

/// What the full compile of `testRuntimeLoader` reflects beyond
/// [`classes`]: the Twig bridge's classes whose constructors the named
/// arguments of the bundle's services refer to (upstream's run has the
/// bridge installed).
fn runtime_loader_classes() -> Arc<ClassRegistry> {
    let mut registry = Arc::unwrap_or_clone(classes());
    let constructor = |parameters: &[(&str, &str, Option<Value>)]| {
        MethodMetadata::public("__construct").with_parameters(
            parameters
                .iter()
                .map(|(name, type_, default)| {
                    let parameter = ParameterMetadata::new(name, Some(type_));
                    match default {
                        Some(default) => parameter.with_default(default.clone()),
                        None => parameter,
                    }
                })
                .collect(),
        )
    };
    registry.add_class(
        ClassMetadata::class(BODY_RENDERER).with_method(constructor(&[
            ("twig", ENVIRONMENT, None),
            ("context", "array", Some(Value::Array(PhpArray::new()))),
            ("converter", HTML_TO_TEXT_CONVERTER, Some(Value::Null)),
            ("localeSwitcher", LOCALE_SWITCHER, Some(Value::Null)),
        ])),
    );
    Arc::new(registry)
}

#[test]
fn testRuntimeLoader() {
    let Some(dir) = dir() else { return };
    set_version();
    let mut container = create_container(&dir, None, None);
    container.set_class_registry(runtime_loader_classes());
    container.load_from_extension("twig", None).expect("load");
    container
        .set_parameter("kernel.environment", Value::from("test"))
        .expect("parameter");
    container
        .set_parameter("debug.file_link_format", Value::from("test"))
        .expect("parameter");
    container
        .set_parameter("foo", Value::from("FooClass"))
        .expect("parameter");
    container
        .register("http_kernel", Some("FooClass"))
        .expect("register");
    container
        .register("foo", Some("%foo%"))
        .expect("register")
        .add_tag("twig.runtime", PhpArray::new());
    container
        .register("error_renderer.html", Some(HTML_ERROR_RENDERER))
        .expect("register");
    let foo_safe = container.register("foo_safe", None).expect("register");
    foo_safe.set_class(Some("stdClass"));
    foo_safe.add_resource_tag("twig.safe_class", php_array!["strategy" => "html"]);
    let bar_safe = container.register("bar_safe", None).expect("register");
    bar_safe.set_class(Some("stdClass"));
    bar_safe.add_resource_tag(
        "twig.safe_class",
        php_array!["strategy" => php_array!["html", "js"]],
    );
    container
        .add_compiler_pass(Pass::new(SafeClassPass::new()), PassType::BeforeRemoving, 0)
        .expect("pass");
    container
        .add_compiler_pass(
            Pass::new(RuntimeLoaderPass::new()),
            PassType::BeforeRemoving,
            0,
        )
        .expect("pass");
    let config = container.get_compiler_pass_config();
    config.set_removing_passes(Vec::new());
    config.set_after_removing_passes(Vec::new());
    container.compile(false).expect("compile");

    assert!(container.has_definition("twig.runtime.escaper"));
    let escaper = definition(&container, "twig.runtime.escaper");
    assert_eq!(Value::from("UTF-8"), escaper.argument(0).expect("charset"));

    let calls = escaper.method_calls();
    let safe_class_call = |strategies: &[&str]| {
        Value::Array(php_array![
            "addSafeClass",
            php_array![
                "stdClass",
                PhpArray::list(strategies.iter().map(|s| Value::from(*s)))
            ],
        ])
    };
    assert!(calls.values().any(|c| *c == safe_class_call(&["html"])));
    assert!(
        calls
            .values()
            .any(|c| *c == safe_class_call(&["html", "js"]))
    );

    let loader = definition(&container, "twig.runtime_loader");
    let locator = loader.argument(0).expect("locator");
    let locator = Reference::from_value(&locator)
        .expect("reference")
        .to_string();
    let args = definition(&container, &locator).argument(0).expect("map");
    let args = args.as_array().expect("map");
    // assertEquals($id, $reference): PHPUnit compares a string with an
    // object by its `__toString()`.
    let first_value = |class: &str| {
        let closure = args.get(&Key::from(class)).expect(class);
        let closure = ServiceClosureArgument::from_value(closure).expect("closure");
        let value = closure.values().get(&Key::Int(0)).cloned().expect("value");
        Reference::from_value(&value)
            .expect("reference")
            .to_string()
    };
    assert_eq!("twig.runtime.escaper", first_value(ESCAPER_RUNTIME));
    assert_eq!("twig.form.renderer", first_value(FORM_RENDERER));
    assert_eq!("foo", first_value("FooClass"));
}

/// Asserts that the argument `index` of the service `id` is a reference to
/// `expected` that gives `null` when that service is missing.
#[track_caller]
fn assert_optional_argument(id: &str, index: i64, expected: &str) {
    let Some(dir) = dir() else { return };
    let mut container = create_container(&dir, None, None);
    container.load_from_extension("twig", None).expect("load");
    compile_container(&mut container);

    let argument = definition(&container, id)
        .argument(index)
        .expect("argument");
    let reference = Reference::from_value(&argument).expect("a reference");
    assert_eq!(
        (expected, InvalidBehavior::Null),
        (reference.id(), reference.invalid_behavior())
    );
}

#[test]
fn testHttpFoundationExtensionReceivesTheUriSigner() {
    assert_optional_argument("twig.extension.httpfoundation", 1, "uri_signer");
}

#[test]
fn testTranslationExtensionReceivesTheHtmlTranslator() {
    assert_optional_argument("twig.extension.trans", 2, "translator.html");
}

#[test]
fn testProfilerExtensionIsReset() {
    let Some(dir) = dir() else { return };
    let mut container = create_container(&dir, None, None);
    container.load_from_extension("twig", None).expect("load");
    compile_container(&mut container);

    let tags = definition(&container, "twig.extension.profiler").tag("kernel.reset");
    let expected = php_array![php_array!["method" => "reset", "on_invalid" => "ignore"]];
    assert!(
        Value::Array(expected).identical(&Value::from(tags.clone())),
        "{tags:?}"
    );
}
