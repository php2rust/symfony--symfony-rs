//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\translation.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/translation.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_iterator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("translator.default"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Translation\\Translator"),
        )?
        .args(php_array![
            abstract_arg("translation loaders locator"),
            service("translator.formatter"),
            param("kernel.default_locale"),
            abstract_arg("translation loaders ids"),
            php_array![
                "cache_dir" => "%kernel.cache_dir%/translations",
                "debug" => param("kernel.debug"),
            ],
            abstract_arg("enabled locales"),
        ])?
        .call(
            "setConfigCacheFactory",
            php_array![service("config_cache_factory")],
            false,
        )?
        .tag("kernel.locale_aware", PhpArray::new())?;
    services.alias(
        "Symfony\\Contracts\\Translation\\TranslatorInterface",
        "translator",
    )?;
    services
        .set(
            Some("translator.logging"),
            Some("Symfony\\Component\\Translation\\LoggingTranslator"),
        )?
        .args(php_array![
            service("translator.logging.inner"),
            service("logger"),
        ])?
        .tag("monolog.logger", php_array!["channel" => "translation"])?;
    services
        .set(
            Some("translator.formatter.default"),
            Some("Symfony\\Component\\Translation\\Formatter\\MessageFormatter"),
        )?
        .args(php_array![service("identity_translator")])?;
    services
        .set(
            Some("translation.loader.php"),
            Some("Symfony\\Component\\Translation\\Loader\\PhpFileLoader"),
        )?
        .tag("translation.loader", php_array!["alias" => "php"])?;
    services
        .set(
            Some("translation.loader.yml"),
            Some("Symfony\\Component\\Translation\\Loader\\YamlFileLoader"),
        )?
        .tag(
            "translation.loader",
            php_array!["alias" => "yaml", "legacy-alias" => "yml"],
        )?;
    services
        .set(
            Some("translation.loader.xliff"),
            Some("Symfony\\Component\\Translation\\Loader\\XliffFileLoader"),
        )?
        .tag(
            "translation.loader",
            php_array!["alias" => "xlf", "legacy-alias" => "xliff"],
        )?;
    services
        .set(
            Some("translation.loader.po"),
            Some("Symfony\\Component\\Translation\\Loader\\PoFileLoader"),
        )?
        .tag("translation.loader", php_array!["alias" => "po"])?;
    services
        .set(
            Some("translation.loader.mo"),
            Some("Symfony\\Component\\Translation\\Loader\\MoFileLoader"),
        )?
        .tag("translation.loader", php_array!["alias" => "mo"])?;
    services
        .set(
            Some("translation.loader.qt"),
            Some("Symfony\\Component\\Translation\\Loader\\QtFileLoader"),
        )?
        .tag("translation.loader", php_array!["alias" => "ts"])?;
    services
        .set(
            Some("translation.loader.csv"),
            Some("Symfony\\Component\\Translation\\Loader\\CsvFileLoader"),
        )?
        .tag("translation.loader", php_array!["alias" => "csv"])?;
    services
        .set(
            Some("translation.loader.res"),
            Some("Symfony\\Component\\Translation\\Loader\\IcuResFileLoader"),
        )?
        .tag("translation.loader", php_array!["alias" => "res"])?;
    services
        .set(
            Some("translation.loader.dat"),
            Some("Symfony\\Component\\Translation\\Loader\\IcuDatFileLoader"),
        )?
        .tag("translation.loader", php_array!["alias" => "dat"])?;
    services
        .set(
            Some("translation.loader.ini"),
            Some("Symfony\\Component\\Translation\\Loader\\IniFileLoader"),
        )?
        .tag("translation.loader", php_array!["alias" => "ini"])?;
    services
        .set(
            Some("translation.loader.json"),
            Some("Symfony\\Component\\Translation\\Loader\\JsonFileLoader"),
        )?
        .tag("translation.loader", php_array!["alias" => "json"])?;
    services
        .set(
            Some("translation.dumper.php"),
            Some("Symfony\\Component\\Translation\\Dumper\\PhpFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "php"])?;
    services
        .set(
            Some("translation.dumper.xliff"),
            Some("Symfony\\Component\\Translation\\Dumper\\XliffFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "xlf"])?;
    services
        .set(
            Some("translation.dumper.xliff.xliff"),
            Some("Symfony\\Component\\Translation\\Dumper\\XliffFileDumper"),
        )?
        .args(php_array!["xliff"])?
        .tag("translation.dumper", php_array!["alias" => "xliff"])?;
    services
        .set(
            Some("translation.dumper.po"),
            Some("Symfony\\Component\\Translation\\Dumper\\PoFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "po"])?;
    services
        .set(
            Some("translation.dumper.mo"),
            Some("Symfony\\Component\\Translation\\Dumper\\MoFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "mo"])?;
    services
        .set(
            Some("translation.dumper.yml"),
            Some("Symfony\\Component\\Translation\\Dumper\\YamlFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "yml"])?;
    services
        .set(
            Some("translation.dumper.yaml"),
            Some("Symfony\\Component\\Translation\\Dumper\\YamlFileDumper"),
        )?
        .args(php_array!["yaml"])?
        .tag("translation.dumper", php_array!["alias" => "yaml"])?;
    services
        .set(
            Some("translation.dumper.qt"),
            Some("Symfony\\Component\\Translation\\Dumper\\QtFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "ts"])?;
    services
        .set(
            Some("translation.dumper.csv"),
            Some("Symfony\\Component\\Translation\\Dumper\\CsvFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "csv"])?;
    services
        .set(
            Some("translation.dumper.ini"),
            Some("Symfony\\Component\\Translation\\Dumper\\IniFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "ini"])?;
    services
        .set(
            Some("translation.dumper.json"),
            Some("Symfony\\Component\\Translation\\Dumper\\JsonFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "json"])?;
    services
        .set(
            Some("translation.dumper.res"),
            Some("Symfony\\Component\\Translation\\Dumper\\IcuResFileDumper"),
        )?
        .tag("translation.dumper", php_array!["alias" => "res"])?;
    services
        .set(
            Some("translation.extractor.php_ast"),
            Some("Symfony\\Component\\Translation\\Extractor\\PhpAstExtractor"),
        )?
        .args(php_array![tagged_iterator(
            "translation.extractor.visitor",
            None,
            PhpArray::new(),
            true
        ),])?
        .tag("translation.extractor", php_array!["alias" => "php"])?;
    services
        .set(
            Some("translation.extractor.visitor.trans_method"),
            Some("Symfony\\Component\\Translation\\Extractor\\Visitor\\TransMethodVisitor"),
        )?
        .tag("translation.extractor.visitor", PhpArray::new())?;
    services
        .set(
            Some("translation.extractor.visitor.translatable_message"),
            Some("Symfony\\Component\\Translation\\Extractor\\Visitor\\TranslatableMessageVisitor"),
        )?
        .tag("translation.extractor.visitor", PhpArray::new())?;
    services
        .set(
            Some("translation.extractor.visitor.constraint"),
            Some("Symfony\\Component\\Translation\\Extractor\\Visitor\\ConstraintVisitor"),
        )?
        .tag("translation.extractor.visitor", PhpArray::new())?;
    services.set(
        Some("translation.reader"),
        Some("Symfony\\Component\\Translation\\Reader\\TranslationReader"),
    )?;
    services.alias(
        "Symfony\\Component\\Translation\\Reader\\TranslationReaderInterface",
        "translation.reader",
    )?;
    services.set(
        Some("translation.extractor"),
        Some("Symfony\\Component\\Translation\\Extractor\\ChainExtractor"),
    )?;
    services.alias(
        "Symfony\\Component\\Translation\\Extractor\\ExtractorInterface",
        "translation.extractor",
    )?;
    services.set(
        Some("translation.writer"),
        Some("Symfony\\Component\\Translation\\Writer\\TranslationWriter"),
    )?;
    services.alias(
        "Symfony\\Component\\Translation\\Writer\\TranslationWriterInterface",
        "translation.writer",
    )?;
    services
        .set(
            Some("translation.warmer"),
            Some("Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\TranslationsCacheWarmer"),
        )?
        .args(php_array![service("Psr\\Container\\ContainerInterface")])?
        .tag(
            "container.service_subscriber",
            php_array!["id" => "translator"],
        )?
        .tag("kernel.cache_warmer", PhpArray::new())?;
    services
        .set(
            Some("translation.locale_switcher"),
            Some("Symfony\\Component\\Translation\\LocaleSwitcher"),
        )?
        .args(php_array![
            param("kernel.default_locale"),
            tagged_iterator(
                "kernel.locale_aware",
                None,
                "translation.locale_switcher",
                true
            ),
            service("router.request_context").ignore_on_invalid(),
        ])?
        .tag("kernel.reset", php_array!["method" => "reset"])?
        .tag("kernel.locale_aware", PhpArray::new())?;
    services.alias(
        "Symfony\\Contracts\\Translation\\LocaleAwareInterface",
        "translation.locale_switcher",
    )?;
    services.alias(
        "Symfony\\Component\\Translation\\LocaleSwitcher",
        "translation.locale_switcher",
    )?;

    Ok(())
}
