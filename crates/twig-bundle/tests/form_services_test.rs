//! The form services of a container, built and compiled from
//! `FrameworkBundle`'s and `TwigBundle`'s `form.php` service files with
//! `FormPass`, render a form as PHP does (`data/form_services.json`,
//! `scripts/record.sh twig-bundle-form-services`).
//!
//! The container has what the two files need around them: a request
//! stack, a property accessor, and a `twig` service with the bridge's form
//! themes (`vendor://`), `FormExtension`, `TranslationExtension` and a
//! runtime loader over the `twig.runtime` services, as `TwigBundle`
//! wires them. The validator's form services are removed, as
//! `FrameworkExtension` removes the validator extension and guesser when
//! symfony/validator is absent (the validator's form extensions are not
//! ported), and so is the HTML sanitizer extension.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::Reference;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::{Pass, PassType, ServiceLocatorTagPass};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::loader::{PhpFileLoader, SharedContainer, shared};
use symfony_form::dependency_injection::FormPass;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::extension::core::types::{choice_type, form_type, text_type};
use symfony_form::form_builder_interface::BuilderChild;
use symfony_twig_bridge::extension::TranslationExtension;
use symfony_twig_bridge::extension::form_extension::{FORM_RENDERER, FormRendererRuntime};
use symfony_twig_bridge::service::EnvironmentObject;

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/form_services.json")).expect("form_services.json")
});

/// The classes: the Twig, form, locator, property accessor and request
/// stack constructors.
fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_twig_bundle::services::register_classes(&mut registry);
    php2rs_rustfony_twig_bundle::bridge_services::register_classes(&mut registry);
    symfony_form::dependency_injection::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    symfony_property_access::dependency_injection::register_classes(&mut registry);
    symfony_framework_bundle::http_services::register_classes(&mut registry);
    registry
}

/// `$loader->load('form.php')` of a bundle's `Resources/config`.
fn load(
    container: &SharedContainer,
    dir: &str,
    files: Vec<(String, symfony_dependency_injection::loader::PhpFile)>,
) {
    let dir = format!("vendor://{dir}");
    let loader = PhpFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([dir.as_bytes()])),
        None,
        false,
    );
    for (path, php) in files {
        loader.register(&path, php);
    }
    loader
        .load(&Value::from("form.php"), None)
        .expect("form.php");
}

/// What `CacheBundle` gives `form.php`'s cache.
fn prepare_cache(c: &mut ContainerBuilder) {
    c.set_parameter("kernel.build_dir", "/build")
        .expect("kernel.build_dir");
    // CacheBundle's, the parent of `cache.form`.
    c.register(
        "cache.system",
        Some("Symfony\\Component\\Cache\\Adapter\\ArrayAdapter"),
    )
    .expect("cache.system");
}

/// The compiled container, shared: its service locators and iterators
/// resolve through it later.
fn container() -> SharedContainer {
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(Arc::new(registry()));
    builder
        .add_compiler_pass(Pass::new(FormPass::new()), PassType::BeforeOptimization, 0)
        .expect("addCompilerPass");
    let container = shared(builder);
    load(
        &container,
        symfony_framework_bundle::resources::config::CONFIG_DIR,
        symfony_framework_bundle::resources::config::php_files(),
    );
    load(
        &container,
        php2rs_rustfony_twig_bundle::resources::config::CONFIG_DIR,
        php2rs_rustfony_twig_bundle::resources::config::php_files(),
    );
    let mut c = container.lock().expect("container");
    prepare_cache(&mut c);
    for id in [
        "form.type_extension.form.validator",
        "form.type_guesser.validator",
        "form.type_extension.repeated.validator",
        "form.type_extension.submit.validator",
        "form.type_extension.upload.validator",
        "form.type_extension.form.html_sanitizer",
    ] {
        c.remove_definition(id);
    }

    c.register(
        "request_stack",
        Some(symfony_http_foundation::request_stack_object::CLASS),
    )
    .expect("request_stack");
    c.register(
        "property_accessor",
        Some("Symfony\\Component\\PropertyAccess\\PropertyAccessor"),
    )
    .expect("property_accessor");
    c.set_parameter(
        "twig.form.resources",
        Value::Array(PhpArray::list([Value::from("form_div_layout.html.twig")])),
    )
    .expect("twig.form.resources");
    c.register(
        "twig.loader",
        Some(symfony_twig_bridge::service::FILESYSTEM_LOADER),
    )
    .expect("twig.loader")
    .set_arguments(
        php_array![0 => Value::Array(PhpArray::list([Value::from(format!(
            "vendor://{}",
            symfony_twig_bridge::form::templates::DIRECTORY
        ))]))],
    );
    c.register("twig.extension.trans", Some(TranslationExtension::CLASS))
        .expect("twig.extension.trans")
        .set_arguments(php_array![0 => Value::Null]);
    let runtimes = ServiceLocatorTagPass::register(
        &mut c,
        &php_array![FORM_RENDERER => Value::from(Reference::new("twig.form.renderer"))],
        None,
    )
    .expect("locator");
    c.register(
        "twig.runtime_loader",
        Some(symfony_twig_bridge::service::CONTAINER_RUNTIME_LOADER),
    )
    .expect("twig.runtime_loader")
    .set_arguments(php_array![0 => Value::from(runtimes)]);
    let twig = c
        .register("twig", Some(symfony_twig_bridge::service::ENVIRONMENT))
        .expect("twig");
    twig.set_arguments(php_array![
        0 => Value::from(Reference::new("twig.loader")),
        1 => Value::Array(php_array!["strict_variables" => true]),
    ])
    .set_public(true);
    for (method, id) in [
        ("addExtension", "twig.extension.form"),
        ("addExtension", "twig.extension.trans"),
        ("addRuntimeLoader", "twig.runtime_loader"),
    ] {
        twig.add_method_call(
            method,
            php_array![0 => Value::from(Reference::new(id))],
            false,
        )
        .expect("method call");
    }
    c.get_definition("form.factory")
        .expect("form.factory")
        .set_public(true);

    c.compile(false).expect("compile");
    c.set_shared(Arc::downgrade(&container));
    drop(c);
    container
}

/// `$container->get($id)`.
fn get(container: &SharedContainer, id: &str) -> Value {
    container
        .lock()
        .expect("container")
        .get(id, InvalidBehavior::Exception)
        .expect(id)
        .expect("a service")
}

#[test]
fn the_form_services_render_a_form() {
    let container = container();
    let factory = get(&container, "form.factory");
    let factory = form_factory_of(&factory).expect("a form factory");
    let builder = factory
        .create_named_builder(
            "form",
            form_type::CLASS,
            Value::Array(php_array!["name" => "Ann", "color" => "b"]),
            PhpArray::new(),
        )
        .expect("createNamedBuilder");
    builder
        .add(
            BuilderChild::Name("name".to_owned()),
            Some(text_type::CLASS),
            PhpArray::new(),
        )
        .expect("add name");
    builder
        .add(
            BuilderChild::Name("color".to_owned()),
            Some(choice_type::CLASS),
            php_array!["choices" => Value::Array(php_array!["Red" => "r", "Blue" => "b"])],
        )
        .expect("add color");
    let view = builder
        .get_form()
        .expect("getForm")
        .create_view(None)
        .expect("createView");

    let twig = get(&container, "twig");
    let twig = EnvironmentObject::of(&twig).expect("an environment");
    let html = twig
        .with_environment(|environment| {
            let renderer = environment.runtime_of::<FormRendererRuntime>(FORM_RENDERER)?;
            renderer
                .render_block(&view, "form", PhpArray::new())
                .map_err(Into::into)
        })
        .expect("render");

    assert_eq!(DATA["form"].as_str().expect("form"), html);
}
