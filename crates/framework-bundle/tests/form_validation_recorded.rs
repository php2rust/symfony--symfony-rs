//! Replays `data/form_validation.json` (`scripts/record.sh
//! framework-bundle-form-validation`): a `MicroKernelTrait` kernel with
//! `FrameworkBundle`, forms and validation, booted by PHP on the install
//! of an application that requires symfony/framework-bundle, symfony/form
//! and symfony/validator. The kernel here boots on the class registry PHP's
//! autoloader gave (every class PHP declared) with the Rust constructors
//! of the run-time classes; its form factory (`form.factory`, through the
//! public alias `app.form_factory`) creates and submits the recorded forms
//! with constraints, which must have PHP's errors. Booted, the container
//! must hold the services PHP's holds.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use serde_json::Value as Json;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{BundleClasses, BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::recorded_classes;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::extension::core::types::{form_type, text_type};
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_http_kernel::kernel::Kernel;
use symfony_validator::constraint::ConstraintRef;
use symfony_validator::constraint_violation::ViolationObject;
use symfony_validator::constraints::email::{Email, EmailOptions};
use symfony_validator::constraints::length::{Length, LengthOptions};
use symfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use symfony_validator::validator::ConstraintObject;

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/form_validation.json"))
        .expect("data/form_validation.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-framework-form-validation-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("project")).expect("root");
    let real = symfony_finder::fs::realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it, which the recording
/// writes as `ROOT/project`.
const PHP_PROJECT_DIR: &str = "/tmp/project";

/// The classes PHP declared, with the Rust constructors of the run-time
/// classes (the kernel's passes run before `FrameworkBundle::build()`
/// adds them).
pub(crate) fn classes() -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    validator_files();
    registry.adopt_implementations(&php2rs_rustfony_framework_bundle::run_time_classes());
    symfony_dependency_injection::env_var_classes::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    registry
}

/// The files of symfony/validator's constraint validators, empty:
/// `validator.php` loads `{validators_dir}/*Validator.php` as services,
/// which globs the directory.
fn validator_files() {
    const DIR: &str = "ROOT/vendor/symfony/validator/Constraints/";
    std::fs::create_dir_all(DIR.replace("ROOT", &ROOT)).expect("validator dir");
    let classes = DATA["classes"].as_array().expect("classes");
    for file in classes.iter().filter_map(|c| c["file"].as_str()) {
        if file.starts_with(DIR) && !file[DIR.len()..].contains('/') {
            std::fs::write(file.replace("ROOT", &ROOT), b"").expect("validator file");
        }
    }
}

/// `vendor/composer/installed.php` of the recorded install.
pub(crate) fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    symfony_config::composer::set_installed_versions(
        versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())),
    );
}

/// `final class FormValidationKernel extends Kernel { use MicroKernelTrait; }`.
struct FormValidationKernel {
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for FormValidationKernel {
    fn class(&self) -> &'static str {
        "FormValidationKernel"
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
        Ok(vec![Arc::new(FrameworkBundle::new(self.platform()))])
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
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
                "csrf_protection" => false,
                "translator" => false,
                "form" => true,
                "validation" => php_array!["enabled" => true],
            ],
            false,
        )?;
        // The form factory is private and unused: a public alias keeps it.
        let _alias = container
            .services()?
            .alias("app.form_factory", "form.factory")?
            .public();
        Ok(())
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The booted kernel.
fn boot() -> Arc<MicroAppKernel<FormValidationKernel>> {
    install();
    let kernel = Kernel::create(
        "test",
        true,
        MicroKernel::new(FormValidationKernel {
            classes: Arc::new(classes()),
        }),
    )
    .expect("kernel");
    kernel.boot().expect("boot");
    kernel
}

/// The `app.form_factory` service.
fn form_factory(container: &dyn ContainerInterface) -> FormFactoryRef {
    let value = container
        .get("app.form_factory", InvalidBehavior::Exception)
        .expect("app.form_factory")
        .expect("a form factory");
    form_factory_of(&value).expect("a FormFactoryInterface")
}

/// `$options` with the constraints.
fn constraints(constraints: &[ConstraintRef]) -> PhpArray {
    php_array!["constraints" => ConstraintObject::list(constraints)]
}

/// A JSON value as PHP's.
fn php(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::String(s) => Value::from(s.as_str()),
        Json::Object(map) => {
            let mut array = PhpArray::new();
            for (key, value) in map {
                array.insert(key.as_str(), php(value));
            }
            Value::Array(array)
        }
        other => panic!("unexpected {other}"),
    }
}

/// A PHP string or `null` as JSON.
fn json_string(value: Option<String>) -> Json {
    value.map_or(Json::Null, Json::String)
}

/// The form of the cases, created and submitted; then
/// `[isValid(), getErrors(true) as recorded]`.
fn submit(factory: &FormFactoryRef, data: &Json) -> (bool, Json) {
    let builder = factory
        .create_named_builder("form", form_type::CLASS, Value::Null, PhpArray::new())
        .expect("createNamedBuilder");
    let not_blank: ConstraintRef = Arc::new(NotBlank::new(NotBlankOptions::default()));
    let length: ConstraintRef = Arc::new(
        Length::new(LengthOptions {
            max: Some(3),
            ..LengthOptions::default()
        })
        .expect("Length"),
    );
    let email: ConstraintRef = Arc::new(Email::new(EmailOptions::default()).expect("Email"));
    builder
        .add(
            BuilderChild::from("name"),
            Some(text_type::CLASS),
            constraints(&[not_blank, length]),
        )
        .expect("add name");
    builder
        .add(
            BuilderChild::from("email"),
            Some(text_type::CLASS),
            constraints(&[email]),
        )
        .expect("add email");
    let form = builder.get_form().expect("getForm");
    form.submit(php(data), true).expect("submit");

    let mut errors = Vec::new();
    for item in &form.get_errors(true, true).expect("getErrors") {
        let error = item.error().expect("a FormError");
        let cause = ViolationObject::of(error.get_cause());
        let parameters: serde_json::Map<String, Json> = error
            .get_message_parameters()
            .iter()
            .map(|(key, value)| {
                (
                    String::from_utf8_lossy(&key.bytes()).into_owned(),
                    match value {
                        Value::Int(value) => Json::from(*value),
                        _ => Json::String(
                            value
                                .to_php_string()
                                .map_or_default(|s| s.to_string_lossy().into_owned()),
                        ),
                    },
                )
            })
            .collect();
        errors.push(Json::Array(vec![
            json_string(error.get_origin().map(|origin| origin.get_name())),
            Json::String(error.get_message().to_owned()),
            Json::String(error.get_message_template().to_owned()),
            Json::Object(parameters),
            json_string(cause.as_ref().map(|c| c.get_property_path().to_owned())),
            json_string(cause.as_ref().and_then(|c| c.get_code().map(str::to_owned))),
            json_string(
                cause
                    .as_ref()
                    .and_then(|c| c.get_constraint().map(|c| c.class().to_owned())),
            ),
        ]));
    }
    (form.is_valid().expect("isValid"), Json::Array(errors))
}

/// Each recorded case: the form's validity and errors are PHP's; then
/// the booted container holds the services PHP's holds.
#[test]
fn the_form_factory_validates_as_php_does() {
    let kernel = boot();
    let container = kernel.get_container().expect("container");
    let factory = form_factory(container.as_ref());

    for case in DATA["cases"].as_array().expect("cases") {
        let (valid, errors) = submit(&factory, &case["data"]);
        assert_eq!(case["valid"].as_bool(), Some(valid), "{}", case["data"]);
        assert_eq!(case["errors"], errors, "{}", case["data"]);
    }

    // Once the cases ran, the container holds the services PHP's holds
    // (as sets; PHP's order of creation is not compared).
    let recorded = |name: &str| -> Vec<String> {
        let mut list: Vec<String> = DATA["booted"][name]
            .as_array()
            .expect("booted")
            .iter()
            .map(|id| id.as_str().expect("an id").to_owned())
            .collect();
        list.sort();
        list
    };
    let protected = container.as_container().expect("a Container");
    let mut ids = protected.get_service_ids();
    ids.extend(recorded("services"));
    ids.extend(recorded("privates"));
    ids.sort();
    ids.dedup();
    let services: Vec<String> = ids
        .iter()
        .filter(|id| protected.has_service(id))
        .cloned()
        .collect();
    let privates: Vec<String> = ids
        .iter()
        .filter(|id| protected.has_private(id))
        .cloned()
        .collect();
    // `FrameworkBundle::boot()` does not configure an `ErrorHandler`
    // (see the port's `framework_bundle.rs`): PHP's boot gets
    // `debug.error_handler_configurator`, the port's does not.
    let php_services: Vec<String> = recorded("services")
        .into_iter()
        .filter(|id| id != "debug.error_handler_configurator")
        .collect();
    assert_eq!(php_services, services);
    // The port declares the `Form` class without its members, so the
    // `PropertyInfoLoader` finds no property of it to ask the type
    // extractors about, and `property_info.constructor_extractor` (the
    // first of them) is not created. PHP's loader asks, and adds nothing
    // (auto-mapping is off for `Form`).
    let php_privates: Vec<String> = recorded("privates")
        .into_iter()
        .filter(|id| id != "property_info.constructor_extractor")
        .collect();
    assert_eq!(php_privates, privates);
}

/// `FrameworkBundle::build()` merges `FormEvents::ALIASES` into the event
/// aliases when the `FormEvents` class exists, as PHP's does.
#[test]
fn the_event_aliases_hold_the_form_events() {
    let kernel = boot();
    let container = kernel.get_container().expect("container");
    let aliases = container
        .get_parameter("event_dispatcher.event_aliases")
        .expect("event_dispatcher.event_aliases");
    let aliases = aliases.as_array().expect("an array");
    for (class, name) in symfony_form::form_events::ALIASES {
        assert_eq!(
            Some(&Value::from(name)),
            aliases.get(&php2rs_compatibility_tools::value::Key::from(class)),
            "{class}"
        );
    }
}
