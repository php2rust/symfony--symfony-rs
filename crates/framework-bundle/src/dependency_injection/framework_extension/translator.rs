//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerTranslatorConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::{Key, PhpArray, Value};
use symfony_dependency_injection::container_builder::TrackContents;
use symfony_dependency_injection::{Alias, Definition, Error, Reference, Result};
use symfony_finder::Finder;

use super::http::key_string;
use super::php::{array, get, isset, merge, php_unexpected_value, string, unique_values};
use super::{Ctx, FORM, FrameworkExtension, VALIDATION};

const LOCALE_SWITCHER: &str = "Symfony\\Component\\Translation\\LocaleSwitcher";
const PHP_PARSER: &str = "PhpParser\\Parser";
const AUTHENTICATION_EXCEPTION: &str =
    "Symfony\\Component\\Security\\Core\\Exception\\AuthenticationException";
const TRANSLATABLE_MESSAGE: &str = "Symfony\\Component\\Translation\\TranslatableMessage";
const PSEUDO_LOCALIZATION_TRANSLATOR: &str =
    "Symfony\\Component\\Translation\\PseudoLocalizationTranslator";

/// `$classToServices`: the provider factories by class, with their
/// packages and services.
const CLASS_TO_SERVICES: &[(&str, &str, &[&str])] = &[
    (
        "Symfony\\Component\\Translation\\Bridge\\Crowdin\\CrowdinProviderFactory",
        "symfony/crowdin-translation-provider",
        &["translation.provider_factory.crowdin"],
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
];

pub(super) fn finder_error(e: &symfony_finder::Error) -> Error {
    Error::new(
        symfony_dependency_injection::ErrorKind::Other(e.class().to_owned()),
        e.message(),
    )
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

impl FrameworkExtension {
    /// `registerTranslatorConfiguration($config, $container, $loader, $defaultLocale, $enabledLocales)`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    pub(super) fn register_translator_configuration(
        &self,
        config: &Value,
        ctx: &Ctx,
        default_locale: &str,
        enabled_locales: &PhpArray,
    ) -> Result<()> {
        if !self.read_config_enabled("translator", ctx, config)? {
            let mut c = ctx.c();
            for id in [
                "console.command.translation_debug",
                "console.command.translation_extract",
                "console.command.translation_pull",
                "console.command.translation_push",
                "console.command.translation_lint",
            ] {
                c.remove_definition(id);
            }

            return Ok(());
        }
        let config = config.as_array().cloned().unwrap_or_default();
        let classes = &ctx.classes;

        ctx.load("translation.php")?;

        {
            let mut c = ctx.c();
            if !classes.will_be_available(
                "symfony/translation",
                LOCALE_SWITCHER,
                &["symfony/framework-bundle"],
            ) {
                c.remove_definition("translation.locale_switcher");
            }

            // don't use ContainerBuilder::willBeAvailable() as these are not needed in production
            if classes.interface_exists(PHP_PARSER) {
                c.remove_definition("translation.extractor.php");
            } else {
                c.remove_definition("translation.extractor.php_ast");
            }
        }

        ctx.load("translation_providers.php")?;

        let mut c = ctx.c();
        // Use the "real" translator instead of the identity default
        c.set_alias("translator", "translator.default")?
            .set_public(true);
        c.set_alias(
            "translator.formatter",
            Alias::new(string(get(&config, "formatter")), false),
        )?;
        let translator = c.find_definition("translator.default")?;
        let fallbacks = get(&config, "fallbacks");
        translator.add_method_call(
            "setFallbackLocales",
            PhpArray::list([if fallbacks.is_truthy() {
                fallbacks.clone()
            } else {
                Value::Array(PhpArray::list([Value::from(default_locale)]))
            }]),
            false,
        )?;

        let mut default_options = translator
            .argument(4)?
            .as_array()
            .cloned()
            .unwrap_or_default();
        default_options.insert("cache_dir", get(&config, "cache_dir").clone());
        translator.set_argument(4, Value::Array(default_options));
        translator.set_argument(5, Value::Array(enabled_locales.clone()));

        c.set_parameter("translator.logging", get(&config, "logging").clone())?;
        c.set_parameter(
            "translator.default_path",
            get(&config, "default_path").clone(),
        )?;

        // Discover translation directories
        let mut dirs: Vec<String> = Vec::new();
        let mut trans_paths: Vec<String> = Vec::new();
        let mut non_existing_dirs: Vec<String> = Vec::new();
        for (package, class, levels) in [
            ("symfony/validator", VALIDATION, 1),
            ("symfony/form", FORM, 1),
            ("symfony/security-core", AUTHENTICATION_EXCEPTION, 2),
        ] {
            if classes.will_be_available(
                package,
                class,
                &["symfony/framework-bundle", "symfony/translation"],
            ) {
                let dir = classes.dirname(class, levels).ok_or_else(|| {
                    Error::logic(format!(
                        "The class metadata of \"{class}\" must give its file, for its translations directory."
                    ))
                })?;
                let dir = format!("{dir}/Resources/translations");
                dirs.push(dir.clone());
                trans_paths.push(dir);
            }
        }
        // the parameter bag returns paths in their escaped form, the filesystem needs the literal one
        let default_dir = {
            let bag = c.get_parameter_bag();
            let resolved = bag.resolve_value(get(&config, "default_path"), &[])?;
            bag.unescape_value(&resolved)
        };
        let bundles = c.get_parameter("kernel.bundles_metadata")?;
        for bundle in bundles
            .as_array()
            .map(PhpArray::values)
            .into_iter()
            .flatten()
        {
            let bundle_path = string(
                &c.get_parameter_bag()
                    .unescape_value(super::php::at(bundle, "path")),
            );
            let resources = format!("{bundle_path}/Resources/translations");
            let plain = format!("{bundle_path}/translations");
            if c.file_exists(&resources, &TrackContents::Yes)? {
                dirs.push(resources.clone());
                trans_paths.push(resources);
            } else if c.file_exists(&plain, &TrackContents::Yes)? {
                dirs.push(plain.clone());
                trans_paths.push(plain);
            } else {
                non_existing_dirs.push(plain);
            }
        }

        for dir in array(&config, "paths").values() {
            let dir = string(dir);
            if c.file_exists(&dir, &TrackContents::Yes)? {
                dirs.push(dir.clone());
                trans_paths.push(dir);
            } else {
                return Err(php_unexpected_value(format!(
                    "\"{dir}\" defined in translator.paths does not exist or is not a directory."
                )));
            }
        }

        let trans_paths_value = Value::Array(super::php::strings(&trans_paths));
        if c.has_definition("console.command.translation_debug") {
            let escaped = c.get_parameter_bag().escape_value(&trans_paths_value);
            c.get_definition("console.command.translation_debug")?
                .replace_argument(5, escaped)?;
        }

        if c.has_definition("console.command.translation_extract") {
            let escaped = c.get_parameter_bag().escape_value(&trans_paths_value);
            c.get_definition("console.command.translation_extract")?
                .replace_argument(6, escaped)?;
        }

        if !default_dir.is_null() {
            let default_dir = string(&default_dir);
            if c.file_exists(&default_dir, &TrackContents::Yes)? {
                dirs.push(default_dir);
            } else {
                non_existing_dirs.push(default_dir);
            }
        }

        // Register translation resources
        if !dirs.is_empty() {
            let mut files = PhpArray::new();

            for dir in &dirs {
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
                    let basename = pathname.rsplit('/').next().unwrap_or_default().to_owned();
                    let parts: Vec<&str> = basename.split('.').collect();
                    let locale = parts[parts.len().saturating_sub(2)];
                    let key = Key::from(locale);
                    if !files.contains_key(&key) {
                        files.insert(key.clone(), Value::Array(PhpArray::new()));
                    }
                    if let Some(Value::Array(list)) = files.get_mut(&key) {
                        let _ = list.push(Value::from(pathname.as_str()));
                    }
                }
            }

            let project_dir = string(
                &c.get_parameter_bag()
                    .unescape_value(&c.get_parameter("kernel.project_dir")?),
            );

            let scanned_directories: Vec<String> =
                dirs.iter().chain(&non_existing_dirs).cloned().collect();
            let prefix = format!("{project_dir}/");
            let vary: Vec<String> = scanned_directories
                .iter()
                .map(|dir| {
                    dir.strip_prefix(&prefix)
                        .map_or_else(|| dir.clone(), str::to_owned)
                })
                .collect();
            let bag = c.get_parameter_bag();
            let mut cache_vary = PhpArray::new();
            cache_vary.insert(
                "scanned_directories",
                bag.escape_value(&Value::Array(super::php::strings(&vary))),
            );
            let mut added = PhpArray::new();
            added.insert("resource_files", bag.escape_value(&Value::Array(files)));
            added.insert(
                "scanned_directories",
                bag.escape_value(&Value::Array(super::php::strings(&scanned_directories))),
            );
            added.insert("cache_vary", Value::Array(cache_vary));
            let options = merge(
                &translator
                    .argument(4)?
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
                &added,
            );

            translator.replace_argument(4, Value::Array(options))?;
        }

        for (name, global) in array(&config, "globals").iter() {
            let global = global.as_array().cloned().unwrap_or_default();
            let value = if isset(&global, "value") {
                get(&global, "value").clone()
            } else {
                let parameters = if isset(&global, "parameters") {
                    get(&global, "parameters").clone()
                } else {
                    Value::Array(PhpArray::new())
                };
                Value::from(Definition::new(
                    Some(TRANSLATABLE_MESSAGE),
                    PhpArray::list([
                        get(&global, "message").clone(),
                        parameters,
                        get(&global, "domain").clone(),
                    ]),
                ))
            };
            translator.add_method_call(
                "addGlobalParameter",
                PhpArray::list([Value::from(key_string(name).as_str()), value]),
                false,
            )?;
        }

        let pseudo_localization = array(&config, "pseudo_localization");
        if get(&pseudo_localization, "enabled").is_truthy() {
            let mut options = pseudo_localization;
            options.remove(&Key::from("enabled"));

            c.register("translator.pseudo", Some(PSEUDO_LOCALIZATION_TRANSLATOR))?
                .set_decorated_service(
                    Some("translator"),
                    None,
                    -1,
                    symfony_dependency_injection::InvalidBehavior::Exception,
                )? // Lower priority than "translator.data_collector"
                .set_arguments(PhpArray::list([
                    Value::from(Reference::new("translator.pseudo.inner")),
                    Value::Array(options),
                ]));
        }

        for (class, package, services) in CLASS_TO_SERVICES {
            if c.has_definition("http_client")
                && classes.will_be_available(
                    package,
                    class,
                    &[
                        "symfony/framework-bundle",
                        "symfony/translation",
                        "symfony/http-client",
                    ],
                )
            {
                continue;
            }

            for service in *services {
                c.remove_definition(service);
            }
        }

        let providers = array(&config, "providers");
        if providers.is_empty() {
            return Ok(());
        }

        let mut locales = enabled_locales.clone();

        for provider in providers.values() {
            let provider_locales = super::php::at(provider, "locales");
            if provider_locales.is_truthy() {
                locales = merge(
                    &locales,
                    &provider_locales.as_array().cloned().unwrap_or_default(),
                );
            }
        }

        let locales = Value::Array(unique_values(&locales));

        let mut paths = super::php::strings(&trans_paths);
        let _ = paths.push(get(&config, "default_path").clone());
        let paths = Value::Array(paths);

        c.get_definition("console.command.translation_pull")?
            .replace_argument(4, paths.clone())?
            .replace_argument(5, locales.clone())?;

        c.get_definition("console.command.translation_push")?
            .replace_argument(2, paths)?
            .replace_argument(3, locales.clone())?;

        c.get_definition("translation.provider_collection_factory")?
            .replace_argument(1, locales)?;

        c.get_definition("translation.provider_collection")?
            .set_argument(0, Value::Array(providers));
        Ok(())
    }
}
