//! Port of ImportMap/ImportMapManagerTest.php.
//!
//! The config reader mock is [`MockConfigReader`] (it records the
//! entries written), the resolver mock is [`MockResolver`], the
//! downloader mock is [`MockDownloader`] and the asset mapper stub is an
//! [`FnAssetMapper`]. The writable root is a temporary directory per
//! test.
//!
//! Upstream: symfony/asset-mapper Tests/ImportMap/ImportMapManagerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_rustfony_asset_mapper::import_map::resolver::{
    DownloadedPackage, PackageResolverInterface, ProgressCallback, ResolvedImportMapPackage,
};
use php2rs_rustfony_asset_mapper::import_map::{
    ImportMapConfig, ImportMapEntries, ImportMapEntry, ImportMapManager, ImportMapType,
    PackageDownloader, PackageRequireOptions, PackageUpdateInfo, ParsedPackageName, UpdateChecker,
};
use php2rs_rustfony_asset_mapper::{Class, Error, MappedAsset, MappedAssetArgs};
use rstest::rstest;
use symfony_filesystem::Filesystem;

use crate::common::{FnAssetMapper, ScratchDir, TestResult, exists, s};

type ConvertPath = dyn Fn(&[u8]) -> php2rs_rustfony_asset_mapper::Result<Vec<u8>> + Send + Sync;
type ConvertFilesystemPath = dyn Fn(&[u8]) -> Option<Vec<u8>> + Send + Sync;

/// `createMock(ImportMapConfigReader::class)`: `getEntries()` answers
/// `entries`, `writeEntries()` records, `createRemoteEntry()` behaves
/// like normal with the path `/path/to/vendor/<specifier>.js`.
#[derive(Default)]
struct MockConfigReader {
    entries: ImportMapEntries,
    get_entries_calls: Mutex<usize>,
    written: Mutex<Vec<ImportMapEntries>>,
    convert_path_to_filesystem_path: Option<Box<ConvertPath>>,
    convert_filesystem_path_to_path: Option<Box<ConvertFilesystemPath>>,
}

impl MockConfigReader {
    fn written(&self) -> Vec<ImportMapEntries> {
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl ImportMapConfig for MockConfigReader {
    fn get_entries(&self) -> php2rs_rustfony_asset_mapper::Result<ImportMapEntries> {
        *self
            .get_entries_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner) += 1;
        Ok(self.entries.clone())
    }

    fn write_entries(&self, entries: ImportMapEntries) -> php2rs_rustfony_asset_mapper::Result<()> {
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(entries);
        Ok(())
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
        let path = [
            b"/path/to/vendor/".as_slice(),
            package_module_specifier,
            b".js",
        ]
        .concat();

        ImportMapEntry::create_remote(
            import_name,
            r#type,
            path,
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
        // an unconfigured mock method answers ''
        self.convert_path_to_filesystem_path
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), |f| f(path))
    }

    fn convert_filesystem_path_to_path(&self, filesystem_path: &[u8]) -> Option<Vec<u8>> {
        self.convert_filesystem_path_to_path
            .as_ref()
            .and_then(|f| f(filesystem_path))
    }
}

/// `createMock(PackageResolverInterface::class)`: `resolvePackages()`
/// answers `resolved` or fails, and records the packages.
#[derive(Default)]
struct MockResolver {
    resolved: Vec<ResolvedImportMapPackage>,
    /// The message of the `RuntimeException` it throws, if any.
    failure: Option<&'static str>,
    calls: Mutex<Vec<Vec<PackageRequireOptions>>>,
}

impl MockResolver {
    fn calls(&self) -> Vec<Vec<PackageRequireOptions>> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PackageResolverInterface for MockResolver {
    fn resolve_packages(
        &self,
        packages_to_require: &[PackageRequireOptions],
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<ResolvedImportMapPackage>> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(packages_to_require.to_vec());
        match self.failure {
            Some(message) => Err(Error::new(Class::Runtime, message)),
            None => Ok(self.resolved.clone()),
        }
    }

    fn download_packages(
        &self,
        _import_map_entries: &[(Vec<u8>, ImportMapEntry)],
        _progress_callback: Option<ProgressCallback<'_>>,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<(Vec<u8>, DownloadedPackage)>> {
        Ok(Vec::new())
    }
}

/// `createMock(RemotePackageDownloader::class)`: counts
/// `downloadPackages()` calls.
#[derive(Default)]
struct MockDownloader(Mutex<usize>);

impl MockDownloader {
    fn calls(&self) -> usize {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PackageDownloader for MockDownloader {
    fn download_packages(
        &self,
        _progress_callback: Option<ProgressCallback<'_>>,
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<Vec<u8>>> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Ok(Vec::new())
    }

    fn get_dependencies(
        &self,
        _import_name: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<Vec<u8>>> {
        Ok(Vec::new())
    }

    fn get_vendor_dir(&self) -> Vec<u8> {
        Vec::new()
    }
}

/// `createImportMapManager()` with these doubles.
fn create_import_map_manager(
    asset_mapper: FnAssetMapper,
    config_reader: &Arc<MockConfigReader>,
    package_resolver: &Arc<MockResolver>,
    remote_package_downloader: &Arc<MockDownloader>,
) -> ImportMapManager {
    ImportMapManager::new(
        Arc::new(asset_mapper),
        Arc::clone(config_reader) as _,
        Arc::clone(remote_package_downloader) as _,
        Arc::clone(package_resolver) as _,
    )
}

/// `resolvedPackage($packageName, $version, $type, $isEntrypoint)`.
fn resolved_package(
    package_name: &str,
    version: &str,
    is_entrypoint: bool,
) -> ResolvedImportMapPackage {
    ResolvedImportMapPackage::new(
        PackageRequireOptions::new(package_name, None, None, None, is_entrypoint),
        version,
        ImportMapType::Js,
    )
}

fn create_local_entry(import_name: &str, path: &str) -> ImportMapEntry {
    ImportMapEntry::create_local(import_name, ImportMapType::Js, path, false)
}

fn create_remote_entry(
    import_name: &str,
    version: &str,
    path: Option<&str>,
    is_entrypoint: bool,
) -> ImportMapEntry {
    ImportMapEntry::create_remote(
        import_name,
        ImportMapType::Js,
        path.unwrap_or("/vendor/any-path.js"),
        version,
        import_name,
        is_entrypoint,
    )
}

/// The one write: `expects($this->once())->method('writeEntries')`.
fn written_once(config_reader: &MockConfigReader) -> ImportMapEntries {
    let mut written = config_reader.written();
    assert_eq!(written.len(), 1, "writeEntries() is called once");
    written.remove(0)
}

fn version(
    entries: &ImportMapEntries,
    name: &str,
) -> php2rs_rustfony_asset_mapper::Result<Option<Vec<u8>>> {
    Ok(entries.get(name.as_bytes())?.version.clone())
}

/// An expected entry of `getRequirePackageTests()`: only the listed
/// fields are compared.
#[derive(Default)]
struct Expected {
    path: Option<&'static str>,
    version: Option<&'static str>,
}

/// A row of `getRequirePackageTests()`.
struct RequireCase {
    name: &'static str,
    packages: Vec<PackageRequireOptions>,
    expected_provider_package_argument_count: usize,
    resolved_packages: Vec<ResolvedImportMapPackage>,
    expected_import_map: Vec<(&'static str, Expected)>,
}

/// `getRequirePackageTests()`; `some_file` is the physical file one row
/// points to.
#[expect(clippy::too_many_lines, reason = "one data provider, as upstream's")]
fn get_require_package_tests(some_file: &[u8]) -> Vec<RequireCase> {
    vec![
        RequireCase {
            name: "require single lodash package",
            packages: vec![PackageRequireOptions::package("lodash")],
            expected_provider_package_argument_count: 1,
            resolved_packages: vec![resolved_package("lodash", "1.2.3", false)],
            expected_import_map: vec![(
                "lodash",
                Expected {
                    version: Some("1.2.3"),
                    ..Expected::default()
                },
            )],
        },
        RequireCase {
            name: "require two packages",
            packages: vec![
                PackageRequireOptions::package("lodash"),
                PackageRequireOptions::package("cowsay"),
            ],
            expected_provider_package_argument_count: 2,
            resolved_packages: vec![
                resolved_package("lodash", "1.2.3", false),
                resolved_package("cowsay", "4.5.6", false),
            ],
            expected_import_map: vec![
                (
                    "lodash",
                    Expected {
                        version: Some("1.2.3"),
                        ..Expected::default()
                    },
                ),
                (
                    "cowsay",
                    Expected {
                        version: Some("4.5.6"),
                        ..Expected::default()
                    },
                ),
            ],
        },
        RequireCase {
            name: "single_package_that_returns_as_two",
            packages: vec![PackageRequireOptions::package("lodash")],
            expected_provider_package_argument_count: 1,
            resolved_packages: vec![
                resolved_package("lodash", "1.2.3", false),
                resolved_package("lodash-dependency", "9.8.7", false),
            ],
            expected_import_map: vec![
                (
                    "lodash",
                    Expected {
                        version: Some("1.2.3"),
                        ..Expected::default()
                    },
                ),
                (
                    "lodash-dependency",
                    Expected {
                        version: Some("9.8.7"),
                        ..Expected::default()
                    },
                ),
            ],
        },
        RequireCase {
            name: "single_package_with_version_constraint",
            packages: vec![PackageRequireOptions::new(
                "lodash",
                Some(b"^1.2.3"),
                None,
                None,
                false,
            )],
            expected_provider_package_argument_count: 1,
            resolved_packages: vec![resolved_package("lodash", "1.2.7", false)],
            expected_import_map: vec![(
                "lodash",
                Expected {
                    version: Some("1.2.7"),
                    ..Expected::default()
                },
            )],
        },
        RequireCase {
            name: "single_package_with_a_path",
            packages: vec![PackageRequireOptions::new(
                "some/module",
                None,
                None,
                Some(some_file),
                false,
            )],
            expected_provider_package_argument_count: 0,
            resolved_packages: vec![],
            expected_import_map: // converted to relative path
            vec![(
                "some/module",
                Expected {
                    path: Some("./assets/some_file.js"),
                    ..Expected::default()
                },
            )],
        },
    ]
}

#[test]
fn testRequire() -> TestResult {
    let root = ScratchDir::new("importmap-manager-require");
    let some_file = root.path("/assets/some_file.js");

    for case in get_require_package_tests(&some_file) {
        run_require_case(case, &some_file)?;
    }
    Ok(())
}

fn run_require_case(case: RequireCase, some_file: &[u8]) -> TestResult {
    let RequireCase {
        name,
        packages,
        expected_provider_package_argument_count,
        resolved_packages,
        expected_import_map,
    } = case;
    // physical file we point to in one test
    Filesystem::new().dump_file(some_file, b"some file contents")?;

    let asset_mapper = FnAssetMapper::default().on_source_path(|source_path| {
        Ok(source_path.ends_with(b"some_file.js").then(|| {
            // physical file we point to in one test
            Arc::new(MappedAsset::with(
                "some_file.js",
                MappedAssetArgs {
                    source_path: Some(source_path.to_vec()),
                    ..MappedAssetArgs::default()
                },
            ))
        }))
    });
    let config_reader = Arc::new(MockConfigReader {
        convert_path_to_filesystem_path: Some(Box::new(|path| {
            if path.ends_with(b"some_file.js") {
                return Ok(b"/path/to/assets/some_file.js".to_vec());
            }
            Err(Error::new(
                php2rs_rustfony_asset_mapper::Class::PhpRuntime,
                format!("Unexpected path \"{}\"", s(path)),
            ))
        })),
        convert_filesystem_path_to_path: Some(Box::new(|path| {
            (path == b"/path/to/assets/some_file.js").then(|| b"./assets/some_file.js".to_vec())
        })),
        ..MockConfigReader::default()
    });
    let package_resolver = Arc::new(MockResolver {
        resolved: resolved_packages,
        ..MockResolver::default()
    });
    let downloader = Arc::new(MockDownloader::default());
    let manager =
        create_import_map_manager(asset_mapper, &config_reader, &package_resolver, &downloader);

    manager.require(packages)?;

    assert_eq!(
        *config_reader
            .get_entries_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
        1,
        "{name}"
    );
    let calls = package_resolver.calls();
    if expected_provider_package_argument_count == 0 {
        assert!(calls.is_empty(), "{name}");
    } else {
        assert_eq!(calls.len(), 1, "{name}");
        assert_eq!(
            calls[0].len(),
            expected_provider_package_argument_count,
            "{name}"
        );
    }

    // assert the $entries look as expected
    let entries = written_once(&config_reader);
    assert_eq!(entries.len(), expected_import_map.len(), "{name}");
    let names: Vec<String> = entries.iter().map(|e| s(&e.import_name)).collect();
    let expected_names: Vec<&str> = expected_import_map.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, expected_names, "{name}");
    for (import_name, expected) in &expected_import_map {
        let entry = entries.get(import_name.as_bytes())?;
        if let Some(path) = expected.path {
            assert_eq!(s(&entry.path), path, "{name}");
        }
        if let Some(version) = expected.version {
            assert!(entry.is_remote_package(), "{name}");
            assert_eq!(entry.version.as_deref(), Some(version.as_bytes()), "{name}");
        }
    }
    Ok(())
}

#[test]
fn testRemove() -> TestResult {
    let config_reader = Arc::new(MockConfigReader {
        entries: ImportMapEntries::new([
            create_remote_entry("lodash", "1.2.3", Some("/vendor/lodash.js"), false),
            create_remote_entry("cowsay", "4.5.6", Some("/vendor/cowsay.js"), false),
            create_remote_entry("chance", "7.8.9", Some("/vendor/chance.js"), false),
            create_local_entry("app", "./app.js"),
            create_local_entry("other", "./other.js"),
        ]),
        ..MockConfigReader::default()
    });
    let manager = create_import_map_manager(
        FnAssetMapper::default(),
        &config_reader,
        &Arc::new(MockResolver::default()),
        &Arc::new(MockDownloader::default()),
    );

    manager.remove(&[b"cowsay", b"app"])?;

    let entries = written_once(&config_reader);
    assert_eq!(entries.len(), 3);
    assert!(entries.has(b"lodash"));
    assert!(entries.has(b"chance"));
    assert!(entries.has(b"other"));
    Ok(())
}

#[test]
fn testUpdateAll() -> TestResult {
    let config_reader = Arc::new(MockConfigReader {
        entries: ImportMapEntries::new([
            create_remote_entry("lodash", "1.2.3", Some("/vendor/lodash.js"), false),
            create_remote_entry("bootstrap", "5.1.3", Some("/vendor/bootstrap.js"), false),
            create_local_entry("app", "app.js"),
        ]),
        ..MockConfigReader::default()
    });
    let package_resolver = Arc::new(MockResolver {
        resolved: vec![
            resolved_package("lodash", "1.2.9", false),
            resolved_package("bootstrap", "5.2.3", false),
        ],
        ..MockResolver::default()
    });
    let manager = create_import_map_manager(
        FnAssetMapper::default(),
        &config_reader,
        &package_resolver,
        &Arc::new(MockDownloader::default()),
    );

    manager.update(&[])?;

    let calls = package_resolver.calls();
    assert_eq!(calls.len(), 1);
    let packages = &calls[0];
    assert_eq!(packages.len(), 2);
    assert_eq!(packages[0].package_module_specifier, b"lodash");
    assert_eq!(packages[1].package_module_specifier, b"bootstrap");

    let entries = written_once(&config_reader);
    assert_eq!(entries.len(), 3);
    assert!(entries.has(b"lodash"));
    assert!(entries.has(b"bootstrap"));
    assert!(entries.has(b"app"));

    assert_eq!(
        version(&entries, "lodash")?.as_deref(),
        Some(b"1.2.9".as_slice())
    );
    assert_eq!(
        version(&entries, "bootstrap")?.as_deref(),
        Some(b"5.2.3".as_slice())
    );
    Ok(())
}

#[test]
fn testUpdateWithSpecificPackages() -> TestResult {
    let config_reader = Arc::new(MockConfigReader {
        entries: ImportMapEntries::new([
            create_remote_entry("lodash", "1.2.3", None, false),
            create_remote_entry("cowsay", "4.5.6", None, false),
            create_remote_entry("bootstrap", "5.1.3", None, false),
            create_local_entry("app", "app.js"),
        ]),
        ..MockConfigReader::default()
    });
    let package_resolver = Arc::new(MockResolver {
        resolved: vec![resolved_package("cowsay", "4.5.9", false)],
        ..MockResolver::default()
    });
    let remote_package_downloader = Arc::new(MockDownloader::default());
    let manager = create_import_map_manager(
        FnAssetMapper::default(),
        &config_reader,
        &package_resolver,
        &remote_package_downloader,
    );

    manager.update(&[b"cowsay"])?;

    assert_eq!(package_resolver.calls().len(), 1);
    assert_eq!(remote_package_downloader.calls(), 1);
    let entries = written_once(&config_reader);
    assert_eq!(entries.len(), 4);

    assert_eq!(
        version(&entries, "lodash")?.as_deref(),
        Some(b"1.2.3".as_slice())
    );
    assert_eq!(
        version(&entries, "cowsay")?.as_deref(),
        Some(b"4.5.9".as_slice())
    );
    Ok(())
}

#[test]
fn testParsePackageName() -> TestResult {
    // getPackageNameTests()
    for (name, package_name, package, version) in [
        ("simple", "lodash", "lodash", None),
        (
            "with_version_constraint",
            "lodash@^1.2.3",
            "lodash",
            Some("^1.2.3"),
        ),
        (
            "with_version_constraint_containing_spaces",
            "lodash@^1.2.3 || ^2.0",
            "lodash",
            Some("^1.2.3 || ^2.0"),
        ),
        (
            "namespaced_package_simple",
            "@hotwired/stimulus",
            "@hotwired/stimulus",
            None,
        ),
        (
            "namespaced_package_with_version_constraint",
            "@hotwired/stimulus@^1.2.3",
            "@hotwired/stimulus",
            Some("^1.2.3"),
        ),
        (
            "namespaced_package_with_version_constraint_containing_spaces",
            "@hotwired/turbo@^7.1.0 || ^8.0",
            "@hotwired/turbo",
            Some("^7.1.0 || ^8.0"),
        ),
        (
            "namespaced_package_with_version_constraint_without_spaces_around_operator",
            "@hotwired/turbo@^7.1.0||^8.0",
            "@hotwired/turbo",
            Some("^7.1.0||^8.0"),
        ),
    ] {
        let expected_return = ParsedPackageName {
            package: package.as_bytes().to_vec(),
            version: version.map(|v: &str| v.as_bytes().to_vec()),
            alias: None,
        };
        let parsed = ImportMapManager::parse_package_name(package_name.as_bytes())?;
        assert_eq!(parsed.as_ref(), Some(&expected_return), "{name}");

        let parsed_with_alias =
            ImportMapManager::parse_package_name(format!("{package_name}=some_alias").as_bytes())?;
        let expected_return_with_alias = ParsedPackageName {
            alias: Some(b"some_alias".to_vec()),
            ..expected_return
        };
        assert_eq!(
            parsed_with_alias,
            Some(expected_return_with_alias),
            "{name}: Asserting with alias"
        );
    }
    Ok(())
}

#[test]
fn testUpdatePreservesEntrypointStatus() -> TestResult {
    let config_reader = Arc::new(MockConfigReader {
        entries: ImportMapEntries::new([
            create_remote_entry("my_entrypoint", "1.0.0", None, true),
            create_remote_entry("standard_lib", "2.0.0", None, false),
        ]),
        ..MockConfigReader::default()
    });
    let package_resolver = Arc::new(MockResolver {
        resolved: vec![
            resolved_package("my_entrypoint", "1.0.1", true),
            resolved_package("standard_lib", "2.1.0", false),
        ],
        ..MockResolver::default()
    });
    let manager = create_import_map_manager(
        FnAssetMapper::default(),
        &config_reader,
        &package_resolver,
        &Arc::new(MockDownloader::default()),
    );

    manager.update(&[])?;

    assert_eq!(package_resolver.calls().len(), 1);
    let entries = written_once(&config_reader);
    assert!(
        entries.get(b"my_entrypoint")?.is_entrypoint,
        "Entrypoint status lost!"
    );
    assert!(!entries.get(b"standard_lib")?.is_entrypoint);
    Ok(())
}

/// `new MappedAsset(basename($path), $path)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the stub callbacks answer an Option"
)]
fn asset_at(path: &[u8]) -> Option<Arc<MappedAsset>> {
    Some(Arc::new(MappedAsset::with(
        s(php2rs_compatibility_tools::value::path::basename(path)),
        MappedAssetArgs {
            source_path: Some(path.to_vec()),
            ..MappedAssetArgs::default()
        },
    )))
}

/// `writeFile($path, $contents)`.
fn write_file(root: &ScratchDir, path: &str) -> TestResult {
    Filesystem::new().dump_file(&root.path(path), b"contents")?;
    Ok(())
}

/// A manager that reads these entries.
fn manager_of(
    asset_mapper: FnAssetMapper,
    entries: Vec<ImportMapEntry>,
    package_resolver: MockResolver,
) -> (ImportMapManager, Arc<MockConfigReader>) {
    let config_reader = Arc::new(MockConfigReader {
        entries: ImportMapEntries::new(entries),
        convert_path_to_filesystem_path: Some(Box::new(|path| Ok(path.to_vec()))),
        ..MockConfigReader::default()
    });
    let manager = create_import_map_manager(
        asset_mapper,
        &config_reader,
        &Arc::new(package_resolver),
        &Arc::new(MockDownloader::default()),
    );
    (manager, config_reader)
}

fn vendor_entry(root: &ScratchDir, import_name: &str, file: &str) -> ImportMapEntry {
    let path = s(&root.path(&format!("/assets/vendor/{file}")));
    create_remote_entry(import_name, "1.2.3", Some(&path), false)
}

#[test]
fn testRemoveLocalEntryAndTheEntryItImports() -> TestResult {
    let asset_mapper = FnAssetMapper::default().on_get_asset(|path| {
        if path == b"./app.js" {
            // the removed entry that app.js imports
            return Err(Error::new(
                Class::Runtime,
                "Unable to find asset \"sortable/sortable.min.css\" imported from \"app.js\".",
            ));
        }
        Ok(asset_at(path))
    });
    let css = "sortable/sortable.min.css";
    let entries = vec![
        create_local_entry("app", "./app.js"),
        create_remote_entry(css, "1.0.0", Some("/vendor/sortable.min.css"), false),
    ];
    let (manager, config_reader) = manager_of(asset_mapper, entries, MockResolver::default());

    manager.remove(&[b"app", css.as_bytes()])?;

    assert_eq!(0, written_once(&config_reader).len());
    Ok(())
}

#[rstest]
#[case::unknown_package("cowsay")]
#[case::package_listed_twice("lodash")]
fn testRemoveKeepsDownloadedFilesWhenAPackageIsNotFound(
    #[case] not_found_package: &str,
) -> TestResult {
    let root = ScratchDir::new("manager-remove-not-found");
    write_file(&root, "/assets/vendor/lodash.js")?;
    let (manager, config_reader) = manager_of(
        FnAssetMapper::default().on_get_asset(|path| Ok(asset_at(path))),
        vec![vendor_entry(&root, "lodash", "lodash.js")],
        MockResolver::default(),
    );

    let error = manager
        .remove(&[b"lodash", not_found_package.as_bytes()])
        .expect_err("An exception should have been thrown.");

    assert_eq!(Class::InvalidArgument, error.class());
    assert_eq!(
        format!(
            "Package \"{not_found_package}\" listed for removal was not found in \"importmap.php\"."
        ),
        error.message_lossy()
    );
    assert_eq!(0, config_reader.written().len());
    assert!(exists(&root.path("/assets/vendor/lodash.js")));
    Ok(())
}

#[test]
fn testRemoveOnlyDeletesDownloadedFiles() -> TestResult {
    let root = ScratchDir::new("manager-remove-local");
    let loader = "/vendor/symfony/stimulus-bundle/assets/dist/loader.js";
    for file in ["/assets/app.js", loader, "/assets/vendor/lodash.js"] {
        write_file(&root, file)?;
    }
    let bundle = "@symfony/stimulus-bundle";
    let (manager, config_reader) = manager_of(
        FnAssetMapper::default().on_source_path(|path| Ok(asset_at(path))),
        vec![
            create_local_entry("app", &s(&root.path("/assets/app.js"))),
            create_local_entry(bundle, &s(&root.path(loader))),
            vendor_entry(&root, "lodash", "lodash.js"),
        ],
        MockResolver::default(),
    );

    manager.remove(&[b"app", bundle.as_bytes(), b"lodash"])?;

    assert_eq!(1, config_reader.written().len());
    assert!(exists(&root.path("/assets/app.js")));
    assert!(exists(&root.path(loader)));
    assert!(!exists(&root.path("/assets/vendor/lodash.js")));
    Ok(())
}

#[test]
fn testUpdateKeepsDownloadedFilesWhenResolvingFails() -> TestResult {
    let root = ScratchDir::new("manager-update-fails");
    write_file(&root, "/assets/vendor/lodash.js")?;
    write_file(&root, "/assets/vendor/bootstrap.css")?;
    let message = "Error 404 requiring packages from jsDelivr for \"bootstrap/bootstrap.css\".";
    let (manager, config_reader) = manager_of(
        FnAssetMapper::default().on_get_asset(|path| Ok(asset_at(path))),
        vec![
            vendor_entry(&root, "lodash", "lodash.js"),
            vendor_entry(&root, "bootstrap/bootstrap.css", "bootstrap.css"),
        ],
        MockResolver {
            failure: Some(message),
            ..MockResolver::default()
        },
    );

    let error = manager
        .update(&[])
        .expect_err("An exception should have been thrown.");

    assert_eq!(Class::Runtime, error.class());
    assert_eq!(message, error.message_lossy());
    assert_eq!(0, config_reader.written().len());
    assert!(exists(&root.path("/assets/vendor/lodash.js")));
    assert!(exists(&root.path("/assets/vendor/bootstrap.css")));
    Ok(())
}

/// `createMock(ImportMapUpdateChecker::class)`.
struct MockUpdateChecker {
    minimum_release_age: i64,
    update: PackageUpdateInfo,
    calls: Mutex<usize>,
}

impl UpdateChecker for MockUpdateChecker {
    fn get_minimum_release_age(&self) -> i64 {
        self.minimum_release_age
    }

    fn get_available_updates(
        &self,
        _packages: &[&[u8]],
    ) -> php2rs_rustfony_asset_mapper::Result<Vec<(Vec<u8>, PackageUpdateInfo)>> {
        *self.calls.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Ok(vec![(b"bootstrap".to_vec(), self.update.clone())])
    }
}

const MINIMUM_RELEASE_AGE: i64 = 604_800;

/// `$manager->update()` of bootstrap in the version `current`: the checker
/// offers `offered`, the resolver gives `resolved`. Answers the version
/// constraint that the resolver gets.
fn update_with_checker(
    minimum_release_age: i64,
    current: &str,
    (offered, update_type): (&str, &str),
    resolved: &str,
    expected_checks: usize,
) -> Result<Option<Vec<u8>>, Box<dyn std::error::Error + Send + Sync>> {
    let config_reader = Arc::new(MockConfigReader {
        entries: ImportMapEntries::new([create_remote_entry("bootstrap", current, None, false)]),
        ..MockConfigReader::default()
    });
    let package_resolver = Arc::new(MockResolver {
        resolved: vec![resolved_package("bootstrap", resolved, false)],
        ..MockResolver::default()
    });
    let downloader = Arc::new(MockDownloader::default());
    let update_checker = Arc::new(MockUpdateChecker {
        minimum_release_age,
        update: PackageUpdateInfo::new(
            "bootstrap",
            current,
            Some(offered.as_bytes()),
            Some(update_type.as_bytes()),
        ),
        calls: Mutex::new(0),
    });
    let manager = create_import_map_manager(
        FnAssetMapper::default(),
        &config_reader,
        &package_resolver,
        &downloader,
    )
    .with_update_checker(Some(Arc::clone(&update_checker) as _));

    manager.update(&[])?;

    assert_eq!(
        expected_checks,
        *update_checker
            .calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    );
    assert_eq!(1, downloader.calls());
    assert_eq!(1, config_reader.written().len());
    let calls = package_resolver.calls();
    assert_eq!(1, calls.len());
    assert_eq!(1, calls[0].len());
    Ok(calls[0][0].version_constraint.clone())
}

#[test]
fn testUpdateUsesAvailableUpdateVersion() -> TestResult {
    let constraint =
        update_with_checker(MINIMUM_RELEASE_AGE, "5.3.1", ("5.3.2", "patch"), "5.3.2", 1)?;
    assert_eq!(Some(b"5.3.2".to_vec()), constraint);
    Ok(())
}

#[test]
fn testUpdateKeepsCurrentVersionWhenMinimumReleaseAgeOnlyOffersADowngrade() -> TestResult {
    // The eligible version is older than the current one: keep the current
    // version instead of downgrading (or jumping to the latest via null).
    let constraint = update_with_checker(
        MINIMUM_RELEASE_AGE,
        "5.3.8",
        ("5.3.7", "downgrade"),
        "5.3.8",
        1,
    )?;
    assert_eq!(Some(b"5.3.8".to_vec()), constraint);
    Ok(())
}

#[test]
fn testUpdateDoesNotConsultCheckerWhenMinimumReleaseAgeDisabled() -> TestResult {
    // Feature off: fall back to the previous behavior (let the resolver pick the latest).
    let constraint = update_with_checker(0, "5.3.1", ("5.3.2", "patch"), "5.3.9", 0)?;
    assert_eq!(None, constraint);
    Ok(())
}

#[test]
fn testUpdatePreservesUseEsm() -> TestResult {
    let config_reader = Arc::new(MockConfigReader {
        entries: ImportMapEntries::new([
            create_remote_entry("esm_lib", "1.0.0", None, false),
            create_remote_entry("raw_lib", "2.0.0", None, false).with_use_esm(false),
        ]),
        ..MockConfigReader::default()
    });
    let package_resolver = Arc::new(MockResolver {
        resolved: vec![
            resolved_package("esm_lib", "1.0.1", false),
            ResolvedImportMapPackage::new(
                PackageRequireOptions::package("raw_lib").with_use_esm(false),
                "2.1.0",
                ImportMapType::Js,
            ),
        ],
        ..MockResolver::default()
    });
    let manager = create_import_map_manager(
        FnAssetMapper::default(),
        &config_reader,
        &package_resolver,
        &Arc::default(),
    );

    manager.update(&[])?;

    let calls = package_resolver.calls();
    assert_eq!(1, calls.len());
    let use_esm: Vec<(String, bool)> = calls[0]
        .iter()
        .map(|package| (s(&package.import_name), package.use_esm))
        .collect();
    assert_eq!(
        vec![("esm_lib".to_owned(), true), ("raw_lib".to_owned(), false)],
        use_esm,
        "useEsm=false lost when rebuilding options for importmap:update"
    );
    let entries = written_once(&config_reader);
    assert!(entries.get(b"esm_lib")?.use_esm);
    assert!(
        !entries.get(b"raw_lib")?.use_esm,
        "useEsm=false lost when re-creating the entry during importmap:update"
    );
    Ok(())
}
