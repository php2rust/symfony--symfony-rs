//! Port of `TranslationBundle.php`: the translator, its loaders, providers and commands.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation TranslationBundle.php

mod console_config;
mod html_translator_config;
mod identity_translator_config;
mod translation_config;
mod translation_debug_config;
mod translation_providers_config;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_config::resource::composer_resource::ComposerResource;
use symfony_config::resource::glob_resource::GlobResource;
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import, tree};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::TrackContents;
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, from_config_error, lock};
use symfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, Error, ErrorKind, InvalidBehavior, Reference, Result,
};
use symfony_finder::Finder;

use crate::dependency_injection::{
    DataCollectorTranslatorPass, LoggingTranslatorPass, RemoveMissingDependenciesPass,
    TranslationDumperPass, TranslationExtractorPass, TranslationLintCommandPass,
    TranslationUpdateCommandPass, TranslatorPass, TranslatorPathsPass,
};

/// `TranslationBundle::class`.
pub const TRANSLATION_BUNDLE: &str = "Symfony\\Component\\Translation\\TranslationBundle";

const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";
const CONSOLE_APPLICATION: &str = "Symfony\\Component\\Console\\Application";
const PHP_PARSER: &str = "PhpParser\\Parser";
const TRANSLATABLE_MESSAGE: &str = "Symfony\\Component\\Translation\\TranslatableMessage";
const PSEUDO_LOCALIZATION_TRANSLATOR: &str =
    "Symfony\\Component\\Translation\\PseudoLocalizationTranslator";

/// `$classToServices`: the provider factories by class, with their
/// packages and services.
const CLASS_TO_SERVICES: &[(&str, &str, &[&str])] = &[
    (
        "Symfony\\Component\\Translation\\Bridge\\Crowdin\\CrowdinProviderFactory",
        "symfony/crowdin-translation-provider",
        &[
            "translation.provider_factory.crowdin",
            "translation.provider_factory.crowdin.http_client",
        ],
    ),
    (
        "Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProviderFactory",
        "symfony/loco-translation-provider",
        &[
            "translation.provider_factory.loco",
            "translation.provider_factory.loco.http_client",
        ],
    ),
    (
        "Symfony\\Component\\Translation\\Bridge\\Lokalise\\LokaliseProviderFactory",
        "symfony/lokalise-translation-provider",
        &["translation.provider_factory.lokalise"],
    ),
    (
        "Symfony\\Component\\Translation\\Bridge\\Phrase\\PhraseProviderFactory",
        "symfony/phrase-translation-provider",
        &["translation.provider_factory.phrase"],
    ),
    (
        "Symfony\\Component\\Translation\\Bridge\\PoEditor\\PoEditorProviderFactory",
        "symfony/po-editor-translation-provider",
        &["translation.provider_factory.poeditor"],
    ),
];

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/translation",
    class_file: "TranslationBundle.php",
    configs: &[
        (
            "Resources/config/identity_translator.php",
            identity_translator_config::configure,
        ),
        (
            "Resources/config/html_translator.php",
            html_translator_config::configure,
        ),
        (
            "Resources/config/translation.php",
            translation_config::configure,
        ),
        (
            "Resources/config/translation_providers.php",
            translation_providers_config::configure,
        ),
        ("Resources/config/console.php", console_config::configure),
        (
            "Resources/config/translation_debug.php",
            translation_debug_config::configure,
        ),
    ],
};

/// `class TranslationBundle extends AbstractBundle`: the subclass's methods;
/// [`TranslationBundle::bundle`] is `new TranslationBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TranslationBundle;

impl TranslationBundle {
    /// `new TranslationBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(TRANSLATION_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(CONSOLE_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for TranslationBundle {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    #[expect(clippy::approx_constant, reason = "upstream's example is 3.14, not pi")]
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
        .can_be_disabled(None)?
        .children()
        .array_node("fallbacks", Some("fallback"))?
        .info("Defaults to the value of \"default_locale\".")
        .accept_and_wrap(&[ExprType::String], None)?
        .prototype("scalar")?
        .end()
        .default_value(Value::Array(PhpArray::new()))?
        .end()
        .boolean_node("logging")?
        .resolves_at_compile_time(true)
        .default_false()?
        .end()
        .scalar_node("formatter")?
        .resolves_at_compile_time(true)
        .default_value(Value::from("translator.formatter.default"))?
        .end()
        .scalar_node("cache_dir")?
        .default_value(Value::from("%kernel.cache_dir%/translations"))?
        .end()
        .scalar_node("default_path")?
        .resolves_at_compile_time(true)
        .info("The default path used to load translations.")
        .default_value(Value::from("%kernel.project_dir%/translations"))?
        .end()
        .array_node("paths", Some("path"))?
        .resolves_at_compile_time(true)
        .prototype("scalar")?
        .end()
        .end()
        .array_node("pseudo_localization", None)?
        .can_be_enabled(None)?
        .children()
        .boolean_node("accents")?
        .default_true()?
        .end()
        .float_node("expansion_factor")?
        .min(1.0)?
        .default_value(Value::Float(1.0))?
        .end()
        .boolean_node("brackets")?
        .default_true()?
        .end()
        .boolean_node("parse_html")?
        .default_false()?
        .end()
        .array_node("localizable_html_attributes", Some("localizable_html_attribute"))?
        .prototype("scalar")?
        .end()
        .end()
        .end()
        .end()
        .array_node("providers", Some("provider"))?
        .info("Translation providers you can read/write your translations from.")
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .children()
        .scalar_node("dsn")?
        .end()
        .array_node("domains", Some("domain"))?
        .use_attribute_as_key("key", true)
        .prototype("scalar")?
        .end()
        .default_value(Value::Array(PhpArray::new()))?
        .end()
        .array_node("locales", Some("locale"))?
        .prototype("scalar")?
        .end()
        .default_value(Value::Array(PhpArray::new()))?
        .info("If not set, all locales listed under framework.enabled_locales are used.")
        .end()
        .end()
        .end()
        .default_value(Value::Array(PhpArray::new()))?
        .end()
        .array_node("globals", Some("global"))?
        .info("Global parameters.")
        .example(Value::Array(php_array!["app_version" => 3.14]))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .array_prototype()?
        .accept_and_wrap(&[ExprType::String, ExprType::Int], Some(b"value"))?
        .before_normalization()
        .if_true_with(|v| matches!(v, Value::Float(_)))
        .then(|v| Ok(Value::Array(php_array!["value" => v])))
        .end()?
        .children()
        .variable_node("value")?
        .end()
        .string_node("message")?
        .end()
        .array_node("parameters", Some("parameter"))?
        .normalize_keys(false)
        .use_attribute_as_key("name", true)
        .scalar_prototype()?
        .end()
        .end()
        .string_node("domain")?
        .end()
        .end()
        .validate()
        .if_true_with(|v| tree::isset(v, "value") == tree::isset(v, "message"))
        .then_invalid("The \"globals\" parameter should be either a string or an array with a \"value\" or a \"message\" key")
        .end()?
        .end()
        .end()
        .end()
        .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for TranslationBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        // support for translations is included by default in the Form and Validator components, so an
        // identity translator has to answer even when translation itself is turned off
        import(configurator, "Resources/config/identity_translator.php")?;
        import(configurator, "Resources/config/html_translator.php")?;

        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/translation.php")?;
        import(configurator, "Resources/config/translation_providers.php")?;

        let has_console =
            Classes(lock(container).class_registry()).class_exists(CONSOLE_APPLICATION);
        if has_console {
            import(configurator, "Resources/config/console.php")?;
        }

        import(configurator, "Resources/config/translation_debug.php")?;

        load_services(&mut lock(container), config, has_console)
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for TranslationBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        let before = PassType::BeforeOptimization;
        container.add_compiler_pass(Pass::new(RemoveMissingDependenciesPass::new()), before, 0)?;
        container.add_compiler_pass(
            Pass::new(TranslationLintCommandPass::new()),
            PassType::BeforeRemoving,
            10,
        )?;
        container.add_compiler_pass(
            Pass::new(TranslationUpdateCommandPass::new()),
            PassType::BeforeRemoving,
            0,
        )?;
        container.add_compiler_pass(Pass::new(DataCollectorTranslatorPass), before, 0)?;
        container.add_compiler_pass(Pass::new(LoggingTranslatorPass), before, 0)?;
        container.add_compiler_pass(Pass::new(TranslationExtractorPass), before, 0)?;
        container.add_compiler_pass(Pass::new(TranslationDumperPass), before, 0)?;
        // must be registered as late as possible to get access to all Twig paths registered in
        // twig.template_iterator definition
        container.add_compiler_pass(Pass::new(TranslatorPass), before, -32)?;
        container.add_compiler_pass(
            Pass::new(TranslatorPathsPass::new()),
            PassType::AfterRemoving,
            0,
        )?;
        Ok(())
    }
}

/// The services and their arguments that depend on the configuration.
fn load_services(
    container: &mut ContainerBuilder,
    config: &PhpArray,
    has_console: bool,
) -> Result<()> {
    container
        .get_definition("translator.data_collector")?
        .set_decorated_service(Some("translator"), None, 0, InvalidBehavior::Exception)?;

    // don't use ContainerBuilder::willBeAvailable() as these are not needed in production
    if Classes(container.class_registry()).interface_exists(PHP_PARSER) {
        container.remove_definition("translation.extractor.php");
    } else {
        container.remove_definition("translation.extractor.php_ast");
    }

    // use the "real" translator instead of the identity default
    container
        .set_alias("translator", "translator.default")?
        .set_public(true);
    container.set_alias(
        "translator.formatter",
        Alias::new(config::string(config::get(config, "formatter")), false),
    )?;

    // the locale parameters belong to another extension, so they are only referenced here and
    // resolved at compile time
    let translator = container.find_definition("translator.default")?;
    let fallbacks = config::get(config, "fallbacks");
    let fallbacks = if fallbacks.is_truthy() {
        fallbacks.clone()
    } else {
        Value::Array(php_array!["%kernel.default_locale%"])
    };
    translator.add_method_call("setFallbackLocales", php_array![fallbacks], false)?;

    let mut default_options = translator
        .argument(4)?
        .as_array()
        .cloned()
        .unwrap_or_default();
    default_options.insert("cache_dir", config::get(config, "cache_dir").clone());
    translator.set_argument(4, Value::Array(default_options));
    translator.set_argument(5, "%kernel.enabled_locales%");

    let default_path = config::get(config, "default_path");
    container.set_parameter("translator.logging", config::get(config, "logging").clone())?;
    container.set_parameter("translator.default_path", default_path.clone())?;

    let found = discover_translation_dirs(container, config)?;
    // the directories were collected from the filesystem as literals, the container needs them escaped
    let escaped_trans_paths = escape(container, &found.trans_paths);

    // the XLIFF files of vendor packages are validated by their own test suites, and the app can't fix them anyway
    let vendors = ComposerResource::new()
        .get_vendors()
        .into_iter()
        .map(|vendor| String::from_utf8_lossy(&vendor).into_owned())
        // the files of the bundles that are compiled into the program (`vendor://`)
        .chain(std::iter::once("vendor:/".to_owned()))
        .collect::<Vec<_>>();
    let vendors = escape(container, &vendors);
    container
        .get_definition("translation.loader.xliff")?
        .set_argument(0, vendors);

    if has_console {
        let mut paths = tree::values(&config::array(config, "paths"));
        tree::push(&mut paths, default_path.clone()).map_err(|error| from_config_error(&error))?;
        container
            .get_definition("console.command.translation_xliff_update_sources")?
            .replace_argument(3, paths)?;

        for (id, argument) in [
            ("console.command.translation_debug", 6),
            ("console.command.translation_extract", 7),
        ] {
            container
                .get_definition(id)?
                .replace_argument(argument, escaped_trans_paths.clone())?;
        }

        let mut paths = escaped_trans_paths;
        tree::push(&mut paths, default_path.clone()).map_err(|error| from_config_error(&error))?;
        for (id, argument) in [
            ("console.command.translation_pull", 4),
            ("console.command.translation_push", 2),
        ] {
            container
                .get_definition(id)?
                .replace_argument(argument, paths.clone())?;
        }
    }

    if !found.dirs.is_empty() {
        let options = translator
            .argument(4)?
            .as_array()
            .cloned()
            .unwrap_or_default();
        let resources = build_resource_options(container, &found)?;
        translator.replace_argument(4, config::merge(&options, &resources))?;
    }

    add_global_parameters(&translator, config)?;
    register_pseudo_localization(container, config)?;
    remove_provider_factories(container);

    let providers = config::array(config, "providers");
    if providers.is_empty() {
        return Ok(());
    }

    // the enabled locales come from another extension, so the pull and push commands only learn the
    // full list once RemoveMissingDependenciesPass merges the two
    let mut locales = PhpArray::new();
    for provider in providers.values() {
        if let Value::Array(provider_locales) = config::at(provider, "locales") {
            locales = config::merge(&locales, provider_locales);
        }
    }
    container.set_parameter(".translator.provider_locales", locales)?;
    container
        .get_definition("translation.provider_collection")?
        .set_argument(0, providers);
    Ok(())
}

fn add_global_parameters(translator: &Definition, config: &PhpArray) -> Result<()> {
    for (name, global) in config::array(config, "globals").iter() {
        let value = match config::at(global, "value") {
            Value::Null => {
                let parameters = match config::at(global, "parameters") {
                    Value::Null => Value::Array(PhpArray::new()),
                    parameters => parameters.clone(),
                };
                let arguments = php_array![
                    config::at(global, "message").clone(),
                    parameters,
                    config::at(global, "domain").clone()
                ];
                Definition::new(Some(TRANSLATABLE_MESSAGE), arguments).into()
            }
            value => value.clone(),
        };
        translator.add_method_call(
            "addGlobalParameter",
            php_array![name.to_value(), value],
            false,
        )?;
    }
    Ok(())
}

fn register_pseudo_localization(container: &mut ContainerBuilder, config: &PhpArray) -> Result<()> {
    let mut options = config::array(config, "pseudo_localization");
    if !config::truthy(&options, "enabled") {
        return Ok(());
    }
    options.remove(&Key::from("enabled"));

    container
        .register("translator.pseudo", Some(PSEUDO_LOCALIZATION_TRANSLATOR))?
        .set_decorated_service(Some("translator"), None, -1, InvalidBehavior::Exception)?
        .add_tag(
            "container.decoration_order",
            php_array!["around" => "translator.data_collector"],
        )
        .set_arguments(php_array![
            Reference::new("translator.pseudo.inner"),
            options
        ]);
    Ok(())
}

/// Drops the provider factories of the bridges that are not installed.
fn remove_provider_factories(container: &mut ContainerBuilder) {
    for (class, package, services) in CLASS_TO_SERVICES {
        if container.will_be_available(
            package,
            class,
            &[
                "symfony/framework-bundle",
                "symfony/translation",
                "symfony/http-client",
            ],
        ) {
            continue;
        }

        for service in *services {
            container.remove_definition(service);
        }
    }
}

/// `escapeValue($paths)`.
fn escape(container: &ContainerBuilder, paths: &[String]) -> PhpArray {
    let paths = PhpArray::list(paths.iter().map(|path| Value::from(path.as_str())));
    match container
        .get_parameter_bag()
        .escape_value(&Value::Array(paths))
    {
        Value::Array(paths) => paths,
        _ => PhpArray::new(),
    }
}

/// `[$dirs, $transPaths, $nonExistingDirs]`.
#[derive(Default)]
struct TranslationDirs {
    dirs: Vec<String>,
    trans_paths: Vec<String>,
    non_existing_dirs: Vec<String>,
}

/// `array_unique()`: the first of each.
fn unique(paths: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    paths.retain(|path| seen.insert(path.clone()));
}

/// `discoverTranslationDirs($config, $container)`.
fn discover_translation_dirs(
    container: &mut ContainerBuilder,
    config: &PhpArray,
) -> Result<TranslationDirs> {
    let mut found = TranslationDirs::default();

    let classes = Classes(container.class_registry());
    for (package, class, levels) in [
        (
            "symfony/validator",
            "Symfony\\Component\\Validator\\Validation",
            1,
        ),
        ("symfony/form", "Symfony\\Component\\Form\\Form", 1),
        (
            "symfony/security-core",
            "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException",
            2,
        ),
    ] {
        if classes.will_be_available(
            package,
            class,
            &["symfony/framework-bundle", "symfony/translation"],
        ) {
            let dir = classes.dirname(class, levels).ok_or_else(|| Error::logic(format!(
                "The class metadata of \"{class}\" must give its file, for its translations directory."
            )))?;
            let dir = format!("{dir}/Resources/translations");
            found.dirs.push(dir.clone());
            found.trans_paths.push(dir);
        }
    }

    let bundles = container.get_parameter("kernel.bundles_metadata")?;
    for bundle in bundles.as_array().into_iter().flat_map(PhpArray::values) {
        let bundle_path = config::string(
            &container
                .get_parameter_bag()
                .unescape_value(config::at(bundle, "path")),
        );
        let resources = format!("{bundle_path}/Resources/translations");
        let plain = format!("{bundle_path}/translations");
        let dir = if has_translation_dir(container, &resources)? {
            resources
        } else if has_translation_dir(container, &plain)? {
            plain
        } else {
            found.non_existing_dirs.push(plain);
            continue;
        };
        found.dirs.push(dir.clone());
        found.trans_paths.push(dir);
    }

    for dir in config::array(config, "paths").values() {
        let dir = config::string(dir);
        if !has_translation_dir(container, &dir)? {
            return Err(config::php_unexpected_value(format!(
                "\"{dir}\" defined in translator.paths does not exist or is not a directory."
            )));
        }

        found.dirs.push(dir.clone());
        found.trans_paths.push(dir);
    }

    // the parameter bag returns paths in their escaped form, the filesystem needs the literal one
    let default_dir = {
        let bag = container.get_parameter_bag();
        bag.unescape_value(&bag.resolve_value(config::get(config, "default_path"), &[])?)
    };
    // allow null
    if !default_dir.is_null() {
        let default_dir = config::string(&default_dir);
        if has_translation_dir(container, &default_dir)? {
            found.dirs.push(default_dir);
        } else {
            found.non_existing_dirs.push(default_dir);
        }
    }

    // a directory can be listed more than once, e.g. by a component that ships a bundle, like the Validator
    unique(&mut found.dirs);
    unique(&mut found.trans_paths);
    unique(&mut found.non_existing_dirs);
    Ok(found)
}

fn finder_error(e: &symfony_finder::Error) -> Error {
    Error::new(ErrorKind::Other(e.class().to_owned()), e.message())
}

/// `2 <= substr_count($name, '.') && preg_match('/\.\w+$/', $name)`.
fn is_translation_file(name: &str) -> bool {
    if name.matches('.').count() < 2 {
        return false;
    }
    let extension = name.rsplit('.').next().unwrap_or_default();
    !extension.is_empty()
        && extension
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The translation files of `dirs`, by locale.
fn translation_files(dirs: &[String]) -> Result<PhpArray> {
    let mut files = PhpArray::new();
    for dir in dirs {
        let mut finder = Finder::create();
        finder.follow_links().files().filter(
            |file| is_translation_file(&String::from_utf8_lossy(file.get_filename())),
            false,
        );
        finder.r#in(dir.as_str()).map_err(|e| finder_error(&e))?;
        finder.sort_by_name(false);
        for file in finder.get_iterator().map_err(|e| finder_error(&e))? {
            let file = file.map_err(|e| finder_error(&e))?;
            let pathname = String::from_utf8_lossy(file.get_pathname()).into_owned();
            let name = php2rs_compatibility_tools::value::path::basename_str(&pathname);
            let locale = Key::from(name.rsplit('.').nth(1).unwrap_or_default());
            if !files.contains_key(&locale) {
                files.insert(locale.clone(), Value::Array(PhpArray::new()));
            }
            if let Some(Value::Array(list)) = files.get_mut(&locale) {
                tree::push(list, Value::from(pathname.as_str()))
                    .map_err(|error| from_config_error(&error))?;
            }
        }
    }
    Ok(files)
}

/// `buildResourceOptions($dirs, $nonExistingDirs, $container)`.
fn build_resource_options(
    container: &ContainerBuilder,
    found: &TranslationDirs,
) -> Result<PhpArray> {
    let files = translation_files(&found.dirs)?;
    let bag = container.get_parameter_bag();
    let project_dir =
        config::string(&bag.unescape_value(&container.get_parameter("kernel.project_dir")?));
    let prefix = format!("{project_dir}/");
    let scanned_directories: Vec<String> = found
        .dirs
        .iter()
        .chain(&found.non_existing_dirs)
        .cloned()
        .collect();
    let vary: Vec<String> = scanned_directories
        .iter()
        .map(|dir| dir.strip_prefix(&prefix).unwrap_or(dir).to_owned())
        .collect();

    Ok(php_array![
        "resource_files" => bag.escape_value(&Value::Array(files)),
        "scanned_directories" => escape(container, &scanned_directories),
        "cache_vary" => php_array!["scanned_directories" => escape(container, &vary)],
    ])
}

/// `hasTranslationDir($container, $dir)`: tracks the list of files in a
/// translation directory, but not their contents, which the translator
/// tracks in its own cache.
fn has_translation_dir(container: &mut ContainerBuilder, dir: &str) -> Result<bool> {
    if !symfony_finder::fs::is_dir(dir.as_bytes()) {
        return container.file_exists(dir, &TrackContents::Yes);
    }

    let resource = GlobResource::new(dir.as_bytes(), b"", true, false, PhpArray::new())
        .map_err(|e| from_config_error(&e))?;
    container.add_resource(Arc::new(resource));

    Ok(true)
}
