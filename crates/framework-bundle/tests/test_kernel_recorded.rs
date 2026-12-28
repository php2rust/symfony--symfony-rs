//! Replays `data/test_kernel.json` (`scripts/record.sh
//! framework-bundle-test-kernel`): symfony/asset-mapper's test kernel
//! (`Tests/Fixtures/AssetMapperTestAppKernel.php`, `FrameworkBundle` with
//! `http_client`, `assets`, `asset_mapper` and `test`), booted by PHP on
//! the install of asset-mapper's own repository. The kernel here builds
//! and compiles its container on the class registry PHP's autoloader gave
//! (every class PHP declared), and the compiled container must dump to
//! the same XML. Booted, it must hold the services PHP's booted
//! container holds. A kernel with the fixtures of the asset-mapper crate
//! and the constructors of its services must give the URL that PHP's
//! `public.assets.packages` gives (`asset_url`).
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, PoisonError};

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::dependency_injection::configuration::Platform;
use serde_json::Value as Json;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::alias::Alias;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::dumper::XmlDumper;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, KernelInterface as _, SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::recorded_classes;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelMethods as _, KernelSubclass};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/test_kernel.json")).expect("data/test_kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-framework-test-kernel-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("project")).expect("root");
    let real = symfony_finder::fs::realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The fixture directory when PHP ran the kernel, which the recording
/// writes as `ROOT/project`.
const PHP_FIXTURES: &str = "/work/upstream/symfony/asset-mapper/Tests/Fixtures";

/// The kernel's project directory when PHP ran it:
/// `sys_get_temp_dir().'/sf_asset-mapper_'.hash('xxh32', __FILE__)`.
const PHP_PROJECT_DIR: &str = "/tmp/sf_asset-mapper_56152656";

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes the bundles create by class and of the run-time classes the
/// kernel's boot creates.
fn classes() -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    symfony_console_dependency_injection::register_classes(&mut registry);
    symfony_http_client::dependency_injection::register_classes(&mut registry);
    symfony_http_kernel::cache_warmer::register_classes(&mut registry);
    symfony_http_kernel::cache_clearer::register_classes(&mut registry);
    symfony_dependency_injection::env_var_classes::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    php2rs_rustfony_framework_bundle::test::register_classes(&mut registry);
    php2rs_rustfony_framework_bundle::secrets::register_classes(&mut registry);
    symfony_cache::dependency_injection::register_classes(&mut registry);
    registry
}

/// `vendor/composer/installed.php` of the recorded install.
fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    symfony_config::composer::set_installed_versions(
        versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())),
    );
}

/// `RecordedTestKernel extends AssetMapperTestAppKernel`.
struct RecordedTestKernel {
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    /// The directory of the asset mapper's fixtures.
    fixtures: String,
    /// The services that get the public alias `app.<id>`.
    public: &'static [&'static str],
}

impl RecordedTestKernel {
    fn new() -> Self {
        let classes = classes();
        Self {
            fixtures: PHP_FIXTURES.to_owned(),
            public: &[],
            // symfony/console is installed.
            bundle_classes: FrameworkBundle::installed_component_bundles(
                BundleClasses::new()
                    .with(SERVICES_BUNDLE, Vec::new(), || {
                        Arc::new(ServicesBundle::bundle())
                    })
                    .with(
                        symfony_console_dependency_injection::CONSOLE_BUNDLE,
                        symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
                        || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
                    )
                    .with(
                        FrameworkBundle::CLASS,
                        FrameworkBundle::required_bundles(),
                        || Arc::new(FrameworkBundle::new(Platform::default())),
                    ),
                &classes,
            ),
            classes: Arc::new(classes),
        }
    }
}

impl KernelSubclass for RecordedTestKernel {
    fn class(&self) -> &'static str {
        "RecordedTestKernel"
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(
            "Symfony\\Component\\AssetMapper\\Tests\\Fixtures\\AssetMapperTestAppKernel",
        )
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(FrameworkBundle::new(Platform::default()))])
    }

    /// PHP's own path, which the cache pools' namespaces hash
    /// (`cache.prefix.seed`); the test reads no file there.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn get_cache_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/project/var/cache/{}",
            *ROOT,
            kernel.environment()
        ))
    }

    fn get_build_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        self.get_cache_dir(kernel)
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/project/var/log", *ROOT)))
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let fixtures = &self.fixtures;
        let mut container = container.lock().unwrap_or_else(PoisonError::into_inner);
        container.load_from_extension(
            "framework",
            Some(php_array![
                "http_client" => true,
                "assets" => php2rs_compatibility_tools::value::Value::Null,
                "asset_mapper" => php_array![
                    "paths" => php_array![
                        format!("{fixtures}/dir1"),
                        format!("{fixtures}/dir2"),
                        format!("{fixtures}/non_ascii"),
                        format!("{fixtures}/assets"),
                    ],
                    "importmap_path" => format!("{fixtures}/importmap.php"),
                    "vendor_dir" => format!("{fixtures}/assets/vendor"),
                    "public_prefix" => "assets",
                ],
                "test" => true,
            ]),
        )?;
        container.set_alias(
            "public.assets.packages",
            Alias::new("assets.packages", true),
        )?;
        container
            .register(
                "pre_assets_compile_listener",
                Some("Symfony\\Component\\AssetMapper\\Tests\\Fixtures\\PreAssetsCompileListener"),
            )?
            .set_public(true)
            .add_tag(
                "kernel.event_listener",
                php_array!["event" => "Symfony\\Component\\AssetMapper\\Event\\PreAssetsCompileEvent"],
            );
        for id in self.public {
            container.set_alias(&format!("app.{id}"), Alias::new(*id, true))?;
        }
        Ok(())
    }

    fn build(&self, _kernel: &AppKernel<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.register("logger", Some("Psr\\Log\\NullLogger"))?;
        Ok(())
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    install();

    let kernel = Kernel::create("test", true, RecordedTestKernel::new()).unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let mut container = container.lock().unwrap();
    container.compile(false).unwrap();
    let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
    // The port reads the packages' own files from `vendor://`.
    let xml = xml
        .to_string_lossy()
        .replace(PHP_FIXTURES, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    let expected = DATA["container"].as_str().expect("container");
    if xml != expected {
        let diff = diff_lines(expected, &xml);
        panic!("{} lines differ:\n{}", diff.len(), diff.join("\n"));
    }
}

/// The ids of the services the booted container holds, public then
/// private.
fn booted(container: &dyn ContainerInterface, ids: &[String]) -> (Vec<String>, Vec<String>) {
    let protected = container.as_container().expect("a Container");
    let mut services: Vec<String> = ids
        .iter()
        .filter(|id| protected.has_service(id))
        .cloned()
        .collect();
    services.sort();
    let mut privates: Vec<String> = ids
        .iter()
        .filter(|id| protected.has_private(id))
        .cloned()
        .collect();
    privates.sort();
    (services, privates)
}

/// The kernel boots as PHP's does: its container then holds the services
/// PHP's holds (`cache.system` a `PhpFilesAdapter` made by
/// `AbstractAdapter::createSystemCache()`, the cache clearers and warmers,
/// the secrets vault and the env var processors). The ids are compared
/// as sets, over the services the compiled container defines; PHP's
/// order of creation is not.
#[test]
fn the_booted_container_holds_the_services_php_holds() {
    install();

    let kernel = Kernel::create("test", true, RecordedTestKernel::new()).unwrap();
    kernel.boot().unwrap();
    let container = kernel.get_container().unwrap();

    let xml = DATA["container"].as_str().expect("container");
    let mut ids: Vec<String> = xml
        .split("<service id=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(|id| id.replace("&amp;", "&"))
        .collect();
    ids.push("kernel".to_owned());
    ids.sort();
    ids.dedup();

    let ids_of = |name: &str| -> Vec<String> {
        let mut list: Vec<String> = DATA["booted"][name]
            .as_array()
            .expect("booted")
            .iter()
            .map(|id| id.as_str().expect("an id").to_owned())
            .collect();
        list.sort();
        list
    };
    let (services, privates) = booted(container.as_ref(), &ids);
    assert_eq!(services, ids_of("services"));
    assert_eq!(privates, ids_of("privates"));

    let system = container
        .get("cache.system", InvalidBehavior::Exception)
        .unwrap()
        .expect("cache.system");
    let php2rs_compatibility_tools::value::Value::Object(system) = system else {
        panic!("cache.system is an object");
    };
    assert_eq!(
        system.class(),
        "Symfony\\Component\\Cache\\Adapter\\PhpFilesAdapter"
    );
}

/// The asset mapper services that no other test creates: with their
/// arguments, they are all services of `asset_mapper.php`.
const ASSET_MAPPER_SERVICES: &[&str] = &[
    "asset_mapper",
    "asset_mapper.command.compile",
    "asset_mapper.command.debug",
    "asset_mapper.importmap.command.require",
    "asset_mapper.importmap.command.remove",
    "asset_mapper.importmap.command.update",
    "asset_mapper.importmap.command.install",
    "asset_mapper.importmap.command.audit",
    "asset_mapper.importmap.command.outdated",
    "asset_mapper.assets.command.compress",
    "asset_mapper.importmap.renderer",
    "asset_mapper.dev_server_subscriber",
    "asset_mapper.compressor.brotli",
    "asset_mapper.compressor.zstandard",
    "asset_mapper.compressor.gzip",
    "request_stack",
];

/// The asset mapper of the container maps the fixtures: the asset
/// package gives PHP's URL, and the importmap renderer adds the preload
/// links to the current request.
#[test]
fn the_asset_mapper_services_map_the_assets() {
    use symfony_asset::service_object::PackagesObject;
    use symfony_asset_mapper::import_map::ImportMapRenderer;
    use symfony_asset_mapper::service_object::ServiceObject;
    use symfony_http_foundation::request::Request;
    use symfony_http_foundation::request_stack_object::RequestStackObject;
    use symfony_web_link::GenericLinkProvider;

    install();

    let mut registry = classes();
    symfony_dependency_injection::logger_object::register_classes(&mut registry);
    php2rs_rustfony_framework_bundle::asset_services::register_classes(&mut registry);
    php2rs_rustfony_framework_bundle::request_services::register_classes(&mut registry);
    symfony_asset_mapper::dependency_injection::register_classes(&mut registry);
    let mut methods = RecordedTestKernel::new();
    methods.classes = Arc::new(registry);
    methods.fixtures = format!(
        "{}/../asset-mapper/tests/Fixtures",
        env!("CARGO_MANIFEST_DIR")
    );
    methods.public = ASSET_MAPPER_SERVICES;
    let kernel = Kernel::create("mapper", true, methods).unwrap();
    kernel.boot().unwrap();
    let container = kernel.get_container().unwrap();
    let get = |id: &str| {
        container
            .get(id, InvalidBehavior::Exception)
            .unwrap_or_else(|e| panic!("{id}: {}", e.message()))
            .unwrap_or_else(|| panic!("{id}"))
    };
    for id in ASSET_MAPPER_SERVICES {
        get(&format!("app.{id}"));
    }

    let packages = PackagesObject::of(&get("public.assets.packages")).unwrap();
    assert_eq!(
        DATA["asset_url"].as_str().unwrap(),
        String::from_utf8(packages.get_url(b"file1.css", None).unwrap()).unwrap()
    );

    let request = php2rs_compatibility_tools::value::Handle::new(Request::create("/").unwrap());
    let stack = RequestStackObject::stack(&get("app.request_stack")).unwrap();
    stack.push(request.clone());
    let renderer =
        ServiceObject::<ImportMapRenderer>::of(&get("app.asset_mapper.importmap.renderer"))
            .unwrap();
    let html = renderer.render(&[b"file6"], &php_array![]).unwrap();
    let html = String::from_utf8(html).unwrap();
    assert!(html.contains("import 'file6';"), "{html}");
    let links = request.with(|r| {
        r.attributes()
            .get("_links", php2rs_compatibility_tools::value::Value::Null)
    });
    assert!(GenericLinkProvider::of(&links).is_some());
}

/// The lines only one side has, `-` for PHP's and `+` for ours (first 80).
fn diff_lines(expected: &str, actual: &str) -> Vec<String> {
    let expected: Vec<&str> = expected.lines().collect();
    let actual: Vec<&str> = actual.lines().collect();
    let mut out = Vec::new();
    for line in &expected {
        if !actual.contains(line) {
            out.push(format!("- {line}"));
        }
    }
    for line in &actual {
        if !expected.contains(line) {
            out.push(format!("+ {line}"));
        }
    }
    out.truncate(80);
    out
}
