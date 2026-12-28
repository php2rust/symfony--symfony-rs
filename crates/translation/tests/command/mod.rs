//! The stubs of the translation command tests: the temporary directory of
//! `setUp()`, `createStub(KernelInterface::class)` (`getBundle()` from a
//! map, or a mock whose `getBundle()` throws), the bundle stubs, and the
//! extractor, reader and writer stubs that add or record messages.
//!
//! Upstream: none

mod translation_debug_command_test;
mod translation_extract_command_completion_test;
mod translation_extract_command_test;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_translation::MessageCatalogue;
use php2rs_rustfony_translation::extractor::{ExtractorInterface, Resource};
use php2rs_rustfony_translation::reader::TranslationReaderInterface;
use php2rs_rustfony_translation::writer::TranslationWriterInterface;
use symfony_console::application::{Application, SharedCommand};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface};
use symfony_dependency_injection::{Error, Result as DiResult};

/// `$this->translationDir`: `setUp()` makes it with `translations/` and
/// `templates/`, `tearDown()` removes it.
pub struct TranslationDir(String);

impl TranslationDir {
    /// `tempnam(sys_get_temp_dir(), 'sf_translation_')`, as a directory.
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sf_translation_{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let dir = dir.to_string_lossy().into_owned();
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(format!("{dir}/translations")).unwrap();
        std::fs::create_dir_all(format!("{dir}/templates")).unwrap();
        Self(dir)
    }

    pub fn path(&self) -> &str {
        &self.0
    }
}

impl Drop for TranslationDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `$this->createStub(BundleInterface::class)` whose `getPath()` returns
/// the path (the other string methods return `''`).
pub struct StubBundle {
    path: String,
    name: String,
    alias: Option<String>,
}

impl StubBundle {
    pub fn shared(path: &str) -> Arc<dyn BundleInterface> {
        Arc::new(Self {
            path: path.to_owned(),
            name: String::new(),
            alias: None,
        })
    }

    /// `getBundle($path, $name, $alias)`.
    pub fn named(path: &str, name: &str, alias: &str) -> Arc<dyn BundleInterface> {
        Arc::new(Self {
            path: path.to_owned(),
            name: name.to_owned(),
            alias: Some(alias.to_owned()),
        })
    }
}

impl BundleInterface for StubBundle {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpKernel\\Bundle\\BundleInterface"
    }

    fn boot(&self) -> DiResult<()> {
        Ok(())
    }

    fn shutdown(&self) -> DiResult<()> {
        Ok(())
    }

    fn build(&self, _container: &mut ContainerBuilder) -> DiResult<()> {
        Ok(())
    }

    fn get_container_extension(&self) -> DiResult<Option<Arc<dyn ExtensionInterface>>> {
        Ok(self
            .alias
            .clone()
            .map(|alias| Arc::new(StubExtension(alias)) as Arc<dyn ExtensionInterface>))
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_path(&self) -> String {
        self.path.clone()
    }

    fn set_container(&self, _container: Option<Arc<dyn ContainerInterface>>) {}
}

/// The extension stub: its `getAlias()` returns the alias.
struct StubExtension(String);

impl ExtensionInterface for StubExtension {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Extension\\ExtensionInterface"
    }

    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> DiResult<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.0.clone()
    }
}

/// What `getBundle()` of the kernel stub does.
pub enum GetBundle {
    /// `willReturnMap()` of the test: `foo` is the translation directory,
    /// `test` the path `test`.
    Map(Vec<(String, Arc<dyn BundleInterface>)>),
    /// `expects($this->once())->with($name)->willThrowException(new
    /// \InvalidArgumentException())`.
    Throws(String),
}

/// `$this->createStub(KernelInterface::class)` (or `createMock`): its
/// `getBundle()`, `getBundles()` and `getContainer()`.
pub struct TranslationKernel {
    get_bundle: GetBundle,
    bundles: Vec<Arc<dyn BundleInterface>>,
    container: Arc<dyn ContainerInterface>,
    get_bundle_calls: Mutex<Vec<String>>,
}

impl TranslationKernel {
    /// The map of the tests: `foo` and `test`.
    pub fn default_map(translation_dir: &str) -> GetBundle {
        GetBundle::Map(vec![
            ("foo".to_owned(), StubBundle::shared(translation_dir)),
            ("test".to_owned(), StubBundle::shared("test")),
        ])
    }

    pub fn new(get_bundle: GetBundle, bundles: Vec<Arc<dyn BundleInterface>>) -> Arc<Self> {
        Arc::new(Self {
            get_bundle,
            bundles,
            container: Container::new(None),
            get_bundle_calls: Mutex::new(Vec::new()),
        })
    }

    /// The names `getBundle()` was called with.
    pub fn get_bundle_calls(&self) -> Vec<String> {
        self.get_bundle_calls.lock().unwrap().clone()
    }

    /// The kernel as the commands take it.
    pub fn shared(self: &Arc<Self>) -> Arc<dyn KernelInterface> {
        Arc::clone(self) as Arc<dyn KernelInterface>
    }
}

impl KernelInterface for TranslationKernel {
    fn boot(&self) -> DiResult<()> {
        Ok(())
    }

    fn shutdown(&self) -> DiResult<()> {
        Ok(())
    }

    fn get_bundles(&self) -> Vec<(String, Arc<dyn BundleInterface>)> {
        self.bundles
            .iter()
            .map(|bundle| (bundle.get_name(), Arc::clone(bundle)))
            .collect()
    }

    fn get_bundle(&self, name: &str) -> DiResult<Arc<dyn BundleInterface>> {
        self.get_bundle_calls.lock().unwrap().push(name.to_owned());
        match &self.get_bundle {
            GetBundle::Map(map) => map
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, bundle)| Arc::clone(bundle))
                .ok_or_else(|| Error::invalid_argument(String::new())),
            GetBundle::Throws(expected) => {
                // ->with($this->equalTo($expected))
                assert_eq!(expected, name, "getBundle() argument");
                Err(Error::invalid_argument(String::new()))
            }
        }
    }

    fn locate_resource(&self, name: &str) -> DiResult<String> {
        Err(Error::invalid_argument(format!("no resource {name}")))
    }

    fn get_environment(&self) -> String {
        String::new()
    }

    fn is_debug(&self) -> bool {
        false
    }

    fn get_container(&self) -> DiResult<Arc<dyn ContainerInterface>> {
        Ok(Arc::clone(&self.container))
    }

    fn get_start_time(&self) -> f64 {
        0.0
    }

    fn get_project_dir(&self) -> String {
        String::new()
    }

    fn get_cache_dir(&self) -> String {
        String::new()
    }

    fn get_build_dir(&self) -> String {
        String::new()
    }

    fn get_share_dir(&self) -> Option<String> {
        None
    }

    fn get_log_dir(&self) -> Option<String> {
        None
    }
}

/// The extractor stub: `extract()` adds the messages of each domain.
pub struct StubExtractor(Vec<(&'static str, PhpArray)>);

impl StubExtractor {
    pub fn shared(messages: Vec<(&'static str, PhpArray)>) -> Arc<dyn ExtractorInterface> {
        Arc::new(Self(messages))
    }
}

impl ExtractorInterface for StubExtractor {
    fn extract(
        &self,
        _resource: &Resource,
        catalogue: &MessageCatalogue,
    ) -> Result<(), php2rs_rustfony_translation::Error> {
        for (domain, messages) in &self.0 {
            catalogue.add(messages, domain.as_bytes());
        }
        Ok(())
    }

    fn set_prefix(&self, _prefix: &str) {}
}

/// The reader stub: `read()` adds the messages (domain `messages`).
pub struct StubReader(PhpArray);

impl StubReader {
    pub fn shared(messages: PhpArray) -> Arc<dyn TranslationReaderInterface> {
        Arc::new(Self(messages))
    }
}

impl TranslationReaderInterface for StubReader {
    fn read(
        &self,
        _directory: &[u8],
        catalogue: &MessageCatalogue,
    ) -> Result<(), php2rs_rustfony_translation::Error> {
        catalogue.add(&self.0, b"messages");
        Ok(())
    }
}

/// The writer stub: `getFormats()` returns the formats, `write()` records
/// `array_keys($catalogue->all()['messages'])`.
pub struct StubWriter {
    formats: Vec<String>,
    written: Mutex<Vec<Vec<String>>>,
}

impl StubWriter {
    pub fn new(formats: &[&str]) -> Arc<Self> {
        Arc::new(Self {
            formats: formats.iter().map(|f| (*f).to_owned()).collect(),
            written: Mutex::new(Vec::new()),
        })
    }

    /// The message ids of each `write()`.
    pub fn written(&self) -> Vec<Vec<String>> {
        self.written.lock().unwrap().clone()
    }
}

impl TranslationWriterInterface for StubWriter {
    fn write(
        &self,
        catalogue: &MessageCatalogue,
        _format: &str,
        _options: &PhpArray,
    ) -> Result<(), php2rs_rustfony_translation::Error> {
        let messages = catalogue.all(Some(b"messages"));
        self.written.lock().unwrap().push(
            messages
                .keys()
                .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
                .collect(),
        );
        Ok(())
    }

    fn get_formats(&self) -> Vec<String> {
        self.formats.clone()
    }
}

/// `new Application()` with the command added, and `find($name)` of it.
pub fn find(command: symfony_console::command::command::Command, name: &str) -> SharedCommand {
    let mut application = Application::default();
    application.add_command(command).unwrap();
    application.find(name).unwrap()
}
