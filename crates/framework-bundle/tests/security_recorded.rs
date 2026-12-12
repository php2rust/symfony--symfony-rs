//! Replays `data/security.json` (`scripts/record.sh
//! framework-bundle-security`): a `MicroKernelTrait` kernel with
//! `FrameworkBundle` and `SecurityBundle` (the security configuration of
//! symfony/ux-live-component's test kernel: a memory user provider and a
//! lazy `main` firewall), booted by PHP in the test environment with
//! debug. Its test client asks for a public action and for an action with
//! `#[IsGranted('ROLE_USER')]` and a `#[CurrentUser]` argument: the
//! responses must be PHP's, and after each request the container must
//! hold the services PHP's holds. The kernel here boots on the class
//! registry PHP's autoloader gave, with the Rust constructors of the
//! run-time classes. The request as a logged in user is not replayed yet
//! (`KernelBrowser::loginUser()` is not ported).
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, Mutex};

use php_value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use serde_json::Value as Json;
use symfony_browser_kit::abstract_browser::{AbstractBrowser, RequestOptions};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    AbstractKernel, BundleClasses, BundleInterface, KernelInterface as _,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::recorded_classes;
use symfony_dotenv::Globals;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_framework_bundle::kernel_browser::KernelBrowser;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry as Controllers, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::kernel::Kernel;
use symfony_http_kernel::program::{self, Program};
use symfony_routing::loader::configurator::RoutingConfigurator;
use symfony_routing::loader::configurator::traits::{AddTrait as _, RouteTrait as _};
use symfony_security_bundle::SecurityBundle;
use symfony_security_core::user::user_interface::user_of;
use symfony_security_http::attribute::{CurrentUser, IsGranted};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/security.json")).expect("data/security.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-framework-security-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("project")).expect("root");
    let real = symfony_finder::fs::realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it, which the recording
/// writes as `ROOT/project`.
const PHP_PROJECT_DIR: &str = "/tmp/project";

/// `SecurityController::class`.
const SECURITY_CONTROLLER: &str = "SecurityController";

/// `InMemoryUser::class`.
const IN_MEMORY_USER: &str = "Symfony\\Component\\Security\\Core\\User\\InMemoryUser";

/// The classes PHP declared, with the Rust constructors of the run-time
/// classes (the kernel's passes run before the bundles' `build()` adds
/// them).
fn classes() -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    registry.adopt_implementations(&symfony_framework_bundle::run_time_classes());
    registry.adopt_implementations(&symfony_security_bundle::run_time_classes());
    symfony_dependency_injection::env_var_classes::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    registry
}

/// `vendor/composer/installed.php` of the recorded install.
fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    symfony_config::composer::set_installed_versions(
        versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())),
    );
}

/// `new Response($content)`.
fn response(content: &str) -> std::result::Result<ControllerResult, Throwable> {
    let response = Response::new(
        Some(PhpString::from(content)),
        200,
        ResponseHeaderBag::empty(),
    )
    .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// The action `method` of `SecurityController`, with its attributes and
/// parameters, whose body is `body`.
fn action(
    method: &str,
    attributes: Vec<Value>,
    parameters: Vec<Parameter>,
    body: impl Fn(&[Value]) -> std::result::Result<ControllerResult, Throwable> + Send + Sync + 'static,
) -> Method {
    let name = format!("{SECURITY_CONTROLLER}::{method}");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters(parameters)
    .with_attributes(attributes);
    Method::new(method, unbound).with_this(move |_, arguments| body(arguments))
}

/// The program `SecurityController` is:
///
/// ```php
/// final class SecurityController
/// {
///     public function public(): Response
///     {
///         return new Response('public');
///     }
///
///     #[IsGranted('ROLE_USER')]
///     public function secured(#[CurrentUser] InMemoryUser $user): Response
///     {
///         return new Response($user->getUserIdentifier());
///     }
/// }
/// ```
fn security_controller_program() -> Program {
    let mut classes = Controllers::new();
    let declared = classes.declare_class(
        Class::new(SECURITY_CONTROLLER)
            .with_method(action("public", Vec::new(), Vec::new(), |_| {
                response("public")
            }))
            .with_method(action(
                "secured",
                vec![IsGranted::new("ROLE_USER").object()],
                vec![
                    Parameter::new("user")
                        .typed(IN_MEMORY_USER)
                        .with_attributes([CurrentUser::new().object()]),
                ],
                |arguments| {
                    let user = arguments
                        .first()
                        .and_then(user_of)
                        .ok_or_else(|| PhpException::new(PhpClass::Error, "no user").throwable())?;
                    response(&user.get_user_identifier())
                },
            )),
    );
    if let Err(error) = declared {
        panic!("SecurityController: {error:?}");
    }
    Program::new(classes, php_value::constants::Registry::default())
}

/// `final class SecurityKernel extends Kernel { use MicroKernelTrait; }`.
struct SecurityKernel {
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for SecurityKernel {
    fn class(&self) -> &'static str {
        "SecurityKernel"
    }

    fn platform(&self) -> Platform {
        Platform {
            extensions: DATA["extensions"]
                .as_array()
                .expect("extensions")
                .iter()
                .filter_map(|e| e.as_str().map(str::to_owned))
                .collect(),
            ..Platform::default()
        }
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn get_cache_dir(&self, kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/project/var/cache/{}",
            *ROOT,
            kernel.environment()
        ))
    }

    fn get_log_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/project/var/log", *ROOT)))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![
            Arc::new(FrameworkBundle::new(self.platform())),
            Arc::new(SecurityBundle::new()),
        ])
    }

    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new()
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        _builder: &SharedContainer,
    ) -> Result<()> {
        container.extension(
            "framework",
            php_array![
                "secret" => "S3CRET",
                "test" => true,
                "router" => php_array!["utf8" => true],
                "secrets" => false,
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
                "csrf_protection" => false,
                "session" => php_array![
                    "storage_factory_id" => "session.storage.factory.mock_file",
                    "cookie_secure" => "auto",
                    "cookie_samesite" => "lax",
                    "handler_id" => Value::Null,
                ],
            ],
            false,
        )?;
        container.extension(
            "security",
            php_array![
                "password_hashers" => php_array![IN_MEMORY_USER => "plaintext"],
                "providers" => php_array![
                    "users" => php_array![
                        "memory" => php_array![
                            "users" => php_array![
                                "kevin" => php_array![
                                    "password" => "pass",
                                    "roles" => php_array![0 => "ROLE_USER"],
                                ],
                            ],
                        ],
                    ],
                ],
                "firewalls" => php_array!["main" => php_array!["lazy" => true]],
            ],
            false,
        )?;
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        routes
            .add("public", "/public")?
            .controller(php_array![0 => SECURITY_CONTROLLER, 1 => "public"])?;
        routes
            .add("secured", "/secured")?
            .controller(php_array![0 => SECURITY_CONTROLLER, 1 => "secured"])?;
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The booted kernel and its test client.
fn boot() -> (
    Arc<MicroAppKernel<SecurityKernel>>,
    AbstractBrowser<KernelBrowser>,
) {
    install();
    program::declare(security_controller_program());
    // As `WebTestCase::createClient()` does: errors are rendered as HTML.
    let mut globals = Globals::from_process(true);
    globals
        .server
        .insert(Key::from("APP_RUNTIME_MODE"), Value::from("web=1"));
    let kernel = AbstractKernel::with_globals(
        "test",
        true,
        Kernel::wrap(MicroKernel::new(SecurityKernel {
            classes: Arc::new(classes()),
        })),
        Arc::new(Mutex::new(globals)),
    )
    .expect("kernel");
    kernel.boot().expect("boot");
    let client = KernelBrowser::browser(
        "SecurityKernel",
        kernel.clone(),
        &PhpArray::new(),
        None,
        None,
    );
    (kernel, client)
}

/// The services a container holds (public, then private), as sets
/// sorted by id, among its own ids and `recorded`'s.
fn booted(kernel: &MicroAppKernel<SecurityKernel>, recorded: &Json) -> (Vec<String>, Vec<String>) {
    let list = |name: &str| -> Vec<String> {
        let mut list: Vec<String> = recorded[name]
            .as_array()
            .expect("booted")
            .iter()
            .map(|id| id.as_str().expect("an id").to_owned())
            .collect();
        list.sort();
        list
    };
    let container = kernel.get_container().expect("container");
    let protected = container.as_container().expect("a Container");
    let mut ids = protected.get_service_ids();
    ids.extend(list("services"));
    ids.extend(list("privates"));
    ids.sort();
    ids.dedup();
    let services = ids
        .iter()
        .filter(|id| container.initialized(id))
        .cloned()
        .collect();
    let privates = ids
        .iter()
        .filter(|id| protected.has_private(id))
        .cloned()
        .collect();
    (services, privates)
}

/// The recorded services, sorted, without
/// `debug.error_handler_configurator`: `FrameworkBundle::boot()` does not
/// configure an `ErrorHandler` (see the port's `framework_bundle.rs`).
fn recorded(recorded: &Json, name: &str) -> Vec<String> {
    let mut list: Vec<String> = recorded[name]
        .as_array()
        .expect("booted")
        .iter()
        .map(|id| id.as_str().expect("an id").to_owned())
        .filter(|id| id != "debug.error_handler_configurator")
        .collect();
    list.sort();
    list
}

/// The services the port's boot creates for its warm-up and its route
/// loading, which PHP's reboot on a fresh cache does not.
const REBOOT_RUST: [&str; 18] = [
    "cache.system",
    "cache.system_clearer",
    "cache_pool_clearer.cache_warmer",
    "cache_warmer",
    "file_locator",
    "router.cache_warmer",
    "routing.loader",
    "routing.loader.attribute",
    "routing.loader.attribute.directory",
    "routing.loader.attribute.file",
    "routing.loader.attribute.services",
    "routing.loader.container",
    "routing.loader.directory",
    "routing.loader.glob",
    "routing.loader.php",
    "routing.loader.psr4",
    "routing.loader.yml",
    "routing.resolver",
];

/// The resource checkers with which PHP's reboot checks that the cached
/// routes are fresh.
const REBOOT_PHP: [&str; 2] = [
    "config.resource.self_checking_resource_checker",
    "dependency_injection.config.container_parameters_resource_checker",
];

/// The value resolvers after `UserValueResolver` (and the service locator
/// of `ServiceValueResolver`).
const AFTER_USER_VALUE_RESOLVER: [&str; 4] = [
    ".service_locator.w7Mc5fs",
    "argument_resolver.default",
    "argument_resolver.service",
    "argument_resolver.variadic",
];

/// The anonymous requests: the public action answers, the secured one is
/// refused with 401 before the action runs (the `#[CurrentUser]`
/// argument has no user); after each, the container holds the services
/// PHP's holds.
#[test]
fn the_anonymous_requests_are_answered_as_php_does() {
    let (kernel, mut client) = boot();
    let requests = DATA["requests"].as_array().expect("requests");
    for (i, case) in requests.iter().filter(|case| case[3].is_null()).enumerate() {
        let name = case[0].as_str().expect("a name");
        let path = case[2].as_str().expect("a path");
        client
            .request("GET", path, RequestOptions::default())
            .expect("request");
        let (status, content) = client.get_response().expect("getResponse").with(|r| {
            (
                r.get_status_code(),
                r.get_content()
                    .map_or_default(|c| c.to_string_lossy().into_owned()),
            )
        });
        assert_eq!(case[4].as_i64(), Some(status), "{name}: {content}");
        if let Some(expected) = case[5].as_str() {
            assert_eq!(expected, content, "{name}");
        }
        let cookie = client
            .get_cookie_jar()
            .all()
            .last()
            .map(|c| c.get_name().to_owned());
        assert_eq!(case[6].as_str(), cookie.as_deref(), "{name}");

        let (mut services, mut privates) = booted(&kernel, &case[7]);
        let php_services = recorded(&case[7], "services");
        let mut php_privates = recorded(&case[7], "privates");
        if i > 0 {
            // The client reboots the kernel before this request. PHP's
            // reboot loads the container its first boot dumped, fresh,
            // so the cache warmers do not run and the router reads its
            // cached routes once their resources are checked; the port
            // has no dumped container or route cache (see http-kernel's
            // `kernel.rs`): it warms up and loads the routes at each boot.
            services.retain(|id| !REBOOT_RUST.contains(&id.as_str()));
            privates.retain(|id| !REBOOT_RUST.contains(&id.as_str()));
            php_privates.retain(|id| !REBOOT_PHP.contains(&id.as_str()));
        }
        if case[4].as_i64() == Some(401) {
            // `UserValueResolver` throws for the `#[CurrentUser]`
            // argument: PHP's iterator stops there, before it creates the
            // resolvers after it; the port's argument resolver makes the
            // whole list at first use.
            privates.retain(|id| !AFTER_USER_VALUE_RESOLVER.contains(&id.as_str()));
        }
        assert_eq!(php_services, services, "{name}");
        assert_eq!(php_privates, privates, "{name}");
    }
}
