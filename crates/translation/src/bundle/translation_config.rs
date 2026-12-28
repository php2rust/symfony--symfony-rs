//! The service definitions of `Resources/config/translation.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Resources/config/translation.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_iterator,
};

const CHAIN_EXTRACTOR: &str = "Symfony\\Component\\Translation\\Extractor\\ChainExtractor";
const CONSTRAINT_VISITOR: &str =
    "Symfony\\Component\\Translation\\Extractor\\Visitor\\ConstraintVisitor";
const CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";
const CSV_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\CsvFileDumper";
const CSV_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\CsvFileLoader";
const EXTRACTOR_INTERFACE: &str = "Symfony\\Component\\Translation\\Extractor\\ExtractorInterface";
const ICU_DAT_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\IcuDatFileLoader";
const ICU_RES_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\IcuResFileDumper";
const ICU_RES_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\IcuResFileLoader";
const INI_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\IniFileDumper";
const INI_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\IniFileLoader";
const JSON_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\JsonFileDumper";
const JSON_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\JsonFileLoader";
const LOCALE_AWARE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\LocaleAwareInterface";
const LOCALE_SWITCHER: &str = "Symfony\\Component\\Translation\\LocaleSwitcher";
const LOGGING_TRANSLATOR: &str = "Symfony\\Component\\Translation\\LoggingTranslator";
const MESSAGE_FORMATTER: &str = "Symfony\\Component\\Translation\\Formatter\\MessageFormatter";
const MO_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\MoFileDumper";
const MO_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\MoFileLoader";
const PHP_AST_EXTRACTOR: &str = "Symfony\\Component\\Translation\\Extractor\\PhpAstExtractor";
const PHP_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\PhpFileDumper";
const PHP_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\PhpFileLoader";
const PO_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\PoFileDumper";
const PO_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\PoFileLoader";
const QT_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\QtFileDumper";
const QT_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\QtFileLoader";
const TRANSLATABLE_MESSAGE_VISITOR: &str =
    "Symfony\\Component\\Translation\\Extractor\\Visitor\\TranslatableMessageVisitor";
const TRANSLATIONS_CACHE_WARMER: &str =
    "Symfony\\Component\\Translation\\CacheWarmer\\TranslationsCacheWarmer";
const TRANSLATION_READER: &str = "Symfony\\Component\\Translation\\Reader\\TranslationReader";
const TRANSLATION_READER_INTERFACE: &str =
    "Symfony\\Component\\Translation\\Reader\\TranslationReaderInterface";
const TRANSLATION_WRITER: &str = "Symfony\\Component\\Translation\\Writer\\TranslationWriter";
const TRANSLATION_WRITER_INTERFACE: &str =
    "Symfony\\Component\\Translation\\Writer\\TranslationWriterInterface";
const TRANSLATOR: &str = "Symfony\\Component\\Translation\\DependencyInjection\\Translator";
const TRANSLATOR_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatorInterface";
const TRANS_METHOD_VISITOR: &str =
    "Symfony\\Component\\Translation\\Extractor\\Visitor\\TransMethodVisitor";
const XLIFF_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\XliffFileDumper";
const XLIFF_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\XliffFileLoader";
const YAML_FILE_DUMPER: &str = "Symfony\\Component\\Translation\\Dumper\\YamlFileDumper";
const YAML_FILE_LOADER: &str = "Symfony\\Component\\Translation\\Loader\\YamlFileLoader";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(Some("translator.default"), Some(TRANSLATOR))?.args(php_array![abstract_arg("translation loaders locator"), service("translator.formatter"), param("kernel.default_locale"), abstract_arg("translation loaders ids"), php_array!["cache_dir" => "%kernel.cache_dir%/translations", "debug" => param("kernel.debug")], abstract_arg("enabled locales")])?.call("setConfigCacheFactory", php_array![service("config_cache_factory")], false)?.tag("kernel.locale_aware", PhpArray::new())?;
    services.alias(TRANSLATOR_INTERFACE, "translator")?;
    services
        .set(Some("translator.logging"), Some(LOGGING_TRANSLATOR))?
        .args(php_array![
            service("translator.logging.inner"),
            service("logger")
        ])?
        .tag("monolog.logger", php_array!["channel" => "translation"])?;
    services
        .set(
            Some("translator.formatter.default"),
            Some(MESSAGE_FORMATTER),
        )?
        .args(php_array![service("identity_translator")])?;
    services
        .set(Some("translation.loader.php"), Some(PHP_FILE_LOADER))?
        .tag("translation.loader", php_array!["alias" => "php"])?;
    services
        .set(Some("translation.loader.yml"), Some(YAML_FILE_LOADER))?
        .tag(
            "translation.loader",
            php_array!["alias" => "yaml", "legacy-alias" => "yml"],
        )?;
    services
        .set(Some("translation.loader.xliff"), Some(XLIFF_FILE_LOADER))?
        .tag(
            "translation.loader",
            php_array!["alias" => "xlf", "legacy-alias" => "xliff"],
        )?;
    services
        .set(Some("translation.loader.po"), Some(PO_FILE_LOADER))?
        .tag("translation.loader", php_array!["alias" => "po"])?;
    services
        .set(Some("translation.loader.mo"), Some(MO_FILE_LOADER))?
        .tag("translation.loader", php_array!["alias" => "mo"])?;
    services
        .set(Some("translation.loader.qt"), Some(QT_FILE_LOADER))?
        .tag("translation.loader", php_array!["alias" => "ts"])?;
    services
        .set(Some("translation.loader.csv"), Some(CSV_FILE_LOADER))?
        .tag("translation.loader", php_array!["alias" => "csv"])?;
    services
        .set(Some("translation.loader.res"), Some(ICU_RES_FILE_LOADER))?
        .tag("translation.loader", php_array!["alias" => "res"])?;
    services
        .set(Some("translation.loader.dat"), Some(ICU_DAT_FILE_LOADER))?
        .tag("translation.loader", php_array!["alias" => "dat"])?;
    services
        .set(Some("translation.loader.ini"), Some(INI_FILE_LOADER))?
        .tag("translation.loader", php_array!["alias" => "ini"])?;
    services
        .set(Some("translation.loader.json"), Some(JSON_FILE_LOADER))?
        .tag("translation.loader", php_array!["alias" => "json"])?;
    services
        .set(Some("translation.dumper.php"), Some(PHP_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "php"])?;
    services
        .set(Some("translation.dumper.xliff"), Some(XLIFF_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "xlf"])?;
    services
        .set(
            Some("translation.dumper.xliff.xliff"),
            Some(XLIFF_FILE_DUMPER),
        )?
        .args(php_array!["xliff"])?
        .tag("translation.dumper", php_array!["alias" => "xliff"])?;
    services
        .set(Some("translation.dumper.po"), Some(PO_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "po"])?;
    services
        .set(Some("translation.dumper.mo"), Some(MO_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "mo"])?;
    services
        .set(Some("translation.dumper.yml"), Some(YAML_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "yml"])?;
    services
        .set(Some("translation.dumper.yaml"), Some(YAML_FILE_DUMPER))?
        .args(php_array!["yaml"])?
        .tag("translation.dumper", php_array!["alias" => "yaml"])?;
    services
        .set(Some("translation.dumper.qt"), Some(QT_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "ts"])?;
    services
        .set(Some("translation.dumper.csv"), Some(CSV_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "csv"])?;
    services
        .set(Some("translation.dumper.ini"), Some(INI_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "ini"])?;
    services
        .set(Some("translation.dumper.json"), Some(JSON_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "json"])?;
    services
        .set(Some("translation.dumper.res"), Some(ICU_RES_FILE_DUMPER))?
        .tag("translation.dumper", php_array!["alias" => "res"])?;
    services
        .set(
            Some("translation.extractor.php_ast"),
            Some(PHP_AST_EXTRACTOR),
        )?
        .args(php_array![tagged_iterator(
            "translation.extractor.visitor",
            None,
            PhpArray::new(),
            true
        )])?
        .tag("translation.extractor", php_array!["alias" => "php"])?;
    services
        .set(
            Some("translation.extractor.visitor.trans_method"),
            Some(TRANS_METHOD_VISITOR),
        )?
        .tag("translation.extractor.visitor", PhpArray::new())?;
    services
        .set(
            Some("translation.extractor.visitor.translatable_message"),
            Some(TRANSLATABLE_MESSAGE_VISITOR),
        )?
        .tag("translation.extractor.visitor", PhpArray::new())?;
    services
        .set(
            Some("translation.extractor.visitor.constraint"),
            Some(CONSTRAINT_VISITOR),
        )?
        .tag("translation.extractor.visitor", PhpArray::new())?;
    services.set(Some("translation.reader"), Some(TRANSLATION_READER))?;
    services.alias(TRANSLATION_READER_INTERFACE, "translation.reader")?;
    services.set(Some("translation.extractor"), Some(CHAIN_EXTRACTOR))?;
    services.alias(EXTRACTOR_INTERFACE, "translation.extractor")?;
    services.set(Some("translation.writer"), Some(TRANSLATION_WRITER))?;
    services.alias(TRANSLATION_WRITER_INTERFACE, "translation.writer")?;
    services
        .set(Some("translation.warmer"), Some(TRANSLATIONS_CACHE_WARMER))?
        .args(php_array![service(CONTAINER_INTERFACE)])?
        .tag(
            "container.service_subscriber",
            php_array!["id" => "translator"],
        )?
        .tag("kernel.cache_warmer", PhpArray::new())?;
    services
        .set(Some("translation.locale_switcher"), Some(LOCALE_SWITCHER))?
        .args(php_array![
            param("kernel.default_locale"),
            tagged_iterator(
                "kernel.locale_aware",
                None,
                "translation.locale_switcher",
                true
            ),
            service("router.request_context").ignore_on_invalid()
        ])?
        .tag("kernel.reset", php_array!["method" => "reset"])?
        .tag("kernel.locale_aware", PhpArray::new())?;
    services.alias(LOCALE_AWARE_INTERFACE, "translation.locale_switcher")?;
    services.alias(LOCALE_SWITCHER, "translation.locale_switcher")?;

    Ok(())
}
