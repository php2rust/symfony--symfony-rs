//! The stubs of the translation command tests: the temporary directory of
//! `setUp()`, `createStub(KernelInterface::class)` (`getBundle()` from a
//! map, or a mock whose `getBundle()` throws), the bundle stubs, and the
//! extractor, reader and writer stubs that add or record messages.
//!
//! Upstream: symfony/http-kernel Tests/Fixtures/ExtensionPresentBundle/ExtensionPresentBundle.php
//! Upstream: symfony/http-kernel Tests/Fixtures/ExtensionPresentBundle/DependencyInjection/ExtensionPresentExtension.php

mod translation_debug_command_test;
mod translation_extract_command_completion_test;
mod translation_extract_command_test;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php_value::{Handle, PhpArray, Value};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface as BaseKernel};
use symfony_dependency_injection::{Error, Result as DiResult};
use symfony_framework_bundle::console::Application;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::KernelInterface;
use symfony_translation::MessageCatalogue;
use symfony_translation::extractor::{ExtractorInterface, Resource};
use symfony_translation::reader::TranslationReaderInterface;
use symfony_translation::writer::TranslationWriterInterface;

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
pub struct StubBundle(String);

impl StubBundle {
    pub fn shared(path: &str) -> Arc<dyn BundleInterface> {
        Arc::new(Self(path.to_owned()))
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
        Ok(None)
    }

    fn get_name(&self) -> String {
        String::new()
    }

    fn get_path(&self) -> String {
        self.0.clone()
    }

    fn set_container(&self, _container: Option<Arc<dyn ContainerInterface>>) {}
}

/// `ExtensionPresentExtension extends Extension`: `load()` does nothing.
struct ExtensionPresentExtension(Extension);

impl ExtensionInterface for ExtensionPresentExtension {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn load(&self, _configs: &[Value], _container: &mut ContainerBuilder) -> DiResult<()> {
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.0.get_alias().unwrap_or_default()
    }

    fn is_extension(&self) -> bool {
        true
    }
}

/// `class ExtensionPresentBundle extends Bundle`.
pub struct ExtensionPresentBundle;

impl ExtensionPresentBundle {
    /// `new ExtensionPresentBundle()`.
    pub fn bundle() -> Arc<dyn BundleInterface> {
        Arc::new(Bundle::new(
            "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\ExtensionPresentBundle\\ExtensionPresentBundle",
            Self,
        ))
    }
}

impl BundleSubclass for ExtensionPresentBundle {
    fn file_name(&self) -> String {
        "/upstream/symfony/http-kernel/Tests/Fixtures/ExtensionPresentBundle/ExtensionPresentBundle.php"
            .to_owned()
    }

    fn create_container_extension(
        bundle: &Bundle<Self>,
    ) -> DiResult<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(ExtensionPresentExtension(Extension::new(
            bundle.get_container_extension_class(),
        )))))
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

    /// `new Application($kernel)`.
    pub fn application(self: &Arc<Self>) -> Application {
        Application::new(Arc::clone(self) as Arc<dyn KernelInterface>).unwrap()
    }
}

impl HttpKernelInterface for TranslationKernel {
    fn handle(
        &self,
        _: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, symfony_http_kernel::exception::Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

impl BaseKernel for TranslationKernel {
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

impl KernelInterface for TranslationKernel {
    fn register_bundles(&self) -> DiResult<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn get_charset(&self) -> String {
        "UTF-8".to_owned()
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
    ) -> Result<(), symfony_translation::Error> {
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
    ) -> Result<(), symfony_translation::Error> {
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
    ) -> Result<(), symfony_translation::Error> {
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
