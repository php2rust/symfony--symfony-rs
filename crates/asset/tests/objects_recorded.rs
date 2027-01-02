//! A package, a version strategy and a context of an application, in the
//! services of the component, as `oracle/recorders/asset_objects.php`
//! recorded them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_asset::bundle::services::register_classes;
use php2rs_rustfony_asset::service_object::{
    CONTEXT_INTERFACE, PACKAGE_INTERFACE, PACKAGES, VERSION_STRATEGY_INTERFACE,
};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_dependency_injection::class_metadata::ClassRegistry;

/// The methods of an application's class.
type Methods = fn(&str, &str) -> Option<Result<Value, Thrown>>;

/// An object of an application's class, which implements `interface`.
#[derive(Debug)]
struct Own {
    class: &'static str,
    interface: &'static str,
    methods: Methods,
}

impl PhpObject for Own {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == self.class || class == self.interface
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let path = arguments.first().and_then(Value::to_php_string);
        (self.methods)(name, &path.unwrap_or_default().to_string_lossy())
    }
}

fn strategy() -> Value {
    Value::new_object(Own {
        class: "OwnStrategy",
        interface: VERSION_STRATEGY_INTERFACE,
        methods: |name, path| match (name, path) {
            ("getVersion", _) => Some(Ok(format!("v-{path}").into())),
            ("applyVersion", "missing.css") => {
                Some(Err(Thrown::new("DomainException", "No missing.css", 7)))
            }
            ("applyVersion", _) => Some(Ok(format!("{path}?v-{path}").into())),
            _ => None,
        },
    })
}

fn context() -> Value {
    Value::new_object(Own {
        class: "OwnContext",
        interface: CONTEXT_INTERFACE,
        methods: |name, _| match name {
            "getBasePath" => Some(Ok("/shop".into())),
            "isSecure" => Some(Ok(true.into())),
            _ => None,
        },
    })
}

fn package() -> Value {
    Value::new_object(Own {
        class: "OwnPackage",
        interface: PACKAGE_INTERFACE,
        methods: |name, path| match name {
            "getVersion" => Some(Ok("own".into())),
            "getUrl" => Some(Ok(format!("/own/{path}").into())),
            _ => None,
        },
    })
}

/// The recorder's `$packages`.
fn packages() -> Value {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let construct = |class: &str, arguments: &PhpArray| {
        let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
        constructor.call(arguments).unwrap()
    };
    let path = construct(
        "Symfony\\Component\\Asset\\PathPackage",
        &php_array!["assets", strategy(), context()],
    );
    let url = construct(
        "Symfony\\Component\\Asset\\UrlPackage",
        &php_array![
            php_array!["http://a.example", "https://b.example"],
            strategy(),
            context()
        ],
    );
    construct(
        PACKAGES,
        &php_array![path, php_array!["own" => package(), "url" => url]],
    )
}

#[rstest]
#[case::the_url_of_an_own_strategy(0)]
#[case::the_version_of_an_own_strategy(1)]
#[case::an_exception_of_an_own_strategy(2)]
#[case::the_url_of_an_own_package(3)]
#[case::the_version_of_an_own_package(4)]
#[case::a_secure_own_context(5)]
fn the_objects_of_an_application_work_as_in_php(#[case] index: usize) {
    let cases: Json = serde_json::from_str(include_str!("data/objects.json")).unwrap();
    let case = &cases[index];
    let text = |key: &str| case[key].as_str().map_or(Value::Null, Value::from);
    let packages = packages();
    let result = packages
        .as_object()
        .unwrap()
        .call_method(
            case["method"].as_str().unwrap(),
            &[text("path"), text("package")],
        )
        .unwrap();
    let mut replayed = match result {
        Ok(value) => json!({"gives": value.to_php_string().unwrap().to_string_lossy()}),
        Err(thrown) => json!({
            "throws": thrown.class,
            "message": thrown.message.to_string_lossy(),
            "code": thrown.code,
        }),
    };
    for key in ["method", "path", "package"] {
        replayed[key] = case[key].clone();
    }
    assert_eq!(&replayed, case);
}
