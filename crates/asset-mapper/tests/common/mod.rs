//! Shared helpers for the `AssetMapper` tests: the upstream fixture tree
//! (tests/Fixtures, copied from symfony/asset-mapper Tests/Fixtures), the
//! recorded data providers (tests/data/providers.json, `scripts/record.sh
//! asset-mapper`) and test doubles for the mocked interfaces.
//!
//! Upstream: none
#![allow(dead_code)]

use php2rs_compatibility_tools::test_support::vectors;
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::vectors::decode;
use serde_json::Value as Json;
use symfony_finder::fs;

fn providers_json() -> &'static Json {
    php2rs_compatibility_tools::test_support::vectors!("providers.json")
        .unwrap_or_else(|e| panic!("providers.json: {e}"))
}

/// The provider rows of `class::test`: (row name, arguments).
pub fn provider(class: &str, test: &str) -> Vec<(String, Vec<Value>)> {
    vectors::lookup(providers_json(), &[class, test, "rows"])
        .and_then(vectors::named_rows)
        .unwrap_or_else(|e| panic!("no rows for {class}::{test}: {e}"))
        .into_iter()
        .map(|row| {
            let args = row
                .args
                .iter()
                .map(|a| decode(a).unwrap_or_else(|e| panic!("{class}::{test}: {e}")))
                .collect();
            (row.name, args)
        })
        .collect()
}

/// A string argument.
pub fn bytes(v: &Value) -> Vec<u8> {
    match v {
        Value::String(s) => s.as_bytes().to_vec(),
        other => panic!("not a string: {other:?}"),
    }
}

/// A string or null argument.
pub fn opt_bytes(v: &Value) -> Option<Vec<u8>> {
    match v {
        Value::Null => None,
        other => Some(bytes(other)),
    }
}

/// A list of strings.
pub fn list(v: &Value) -> Vec<Vec<u8>> {
    match v {
        Value::Array(a) => a.values().map(bytes).collect(),
        other => panic!("not a list: {other:?}"),
    }
}

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// `__DIR__` of the upstream test files (this crate's tests directory).
pub fn tests_dir() -> Vec<u8> {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests")
        .as_bytes()
        .to_vec()
}

/// `__DIR__.'/Fixtures'.$suffix`.
pub fn fixture(suffix: &str) -> Vec<u8> {
    [tests_dir().as_slice(), b"/Fixtures", suffix.as_bytes()].concat()
}

/// `realpath(__DIR__.'/Fixtures'.$suffix)`.
pub fn real_fixture(suffix: &str) -> Vec<u8> {
    fs::realpath(&fixture(suffix)).unwrap_or_else(|| panic!("no fixture {suffix}"))
}

/// The `(path, namespace)` pairs of an upstream `[path => namespace]` array.
pub fn paths(pairs: &[(&[u8], &str)]) -> Vec<(Vec<u8>, Vec<u8>)> {
    pairs
        .iter()
        .map(|(p, n)| (p.to_vec(), n.as_bytes().to_vec()))
        .collect()
}

/// Bytes as text, for readable assertion failures.
pub fn s(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A writable directory for one test, removed again on drop (upstream's
/// `setUp()`/`tearDown()` pair; one per test, as Rust runs tests at once).
pub struct ScratchDir(pub Vec<u8>);

impl ScratchDir {
    pub fn new(name: &str) -> Self {
        // The cases of one test run at the same time and give the same name.
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "asset-mapper-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{name}: {e}"));
        let dir = php2rs_compatibility_tools::value::path::from_path(&dir);
        Self(php2rs_compatibility_tools::value::path::realpath(&dir).unwrap_or(dir))
    }

    /// `$writableRoot.$suffix`.
    pub fn path(&self, suffix: &str) -> Vec<u8> {
        [self.0.as_slice(), suffix.as_bytes()].concat()
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(os(&self.0));
    }
}

/// A PHP path for a system call.
pub fn os(path: &[u8]) -> std::path::PathBuf {
    php2rs_compatibility_tools::value::path::to_path(path)
        .unwrap_or_else(|| panic!("not a path: {}", s(path)))
}

/// `sys_get_temp_dir()`.
pub fn temp_dir() -> Vec<u8> {
    php2rs_compatibility_tools::value::path::from_path(&std::env::temp_dir())
}

/// `file_exists()`.
pub fn exists(path: &[u8]) -> bool {
    fs::file_exists(path)
}

/// `touch()`.
pub fn touch(path: &[u8]) {
    std::fs::File::create(os(path)).unwrap_or_else(|e| panic!("touch {}: {e}", s(path)));
}

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_rustfony_asset_mapper::factory::MappedAssetFactoryInterface;
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapConfig, ImportMapEntries, ImportMapEntry, ImportMapType,
};
use php2rs_rustfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset};

type CreateFn = dyn Fn(&[u8], &[u8]) -> Option<Arc<MappedAsset>> + Send + Sync;

/// A `createMock(MappedAssetFactoryInterface::class)`: answers with a
/// callback and records each `createMappedAsset()` call.
pub struct MockFactory {
    callback: Box<CreateFn>,
    pub calls: Mutex<Vec<(Vec<u8>, Vec<u8>)>>,
}

impl MockFactory {
    pub fn new(
        callback: impl Fn(&[u8], &[u8]) -> Option<Arc<MappedAsset>> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            callback: Box::new(callback),
            calls: Mutex::new(Vec::new()),
        })
    }

    /// `willReturn($asset)`.
    pub fn returning(asset: Arc<MappedAsset>) -> Arc<Self> {
        Self::new(move |_, _| Some(Arc::clone(&asset)))
    }

    pub fn calls(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        self.calls.lock().map_or_else(|_| Vec::new(), |c| c.clone())
    }
}

impl MappedAssetFactoryInterface for MockFactory {
    fn create_mapped_asset(
        &self,
        logical_path: &[u8],
        source_path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push((logical_path.to_vec(), source_path.to_vec()));
        }
        Ok((self.callback)(logical_path, source_path))
    }
}

type Lookup =
    dyn Fn(&[u8]) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> + Send + Sync;
type PublicPathLookup = dyn Fn(&[u8]) -> Option<Vec<u8>> + Send + Sync;

/// A `createStub(AssetMapperInterface::class)`: `getAsset()` and
/// `getAssetFromSourcePath()` answer with callbacks (null when unset),
/// `allAssets()` is empty and `getPublicPath()` answers with a callback
/// (null when unset).
#[derive(Default)]
#[expect(
    clippy::struct_field_names,
    reason = "the fields are the stubbed methods' names"
)]
pub struct FnAssetMapper {
    pub get_asset: Option<Box<Lookup>>,
    pub get_asset_from_source_path: Option<Box<Lookup>>,
    pub get_public_path: Option<Box<PublicPathLookup>>,
}

impl FnAssetMapper {
    /// `->method('getAsset')->willReturnCallback($callback)`.
    #[must_use]
    pub fn on_get_asset(
        mut self,
        callback: impl Fn(&[u8]) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.get_asset = Some(Box::new(callback));
        self
    }

    /// `->method('getAssetFromSourcePath')->willReturnCallback($callback)`.
    #[must_use]
    pub fn on_source_path(
        mut self,
        callback: impl Fn(&[u8]) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.get_asset_from_source_path = Some(Box::new(callback));
        self
    }

    /// `->method('getPublicPath')->willReturnCallback($callback)`.
    #[must_use]
    pub fn on_public_path(
        mut self,
        callback: impl Fn(&[u8]) -> Option<Vec<u8>> + Send + Sync + 'static,
    ) -> Self {
        self.get_public_path = Some(Box::new(callback));
        self
    }
}

impl AssetMapperInterface for FnAssetMapper {
    fn get_asset(
        &self,
        logical_path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        self.get_asset
            .as_ref()
            .map_or(Ok(None), |f| f(logical_path))
    }

    fn all_assets(&self) -> Assets<'_> {
        Box::new(std::iter::empty())
    }

    fn get_asset_from_source_path(
        &self,
        source_path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        self.get_asset_from_source_path
            .as_ref()
            .map_or(Ok(None), |f| f(source_path))
    }

    fn get_public_path(
        &self,
        logical_path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Vec<u8>>> {
        Ok(self.get_public_path.as_ref().and_then(|f| f(logical_path)))
    }
}

type FindEntry = dyn Fn(&[u8]) -> Option<ImportMapEntry> + Send + Sync;
type ConvertPath = dyn Fn(&[u8]) -> php2rs_rustfony_asset_mapper::Result<Vec<u8>> + Send + Sync;

/// A `createStub(ImportMapConfigReader::class)`: the given entries (none
/// when unset);
/// `findRootImportMapEntry()` and `convertPathToFilesystemPath()` answer
/// with callbacks (null and "" when unset).
#[derive(Default)]
pub struct FnImportMapConfig {
    pub entries: ImportMapEntries,
    pub find_root_import_map_entry: Option<Box<FindEntry>>,
    pub convert_path_to_filesystem_path: Option<Box<ConvertPath>>,
}

impl FnImportMapConfig {
    /// `->method('getEntries')->willReturn($entries)`.
    #[must_use]
    pub fn with_entries(mut self, entries: ImportMapEntries) -> Self {
        self.entries = entries;
        self
    }

    #[must_use]
    pub fn on_find_root(
        mut self,
        callback: impl Fn(&[u8]) -> Option<ImportMapEntry> + Send + Sync + 'static,
    ) -> Self {
        self.find_root_import_map_entry = Some(Box::new(callback));
        self
    }

    #[must_use]
    pub fn on_convert_path(
        mut self,
        callback: impl Fn(&[u8]) -> php2rs_rustfony_asset_mapper::Result<Vec<u8>>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.convert_path_to_filesystem_path = Some(Box::new(callback));
        self
    }
}

impl ImportMapConfig for FnImportMapConfig {
    fn get_entries(&self) -> php2rs_rustfony_asset_mapper::Result<ImportMapEntries> {
        Ok(self.entries.clone())
    }

    fn write_entries(
        &self,
        _entries: ImportMapEntries,
    ) -> php2rs_rustfony_asset_mapper::Result<()> {
        Ok(())
    }

    fn find_root_import_map_entry(
        &self,
        module_name: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<ImportMapEntry>> {
        Ok(self
            .find_root_import_map_entry
            .as_ref()
            .and_then(|f| f(module_name)))
    }

    fn create_remote_entry(
        &self,
        import_name: &[u8],
        r#type: ImportMapType,
        version: &[u8],
        package_module_specifier: &[u8],
        is_entrypoint: bool,
        use_esm: bool,
    ) -> ImportMapEntry {
        ImportMapEntry::create_remote(
            import_name,
            r#type,
            Vec::new(),
            version,
            package_module_specifier,
            is_entrypoint,
        )
        .with_use_esm(use_esm)
    }

    fn convert_path_to_filesystem_path(
        &self,
        path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<u8>> {
        self.convert_path_to_filesystem_path
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), |f| f(path))
    }

    fn convert_filesystem_path_to_path(&self, _filesystem_path: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

/// A `createStub(RemotePackageStorage::class)`: nothing is downloaded,
/// saving does nothing and `getDownloadPath()` answers
/// `'/path/to/vendor/'.$packageModuleSpecifier.'.'.$type->value`
/// (an unconfigured stub would answer "").
#[derive(Default)]
pub struct StubPackageStorage;

impl php2rs_rustfony_asset_mapper::import_map::RemotePackageStore for StubPackageStorage {
    fn get_storage_dir(&self) -> Vec<u8> {
        Vec::new()
    }

    fn is_downloaded(&self, _entry: &ImportMapEntry) -> php2rs_rustfony_asset_mapper::Result<bool> {
        Ok(false)
    }

    fn is_extra_file_downloaded(
        &self,
        _entry: &ImportMapEntry,
        _extra_filename: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<bool> {
        Ok(false)
    }

    fn save(
        &self,
        _entry: &ImportMapEntry,
        _contents: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<()> {
        Ok(())
    }

    fn save_extra_file(
        &self,
        _entry: &ImportMapEntry,
        _extra_filename: &[u8],
        _contents: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<()> {
        Ok(())
    }

    fn get_download_path(
        &self,
        package_module_specifier: &[u8],
        import_map_type: ImportMapType,
    ) -> Vec<u8> {
        [
            b"/path/to/vendor/".as_slice(),
            package_module_specifier,
            b".",
            import_map_type.value().as_bytes(),
        ]
        .concat()
    }
}

/// A `createMock(LoggerInterface::class)` that records each message.
#[derive(Default)]
pub struct RecordingLogger(pub std::sync::Mutex<Vec<(psr_log::LogLevel, String)>>);

impl RecordingLogger {
    /// The recorded `(level, message)` pairs.
    pub fn records(&self) -> Vec<(psr_log::LogLevel, String)> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl psr_log::LoggerInterface for RecordingLogger {
    fn log(&self, level: psr_log::LogLevel, message: &str, _context: psr_log::Context) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((level, message.to_owned()));
    }
}

/// A public property of a recorded object (`null` when it has none).
pub fn prop(object: &Value, name: &str) -> Value {
    let Value::Object(object) = object else {
        panic!("not an object: {object:?}");
    };
    object
        .properties()
        .get(&php2rs_compatibility_tools::value::Key::from_bytes(
            name.as_bytes(),
        ))
        .cloned()
        .unwrap_or(Value::Null)
}

/// A recorded `ImportMapEntry`: remote when it has a version.
pub fn recorded_entry(object: &Value) -> ImportMapEntry {
    let r#type = ImportMapType::try_from_value(&bytes(&prop(&prop(object, "type"), "value")))
        .unwrap_or_else(|| panic!("no type: {object:?}"));
    let import_name = bytes(&prop(object, "importName"));
    let path = bytes(&prop(object, "path"));
    let entrypoint = prop(object, "isEntrypoint").is_truthy();
    match opt_bytes(&prop(object, "version")) {
        Some(version) => ImportMapEntry::create_remote(
            import_name,
            r#type,
            path,
            version,
            bytes(&prop(object, "packageModuleSpecifier")),
            entrypoint,
        )
        .with_use_esm(!matches!(prop(object, "useEsm"), Value::Bool(false))),
        None => ImportMapEntry::create_local(import_name, r#type, path, entrypoint),
    }
}

/// The values of a recorded array, in order.
pub fn array_values(array: &Value) -> Vec<Value> {
    match array {
        Value::Array(array) => array.values().cloned().collect(),
        other => panic!("not an array: {other:?}"),
    }
}

/// `$_SERVER` of a script that is not `bin/console`, started by the
/// Symfony CLI or not. The variables are the test thread's.
pub fn set_launcher(symfony_cli: bool) {
    use symfony_console::env::set_server;

    let file = format!("{}/main.rs", s(&tests_dir()));
    set_server("PHP_SELF", Some("tools/render-importmap.php"));
    set_server("SCRIPT_FILENAME", Some(&file));
    set_server(
        "SYMFONY_CLI_CONSOLE_COMMAND",
        symfony_cli.then_some(r#"["symfony","console"]"#),
    );
    set_server(
        "SYMFONY_CLI_CONSOLE_SCRIPT",
        symfony_cli.then_some(file.as_str()),
    );
}
