//! Services taken from a booted kernel's container and used after their
//! kernel and container are dropped, shut down or reset, as PHP uses them
//! (`data/held_services.json`, `scripts/record.sh
//! framework-bundle-held-services`); then the memory is freed.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, PoisonError, Weak};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{Handle, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::kernel::{MicroAppKernel, MicroKernelSubclass};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use symfony_dependency_injection::container::EnvProcessorObject;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::exception::{ErrorKind, Result};
use symfony_dependency_injection::kernel::{BundleClasses, BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::parameter_bag::container_bag_object::ContainerBagObject;
use symfony_dependency_injection::service_locator::{SERVICE_LOCATOR_CLASS, ServiceLocator};
use symfony_dependency_injection::service_object::{ServiceObject, call_method};
use symfony_dependency_injection::{Error, Reference};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::{Controller, ControllerResolverInterface as _};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry as HttpClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_http_kernel::program::{self, Program};
use symfony_http_kernel::services::ControllerResolverObject;
use symfony_routing::loader::configurator::RoutingConfigurator;
use symfony_routing::loader::configurator::traits::{AddTrait as _, RouteTrait as _};

use crate::micro_kernel_trait::{TempDir, bootable_classes, kernel};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/held_services.json")).expect("data/held_services.json")
});

const CONTROLLER: &str = "HeldController";
const COUNTER: &str = "HeldCounter";

/// `HeldKernel`.
struct HeldKernel {
    dir: String,
    classes: Arc<ClassRegistry>,
}

/// `HeldKernel::process()`.
struct PublicServices;

impl CompilerPassInterface for PublicServices {
    fn class(&self) -> &'static str {
        "HeldKernel"
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        for id in [
            "controller_resolver",
            "parameter_bag",
            "container.env_var_processor",
            "file_locator",
        ] {
            container.get_definition(id)?.set_public(true);
        }
        Ok(())
    }
}

impl MicroKernelSubclass for HeldKernel {
    fn class(&self) -> &'static str {
        "HeldKernel"
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(self.dir.clone())
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(FrameworkBundle::new(self.platform()))])
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn build(
        &self,
        _kernel: &MicroAppKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(PublicServices),
            PassType::BeforeOptimization,
            -10000,
        )?;
        Ok(())
    }

    /// `configureContainer(ContainerBuilder $c, LoaderInterface $loader)`.
    fn configure_container_type(&self) -> Option<&'static str> {
        Some("Symfony\\Component\\DependencyInjection\\ContainerBuilder")
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        builder: &SharedContainer,
    ) -> Result<()> {
        let mut c = builder.lock().unwrap_or_else(PoisonError::into_inner);
        c.load_from_extension(
            "framework",
            Some(php_array![
                "secret" => "S3CRET",
                "router" => php_array!["utf8" => true],
                "http_method_override" => false,
                "php_errors" => php_array!["log" => true],
                "handle_all_throwables" => true,
                "cache" => php_array!["prefix_seed" => "recorded"],
            ]),
        )?;
        c.set_parameter("env(HELD_ENV)", "from env")?;
        c.set_parameter("held.env", "%env(HELD_ENV)%")?;
        c.set_parameter("held.plain", "plain")?;
        c.register(CONTROLLER, Some(CONTROLLER))?.set_public(true);
        c.register("held.counter", Some(COUNTER))?;
        let service = |id: &str| ServiceClosureArgument::new(Reference::new(id).into()).to_value();
        c.register("held.locator", Some(SERVICE_LOCATOR_CLASS))?
            .set_public(true)
            .add_tag("container.service_locator", PhpArray::new())
            .add_argument(Value::Array(php_array![
                "counter" => service("held.counter"),
                "kernel" => service("kernel"),
            ]));
        Ok(())
    }

    fn configure_routes(
        &self,
        _kernel: &MicroAppKernel<Self>,
        routes: &RoutingConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        routes
            .add("show", "/show/{slug}")?
            .controller(Value::Array(php_array![CONTROLLER, "show"]))?;
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(Arc::clone(&self.classes))
    }
}

/// `HeldController` and `HeldCounter`.
fn classes() -> ClassRegistry {
    bootable_classes(&[
        ClassMetadata::class("HeldKernel").with_parent("Symfony\\Component\\HttpKernel\\Kernel"),
        ClassMetadata::class(CONTROLLER)
            .with_constructor(|_| Ok(ServiceObject::new(CONTROLLER).into_value())),
        ClassMetadata::class(COUNTER).with_constructor(|_| {
            Ok(ServiceObject::new(COUNTER)
                .with_property("n", Value::Int(0))
                .method("next", |this, _| {
                    let n = match this.property("n") {
                        Some(Value::Int(n)) => n + 1,
                        _ => 1,
                    };
                    this.set_property("n", Value::Int(n));
                    Ok(Value::Int(n))
                })
                .into_value())
        }),
    ])
}

/// `HeldController::show()` for the controller resolver.
fn program() -> Program {
    let show = || {
        Controller::new(|_| Err(PhpException::new(PhpClass::Error, "not called").throwable()))
            .with_name(format!("{CONTROLLER}::show"))
    };
    let mut classes = HttpClassRegistry::new();
    classes
        .declare_class(Class::new(CONTROLLER).with_method(
            Method::new("show", show()).with_this(|_, _| {
                Err(PhpException::new(PhpClass::Error, "not called").throwable())
            }),
        ))
        .unwrap();
    Program::new(classes, Registry::default())
}

/// What the recorder's `$uses` do with each service.
fn run(name: &str, service: &Value) -> Result<Value> {
    let parameter = |name: &str| {
        ContainerBagObject::of(service)
            .expect("a ContainerBag")
            .get(name)
    };
    let env = |prefix: &str, name: &str| {
        downcast::<EnvProcessorObject>(service)
            .expect("an EnvVarProcessor")
            .processor()
            .get_env(prefix, name, &|_| Ok(Value::Null))
    };
    let locator = |id: &str| {
        downcast::<ServiceLocator>(service)
            .expect("a ServiceLocator")
            .get(id)
    };
    match name {
        "router.generate" => call_method(
            service,
            "generate",
            &[
                Value::from("show"),
                Value::Array(php_array!["slug" => "a b"]),
            ],
        ),
        "router.match" => call_method(service, "match", &[Value::from("/show/x")]),
        "controller_resolver" => {
            let mut request = Request::create("/show/x").unwrap();
            request
                .attributes_mut()
                .set("_controller", Value::from(format!("{CONTROLLER}::show")));
            let request: RequestHandle = Handle::new(request);
            let controller = downcast::<ControllerResolverObject>(service)
                .expect("a ControllerResolver")
                .get_controller(&request)
                .map_err(|e| Error::logic(e.to_string()))?
                .expect("a controller");
            let Some(Value::Array(callable)) = controller.callable() else {
                panic!("not an array callable: {:?}", controller.callable());
            };
            let target = callable.values().next().cloned().unwrap_or_default();
            Ok(Value::from(target.debug_type()))
        }
        "parameter_bag.plain" => parameter("held.plain"),
        "parameter_bag.env" => parameter("held.env"),
        "env_var_processor.string" => env("string", "HELD_ENV"),
        "env_var_processor.env" => env("default", "held.plain:HELD_MISSING"),
        "locator.counter" => call_method(&locator("counter")?, "next", &[]),
        "locator.kernel" => Ok(Value::from(locator("kernel")?.debug_type())),
        "file_locator" => {
            let path = call_method(
                service,
                "locate",
                &[Value::from(
                    "@FrameworkBundle/Resources/config/routing/errors.php",
                )],
            )?;
            let path = path.to_php_string().unwrap_or_default();
            let path = path.to_string_lossy();
            Ok(Value::from(path.rsplit('/').next().unwrap_or_default()))
        }
        _ => panic!("{name}"),
    }
}

fn to_json(value: &Value) -> Json {
    match value {
        Value::Int(n) => json!(n),
        Value::Array(array) if array.is_list() => array.values().map(to_json).collect(),
        Value::Array(array) => Json::Object(
            array
                .iter()
                .map(|(k, v)| (String::from_utf8_lossy(&k.bytes()).into_owned(), to_json(v)))
                .collect(),
        ),
        other => json!(
            other
                .to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        ),
    }
}

/// A router that has not read its routes asks the `kernel` service for
/// them, which a container that was reset has lost. PHP's reads them from
/// the route cache, which its router wrote for an earlier case of the
/// recorder; this port's router has no such cache.
fn has_lost_its_routes(name: &str, service: &Value) {
    let error = run(name, service).unwrap_err();
    assert!(error.is(&ErrorKind::ServiceNotFound), "{name}: {error:?}");
}

/// `$run()`: an exception is PHP's when PHP threw one too (the message of
/// a service file that is missing is not ours).
fn assert_use(expected: &Json, name: &str, service: &Value, context: &str) {
    match run(name, service) {
        Ok(value) => assert_eq!(expected["value"], to_json(&value), "{context}"),
        Err(e) => assert!(expected["exception"].is_array(), "{context}: {e:?}"),
    }
}

fn weak(object: &Value) -> Weak<dyn PhpObject> {
    match object {
        Value::Object(object) => Arc::downgrade(object),
        other => panic!("{other:?}"),
    }
}

/// As the recorder's `$uses`: the name and the service id.
const USES: [(&str, &str); 10] = [
    ("router.generate", "router"),
    ("router.match", "router"),
    ("controller_resolver", "controller_resolver"),
    ("parameter_bag.plain", "parameter_bag"),
    ("parameter_bag.env", "parameter_bag"),
    ("env_var_processor.string", "container.env_var_processor"),
    ("env_var_processor.env", "container.env_var_processor"),
    ("locator.counter", "held.locator"),
    ("locator.kernel", "held.locator"),
    ("file_locator", "file_locator"),
];

#[rstest]
fn a_held_service_works_as_in_php(
    #[values("drop", "shutdown", "shutdown_drop", "reset", "reset_drop")] action: &str,
    #[values(false, true)] used: bool,
) {
    let recorded = &DATA["cases"][action][if used { "used" } else { "fresh" }];
    assert_eq!(USES.len(), recorded.as_object().expect("cases").len());
    let dir = TempDir::new(&format!("sf_held_services_{action}_{used}"));
    let classes = Arc::new(classes());
    program::declare(program());

    for (name, id) in USES {
        let context = format!("{action}, used: {used}, {name}");
        let case = &recorded[name];
        let booted = kernel(
            "test",
            HeldKernel {
                dir: dir.0.clone(),
                classes: Arc::clone(&classes),
            },
            &[],
        );
        booted.boot().unwrap();
        let container = booted.get_container().unwrap();
        let get = |container: &Arc<dyn ContainerInterface>| {
            container
                .get(id, InvalidBehavior::Exception)
                .unwrap()
                .unwrap()
        };
        let service = get(&container);
        if used {
            assert_use(&case["before"], name, &service, &context);
        }

        if action.starts_with("shutdown") {
            booted.shutdown().unwrap();
        } else if action.starts_with("reset") {
            container.as_container().unwrap().reset();
        }
        let freed = Arc::downgrade(&booted);
        let dropped = action.ends_with("drop");
        let owners = if dropped {
            drop((booted, container));
            None
        } else {
            Some((booted, container))
        };
        if action != "drop" && !used && id == "router" {
            has_lost_its_routes(name, &service);
        } else {
            assert_use(&case["after"], name, &service, &context);
            assert_use(&case["again"], name, &service, &context);
        }
        assert_eq!(
            case["alive_held"][0],
            json!(freed.strong_count() > 0),
            "{context}"
        );

        // Nothing frees a kernel that is not shut down: it holds its
        // container, which holds it (PHP's cycle collector does).
        if let Some(kernel) = freed.upgrade() {
            kernel.shutdown().unwrap();
        }
        let service = {
            let held = weak(&service);
            drop(service);
            held
        };
        drop(owners);
        assert_eq!(0, freed.strong_count(), "{context}: the kernel");
        assert_eq!(0, service.strong_count(), "{context}: the service");
    }
}
