//! The run-time constructors of the services that `asset_mapper.php`
//! defines: the asset mapper, its repository, factories, compilers and
//! compressors, the importmap services, the dev-server subscriber and the
//! commands.
//!
//! A service is a [`ServiceObject`] of the Rust type or trait that the
//! other services take. A program gives its own classes with it too: a
//! compiler of the tag `asset_mapper.compiler` is
//! `ServiceObject::<dyn AssetCompilerInterface>::value(...)`.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_asset::service_object::{PACKAGE_INTERFACE, PackageObject, PackagesObject};
use symfony_cache::dependency_injection::pool_of;
use symfony_clock::object::clock_of;
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_console::exception::Result as ConsoleResult;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::bundle_support::service::add_interfaces;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, declare_subscriber, dispatcher_of,
};
use symfony_http_client::HttpClientInterface;
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject,
};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::profiler::services::ProfilerObject;

use crate::asset_mapper_dev_server_subscriber::{AssetMapperDevServerSubscriber, CacheMapCache};
use crate::command::{
    AssetMapperCompileCommand, CompressAssetsCommand, DebugAssetMapperCommand,
    ImportMapAuditCommand, ImportMapInstallCommand, ImportMapOutdatedCommand,
    ImportMapRemoveCommand, ImportMapRequireCommand, ImportMapUpdateCommand,
};
use crate::compiler::{
    AssetCompilerInterface, CssAssetUrlCompiler, JavaScriptImportPathCompiler, MissingImportMode,
    SourceMappingUrlsCompiler,
};
use crate::compressor::{
    BrotliCompressor, ChainCompressor, CompressorInterface, GzipCompressor, ZstandardCompressor,
};
use crate::factory::{CachedMappedAssetFactory, MappedAssetFactory, MappedAssetFactoryInterface};
use crate::import_map::resolver::{JsDelivrEsmResolver, PackageResolverInterface};
use crate::import_map::{
    ENTRIES_ALL, ImportMapAuditor, ImportMapConfig, ImportMapConfigReader, ImportMapGenerator,
    ImportMapManager, ImportMapRenderer, ImportMapUpdateChecker, ImportMapVersionChecker,
    PackageDownloader, RemotePackageDownloader, RemotePackageStorage, RemotePackageStore,
    UpdateChecker, VersionChecker,
};
use crate::path::{
    LocalPublicAssetsFilesystem, PublicAssetsFilesystemInterface, PublicAssetsPathResolver,
    PublicAssetsPathResolverInterface,
};
use crate::service_object::{IMPORT_MAP_RENDERER, ServiceObject};
use crate::{
    AssetMapper, AssetMapperCompiler, AssetMapperInterface, AssetMapperRepository,
    CompiledAssetMapperConfig, CompiledAssetMapperConfigReader, Error as AssetMapperError,
    MapperAwareAssetPackage, RepositoryOptions, Result as AssetMapperResult,
};

/// A name of the `Symfony\Component\AssetMapper` namespace.
macro_rules! asset_mapper {
    ($name:literal) => {
        concat!("Symfony\\Component\\AssetMapper\\", $name)
    };
}

/// `AssetMapperInterface::class`.
const ASSET_MAPPER_INTERFACE: &str = asset_mapper!("AssetMapperInterface");
/// `AssetCompilerInterface::class`.
pub(crate) const ASSET_COMPILER_INTERFACE: &str = asset_mapper!("Compiler\\AssetCompilerInterface");
/// `CompressorInterface::class`.
const COMPRESSOR_INTERFACE: &str = asset_mapper!("Compressor\\CompressorInterface");
/// `MappedAssetFactoryInterface::class`.
const MAPPED_ASSET_FACTORY_INTERFACE: &str = asset_mapper!("Factory\\MappedAssetFactoryInterface");
/// `PublicAssetsPathResolverInterface::class`.
const PUBLIC_ASSETS_PATH_RESOLVER_INTERFACE: &str =
    asset_mapper!("Path\\PublicAssetsPathResolverInterface");
/// `PublicAssetsFilesystemInterface::class`.
const PUBLIC_ASSETS_FILESYSTEM_INTERFACE: &str =
    asset_mapper!("Path\\PublicAssetsFilesystemInterface");
/// `PackageResolverInterface::class`.
const PACKAGE_RESOLVER_INTERFACE: &str =
    asset_mapper!("ImportMap\\Resolver\\PackageResolverInterface");
const ASSET_MAPPER_REPOSITORY: &str = asset_mapper!("AssetMapperRepository");
const ASSET_MAPPER_COMPILER: &str = asset_mapper!("AssetMapperCompiler");
const COMPILED_CONFIG_READER: &str = asset_mapper!("CompiledAssetMapperConfigReader");
const IMPORT_MAP_CONFIG_READER: &str = asset_mapper!("ImportMap\\ImportMapConfigReader");
const IMPORT_MAP_GENERATOR: &str = asset_mapper!("ImportMap\\ImportMapGenerator");
const IMPORT_MAP_MANAGER: &str = asset_mapper!("ImportMap\\ImportMapManager");
const IMPORT_MAP_AUDITOR: &str = asset_mapper!("ImportMap\\ImportMapAuditor");
const IMPORT_MAP_UPDATE_CHECKER: &str = asset_mapper!("ImportMap\\ImportMapUpdateChecker");
const IMPORT_MAP_VERSION_CHECKER: &str = asset_mapper!("ImportMap\\ImportMapVersionChecker");
const REMOTE_PACKAGE_STORAGE: &str = asset_mapper!("ImportMap\\RemotePackageStorage");
const REMOTE_PACKAGE_DOWNLOADER: &str = asset_mapper!("ImportMap\\RemotePackageDownloader");

/// The arguments of the constructor of `class`.
struct Arguments<'a> {
    class: &'a str,
    given: &'a PhpArray,
}

impl Arguments<'_> {
    /// The argument at `position`, or named `name`; `null` when not given.
    fn get(&self, position: i64, name: &str) -> Value {
        self.given
            .get(&Key::Int(position))
            .or_else(|| self.given.get(&Key::from(name)))
            .cloned()
            .unwrap_or_default()
    }

    fn bytes(&self, position: i64, name: &str) -> Vec<u8> {
        bytes(&self.get(position, name))
    }

    /// A constructor argument of the wrong type, as PHP's `TypeError`.
    fn type_error(&self, position: i64, name: &str, ty: &str, given: &Value) -> Error {
        Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{}::__construct(): Argument #{} (${name}) must be of type {ty}, {} given",
                self.class,
                position + 1,
                given.debug_type()
            ),
        )
    }

    /// An argument that `read` reads, of the PHP type `ty`.
    fn read<T>(
        &self,
        position: i64,
        name: &str,
        ty: &str,
        read: impl FnOnce(&Value) -> Option<T>,
    ) -> Result<T> {
        let value = self.get(position, name);
        read(&value).ok_or_else(|| self.type_error(position, name, ty, &value))
    }

    /// The same for the type `?ty`.
    fn read_optional<T>(
        &self,
        position: i64,
        name: &str,
        ty: &str,
        read: impl FnOnce(&Value) -> Option<T>,
    ) -> Result<Option<T>> {
        if self.get(position, name).is_null() {
            return Ok(None);
        }
        self.read(position, name, &format!("?{ty}"), read).map(Some)
    }

    /// An asset mapper service.
    fn service<T: ?Sized + Send + Sync + 'static>(
        &self,
        position: i64,
        name: &str,
        ty: &str,
    ) -> Result<Arc<T>> {
        self.read(position, name, ty, ServiceObject::<T>::of)
    }

    fn asset_mapper(&self, position: i64) -> Result<Arc<dyn AssetMapperInterface>> {
        self.service(position, "assetMapper", ASSET_MAPPER_INTERFACE)
    }

    fn import_map_config(&self, position: i64) -> Result<Arc<dyn ImportMapConfig>> {
        self.service(position, "importMapConfigReader", IMPORT_MAP_CONFIG_READER)
    }

    fn http_client(&self, position: i64) -> Result<Option<Arc<dyn HttpClientInterface>>> {
        let client = self.read_optional(
            position,
            "httpClient",
            HTTP_CLIENT_INTERFACE,
            HttpClientObject::of,
        )?;
        Ok(client.map(|client| Arc::new(client) as Arc<dyn HttpClientInterface>))
    }

    fn logger(&self, position: i64) -> Result<Option<Arc<dyn psr_log::LoggerInterface>>> {
        self.read_optional(position, "logger", "Psr\\Log\\LoggerInterface", logger_of)
    }

    /// `$missingImportMode`.
    fn missing_import_mode(&self, position: i64) -> Result<MissingImportMode> {
        let given = self.get(position, "missingImportMode");
        if given.is_null() {
            return Ok(MissingImportMode::default());
        }
        let name = String::from_utf8_lossy(&bytes(&given)).into_owned();
        MissingImportMode::from_name(&name).ok_or_else(|| {
            Error::invalid_argument(format!(
                "{}: the missing import mode \"{name}\" does not exist.",
                self.class
            ))
        })
    }
}

/// `(string) $value`.
fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// The `string => string` pairs of an array argument.
fn pairs(value: &Value) -> Vec<(Vec<u8>, Vec<u8>)> {
    value.as_array().map_or_default(|array| {
        array
            .iter()
            .map(|(key, value)| (key.bytes().to_vec(), bytes(value)))
            .collect()
    })
}

/// The strings of an array argument.
fn list(value: &Value) -> Vec<Vec<u8>> {
    value
        .as_array()
        .map_or_default(|array| array.values().map(bytes).collect())
}

/// The values of an iterable argument.
fn iterable(value: &Value) -> Result<Vec<Value>> {
    if let Some(generator) = downcast::<RewindableGenerator>(value) {
        return generator
            .get_iterator()
            .map(|entry| entry.map(|(_, value)| value))
            .collect();
    }
    Ok(value
        .as_array()
        .map_or_default(|array| array.values().cloned().collect()))
}

/// An error of symfony/asset-mapper, as the container throws it.
fn container_error(error: &AssetMapperError) -> Error {
    Error::new(
        ErrorKind::Other(error.class().name().to_owned()),
        error.message_lossy(),
    )
}

/// Declares the constructor of `class` to `registry`.
fn add(
    registry: &mut ClassRegistry,
    class: &'static str,
    constructor: impl Fn(&Arguments<'_>) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(move |given: &PhpArray| constructor(&Arguments { class, given }));
    registry.add_implementation(metadata);
}

/// `new AssetMapperCompiler($assetCompilers, $assetMapperFactory)`: both
/// are read when an asset is compiled first. The factory is a service
/// closure, and a compiler may need the asset mapper.
fn compiler(arguments: &Arguments<'_>) -> Result<Value> {
    let compilers = arguments.get(0, "assetCompilers");
    let factory = arguments.read(1, "assetMapperFactory", Closure::CLASS, |value| {
        Closure::from_value(value).cloned()
    })?;
    Ok(ServiceObject::value(
        ASSET_MAPPER_COMPILER,
        None,
        Arc::new(AssetMapperCompiler::with_iterator(
            Box::new(move || {
                let compilers = iterable(&compilers).map_err(|e| thrown(e.message()))?;
                let compilers = compilers.iter().map(asset_compiler);
                compilers.collect()
            }),
            Box::new(move || {
                let service = factory.invoke(&[]).map_err(|e| thrown(e.message()))?;
                ServiceObject::<dyn AssetMapperInterface>::of(&service).ok_or_else(|| {
                    thrown(format!(
                        "{} is not an {ASSET_MAPPER_INTERFACE}",
                        service.debug_type()
                    ))
                })
            }),
        )),
    ))
}

fn asset_compiler(value: &Value) -> AssetMapperResult<Arc<dyn AssetCompilerInterface>> {
    ServiceObject::<dyn AssetCompilerInterface>::of(value).ok_or_else(|| {
        thrown(format!(
            "{} is not an {ASSET_COMPILER_INTERFACE}",
            value.debug_type()
        ))
    })
}

/// What the container throws, as an error of this package.
fn thrown(message: impl Into<String>) -> AssetMapperError {
    AssetMapperError::new(crate::Class::PhpRuntime, message.into())
}

/// The asset mapper, its repository, factories and paths.
fn register_mapper(registry: &mut ClassRegistry) {
    add(registry, asset_mapper!("AssetMapper"), |arguments| {
        let mapper: Arc<dyn AssetMapperInterface> = Arc::new(AssetMapper::new(
            arguments.service(0, "mapperRepository", ASSET_MAPPER_REPOSITORY)?,
            arguments.service(1, "mappedAssetFactory", MAPPED_ASSET_FACTORY_INTERFACE)?,
            arguments.service(2, "compiledConfigReader", COMPILED_CONFIG_READER)?,
        ));
        Ok(ServiceObject::value(
            arguments.class,
            Some(ASSET_MAPPER_INTERFACE),
            mapper,
        ))
    });
    add(registry, ASSET_MAPPER_REPOSITORY, |arguments| {
        let defaults = RepositoryOptions::default();
        let flag = |position, name: &str, default: bool| match arguments.get(position, name) {
            Value::Null => default,
            given => given.is_truthy(),
        };
        let repository = AssetMapperRepository::with_options(
            pairs(&arguments.get(0, "paths")),
            arguments.bytes(1, "projectRootDir"),
            RepositoryOptions {
                excluded_path_patterns: list(&arguments.get(2, "excludedPathPatterns")),
                exclude_dot_files: flag(3, "excludeDotFiles", defaults.exclude_dot_files),
                debug: flag(4, "debug", defaults.debug),
            },
        );
        Ok(ServiceObject::value(
            arguments.class,
            None,
            Arc::new(repository),
        ))
    });
    add(
        registry,
        asset_mapper!("Factory\\MappedAssetFactory"),
        |arguments| {
            let factory = Arc::new(MappedAssetFactory::new(
                arguments.service(
                    0,
                    "assetsPathResolver",
                    PUBLIC_ASSETS_PATH_RESOLVER_INTERFACE,
                )?,
                arguments.service(1, "compiler", ASSET_MAPPER_COMPILER)?,
                arguments.bytes(2, "vendorDir"),
            ));
            Ok(factory_value(arguments.class, factory))
        },
    );
    add(
        registry,
        asset_mapper!("Factory\\CachedMappedAssetFactory"),
        |arguments| {
            let factory = Arc::new(CachedMappedAssetFactory::new(
                arguments.service(0, "innerFactory", MAPPED_ASSET_FACTORY_INTERFACE)?,
                arguments.bytes(1, "cacheDir"),
                arguments.get(2, "debug").is_truthy(),
            ));
            Ok(factory_value(arguments.class, factory))
        },
    );
}

/// The public paths and the compiled configuration.
fn register_paths(registry: &mut ClassRegistry) {
    add(
        registry,
        asset_mapper!("Path\\PublicAssetsPathResolver"),
        |arguments| {
            let resolver: Arc<dyn PublicAssetsPathResolverInterface> =
                Arc::new(match arguments.get(0, "publicPrefix") {
                    Value::Null => PublicAssetsPathResolver::default(),
                    prefix => PublicAssetsPathResolver::new(&bytes(&prefix)),
                });
            Ok(ServiceObject::value(
                arguments.class,
                Some(PUBLIC_ASSETS_PATH_RESOLVER_INTERFACE),
                resolver,
            ))
        },
    );
    add(
        registry,
        asset_mapper!("Path\\LocalPublicAssetsFilesystem"),
        |arguments| {
            let compressor = arguments.read_optional(
                1,
                "compressor",
                COMPRESSOR_INTERFACE,
                ServiceObject::<dyn CompressorInterface>::of,
            )?;
            let filesystem: Arc<dyn PublicAssetsFilesystemInterface> =
                Arc::new(LocalPublicAssetsFilesystem::with_compressor(
                    arguments.bytes(0, "publicDir"),
                    compressor,
                    list(&arguments.get(2, "extensionsToCompress")),
                ));
            Ok(ServiceObject::value(
                arguments.class,
                Some(PUBLIC_ASSETS_FILESYSTEM_INTERFACE),
                filesystem,
            ))
        },
    );
    add(registry, COMPILED_CONFIG_READER, |arguments| {
        let reader: Arc<dyn CompiledAssetMapperConfig> = Arc::new(
            CompiledAssetMapperConfigReader::new(arguments.bytes(0, "directory"))
                .with_debug(arguments.get(1, "debug").is_truthy())
                .with_cache(
                    arguments
                        .read_optional(2, "cache", "Psr\\Cache\\CacheItemPoolInterface", pool_of)?
                        .map(|pool| -> CacheMapCache { pool }),
                ),
        );
        Ok(ServiceObject::value(arguments.class, None, reader))
    });
}

/// A mapped asset factory, with its `reset()`.
fn factory_value(class: &str, factory: Arc<dyn MappedAssetFactoryInterface>) -> Value {
    let resettable = Arc::clone(&factory);
    ServiceObject::resettable(
        class,
        Some(MAPPED_ASSET_FACTORY_INTERFACE),
        factory,
        move || resettable.reset(),
    )
}

/// The services of the web server side: the asset package and the
/// dev-server subscriber.
fn register_http(registry: &mut ClassRegistry) {
    const PACKAGE: &str = asset_mapper!("MapperAwareAssetPackage");
    add(registry, PACKAGE, |arguments| {
        let optional = |position, name: &str| match arguments.get(position, name) {
            Value::Null => None,
            given => Some(bytes(&given)),
        };
        let package = MapperAwareAssetPackage::new(
            arguments.read(0, "innerPackage", PACKAGE_INTERFACE, PackageObject::of)?,
            arguments.asset_mapper(1)?,
            arguments.read_optional(
                2,
                "requestStack",
                symfony_http_foundation::request_stack_object::CLASS,
                RequestStackObject::stack,
            )?,
            optional(3, "devServerPublicPrefix").as_deref(),
            arguments.read_optional(
                4,
                "innerPackageWithoutVersion",
                PACKAGE_INTERFACE,
                PackageObject::of,
            )?,
            optional(5, "publicPrefix").as_deref(),
        );
        Ok(PackageObject::value(PACKAGE, Arc::new(package)))
    });
    add(
        registry,
        asset_mapper!("AssetMapperDevServerSubscriber"),
        |arguments| {
            let prefix = match arguments.get(1, "publicPrefix") {
                Value::Null => None,
                given => Some(bytes(&given)),
            };
            let cache = arguments
                .read_optional(
                    3,
                    "cacheMapCache",
                    "Psr\\Cache\\CacheItemPoolInterface",
                    pool_of,
                )?
                .map(|pool| -> CacheMapCache { pool });
            let subscriber = AssetMapperDevServerSubscriber::new(
                arguments.asset_mapper(0)?,
                prefix.as_deref(),
                &pairs(&arguments.get(2, "extensionsMap")),
                cache,
            )
            .with_profiler(arguments.read_optional(
                4,
                "profiler",
                "Symfony\\Component\\HttpKernel\\Profiler\\Profiler",
                ProfilerObject::of,
            )?);
            Ok(CallableObject::subscriber(Arc::new(subscriber)).into_value())
        },
    );
    declare_subscriber(
        registry,
        asset_mapper!("AssetMapperDevServerSubscriber"),
        AssetMapperDevServerSubscriber::get_subscribed_events(),
    );
}

/// The compilers.
fn register_compilers(registry: &mut ClassRegistry) {
    fn value(class: &str, compiler: Arc<dyn AssetCompilerInterface>) -> Value {
        ServiceObject::value(class, Some(ASSET_COMPILER_INTERFACE), compiler)
    }

    add(registry, ASSET_MAPPER_COMPILER, compiler);
    add(
        registry,
        asset_mapper!("Compiler\\CssAssetUrlCompiler"),
        |arguments| {
            Ok(value(
                arguments.class,
                Arc::new(CssAssetUrlCompiler::new(
                    arguments.missing_import_mode(0)?,
                    arguments.logger(1)?,
                )),
            ))
        },
    );
    add(
        registry,
        asset_mapper!("Compiler\\SourceMappingUrlsCompiler"),
        |arguments| {
            Ok(value(
                arguments.class,
                Arc::new(SourceMappingUrlsCompiler::new()),
            ))
        },
    );
    add(
        registry,
        asset_mapper!("Compiler\\JavaScriptImportPathCompiler"),
        |arguments| {
            Ok(value(
                arguments.class,
                Arc::new(JavaScriptImportPathCompiler::new(
                    arguments.import_map_config(0)?,
                    arguments.missing_import_mode(1)?,
                    arguments.logger(2)?,
                )),
            ))
        },
    );

    // `?string $executable = null`: `asset_mapper.php` gives none.
}

/// The compressors.
fn register_compressors(registry: &mut ClassRegistry) {
    fn compressor(class: &str, compressor: Arc<dyn CompressorInterface>) -> Value {
        ServiceObject::value(class, Some(COMPRESSOR_INTERFACE), compressor)
    }

    add(
        registry,
        asset_mapper!("Compressor\\BrotliCompressor"),
        |arguments| {
            Ok(compressor(
                arguments.class,
                Arc::new(BrotliCompressor::default()),
            ))
        },
    );
    add(
        registry,
        asset_mapper!("Compressor\\ZstandardCompressor"),
        |arguments| {
            Ok(compressor(
                arguments.class,
                Arc::new(ZstandardCompressor::default()),
            ))
        },
    );
    add(
        registry,
        asset_mapper!("Compressor\\GzipCompressor"),
        |arguments| {
            Ok(compressor(
                arguments.class,
                Arc::new(GzipCompressor::default()),
            ))
        },
    );
    add(
        registry,
        asset_mapper!("Compressor\\ChainCompressor"),
        |arguments| {
            let given = arguments.get(0, "compressors");
            let compressors = if given.is_null() {
                None
            } else {
                Some(
                    iterable(&given)?
                        .iter()
                        .map(|value| {
                            ServiceObject::<dyn CompressorInterface>::of(value).ok_or_else(|| {
                                Error::new(
                                    ErrorKind::Other("Error".to_owned()),
                                    format!(
                                        "{} is not a {COMPRESSOR_INTERFACE}",
                                        value.debug_type()
                                    ),
                                )
                            })
                        })
                        .collect::<Result<Vec<_>>>()?,
                )
            };
            Ok(compressor(
                arguments.class,
                Arc::new(ChainCompressor::new(compressors, arguments.logger(1)?)),
            ))
        },
    );
}

/// The services of the remote packages.
fn register_remote_packages(registry: &mut ClassRegistry) {
    add(registry, REMOTE_PACKAGE_STORAGE, |arguments| {
        let storage: Arc<dyn RemotePackageStore> =
            Arc::new(RemotePackageStorage::new(arguments.bytes(0, "vendorDir")));
        Ok(ServiceObject::value(arguments.class, None, storage))
    });
    add(registry, REMOTE_PACKAGE_DOWNLOADER, |arguments| {
        let downloader: Arc<dyn PackageDownloader> = Arc::new(RemotePackageDownloader::new(
            arguments.service(0, "remotePackageStorage", REMOTE_PACKAGE_STORAGE)?,
            arguments.import_map_config(1)?,
            arguments.service(2, "packageResolver", PACKAGE_RESOLVER_INTERFACE)?,
        ));
        Ok(ServiceObject::value(arguments.class, None, downloader))
    });
    add(registry, IMPORT_MAP_VERSION_CHECKER, |arguments| {
        let checker: Arc<dyn VersionChecker> = Arc::new(
            ImportMapVersionChecker::new(
                arguments.import_map_config(0)?,
                arguments.service(1, "packageDownloader", REMOTE_PACKAGE_DOWNLOADER)?,
                arguments.http_client(2)?,
            )
            .map_err(|e| container_error(&e))?,
        );
        Ok(ServiceObject::value(arguments.class, None, checker))
    });
    add(
        registry,
        asset_mapper!("ImportMap\\Resolver\\JsDelivrEsmResolver"),
        |arguments| {
            let resolver: Arc<dyn PackageResolverInterface> = Arc::new(
                JsDelivrEsmResolver::new(arguments.http_client(0)?)
                    .map_err(|e| container_error(&e))?,
            );
            Ok(ServiceObject::value(
                arguments.class,
                Some(PACKAGE_RESOLVER_INTERFACE),
                resolver,
            ))
        },
    );
}

/// The importmap services.
fn register_import_map(registry: &mut ClassRegistry) {
    add(registry, IMPORT_MAP_CONFIG_READER, |arguments| {
        let reader: Arc<dyn ImportMapConfig> = Arc::new(ImportMapConfigReader::new(
            arguments.bytes(0, "importMapConfigPath"),
            arguments.service(1, "remotePackageStorage", REMOTE_PACKAGE_STORAGE)?,
        ));
        Ok(ServiceObject::value(arguments.class, None, reader))
    });
    add(registry, IMPORT_MAP_MANAGER, |arguments| {
        let manager = ImportMapManager::new(
            arguments.asset_mapper(0)?,
            arguments.import_map_config(1)?,
            arguments.service(2, "packageDownloader", REMOTE_PACKAGE_DOWNLOADER)?,
            arguments.service(3, "resolver", PACKAGE_RESOLVER_INTERFACE)?,
        )
        .with_update_checker(
            arguments
                .read_optional(
                    4,
                    "updateChecker",
                    IMPORT_MAP_UPDATE_CHECKER,
                    ServiceObject::<ImportMapUpdateChecker>::of,
                )?
                .map(|checker| checker as Arc<dyn UpdateChecker>),
        );
        Ok(ServiceObject::value(
            arguments.class,
            None,
            Arc::new(manager),
        ))
    });
    add(registry, IMPORT_MAP_GENERATOR, |arguments| {
        let generator = ImportMapGenerator::new(
            arguments.asset_mapper(0)?,
            arguments.service(1, "compiledConfigReader", COMPILED_CONFIG_READER)?,
            arguments.import_map_config(2)?,
        )
        .with_options(
            list(&arguments.get(3, "integrityHashAlgorithms"))
                .iter()
                .map(|algorithm| String::from_utf8_lossy(algorithm).into_owned())
                .collect(),
            &match arguments.get(4, "entries") {
                Value::Null => ENTRIES_ALL.to_owned(),
                entries => String::from_utf8_lossy(&bytes(&entries)).into_owned(),
            },
            arguments.logger(5)?,
        )
        .map_err(|e| container_error(&e))?;
        Ok(ServiceObject::value(
            arguments.class,
            None,
            Arc::new(generator),
        ))
    });
    add(registry, IMPORT_MAP_RENDERER, renderer);
    add(registry, IMPORT_MAP_AUDITOR, |arguments| {
        let auditor =
            ImportMapAuditor::new(arguments.import_map_config(0)?, arguments.http_client(1)?)
                .map_err(|e| container_error(&e))?;
        Ok(ServiceObject::value(
            arguments.class,
            None,
            Arc::new(auditor),
        ))
    });
    add(registry, IMPORT_MAP_UPDATE_CHECKER, |arguments| {
        let checker =
            ImportMapUpdateChecker::new(arguments.import_map_config(0)?, arguments.http_client(1)?)
                .map_err(|e| container_error(&e))?
                .with_minimum_release_age(
                    arguments.read_optional(2, "clock", "Psr\\Clock\\ClockInterface", clock_of)?,
                    php2rs_compatibility_tools::value::ops::to_int(
                        &arguments.get(3, "minimumReleaseAge"),
                    ),
                    arguments.logger(4)?,
                );
        Ok(ServiceObject::value(
            arguments.class,
            None,
            Arc::new(checker),
        ))
    });
}

/// `new ImportMapRenderer($importMapGenerator, $assetPackages, $charset,
/// $polyfillImportName, $scriptAttributes, $requestStack)`.
fn renderer(arguments: &Arguments<'_>) -> Result<Value> {
    let generator: Arc<ImportMapGenerator> =
        arguments.service(0, "importMapGenerator", IMPORT_MAP_GENERATOR)?;
    let packages = arguments.read_optional(
        1,
        "assetPackages",
        symfony_asset::service_object::PACKAGES,
        PackagesObject::of,
    )?;
    let charset = match arguments.get(2, "charset") {
        Value::Null => "UTF-8".to_owned(),
        charset => String::from_utf8_lossy(&bytes(&charset)).into_owned(),
    };
    // `string|false $polyfillImportName = false`
    let polyfill = match arguments.get(3, "polyfillImportName") {
        Value::Null | Value::Bool(false) => None,
        name => Some(bytes(&name)),
    };
    let script_attributes = arguments
        .get(4, "scriptAttributes")
        .as_array()
        .cloned()
        .unwrap_or_default();
    let renderer = ImportMapRenderer::new(
        generator,
        packages.map(|packages| (*packages).clone()),
        &charset,
        polyfill,
        script_attributes,
    )
    .map_err(|e| container_error(&e))?
    .with_request_stack(arguments.read_optional(
        5,
        "requestStack",
        symfony_http_foundation::request_stack_object::CLASS,
        RequestStackObject::stack,
    )?);
    Ok(ServiceObject::value(
        arguments.class,
        None,
        Arc::new(renderer),
    ))
}

/// Declares the constructor of the command `class`.
fn command(
    registry: &mut ClassRegistry,
    class: &'static str,
    new: impl Fn(&Arguments<'_>) -> Result<ConsoleResult<Command>> + Send + Sync + 'static,
) {
    add(registry, class, move |arguments| {
        let command = new(arguments)?.map_err(|error| {
            Error::new(ErrorKind::Other(error.class().to_owned()), error.message())
        })?;
        Ok(SharedCommand::new(command).to_value())
    });
}

/// The commands.
fn register_commands(registry: &mut ClassRegistry) {
    command(
        registry,
        asset_mapper!("Command\\AssetMapperCompileCommand"),
        |arguments| {
            Ok(AssetMapperCompileCommand::command(
                arguments.service(0, "compiledConfigReader", COMPILED_CONFIG_READER)?,
                arguments.asset_mapper(1)?,
                arguments.service(2, "importMapGenerator", IMPORT_MAP_GENERATOR)?,
                arguments.service(3, "assetsFilesystem", PUBLIC_ASSETS_FILESYSTEM_INTERFACE)?,
                &arguments.bytes(4, "projectDir"),
                arguments.get(5, "isDebug").is_truthy(),
                arguments.read_optional(
                    6,
                    "eventDispatcher",
                    "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface",
                    dispatcher_of,
                )?,
            ))
        },
    );
    command(
        registry,
        asset_mapper!("Command\\DebugAssetMapperCommand"),
        |arguments| {
            Ok(DebugAssetMapperCommand::command(
                arguments.asset_mapper(0)?,
                arguments.service(1, "assetMapperRepository", ASSET_MAPPER_REPOSITORY)?,
                &arguments.bytes(2, "projectDir"),
            ))
        },
    );
    command(
        registry,
        asset_mapper!("Command\\ImportMapRequireCommand"),
        |arguments| {
            let manager: Arc<ImportMapManager> =
                arguments.service(0, "importMapManager", IMPORT_MAP_MANAGER)?;
            Ok(ImportMapRequireCommand::command(
                manager,
                arguments.service(1, "importMapVersionChecker", IMPORT_MAP_VERSION_CHECKER)?,
                &arguments.bytes(2, "projectDir"),
            ))
        },
    );
}

/// The commands that change or read the importmap, and the compressor's.
fn register_import_map_commands(registry: &mut ClassRegistry) {
    command(
        registry,
        asset_mapper!("Command\\ImportMapRemoveCommand"),
        |arguments| {
            Ok(ImportMapRemoveCommand::command(arguments.service(
                0,
                "importMapManager",
                IMPORT_MAP_MANAGER,
            )?))
        },
    );
    command(
        registry,
        asset_mapper!("Command\\ImportMapUpdateCommand"),
        |arguments| {
            let manager: Arc<ImportMapManager> =
                arguments.service(0, "importMapManager", IMPORT_MAP_MANAGER)?;
            Ok(ImportMapUpdateCommand::command(
                manager,
                arguments.service(1, "importMapVersionChecker", IMPORT_MAP_VERSION_CHECKER)?,
            ))
        },
    );
    command(
        registry,
        asset_mapper!("Command\\ImportMapInstallCommand"),
        |arguments| {
            Ok(ImportMapInstallCommand::command(
                arguments.service(0, "packageDownloader", REMOTE_PACKAGE_DOWNLOADER)?,
                arguments.bytes(1, "projectDir"),
            ))
        },
    );
    command(
        registry,
        asset_mapper!("Command\\ImportMapAuditCommand"),
        |arguments| {
            Ok(ImportMapAuditCommand::command(arguments.service(
                0,
                "importMapAuditor",
                IMPORT_MAP_AUDITOR,
            )?))
        },
    );
    command(
        registry,
        asset_mapper!("Command\\ImportMapOutdatedCommand"),
        |arguments| {
            let checker: Arc<ImportMapUpdateChecker> =
                arguments.service(0, "updateChecker", IMPORT_MAP_UPDATE_CHECKER)?;
            Ok(ImportMapOutdatedCommand::command(checker))
        },
    );
    command(
        registry,
        asset_mapper!("Command\\CompressAssetsCommand"),
        |arguments| {
            Ok(CompressAssetsCommand::command(arguments.service(
                0,
                "compressor",
                COMPRESSOR_INTERFACE,
            )?))
        },
    );
}

/// Declares to `registry` the constructors of the asset mapper services.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_interfaces(
        registry,
        &[
            ASSET_MAPPER_INTERFACE,
            ASSET_COMPILER_INTERFACE,
            COMPRESSOR_INTERFACE,
            MAPPED_ASSET_FACTORY_INTERFACE,
            PUBLIC_ASSETS_PATH_RESOLVER_INTERFACE,
            PUBLIC_ASSETS_FILESYSTEM_INTERFACE,
            PACKAGE_RESOLVER_INTERFACE,
            HTTP_CLIENT_INTERFACE,
        ],
    );
    register_mapper(registry);
    register_paths(registry);
    register_http(registry);
    register_compilers(registry);
    register_compressors(registry);
    register_remote_packages(registry);
    register_import_map(registry);
    register_commands(registry);
    register_import_map_commands(registry);
}
