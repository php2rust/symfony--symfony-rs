//! Port of Symfony\Component\Translation\Tests\TranslationBundleTest.php, and
//! tests of the services that the bundle makes at run time.
//!
//! PHP's `ConfigCacheFactory` is the container's
//! `ResourceCheckerConfigCacheFactory` here, with the self-checking
//! checker when it is made for debugging and with no checker otherwise.
//!
//! Upstream: symfony/translation Tests/TranslationBundleTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json, php_array};
use php2rs_rustfony_translation::bundle::TranslationBundle;
use php2rs_rustfony_translation::dependency_injection::{
    RemoveMissingDependenciesPass, register_classes,
};
use rstest::rstest;
use symfony_bundle_test::{process, reference_id};
use symfony_config::config_cache::{ConfigCache, ConfigCacheInterface as _};
use symfony_config::definition::dumper::JsonSchemaDumper;
use symfony_config::definition::{Configuration, ConfigurationInterface as _};
use symfony_config::resource::composer_resource::ComposerResource;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::bundle_support::tree;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface as _, MergeExtensionConfigurationPass, Pass, PassType,
    RemoveMissingDependenciesPass as ContainerRemoveMissingDependenciesPass,
    ResolveTaggedIteratorArgumentPass,
};
use symfony_dependency_injection::container_interface::ContainerInterface as _;
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, InvalidBehavior, ParameterBag, Reference, Result,
};
use symfony_yaml::schema::{SchemaValidator, SchemaValidatorInterface as _};

use crate::common::TmpDir;
use crate::dependency_injection::vendor_dir;

const VALIDATION: &str = "Symfony\\Component\\Validator\\Validation";

/// The provider factories of the bridges, which are other crates.
const PROVIDER_FACTORIES: [&str; 5] = [
    "Symfony\\Component\\Translation\\Bridge\\Crowdin\\CrowdinProviderFactory",
    "Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProviderFactory",
    "Symfony\\Component\\Translation\\Bridge\\Lokalise\\LokaliseProviderFactory",
    "Symfony\\Component\\Translation\\Bridge\\Phrase\\PhraseProviderFactory",
    "Symfony\\Component\\Translation\\Bridge\\PoEditor\\PoEditorProviderFactory",
];

/// The class registry of the bundle, with the classes of the bridges and
/// `files`: more classes and the files that declare them.
pub fn registry(files: &[(&str, &str)]) -> Arc<ClassRegistry> {
    symfony_bundle_test::registry(|registry| {
        register_classes(registry);
        for class in PROVIDER_FACTORIES {
            registry.add_class(ClassMetadata::class(class));
        }
        for (class, file) in files {
            registry.add_class(ClassMetadata::class(class).with_file(file));
        }
    })
}

/// `__DIR__.'/Fixtures/translations'`.
fn translations_dir() -> String {
    format!("{}/tests/fixtures/translations", env!("CARGO_MANIFEST_DIR"))
}

/// The arguments of `TranslationBundleTest::load()`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the parameters of the PHP helper"
)]
struct Load {
    debug: bool,
    merge: bool,
    profiler: bool,
    enabled_locales: Vec<&'static str>,
    project_dir: String,
    bundles_metadata: PhpArray,
    files: Vec<(&'static str, String)>,
}

impl Default for Load {
    fn default() -> Self {
        Self {
            debug: false,
            merge: true,
            profiler: false,
            enabled_locales: Vec::new(),
            project_dir: format!("{}/tests", env!("CARGO_MANIFEST_DIR")),
            bundles_metadata: PhpArray::new(),
            files: Vec::new(),
        }
    }
}

impl Load {
    /// `load($config)`.
    fn try_container(self, config: PhpArray) -> Result<ContainerBuilder> {
        let enabled_locales = self
            .enabled_locales
            .iter()
            .map(|locale| Value::from(*locale));
        let mut container =
            ContainerBuilder::with_parameter_bag(ParameterBag::env_placeholder(&php_array![
                "kernel.debug" => self.debug,
                "kernel.build_dir" => "/build",
                "kernel.cache_dir" => "/build",
                "kernel.project_dir" => self.project_dir.replace('%', "%%"),
                "kernel.default_locale" => "en",
                "kernel.enabled_locales" => PhpArray::list(enabled_locales),
                "kernel.bundles_metadata" => self.bundles_metadata,
                "kernel.container_class" => "TestContainer",
            ])?);
        let files: Vec<(&str, &str)> = self
            .files
            .iter()
            .map(|(class, file)| (*class, file.as_str()))
            .collect();
        container.set_class_registry(registry(&files));

        if self.profiler {
            container.register("profiler", Some("stdClass"))?;
        }

        let bundle = TranslationBundle::bundle();
        bundle.build(&mut container)?;
        let extension = bundle.get_container_extension()?;
        container.register_extension(extension.expect("an extension"));
        container.load_from_extension("translation", Some(config))?;

        if !self.merge {
            // the caller compiles, which runs the passes build() registered
            container
                .get_compiler_pass_config()
                .set_removing_passes(Vec::new());
            return Ok(container);
        }

        MergeExtensionConfigurationPass::new().process(&mut container)?;
        ContainerRemoveMissingDependenciesPass.process(&mut container)?;
        RemoveMissingDependenciesPass::new().process(&mut container)?;
        Ok(container)
    }

    #[track_caller]
    fn container(self, config: PhpArray) -> ContainerBuilder {
        self.try_container(config)
            .unwrap_or_else(|e| panic!("load(): {}: {}", e.class(), e.message()))
    }
}

#[track_caller]
fn load(config: PhpArray) -> ContainerBuilder {
    Load::default().container(config)
}

/// `$container->getDefinition('translator.default')`.
#[track_caller]
fn translator(container: &ContainerBuilder) -> Definition {
    container.get_definition("translator.default").unwrap()
}

/// `$translator->getArgument(4)`.
#[track_caller]
fn options(container: &ContainerBuilder) -> Value {
    translator(container).argument(4).unwrap()
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flat_map(PhpArray::values)
        .map(|v| v.to_php_string().unwrap().to_string_lossy().into_owned())
        .collect()
}

/// `$options['resource_files']['en']`.
fn english_files(options: &Value) -> Vec<String> {
    strings(tree::get(options, "resource_files").and_then(|files| tree::get(files, "en")))
}

fn count(values: &[String], value: &str) -> usize {
    values.iter().filter(|v| *v == value).count()
}

/// The arguments of the method calls named `method`.
fn calls(definition: &Definition, method: &str) -> Vec<Value> {
    definition
        .method_calls()
        .values()
        .filter(|call| tree::get_index(call, 0) == Some(&Value::from(method)))
        .map(|call| tree::get_index(call, 1).cloned().unwrap_or_default())
        .collect()
}

/// `fallbackLocales($translator)`.
fn fallback_locales(translator: &Definition) -> Vec<String> {
    calls(translator, "setFallbackLocales")
        .first()
        .map_or_default(|arguments| strings(tree::get_index(arguments, 0)))
}

/// A project directory, removed at the end of the test.
struct ProjectDir(String);

impl ProjectDir {
    fn new(name: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = Self(format!(
            "{}/sf_translation_{name}_{}_{}",
            std::env::temp_dir().to_string_lossy(),
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir.0);
        std::fs::create_dir_all(format!("{}/translations", dir.0)).unwrap();
        dir
    }

    /// `createProjectDir()`.
    fn with_translations() -> Self {
        let dir = Self::new("project");
        std::fs::create_dir_all(dir.path("translations/admin")).unwrap();
        dir.write("translations/messages.en.yaml", "hello: Hello\n");
        dir.write(
            "translations/admin/messages.en.yaml",
            "title: Administration\n",
        );

        // the project was not touched in the second before the container is built
        let before = SystemTime::now() - Duration::from_secs(10);
        for path in [
            "translations/admin/messages.en.yaml",
            "translations/messages.en.yaml",
            "translations/admin",
            "translations",
        ] {
            touch(&dir.path(path), before);
        }
        dir
    }

    fn path(&self, path: &str) -> String {
        format!("{}/{path}", self.0)
    }

    fn write(&self, path: &str, contents: &str) {
        std::fs::write(self.path(path), contents).unwrap();
    }
}

impl Drop for ProjectDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `touch($path, $time)`, for a directory too.
fn touch(path: &str, time: SystemTime) {
    let mut options = std::fs::File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        // FILE_WRITE_ATTRIBUTES, FILE_FLAG_BACKUP_SEMANTICS
        options.access_mode(0x100).custom_flags(0x0200_0000);
    }
    #[cfg(not(windows))]
    options.read(true);
    options.open(path).unwrap().set_modified(time).unwrap();
}

/// `$container->register('config_cache_factory',
/// ConfigCacheFactory::class)->setArguments([$debug])`.
fn register_config_cache_factory(container: &mut ContainerBuilder, debug: bool) {
    let checkers = if debug {
        let checker = Definition::new(
            Some(symfony_config::resource::self_checking_resource_checker::CLASS),
            PhpArray::new(),
        );
        php_array![checker]
    } else {
        PhpArray::new()
    };
    container
        .register(
            "config_cache_factory",
            Some(symfony_dependency_injection::config::run_time::RESOURCE_CHECKER_CONFIG_CACHE_FACTORY),
        )
        .unwrap()
        .set_arguments(php_array![checkers]);
}

/// `$container->compile()`, then `$container->get('translator')->trans($id)`.
fn trans(mut container: ContainerBuilder, id: &str) -> Result<String> {
    container.compile(false)?;
    let shared = Arc::new(Mutex::new(container));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    let translator = shared
        .get("translator", InvalidBehavior::Exception)?
        .expect("a translator");
    let message = call_method(&translator, "trans", &[Value::from(id)])?;
    Ok(message
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned())
}

#[test]
fn testTranslatorEnabledByDefault() {
    let container = load(PhpArray::new());

    assert!(container.has_definition("translator.default"));
    assert_eq!(
        "translator.default",
        container.get_alias("translator").unwrap().id()
    );
}

#[test]
fn testProviderNamesWithDashesAreNotNormalized() {
    let config = process(
        TranslationBundle,
        "translation",
        vec![Value::Array(php_array![
            "providers" => php_array!["my-provider" => php_array!["dsn" => "null://null"]]
        ])],
    )
    .unwrap();

    let providers = tree::at(&config, "providers");
    let keys: Vec<Key> = providers.as_array().unwrap().keys().cloned().collect();
    assert_eq!(vec![Key::from("my-provider")], keys);
}

#[test]
fn testTheIdentityTranslatorAnswersWhenTranslationIsDisabled() {
    let container = load(php_array!["enabled" => false]);

    assert!(!container.has_definition("translator.default"));
    assert!(container.has_definition("translator"));
    assert_eq!(
        Some("Symfony\\Component\\Translation\\IdentityTranslator".to_owned()),
        container.get_definition("translator").unwrap().class()
    );
}

#[rstest]
#[case(true)]
#[case(false)]
fn testTheHtmlTranslatorWrapsTheTranslator(#[case] enabled: bool) {
    const HTML_TRANSLATOR: &str = "Symfony\\Component\\Translation\\HtmlTranslator";

    let container = load(php_array!["enabled" => enabled]);

    let html = container.get_definition("translator.html").unwrap();
    assert_eq!(Some(HTML_TRANSLATOR.to_owned()), html.class());
    assert_eq!(2, html.arguments().len());
    assert_eq!("translator", reference_id(&html.argument(0).unwrap()));
    assert_eq!(Value::from("%kernel.charset%"), html.argument(1).unwrap());
    assert_eq!(
        "translator.html",
        container.get_alias(HTML_TRANSLATOR).unwrap().id()
    );
}

#[test]
fn testTheLocalesAreReferencedInsteadOfResolved() {
    let translator = translator(&load(PhpArray::new()));

    assert_eq!(
        Value::from("%kernel.enabled_locales%"),
        translator.argument(5).unwrap()
    );
    assert_eq!(
        vec!["%kernel.default_locale%"],
        fallback_locales(&translator)
    );
}

#[test]
fn testMultipleFallbacks() {
    let translator = translator(&load(php_array!["fallbacks" => php_array!["en", "fr"]]));

    assert_eq!(vec!["en", "fr"], fallback_locales(&translator));
}

#[test]
fn testCacheDirCanBeDisabled() {
    assert_eq!(
        Some(&Value::Null),
        tree::get(
            &options(&load(php_array!["cache_dir" => Value::Null])),
            "cache_dir"
        )
    );
    assert_eq!(
        Some(&Value::from("%kernel.cache_dir%/translations")),
        tree::get(&options(&load(PhpArray::new())), "cache_dir")
    );
}

#[test]
fn testTranslationResourcesAreDiscovered() {
    let dir = translations_dir();
    let options = options(&load(php_array!["paths" => php_array![dir.as_str()]]));

    assert_eq!(
        1,
        count(&english_files(&options), &format!("{dir}/messages.en.yaml"))
    );
    assert!(strings(tree::get(&options, "scanned_directories")).contains(&dir));
}

#[test]
fn testTheTranslationsOfTheValidatorAreRegisteredOnceWhenItsBundleIsEnabled() {
    // the directory of the Validator component
    let validator = ProjectDir::new("validator");
    let translations = validator.path("Resources/translations");
    std::fs::create_dir_all(&translations).unwrap();
    validator.write("Resources/translations/validators.en.xlf", "");
    let validator_dir = validator.0.as_str();

    let options = options(
        &Load {
            bundles_metadata: php_array!["ValidationBundle" => php_array![
                "path" => validator_dir,
                "namespace" => "Symfony\\Component\\Validator",
            ]],
            files: vec![(VALIDATION, validator.path("Validation.php"))],
            ..Load::default()
        }
        .container(PhpArray::new()),
    );

    assert_eq!(
        1,
        count(
            &english_files(&options),
            &format!("{translations}/validators.en.xlf")
        )
    );
    assert_eq!(
        1,
        count(
            &strings(tree::get(&options, "scanned_directories")),
            &translations
        )
    );
}

#[test]
fn testADirectoryListedInPathsAndAsTheDefaultPathIsRegisteredOnce() {
    let dir = translations_dir();
    let options = options(&load(php_array![
        "paths" => php_array![dir.as_str()],
        "default_path" => dir.as_str(),
    ]));

    assert_eq!(
        1,
        count(&english_files(&options), &format!("{dir}/messages.en.yaml"))
    );
    assert_eq!(
        1,
        count(&strings(tree::get(&options, "scanned_directories")), &dir)
    );
}

#[test]
fn testDefaultPathContainingAPercentSign() {
    // two percent signs are required: "%2Fother%" is what the parameter bag reads as a reference
    let project = ProjectDir::new("my%2Fother%2Fbranch");
    project.write("translations/messages.en.yaml", "hello: Hello there\n");

    let options = options(
        &Load {
            project_dir: project.0.clone(),
            ..Load::default()
        }
        .container(php_array!["default_path" => "%kernel.project_dir%/translations"]),
    );
    let expected = project.path("translations/messages.en.yaml");
    assert!(
        english_files(&options)
            .iter()
            .any(|file| file.replace("%%", "%") == expected)
    );
}

#[test]
fn testTheXliffLoaderDoesNotValidateTheTranslationsOfVendorPackages() {
    let vendor_dir = vendor_dir();
    let container = load(php_array!["paths" => php_array![translations_dir()]]);

    let loader = container
        .get_definition("translation.loader.xliff")
        .unwrap();
    let vendors: Vec<String> = ComposerResource::new()
        .get_vendors()
        .into_iter()
        .map(|vendor| String::from_utf8(vendor).unwrap())
        .collect();
    assert_eq!(vec![vendor_dir], vendors);
    assert_eq!(vendors, strings(Some(&loader.argument(0).unwrap())));
}

#[test]
fn testTheXliffFilesOfTheApplicationAreValidated() {
    let project = ProjectDir::new("xliff");
    std::fs::copy(
        format!(
            "{}/tests/fixtures/non-valid.xlf",
            env!("CARGO_MANIFEST_DIR")
        ),
        project.path("translations/messages.en.xlf"),
    )
    .unwrap();

    let mut container = Load {
        merge: false,
        project_dir: project.0.clone(),
        ..Load::default()
    }
    .container(php_array![
        "cache_dir" => Value::Null,
        "default_path" => "%kernel.project_dir%/translations",
    ]);
    register_config_cache_factory(&mut container, false);

    let error: Error = trans(container, "foo").expect_err("an InvalidResourceException");
    assert_eq!(
        "Symfony\\Component\\Translation\\Exception\\InvalidResourceException",
        error.class()
    );
    let message = error.message();
    assert!(
        message.starts_with("Invalid resource provided: \"")
            && message.contains("messages.en.xlf\"; Errors: "),
        "{message}"
    );
}

/// `dumpContainerResources($projectDir)`.
fn dump_container_resources(project: &ProjectDir) -> ConfigCache {
    let container = Load {
        project_dir: project.0.clone(),
        ..Load::default()
    }
    .container(php_array!["default_path" => "%kernel.project_dir%/translations"]);

    let mut cache = ConfigCache::new(
        project.path("var/container.php").as_bytes(),
        true,
        None,
        None,
    );
    cache
        .write(b"<?php return null;", Some(&container.get_resources()))
        .unwrap();
    cache
}

/// `translate($projectDir, $id)`.
fn translate(project: &ProjectDir, id: &str) -> String {
    let mut container = Load {
        merge: false,
        project_dir: project.0.clone(),
        ..Load::default()
    }
    .container(php_array![
        "cache_dir" => project.path("var/translations"),
        "default_path" => "%kernel.project_dir%/translations",
    ]);
    register_config_cache_factory(&mut container, true);
    trans(container, id).unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
}

#[rstest]
#[case::in_place(false)]
// editors often save by renaming a temporary file over the edited one
#[case::renamed_over(true)]
fn testEditingATranslationFileRefreshesTheCatalogueWithoutRebuildingTheContainer(
    #[case] rename_over: bool,
) {
    let project = ProjectDir::with_translations();

    let mut cache = dump_container_resources(&project);
    assert_eq!("Hello", translate(&project, "hello"));

    let file = project.path("translations/messages.en.yaml");
    if rename_over {
        project.write("translations/messages.en.yaml~", "hello: Hello again\n");
        std::fs::rename(format!("{file}~"), &file).unwrap();
    } else {
        project.write("translations/messages.en.yaml", "hello: Hello again\n");
    }
    // the catalogue was dumped in the same second
    touch(&file, SystemTime::now() + Duration::from_secs(10));

    assert!(cache.is_fresh().unwrap());
    assert_eq!("Hello again", translate(&project, "hello"));
}

#[rstest]
#[case::add("add")]
#[case::add_in_a_subdirectory("add in a subdirectory")]
#[case::remove_from_a_subdirectory("remove from a subdirectory")]
#[case::rename("rename")]
fn testAddingRemovingOrRenamingATranslationFileRebuildsTheContainer(#[case] change: &str) {
    let project = ProjectDir::with_translations();

    let mut cache = dump_container_resources(&project);
    assert!(cache.is_fresh().unwrap());

    match change {
        "add" => project.write("translations/messages.fr.yaml", "hello: Bonjour\n"),
        "add in a subdirectory" => project.write(
            "translations/admin/messages.fr.yaml",
            "title: Administration\n",
        ),
        "remove from a subdirectory" => {
            std::fs::remove_file(project.path("translations/admin/messages.en.yaml")).unwrap();
        }
        _ => std::fs::rename(
            project.path("translations/messages.en.yaml"),
            project.path("translations/messages.en_GB.yaml"),
        )
        .unwrap(),
    }

    assert!(!cache.is_fresh().unwrap());
}

#[test]
fn testAnUnknownPathIsRejected() {
    let error = Load::default()
        .try_container(php_array!["paths" => php_array!["/nowhere"]])
        .map(drop)
        .expect_err("an UnexpectedValueException");

    assert_eq!("UnexpectedValueException", error.class());
    assert_eq!(
        "\"/nowhere\" defined in translator.paths does not exist or is not a directory.",
        error.message()
    );
}

#[test]
fn testGlobals() {
    let container = load(php_array!["globals" => php_array![
        "%%app_name%%" => "My application",
        "{app_version}" => "1.2.3",
        "{url}" => php_array![
            "message" => "url",
            "parameters" => php_array!["scheme" => "https://"],
            "domain" => "global",
        ],
    ]]);
    let calls = calls(&translator(&container), "addGlobalParameter");

    assert_eq!(3, calls.len());
    assert_eq!(
        Value::Array(php_array!["%%app_name%%", "My application"]),
        calls[0]
    );
    assert_eq!(Value::Array(php_array!["{app_version}", "1.2.3"]), calls[1]);
    assert_eq!(Some(&Value::from("{url}")), tree::get_index(&calls[2], 0));
    let message = Definition::from_value(tree::get_index(&calls[2], 1).unwrap()).unwrap();
    assert_eq!(
        Some("Symfony\\Component\\Translation\\TranslatableMessage".to_owned()),
        message.class()
    );
    assert_eq!(
        php_array!["url", php_array!["scheme" => "https://"], "global"],
        message.arguments()
    );
}

#[test]
fn testGlobalsAcceptScalarValues() {
    let configuration = Configuration::new(Arc::new(TranslationBundle), None, "translation");
    let globals = configuration
        .get_config_tree_builder()
        .unwrap()
        .build_tree()
        .unwrap()
        .get_children()
        .into_iter()
        .flatten()
        .find(|(name, _)| *name == Key::from("globals"))
        .expect("the node")
        .1;
    let mut parameters = globals.get_example().as_array().cloned().unwrap();
    parameters.union(&php_array![
        "{app_name}" => "My application",
        "{year}" => 2025,
        "{ratio}" => 0.5,
    ]);

    let config = process(
        TranslationBundle,
        "translation",
        vec![Value::Array(php_array!["globals" => parameters])],
    )
    .unwrap();

    let global =
        |value: Value| Value::Array(php_array!["value" => value, "parameters" => PhpArray::new()]);
    #[expect(clippy::approx_constant, reason = "upstream's example is 3.14, not pi")]
    let version = Value::Float(3.14);
    let expected = php_array![
        "app_version" => global(version),
        "{app_name}" => global(Value::from("My application")),
        "{year}" => global(Value::Int(2025)),
        "{ratio}" => global(Value::Float(0.5)),
    ];
    assert_eq!(Value::Array(expected), tree::at(&config, "globals"));
}

#[test]
fn testWithoutGlobals() {
    let container = load(php_array!["globals" => PhpArray::new()]);

    assert_eq!(
        0,
        calls(&translator(&container), "addGlobalParameter").len()
    );
}

#[test]
fn testPseudoLocalization() {
    assert!(!load(PhpArray::new()).has_definition("translator.pseudo"));

    let container = load(php_array![
        "pseudo_localization" => php_array!["enabled" => true, "accents" => false],
    ]);
    let definition = container.get_definition("translator.pseudo").unwrap();

    let decorated = Value::Array(definition.decorated_service().unwrap().to_array());
    assert_eq!(
        Some(&Value::from("translator")),
        tree::get_index(&decorated, 0)
    );
    assert_eq!(
        Some(&Value::Bool(false)),
        tree::get(&definition.argument(1).unwrap(), "accents")
    );
}

#[test]
fn testProviderLocalesAreMergedWithTheEnabledOnes() {
    let container = Load {
        enabled_locales: vec!["es"],
        ..Load::default()
    }
    .container(php_array!["providers" => php_array![
        "foo_provider" => php_array!["locales" => php_array!["en", "fr"]],
        "bar_provider" => php_array!["locales" => php_array!["de", "pl"]],
    ]]);

    let expected = Value::Array(php_array!["es", "en", "fr", "de", "pl"]);
    for (id, argument) in [
        ("translation.provider_collection_factory", 1),
        ("console.command.translation_pull", 5),
        ("console.command.translation_push", 3),
    ] {
        assert_eq!(
            expected,
            container
                .get_definition(id)
                .unwrap()
                .argument(argument)
                .unwrap(),
            "{id}"
        );
    }
}

/// The configuration of a provider with these domains.
fn provider_domains(domains: PhpArray) -> Value {
    Value::Array(php_array!["providers" => php_array!["loco" => php_array!["domains" => domains]]])
}

#[rstest]
#[case::list(
    php_array!["messages", "validators"],
    vec![php_array!["messages", "validators"]]
)]
#[case::lists_in_several_files(
    php_array!["messages", "validators"],
    vec![php_array!["messages"], php_array!["validators"]]
)]
#[case::map_of_tag_filters(
    php_array!["my-tag" => "messages", "" => "*"],
    vec![php_array!["my-tag" => "messages", "" => "*"]]
)]
#[case::maps_in_several_files(
    php_array!["foo" => "baz", "" => "*"],
    vec![php_array!["foo" => "bar"], php_array!["foo" => "baz", "" => "*"]]
)]
fn testProviderDomains(#[case] expected: PhpArray, #[case] domains: Vec<PhpArray>) {
    let config = process(
        TranslationBundle,
        "translation",
        domains.into_iter().map(provider_domains).collect(),
    )
    .unwrap();

    let domains = tree::get(&tree::at(&config, "providers"), "loco")
        .and_then(|loco| tree::get(loco, "domains"))
        .cloned();
    assert_eq!(Some(Value::Array(expected)), domains);
}

#[rstest]
#[case(php_array!["messages", "validators"])]
#[case(php_array!["foo" => "messages", "" => "*"])]
fn testTheJsonSchemaAcceptsListsAndMapsOfDomains(#[case] domains: PhpArray) {
    let tree = Configuration::new(Arc::new(TranslationBundle), None, "translation")
        .get_config_tree_builder()
        .unwrap()
        .build_tree()
        .unwrap();
    let dir = TmpDir::new("sf_translation_schema");
    std::fs::create_dir_all(&dir.0).unwrap();
    let schema_file = dir.0.join("schema.json");
    let schema = JsonSchemaDumper::default()
        .dump(&tree, &PhpArray::new())
        .unwrap();
    std::fs::write(
        &schema_file,
        json::encode(&Value::Array(schema), 0, 512)
            .unwrap()
            .json
            .unwrap(),
    )
    .unwrap();

    let errors = SchemaValidator::new()
        .validate(
            &provider_domains(domains),
            &schema_file.to_string_lossy().into_owned().into(),
            None,
        )
        .unwrap();

    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn testThePhraseProviderCachesItsResponsesInTheProvidersPool() {
    let mut container = Load {
        merge: false,
        ..Load::default()
    }
    .container(PhpArray::new());
    MergeExtensionConfigurationPass::new()
        .process(&mut container)
        .unwrap();

    let factory = container
        .get_definition("translation.provider_factory.phrase")
        .unwrap();
    assert_eq!(
        "cache.translation.providers",
        reference_id(&factory.argument(4).unwrap())
    );

    let pool = container
        .get_definition("cache.translation.providers")
        .unwrap();
    assert_eq!(Some("cache.app".to_owned()), pool.parent());
    assert_eq!(
        php_array![
            "cache.pool" => php_array![PhpArray::new()],
            "kernel.test_state" => php_array![php_array!["method" => "clear"]],
            "container.remove_if_missing" => php_array![php_array!["service" => "cache.app"]],
        ],
        pool.tags()
    );
}

#[rstest]
#[case(false)]
#[case(true)]
fn testDataCollectorFollowsTheProfiler(#[case] debug: bool) {
    let container = Load {
        debug,
        profiler: true,
        ..Load::default()
    }
    .container(PhpArray::new());
    assert!(container.has_definition("data_collector.translation"));
    let decorated = container
        .get_definition("translator.data_collector")
        .unwrap()
        .decorated_service()
        .unwrap()
        .to_array();
    assert_eq!(
        Some(&Value::from("translator")),
        tree::get_index(&Value::Array(decorated), 0)
    );

    let container = Load {
        debug,
        ..Load::default()
    }
    .container(PhpArray::new());
    assert!(!container.has_definition("data_collector.translation"));
    assert!(!container.has_definition("translator.data_collector"));
}

#[test]
fn testLocaleSwitcherServiceRegistered() {
    let mut container = Load {
        merge: false,
        ..Load::default()
    }
    .container(PhpArray::new());
    container
        .register("router.request_context", Some("stdClass"))
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(ResolveTaggedIteratorArgumentPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    let definition = container
        .get_definition("translation.locale_switcher")
        .unwrap();
    let locale_aware = definition.argument(1).unwrap();

    assert_eq!(Value::from("en"), definition.argument(0).unwrap());
    let context = definition.argument(2).unwrap();
    let context = Reference::from_value(&context).unwrap();
    assert_eq!("router.request_context", context.id());
    assert_eq!(InvalidBehavior::Ignore, context.invalid_behavior());
    // the switcher drives the locale-aware services, so it must not be one of them
    let services = IteratorArgument::from_value(&locale_aware).map_or_else(
        || locale_aware.as_array().cloned().unwrap_or_default(),
        |argument| argument.values(),
    );
    assert!(
        services
            .values()
            .all(|service| reference_id(service) != "translation.locale_switcher")
    );
}
