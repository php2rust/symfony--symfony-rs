//! Port of Symfony\Component\Translation\Tests\DependencyInjection\TranslatorTest.php.
//! Names and assertions are PHPUnit's. The `LoaderInterface` mocks are
//! loaders that return their catalogues in turn and count their calls;
//! `$this->never()` is a loader that panics. The YAML fixtures are copies
//! of upstream's (`tests/fixtures/resources`).
//!
//! Upstream: symfony/translation Tests/DependencyInjection/TranslatorTest.php

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_translation::dependency_injection::Translator;
use php2rs_rustfony_translation::loader::LoaderObject;
use php2rs_rustfony_translation::{
    LoaderInterface, MessageCatalogue, MessageFormatter, YamlFileLoader,
};
use rstest::{fixture, rstest};
use symfony_config::resource::ResourceInterface;
use symfony_config::resource::directory_resource::DirectoryResource;
use symfony_config::resource::file_existence_resource::FileExistenceResource;
use symfony_config::resource::file_resource::FileResource;
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_translation_contracts::TranslatorInterface;

use super::vendor_dir;

const MOCK_CLASS: &str = "Mock_LoaderInterface";
const YAML_LOADER_CLASS: &str = "Symfony\\Component\\Translation\\Loader\\YamlFileLoader";

/// `$this->tmpDir`: `sys_get_temp_dir().'/sf_translation_'.uniqid()`,
/// removed by `setUp()` and `tearDown()`.
struct TmpDir(PathBuf);

impl TmpDir {
    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }

    /// `glob($this->tmpDir.'/catalogue.*.*.php')`, counted.
    fn catalogue_files(&self) -> usize {
        std::fs::read_dir(&self.0).map_or(0, |entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| {
                    let path = e.path();
                    let name = e.file_name().to_string_lossy().into_owned();
                    name.starts_with("catalogue.")
                        && path.extension().is_some_and(|x| x == "php")
                        && name.split('.').count() >= 4
                })
                .count()
        })
    }

    /// `deleteTmpDir()`.
    fn delete(&self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Drop for TmpDir {
    fn drop(&mut self) {
        self.delete();
    }
}

#[fixture]
fn tmp_dir() -> TmpDir {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = TmpDir(std::env::temp_dir().join(format!(
        "sf_translation_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )));
    dir.delete();
    dir
}

/// `__DIR__.'/../Fixtures/Resources/'.$path`.
fn fixture_path(path: &str) -> String {
    format!(
        "{}/tests/fixtures/resources/{path}",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// `__DIR__`.
fn test_dir() -> String {
    format!("{}/tests", env!("CARGO_MANIFEST_DIR"))
}

/// `getCatalogue($locale, $messages)`.
fn get_catalogue(locale: &str, messages: &[(&str, &str)]) -> MessageCatalogue {
    let catalogue = MessageCatalogue::new(locale, PhpArray::new());
    for (key, translation) in messages {
        catalogue.set(key.as_bytes(), translation.as_bytes(), b"messages");
    }
    catalogue
}

/// A `LoaderInterface` mock: `load()` checks its arguments (when given)
/// and returns the next catalogue.
#[derive(Default)]
struct MockLoader {
    series: Mutex<VecDeque<(Option<[String; 3]>, MessageCatalogue)>>,
    calls: AtomicUsize,
    never: bool,
}

impl MockLoader {
    /// `$loader->expects($this->never())->method('load')`.
    fn never() -> Arc<Self> {
        Arc::new(Self {
            never: true,
            ..Self::default()
        })
    }

    fn returning(catalogues: Vec<MessageCatalogue>) -> Arc<Self> {
        Arc::new(Self {
            series: Mutex::new(catalogues.into_iter().map(|c| (None, c)).collect()),
            ..Self::default()
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl LoaderInterface for MockLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, php2rs_rustfony_translation::Error> {
        assert!(!self.never, "load() was not expected to be called");
        self.calls.fetch_add(1, Ordering::SeqCst);
        let (expected, catalogue) = self
            .series
            .lock()
            .unwrap()
            .pop_front()
            .expect("load() was called more times than expected");
        if let Some(expected) = expected {
            let args = [resource, locale, domain].map(|a| String::from_utf8_lossy(a).into_owned());
            assert_eq!(expected, args);
        }
        Ok(catalogue)
    }
}

/// `getLoader()`: seven catalogues, `$this->exactly(7)`.
fn get_loader() -> Arc<MockLoader> {
    MockLoader::returning(vec![
        get_catalogue("fr", &[("foo", "foo (FR)")]),
        get_catalogue(
            "en",
            &[
                ("foo", "foo (EN)"),
                ("bar", "bar (EN)"),
                (
                    "choice",
                    "{0} choice 0 (EN)|{1} choice 1 (EN)|]1,Inf] choice inf (EN)",
                ),
            ],
        ),
        get_catalogue("es", &[("foobar", "foobar (ES)")]),
        get_catalogue("pt-PT", &[("foobarfoo", "foobarfoo (PT-PT)")]),
        get_catalogue(
            "pt_BR",
            &[(
                "other choice",
                "{0} other choice 0 (PT-BR)|{1} other choice 1 (PT-BR)|]1,Inf] other choice inf (PT-BR)",
            )],
        ),
        get_catalogue("fr.UTF-8", &[("foobarbaz", "foobarbaz (fr.UTF-8)")]),
        get_catalogue("sr@latin", &[("foobarbax", "foobarbax (sr@latin)")]),
    ])
}

/// `getContainer($loader)`.
fn get_container(loader: Value) -> Arc<dyn ContainerInterface> {
    let container = Container::new(None);
    container.set("loader", Some(loader.clone())).unwrap();
    container.set("yml", Some(loader)).unwrap();
    container
}

fn options(pairs: Vec<(&str, Value)>) -> PhpArray {
    let mut options = PhpArray::new();
    for (name, value) in pairs {
        options.insert(Key::from(name), value);
    }
    options
}

fn strings(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

/// `'resource_files' => [$locale => $files]`.
fn resource_files(locale: &str, files: &[&str]) -> Value {
    let mut by_locale = PhpArray::new();
    by_locale.insert(Key::from(locale), strings(files));
    Value::Array(by_locale)
}

/// `createTranslator($loader, $options, Translator::class, $loaderFormat,
/// $defaultLocale, $enabledLocales)`.
fn create_translator(
    loader: Value,
    options: &PhpArray,
    loader_format: &str,
    default_locale: &str,
    enabled_locales: &[&str],
) -> Translator {
    Translator::new(
        get_container(loader),
        Arc::new(MessageFormatter::default()),
        default_locale,
        vec![(loader_format.to_owned(), vec![loader_format.to_owned()])],
        options,
        enabled_locales.iter().map(|l| (*l).to_owned()).collect(),
    )
    .expect("translator")
}

/// `getTranslator($loader, $options, $loaderFormat, Translator::class,
/// $defaultLocale, $enabledLocales)`.
fn get_translator_with(
    loader: Value,
    options: &PhpArray,
    loader_format: &str,
    default_locale: &str,
    enabled_locales: &[&str],
) -> Translator {
    let translator = create_translator(
        loader,
        options,
        loader_format,
        default_locale,
        enabled_locales,
    );
    if loader_format == "loader" {
        for locale in ["fr", "en", "es", "pt-PT", "pt_BR", "fr.UTF-8", "sr@latin"] {
            translator
                .add_resource("loader", Value::from("foo"), locale, None)
                .unwrap();
        }
    }
    translator
}

fn get_translator(loader: Value, options: &PhpArray, loader_format: &str) -> Translator {
    get_translator_with(loader, options, loader_format, "en", &[])
}

fn mock(loader: &Arc<MockLoader>) -> Value {
    LoaderObject::value(MOCK_CLASS, Arc::clone(loader) as Arc<dyn LoaderInterface>)
}

fn yaml_loader() -> Value {
    LoaderObject::value(YAML_LOADER_CLASS, Arc::new(YamlFileLoader::new()))
}

fn trans_with(
    translator: &Translator,
    id: &str,
    parameters: &[(&str, i64)],
    domain: Option<&str>,
    locale: Option<&str>,
) -> String {
    let mut params = PhpArray::new();
    for (name, value) in parameters {
        params.insert(Key::from(*name), Value::Int(*value));
    }
    translator
        .trans(Some(id.as_bytes()), &params, domain, locale)
        .expect("trans")
        .to_string_lossy()
        .into_owned()
}

fn trans(translator: &Translator, id: &str) -> String {
    trans_with(translator, id, &[], None, None)
}

const FALLBACKS: [&str; 6] = ["en", "es", "pt-PT", "pt_BR", "fr.UTF-8", "sr@latin"];

#[test]
fn testTransWithoutCaching() {
    let loader = get_loader();
    let translator = get_translator(mock(&loader), &PhpArray::new(), "loader");
    translator.set_locale("fr").unwrap();
    translator.set_fallback_locales(&FALLBACKS).unwrap();

    assert_eq!("foo (FR)", trans(&translator, "foo"));
    assert_eq!("bar (EN)", trans(&translator, "bar"));
    assert_eq!("foobar (ES)", trans(&translator, "foobar"));
    assert_eq!(
        "choice 0 (EN)",
        trans_with(&translator, "choice", &[("%count%", 0)], None, None)
    );
    assert_eq!("no translation", trans(&translator, "no translation"));
    assert_eq!("foobarfoo (PT-PT)", trans(&translator, "foobarfoo"));
    assert_eq!(
        "other choice 1 (PT-BR)",
        trans_with(&translator, "other choice", &[("%count%", 1)], None, None)
    );
    assert_eq!("foobarbaz (fr.UTF-8)", trans(&translator, "foobarbaz"));
    assert_eq!("foobarbax (sr@latin)", trans(&translator, "foobarbax"));
    assert_eq!(7, loader.calls());
}

#[rstest]
fn testTransWithCaching(tmp_dir: TmpDir) {
    // prime the cache
    let loader = get_loader();
    let cache = options(vec![("cache_dir", Value::from(tmp_dir.path()))]);
    let translator = get_translator(mock(&loader), &cache, "loader");
    translator.set_locale("fr").unwrap();
    translator.set_fallback_locales(&FALLBACKS).unwrap();

    assert_eq!("foo (FR)", trans(&translator, "foo"));
    assert_eq!("bar (EN)", trans(&translator, "bar"));
    assert_eq!("foobar (ES)", trans(&translator, "foobar"));
    assert_eq!(
        "choice 0 (EN)",
        trans_with(&translator, "choice", &[("%count%", 0)], None, None)
    );
    assert_eq!("no translation", trans(&translator, "no translation"));
    assert_eq!("foobarfoo (PT-PT)", trans(&translator, "foobarfoo"));
    assert_eq!(
        "other choice 1 (PT-BR)",
        trans_with(&translator, "other choice", &[("%count%", 1)], None, None)
    );
    assert_eq!("foobarbaz (fr.UTF-8)", trans(&translator, "foobarbaz"));
    assert_eq!("foobarbax (sr@latin)", trans(&translator, "foobarbax"));
    assert_eq!(7, loader.calls());

    // do it another time as the cache is primed now
    let loader = MockLoader::never();
    let translator = get_translator(mock(&loader), &cache, "loader");
    translator.set_locale("fr").unwrap();
    translator.set_fallback_locales(&FALLBACKS).unwrap();

    assert_eq!("foo (FR)", trans(&translator, "foo"));
    assert_eq!("bar (EN)", trans(&translator, "bar"));
    assert_eq!("foobar (ES)", trans(&translator, "foobar"));
    assert_eq!("no translation", trans(&translator, "no translation"));
    assert_eq!("foobarfoo (PT-PT)", trans(&translator, "foobarfoo"));
    assert_eq!("foobarbaz (fr.UTF-8)", trans(&translator, "foobarbaz"));
    assert_eq!("foobarbax (sr@latin)", trans(&translator, "foobarbax"));
}

#[test]
fn testLoadResourcesWithoutCaching() {
    let files = fixture_path("translations/messages.fr.yml");
    let translator = get_translator(
        yaml_loader(),
        &options(vec![("resource_files", resource_files("fr", &[&files]))]),
        "yml",
    );
    translator.set_locale("fr").unwrap();

    assert_eq!("répertoire", trans(&translator, "folder"));
}

#[test]
fn testGetDefaultLocale() {
    let translator = Translator::new(
        Container::new(None),
        Arc::new(MessageFormatter::default()),
        "en",
        Vec::new(),
        &PhpArray::new(),
        Vec::new(),
    )
    .unwrap();

    assert_eq!("en", translator.get_locale());
}

#[test]
fn testInvalidOptions() {
    let error = Translator::new(
        Container::new(None),
        Arc::new(MessageFormatter::default()),
        "en",
        Vec::new(),
        &options(vec![("foo", Value::from("bar"))]),
        Vec::new(),
    )
    .unwrap_err();

    assert_eq!(
        "Symfony\\Component\\Translation\\Exception\\InvalidArgumentException",
        error.class
    );
    assert!(
        error
            .message
            .to_string_lossy()
            .contains("The Translator does not support the following options: 'foo'")
    );
}

#[rstest]
#[case(false, false)]
#[case(true, false)]
#[case(false, true)]
#[case(true, true)]
fn testResourceFilesOptionLoadsBeforeOtherAddedResources(
    #[case] debug: bool,
    #[case] enable_cache: bool,
    tmp_dir: TmpDir,
) {
    let some_catalogue = get_catalogue("some_locale", &[]);
    let args = |resource: &str| {
        Some([
            resource.to_owned(),
            "some_locale".to_owned(),
            "messages".to_owned(),
        ])
    };
    let loader = Arc::new(MockLoader {
        series: Mutex::new(VecDeque::from([
            /* The "messages.some_locale.loader" is passed via the resource_file option and shall be loaded first */
            (args("messages.some_locale.loader"), some_catalogue.clone()),
            /* This resource is added by an addResource() call and shall be loaded after the resource_files */
            (args("second_resource.some_locale.loader"), some_catalogue),
        ])),
        ..MockLoader::default()
    });

    let mut options = options(vec![
        (
            "resource_files",
            resource_files("some_locale", &["messages.some_locale.loader"]),
        ),
        ("debug", Value::Bool(debug)),
    ]);
    if enable_cache {
        options.insert(Key::from("cache_dir"), Value::from(tmp_dir.path()));
    }

    let translator = create_translator(mock(&loader), &options, "loader", "en", &[]);
    translator
        .add_resource(
            "loader",
            Value::from("second_resource.some_locale.loader"),
            "some_locale",
            Some("messages"),
        )
        .unwrap();

    trans_with(&translator, "some_message", &[], None, Some("some_locale"));
    assert_eq!(2, loader.calls());
}

fn assert_resource_equals(expected: &dyn ResourceInterface, actual: &dyn ResourceInterface) {
    assert_eq!(expected.class(), actual.class());
    assert_eq!(expected.serialize().unwrap(), actual.serialize().unwrap());
}

#[test]
fn testCatalogResourcesAreAddedForScannedDirectories() {
    let files = fixture_path("translations/messages.fr.yml");
    let missing = "/tmp/I/sure/hope/this/does/not/exist";
    let translator = get_translator(
        yaml_loader(),
        &options(vec![
            ("resource_files", resource_files("fr", &[&files])),
            ("scanned_directories", strings(&[&test_dir(), missing])),
        ]),
        "yml",
    );

    let catalogue = translator.get_catalogue(Some("fr")).unwrap();

    let resources = catalogue.get_resources();

    assert_resource_equals(
        &DirectoryResource::new(test_dir().as_bytes(), None).unwrap(),
        resources[1].as_ref(),
    );
    assert_resource_equals(
        &FileExistenceResource::new(missing.as_bytes()),
        resources[2].as_ref(),
    );
}

/// `'cache_vary' => ['scanned_directories' => $directories]`.
fn cache_vary(directories: &[&str]) -> Value {
    let mut vary = PhpArray::new();
    vary.insert(Key::from("scanned_directories"), strings(directories));
    Value::Array(vary)
}

#[rstest]
fn testCachedCatalogueIsReDumpedWhenScannedDirectoriesChange(tmp_dir: TmpDir) {
    let messages = fixture_path("translations/messages.fr.yml");
    let translator = get_translator(
        yaml_loader(),
        &options(vec![
            ("cache_dir", Value::from(tmp_dir.path())),
            ("resource_files", resource_files("fr", &[&messages])),
            (
                "cache_vary",
                cache_vary(&["/Fixtures/Resources/translations/"]),
            ),
        ]),
        "yml",
    );

    // Cached catalogue is dumped
    assert_eq!(
        "répertoire",
        trans_with(&translator, "folder", &[], Some("messages"), Some("fr"))
    );

    let ccc = fixture_path("translations2/ccc.fr.yml");
    let translator = get_translator(
        yaml_loader(),
        &options(vec![
            ("cache_dir", Value::from(tmp_dir.path())),
            ("resource_files", resource_files("fr", &[&messages, &ccc])),
            (
                "cache_vary",
                cache_vary(&[
                    "/Fixtures/Resources/translations/",
                    "/Fixtures/Resources/translations2/",
                ]),
            ),
        ]),
        "yml",
    );

    assert_eq!(
        "bar",
        trans_with(&translator, "foo", &[], Some("ccc"), Some("fr"))
    );
}

#[test]
fn testTheScannedDirectoriesOfVendorsAreTrackedThroughTheInstalledPackages() {
    let vendor_dir = vendor_dir();
    let tracked = format!("{vendor_dir}/acme-tracked/translations");
    std::fs::create_dir_all(&tracked).unwrap();

    let files = fixture_path("translations/messages.fr.yml");
    let missing = "/tmp/I/sure/hope/this/does/not/exist";
    let translator = get_translator(
        yaml_loader(),
        &options(vec![
            ("resource_files", resource_files("fr", &[&files])),
            (
                "scanned_directories",
                strings(&[
                    &test_dir(),
                    &tracked,
                    &format!("{vendor_dir}/acme-tracked/missing"),
                    missing,
                ]),
            ),
        ]),
        "yml",
    );

    let resources = translator
        .get_catalogue(Some("fr"))
        .unwrap()
        .get_resources();

    assert_eq!(4, resources.len());
    assert_resource_equals(
        &DirectoryResource::new(test_dir().as_bytes(), None).unwrap(),
        resources[1].as_ref(),
    );
    assert_resource_equals(
        &FileResource::new(format!("{vendor_dir}/composer/installed.json").as_bytes()).unwrap(),
        resources[2].as_ref(),
    );
    assert_resource_equals(
        &FileExistenceResource::new(missing.as_bytes()),
        resources[3].as_ref(),
    );
}

/// `touch($file, $time)`.
fn touch(file: &str, time: SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

/// `extractPackage($file, $contents)`.
fn extract_package(file: &str, contents: &str) {
    let dir = PathBuf::from(file).parent().unwrap().to_path_buf();
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(file, contents).unwrap();

    // the files of a package keep the modification time they have in its archive
    touch(file, SystemTime::now() - Duration::from_secs(100));
}

#[rstest]
fn testUpdatingAPackageRefreshesTheCachedCatalogue(tmp_dir: TmpDir) {
    let vendor_dir = vendor_dir();
    let dir = format!("{vendor_dir}/acme-updated/translations");
    let file = format!("{dir}/messages.fr.yml");
    let options = options(vec![
        (
            "cache_dir",
            Value::from(format!("{}/cache", tmp_dir.path())),
        ),
        ("debug", Value::Bool(true)),
        ("resource_files", resource_files("fr", &[&file])),
        ("scanned_directories", strings(&[&dir])),
    ]);
    let foo = || {
        let translator = get_translator(yaml_loader(), &options, "yml");
        trans_with(&translator, "foo", &[], Some("messages"), Some("fr"))
    };

    extract_package(&file, "foo: before\n");
    assert_eq!("before", foo());

    extract_package(&file, "foo: after\n");
    // the catalogue was dumped in the same second
    touch(
        &format!("{vendor_dir}/composer/installed.json"),
        SystemTime::now() + Duration::from_secs(1),
    );

    assert_eq!("after", foo());
}

#[rstest]
fn testWarmup(tmp_dir: TmpDir) {
    let files = fixture_path("translations/messages.fr.yml");
    let opts = options(vec![
        ("cache_dir", Value::from(tmp_dir.path())),
        ("resource_files", resource_files("fr", &[&files])),
    ]);

    // prime the cache
    let translator = get_translator(yaml_loader(), &opts, "yml");
    translator.set_fallback_locales(&["fr"]).unwrap();
    translator.warm_up(&tmp_dir.path(), None).unwrap();

    let loader = MockLoader::never();

    let translator = get_translator(mock(&loader), &opts, "yml");
    translator.set_locale("fr").unwrap();
    translator.set_fallback_locales(&["fr"]).unwrap();
    assert_eq!("répertoire", trans(&translator, "folder"));
}

#[rstest]
fn testEnabledLocales(tmp_dir: TmpDir) {
    let files = fixture_path("translations/messages.fr.yml");
    let opts = options(vec![
        ("cache_dir", Value::from(tmp_dir.path())),
        ("resource_files", resource_files("fr", &[&files])),
    ]);

    // prime the cache without configuring the enabled locales
    let translator = get_translator_with(yaml_loader(), &opts, "yml", "en", &[]);
    translator.set_fallback_locales(&["fr"]).unwrap();
    translator.warm_up(&tmp_dir.path(), None).unwrap();

    assert_eq!(
        2,
        tmp_dir.catalogue_files(),
        "Both \"en\" and \"fr\" catalogues are generated."
    );

    // prime the cache and configure the enabled locales
    tmp_dir.delete();
    let translator = get_translator_with(yaml_loader(), &opts, "yml", "en", &["fr"]);
    translator.set_fallback_locales(&["fr"]).unwrap();
    translator.warm_up(&tmp_dir.path(), None).unwrap();

    assert_eq!(
        1,
        tmp_dir.catalogue_files(),
        "Only the \"fr\" catalogue is generated."
    );
}

#[rstest]
fn testLoadingTranslationFilesWithDotsInMessageDomain(tmp_dir: TmpDir) {
    let files = fixture_path("translations/domain.with.dots.en.yml");
    let translator = get_translator(
        yaml_loader(),
        &options(vec![
            ("cache_dir", Value::from(tmp_dir.path())),
            ("resource_files", resource_files("en", &[&files])),
        ]),
        "yml",
    );
    translator.set_locale("en").unwrap();
    translator.set_fallback_locales(&["fr"]).unwrap();
    assert_eq!(
        "It works!",
        trans_with(&translator, "message", &[], Some("domain.with.dots"), None)
    );
}
