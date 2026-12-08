//! Replays `data/kernel.json` (`scripts/record.sh framework-bundle-kernel`):
//! a `MicroKernelTrait` kernel with `FrameworkBundle`, booted by PHP on a
//! project that requires only symfony/framework-bundle and
//! symfony/console. The kernel here builds and compiles its container on
//! the class registry PHP's autoloader gave (every class PHP declared),
//! and the compiled container must dump to the same XML.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php_value::vectors::decode;
use php_value::{PhpArray, Value, php_array};
use serde_json::Value as Json;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
    PropertyMetadata, Visibility,
};
use symfony_dependency_injection::dumper::XmlDumper;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleClasses};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dotenv::Globals;
use symfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use symfony_http_kernel::kernel::{Kernel, KernelMethods as _};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-framework-kernel-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("project")).expect("root");
    let real = symfony_finder::fs::realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

fn text(json: &Json) -> Option<String> {
    json.as_str().map(str::to_owned)
}

fn strings(json: &Json) -> Vec<String> {
    json.as_array()
        .map_or_else(Vec::new, |a| a.iter().filter_map(text).collect())
}

/// A recorded value, or `None` for one PHP could not encode.
fn value(json: &Json) -> Option<Value> {
    if json.is_null() || json.get(0).and_then(Json::as_str) == Some("unsupported") {
        return None;
    }
    decode(json).ok()
}

fn attributes(json: &Json) -> Vec<AttributeMetadata> {
    json.as_array()
        .into_iter()
        .flatten()
        .map(|a| AttributeMetadata {
            class: text(&a[0]).expect("attribute class"),
            arguments: match value(&a[1]) {
                Some(Value::Array(arguments)) => arguments,
                _ => PhpArray::new(),
            },
        })
        .collect()
}

fn visibility(json: &Json) -> Visibility {
    match json.as_str() {
        Some("protected") => Visibility::Protected,
        Some("private") => Visibility::Private,
        _ => Visibility::Public,
    }
}

fn class(json: &Json) -> ClassMetadata {
    let name = text(&json["name"]).expect("class name");
    let mut class = ClassMetadata::class(&name);
    class.kind = match json["kind"].as_str() {
        Some("interface") => ClassKind::Interface,
        Some("trait") => ClassKind::Trait,
        Some("enum") => ClassKind::Enum,
        _ => ClassKind::Class,
    };
    class.is_internal = json["internal"].as_bool().unwrap_or(false);
    class.parent = text(&json["parent"]);
    class.interfaces = strings(&json["interfaces"]);
    if class.is_internal {
        return class;
    }
    class.file = text(&json["file"]).map(|f| f.replace("ROOT", &ROOT));
    class.is_abstract = json["abstract"].as_bool().unwrap_or(false);
    class.is_final = json["final"].as_bool().unwrap_or(false);
    class.traits = strings(&json["traits"]);
    class.doc_comment = text(&json["doc"]);
    class.attributes = attributes(&json["attributes"]);
    class.methods = json["methods"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| MethodMetadata {
            name: text(&m["name"]).expect("method name"),
            visibility: visibility(&m["visibility"]),
            is_static: m["static"].as_bool().unwrap_or(false),
            is_abstract: m["abstract"].as_bool().unwrap_or(false),
            parameters: m["parameters"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| ParameterMetadata {
                    name: text(&p["name"]).expect("parameter name"),
                    type_: text(&p["type"]),
                    default: value(&p["default"]),
                    is_optional: p["optional"].as_bool().unwrap_or(false),
                    is_variadic: p["variadic"].as_bool().unwrap_or(false),
                    is_by_reference: p["reference"].as_bool().unwrap_or(false),
                    attributes: attributes(&p["attributes"]),
                })
                .collect(),
            return_type: text(&m["return"]),
            returns: value(&m["returns"]),
            doc_comment: text(&m["doc"]),
            attributes: attributes(&m["attributes"]),
            ..MethodMetadata::default()
        })
        .collect();
    class.properties = json["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| PropertyMetadata {
            name: text(&p["name"]).expect("property name"),
            visibility: visibility(&p["visibility"]),
            is_static: p["static"].as_bool().unwrap_or(false),
            is_readonly: p["readonly"].as_bool().unwrap_or(false),
            type_: text(&p["type"]),
            attributes: attributes(&p["attributes"]),
            default: value(&p["default"]),
            ..PropertyMetadata::default()
        })
        .collect();
    class.constants = json["constants"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| Some((text(&c[0])?, value(&c[1])?)))
        .collect();
    class
}

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes the bundles create by class.
pub(crate) fn classes() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    for entry in DATA["classes"].as_array().expect("classes") {
        registry.add_class(class(entry));
    }
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    symfony_console_dependency_injection::register_classes(&mut registry);
    registry
}

/// `vendor/composer/installed.php` of the recorded install.
pub(crate) fn install() {
    let versions: Vec<(String, Option<String>)> = DATA["versions"]
        .as_object()
        .expect("versions")
        .iter()
        .map(|(name, version)| (name.clone(), text(version)))
        .collect();
    symfony_config::composer::set_installed_versions(
        versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())),
    );
}

/// `RecordedKernel`.
struct RecordedKernel {
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for RecordedKernel {
    fn class(&self) -> &'static str {
        "RecordedKernel"
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/project", *ROOT))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn symfony_dependency_injection::kernel::BundleInterface>>> {
        Ok(vec![Arc::new(
            symfony_framework_bundle::FrameworkBundle::new(self.platform()),
        )])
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
        builder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .load_from_extension(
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
        Ok(())
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    install();

    let kernel = AbstractKernel::with_globals(
        "test",
        false,
        Kernel::wrap(MicroKernel::new(RecordedKernel {
            classes: Arc::new(classes()),
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let mut container = container.lock().unwrap();
    container.compile(false).unwrap();
    let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
    // The port reads the packages' own files from `vendor://`.
    let xml = xml
        .to_string_lossy()
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    let expected = text(&DATA["container"]).expect("container");
    if xml != expected {
        let diff: Vec<String> = diff_lines(&expected, &xml);
        panic!("{} lines differ:\n{}", diff.len(), diff.join("\n"));
    }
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
