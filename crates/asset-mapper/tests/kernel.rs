//! `Tests/Fixtures/AssetMapperTestAppKernel.php` as far as the ported tests
//! need it: the services `FrameworkBundle`'s `asset_mapper.php` defines, with
//! the arguments its extension gives them for the kernel's configuration
//! (`asset_mapper.paths: [dir1, dir2, non_ascii, assets]`,
//! `public_prefix: assets`, `assets: ~`, debug mode, the `test`
//! environment), wired by hand; the console application of its commands;
//! and a browser that sends requests through an `HttpKernel` with the
//! dev-server subscriber.
//!
//! Differences, none of which the tests see: `cache.asset_mapper` is an
//! `ArrayAdapter` (a filesystem pool upstream), the kernel's cache
//! directory is a scratch directory, and the browser turns an
//! `HttpException` into a response of its status code, as `FrameworkBundle`'s
//! `ErrorListener` and `ErrorController` do (they are not ported).
//!
//! The kernel's project directory is `tests/Fixtures`, which
//! `asset-map:compile` writes into: [`lock`] keeps the kernel tests from
//! running at the same time.
//!
//! [`ImportMapTestAppKernel`] is `Tests/Fixtures/ImportMapTestAppKernel.php`
//! in the same way: its importmap services and the `importmap:require`
//! command. Its `ImportMapManager` is set by the test (upstream's test
//! replaces the service with a mock), so the asset mapper the real one
//! needs is not wired.
//!
//! Upstream: symfony/asset-mapper Tests/Fixtures/AssetMapperTestAppKernel.php

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::Handle;
use php2rs_rustfony_asset_mapper::asset_mapper_dev_server_subscriber::AssetMapperDevServerSubscriber;
use php2rs_rustfony_asset_mapper::command::{
    AssetMapperCompileCommand, DebugAssetMapperCommand, ImportMapRequireCommand,
};
use php2rs_rustfony_asset_mapper::compiler::{
    CssAssetUrlCompiler, JavaScriptImportPathCompiler, MissingImportMode, SourceMappingUrlsCompiler,
};
use php2rs_rustfony_asset_mapper::factory::{CachedMappedAssetFactory, MappedAssetFactory};
use php2rs_rustfony_asset_mapper::import_map::resolver::JsDelivrEsmResolver;
use php2rs_rustfony_asset_mapper::import_map::{
    ENTRIES_ALL, ImportMapConfigReader, ImportMapGenerator, ImportMapPackageManager,
    ImportMapVersionChecker, RemotePackageDownloader, RemotePackageStorage, VersionChecker,
};
use php2rs_rustfony_asset_mapper::path::{LocalPublicAssetsFilesystem, PublicAssetsPathResolver};
use php2rs_rustfony_asset_mapper::{
    AssetMapper, AssetMapperCompiler, AssetMapperInterface, AssetMapperRepository,
    CompiledAssetMapperConfigReader, MapperAwareAssetPackage,
};
use symfony_asset::context::RequestStackContext;
use symfony_asset::version_strategy::EmptyVersionStrategy;
use symfony_asset::{PackageInterface, Packages, PathPackage};
use symfony_cache::ArrayAdapter;
use symfony_console::application::Application;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{
    ArgumentResolverInterface, Controller, ControllerResolverInterface, Parameter, ResponseHandle,
};
use symfony_http_kernel::event::ExceptionEvent;
use symfony_http_kernel::exception::{HttpException, Throwable};
use symfony_http_kernel::http_kernel::{HttpKernel, HttpKernelInterface, KernelEvents, Options};

use crate::common::{ScratchDir, s, tests_dir};

/// Keeps the kernel tests from running at the same time.
pub fn lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `getProjectDir()`: `tests/Fixtures`.
pub fn project_dir() -> Vec<u8> {
    let mut dir = tests_dir();
    dir.extend_from_slice(b"/Fixtures");
    dir
}

fn project_path(suffix: &str) -> Vec<u8> {
    let mut path = project_dir();
    path.extend_from_slice(suffix.as_bytes());
    path
}

/// The booted kernel's services.
pub struct AssetMapperTestAppKernel {
    /// `kernel.cache_dir`, removed with the kernel.
    _cache_dir: ScratchDir,
    pub asset_mapper: Arc<AssetMapper>,
    pub repository: Arc<AssetMapperRepository>,
    pub compiled_config_reader: Arc<CompiledAssetMapperConfigReader>,
    pub import_map_generator: Arc<ImportMapGenerator>,
    pub local_public_assets_filesystem: Arc<LocalPublicAssetsFilesystem>,
    /// `event_dispatcher`.
    pub event_dispatcher: Arc<EventDispatcher>,
    /// `assets.packages` (`public.assets.packages`).
    pub packages: Packages,
}

impl AssetMapperTestAppKernel {
    /// `new AssetMapperTestAppKernel('test', true)`, booted.
    pub fn boot() -> Self {
        Self::boot_with_entries(ENTRIES_ALL)
    }

    /// The kernel with `importmap_entries: $entries`; the environment
    /// `reachable_entries` sets it to `reachable`.
    #[expect(
        clippy::expect_used,
        reason = "the asset mapper is set before the compiler runs, the options are known"
    )]
    #[expect(clippy::too_many_lines, reason = "one statement per service")]
    pub fn boot_with_entries(entries: &str) -> Self {
        let cache_dir = ScratchDir::new("kernel-cache");
        let missing_import_mode = MissingImportMode::Warn;
        let logger: Arc<dyn psr_log::LoggerInterface> = Arc::new(psr_log::NullLogger);
        let vendor_dir = project_path("/assets/vendor");

        let repository = Arc::new(AssetMapperRepository::new(
            ["dir1", "dir2", "non_ascii", "assets"]
                .iter()
                .map(|path| (path.as_bytes().to_vec(), Vec::new()))
                .collect(),
            project_dir(),
        ));
        let path_resolver = Arc::new(PublicAssetsPathResolver::new(b"/assets/"));
        let compiled_config_reader = Arc::new(
            CompiledAssetMapperConfigReader::new(project_path("/public/assets")).with_debug(true),
        );
        let config_reader = Arc::new(ImportMapConfigReader::new(
            project_path("/importmap.php"),
            Arc::new(RemotePackageStorage::new(vendor_dir.clone())),
        ));

        // asset_mapper_compiler's service locator: the asset_mapper service
        let mapper_slot: Arc<OnceLock<Arc<AssetMapper>>> = Arc::new(OnceLock::new());
        let slot = Arc::clone(&mapper_slot);
        let compiler = Arc::new(AssetMapperCompiler::new(
            vec![
                Arc::new(CssAssetUrlCompiler::new(
                    missing_import_mode,
                    Some(logger.clone()),
                )),
                Arc::new(SourceMappingUrlsCompiler::new()),
                Arc::new(JavaScriptImportPathCompiler::new(
                    config_reader.clone(),
                    missing_import_mode,
                    Some(logger),
                )),
            ],
            Box::new(move || {
                let mapper: Arc<dyn AssetMapperInterface> =
                    slot.get().expect("the asset mapper is built").clone();
                Ok(mapper)
            }),
        ));
        let factory = Arc::new(CachedMappedAssetFactory::new(
            Arc::new(MappedAssetFactory::new(path_resolver, compiler, vendor_dir)),
            cache_dir.path("/asset_mapper"),
            true,
        ));
        let asset_mapper = Arc::new(AssetMapper::new(
            repository.clone(),
            factory,
            compiled_config_reader.clone(),
        ));
        let _ = mapper_slot.set(asset_mapper.clone());

        let import_map_generator = Arc::new(
            ImportMapGenerator::new(
                asset_mapper.clone(),
                compiled_config_reader.clone(),
                config_reader,
            )
            .with_options(Vec::new(), entries, None)
            .expect("the options are supported"),
        );

        // assets._default_package, decorated by asset_mapper.asset_package
        let request_stack = RequestStack::default();
        let default_package: Arc<dyn PackageInterface> = Arc::new(PathPackage::new(
            b"",
            Arc::new(EmptyVersionStrategy),
            Some(Arc::new(RequestStackContext::new(
                request_stack.clone(),
                b"",
                false,
            ))),
        ));
        let asset_package = Arc::new(MapperAwareAssetPackage::new(
            default_package,
            asset_mapper.clone(),
            Some(request_stack),
            Some(b"/assets/"),
            None,
            Some(b"/assets/"),
        ));
        let packages = Packages::new(Some(asset_package), []);

        let dev_server_subscriber = Arc::new(AssetMapperDevServerSubscriber::new(
            asset_mapper.clone(),
            Some(b"/assets/"),
            &[],
            Some(Arc::new(ArrayAdapter::new())),
        ));
        let event_dispatcher = Arc::new(EventDispatcher::new());
        event_dispatcher
            .add_subscriber(dev_server_subscriber)
            .unwrap_or_default();

        Self {
            _cache_dir: cache_dir,
            asset_mapper,
            repository,
            compiled_config_reader,
            import_map_generator,
            local_public_assets_filesystem: Arc::new(LocalPublicAssetsFilesystem::new(
                project_path("/public"),
            )),
            event_dispatcher,
            packages,
        }
    }

    /// `new Application($kernel)`: the kernel's commands.
    #[expect(
        clippy::expect_used,
        reason = "the kernel's commands are known to build"
    )]
    pub fn application(&self) -> Application {
        let mut application = Application::default();
        let compile = AssetMapperCompileCommand::command(
            self.compiled_config_reader.clone(),
            self.asset_mapper.clone(),
            self.import_map_generator.clone(),
            self.local_public_assets_filesystem.clone(),
            &project_dir(),
            true,
            Some(self.event_dispatcher.clone()),
        )
        .expect("asset-map:compile");
        let debug = DebugAssetMapperCommand::command(
            self.asset_mapper.clone(),
            self.repository.clone(),
            &project_dir(),
        )
        .expect("debug:asset-map");
        for command in [compile, debug] {
            application
                .add_command(symfony_console::application::SharedCommand::from(command))
                .expect("add command");
        }
        application
    }

    /// `static::createClient()`.
    pub fn client(&self) -> Client {
        Client {
            kernel: HttpKernel::new(
                self.browser_dispatcher(),
                Arc::new(NoController),
                Options {
                    request_stack: Some(RequestStack::default()),
                    argument_resolver: Arc::new(NoArguments),
                    handle_all_throwables: true,
                },
            ),
            response: None,
        }
    }

    /// The kernel's dispatcher, with `FrameworkBundle`'s error handling.
    fn browser_dispatcher(&self) -> Arc<EventDispatcher> {
        let dispatcher = self.event_dispatcher.clone();
        dispatcher
            .add_listener(
                KernelEvents::EXCEPTION,
                Listener::closure(|event, _, _| {
                    if let Some(event) = event.downcast_mut::<ExceptionEvent>() {
                        let status = event
                            .get_throwable()
                            .downcast_ref::<HttpException>()
                            .map_or(500, HttpException::get_status_code);
                        let response = ResponseHeaderBag::new::<&[u8], &str>([])
                            .and_then(|headers| Response::new(Some(""), status, headers))
                            .map_err(|e| -> symfony_event_dispatcher::Throwable { Box::new(e) })?;
                        event.set_response(Handle::new(response));
                    }
                    Ok(())
                }),
                -128,
            )
            .unwrap_or_default();
        dispatcher
    }
}

/// No route matches: the dev-server subscriber answers every request the
/// tests send, or throws.
struct NoController;

impl ControllerResolverInterface for NoController {
    fn get_controller(&self, _: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        Ok(None)
    }
}

struct NoArguments;

impl ArgumentResolverInterface for NoArguments {
    fn get_arguments(
        &self,
        _: &RequestHandle,
        _: &Controller,
        _: &[Parameter],
    ) -> Result<Vec<php2rs_compatibility_tools::value::Value>, Throwable> {
        Ok(Vec::new())
    }
}

/// `KernelBrowser`.
pub struct Client {
    kernel: Arc<HttpKernel>,
    response: Option<ResponseHandle>,
}

impl Client {
    /// `request($method, $uri)`.
    pub fn request(&mut self, method: &str, uri: &str) {
        let mut request = Request::create(uri).unwrap_or_else(|e| panic!("{uri}: {e}"));
        request.set_method(method);
        let request = Handle::new(request);
        let response = self
            .kernel
            .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
            .unwrap_or_else(|e| panic!("{uri}: {e}"));
        self.response = Some(response);
    }

    /// `getResponse()`.
    #[expect(
        clippy::expect_used,
        reason = "a test reads the response of its request"
    )]
    pub fn get_response(&self) -> &ResponseHandle {
        self.response.as_ref().expect("a request was sent")
    }

    /// `getInternalResponse()->getContent()`: the body sent, the file's
    /// contents for a `BinaryFileResponse`.
    pub fn internal_content(&self) -> Vec<u8> {
        self.get_response()
            .with(|response| match response.binary_file() {
                Some(file) => std::fs::read(s(file.get_file().get_pathname())).unwrap_or_default(),
                None => response
                    .get_content()
                    .map_or_default(|content| content.as_bytes().to_vec()),
            })
    }
}

/// The booted `ImportMapTestAppKernel`'s services (`asset_mapper.paths:
/// [assets]`, `http_client: true`).
pub struct ImportMapTestAppKernel {
    /// `asset_mapper.importmap.version_checker`.
    pub version_checker: Arc<dyn VersionChecker>,
    /// `asset_mapper.importmap.manager`, as the test sets it.
    import_map_manager: Option<Arc<dyn ImportMapPackageManager>>,
}

impl ImportMapTestAppKernel {
    /// `self::bootKernel()`.
    #[expect(
        clippy::expect_used,
        reason = "HttpClient::create() and the resolver build without options"
    )]
    pub fn boot() -> Self {
        let storage = Arc::new(RemotePackageStorage::new(project_path("/assets/vendor")));
        let config_reader = Arc::new(ImportMapConfigReader::new(
            project_path("/importmap.php"),
            storage.clone(),
        ));
        let resolver = Arc::new(JsDelivrEsmResolver::new(None).expect("the resolver"));
        let downloader = Arc::new(RemotePackageDownloader::new(
            storage,
            config_reader.clone(),
            resolver,
        ));
        let version_checker = Arc::new(
            ImportMapVersionChecker::new(config_reader, downloader, None)
                .expect("the version checker"),
        );
        Self {
            version_checker,
            import_map_manager: None,
        }
    }

    /// `self::getContainer()->set(ImportMapManager::class, $manager)`.
    pub fn set_import_map_manager(&mut self, manager: Arc<dyn ImportMapPackageManager>) {
        self.import_map_manager = Some(manager);
    }

    /// `new Application($kernel)`: the kernel's `importmap:require`.
    #[expect(
        clippy::expect_used,
        reason = "the test sets the manager and the command builds"
    )]
    pub fn application(&self) -> Application {
        let mut application = Application::default();
        let require = ImportMapRequireCommand::command(
            self.import_map_manager
                .clone()
                .expect("the test sets the ImportMapManager"),
            self.version_checker.clone(),
            &project_dir(),
        )
        .expect("importmap:require");
        application
            .add_command(symfony_console::application::SharedCommand::from(require))
            .expect("add command");
        application
    }
}
