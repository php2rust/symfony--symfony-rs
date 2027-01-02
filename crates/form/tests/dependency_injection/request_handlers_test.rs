//! A request handler of an application's own class, and form types that the
//! factory makes itself, as `oracle/recorders/form_request_handlers.php`
//! recorded them.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_form::dependency_injection::services::{
    form_type_extension_of, register_classes,
};
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::objects::factory::factory_value;
use php2rs_rustfony_form::{forms, php};
use rstest::{fixture, rstest};
use serde_json::{Map, Value as Json, json};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::to_thrown;
use symfony_type_info::class_table;

const FORM: &str = "Symfony\\Component\\Form";
const TEXT_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TextType";
const FILE_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType";
const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";

type Given = Result<Value, Thrown>;

/// An object of the recorder's classes.
#[derive(Debug)]
enum Own {
    ListHandler,
    PlainType,
    NotAType,
}

impl PhpObject for Own {
    fn class(&self) -> &str {
        match self {
            Self::ListHandler => "ListHandler",
            Self::PlainType => "PlainType",
            Self::NotAType => "NotAType",
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        match self {
            Self::ListHandler => class == format!("{FORM}\\RequestHandlerInterface"),
            Self::PlainType => class == format!("{FORM}\\FormTypeInterface"),
            Self::NotAType => false,
        }
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Given> {
        Some(match (self, name) {
            (Self::ListHandler, "handleRequest") => handle(&arguments[0], &arguments[1]),
            (Self::ListHandler, "isFileUpload") if string(&arguments[0]) == "broken" => {
                Err(Thrown::new("DomainException", "No uploads today.", 7))
            }
            (Self::ListHandler, "isFileUpload") => {
                Ok(string(&arguments[0]).starts_with("file:").into())
            }
            (Self::ListHandler, "getUploadFileError") => {
                let is_partial = string(&arguments[0]) == "file:partial";
                Ok(if is_partial { 3.into() } else { Value::Null })
            }
            (Self::PlainType, "getParent") => Ok(TEXT_TYPE.into()),
            (Self::PlainType, "getBlockPrefix") => Ok("shop_plain".into()),
            _ => return None,
        })
    }
}

fn handle(form: &Value, request: &Value) -> Given {
    let name = string(&call(form, "getName", &[])?);
    let Some(request) = request.as_array() else {
        let message = format!("Not a list for {name}.");
        return Err(Thrown::new("DomainException", message, 6));
    };
    if let Some(data) = request.get(&name.as_str().into()) {
        call(form, "submit", &[data.clone(), false.into()])?;
    }
    Ok(Value::Null)
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Given {
    let object = object.as_object().unwrap();
    let missing = || panic!("{}::{method}()", object.class());
    object
        .call_method(method, arguments)
        .unwrap_or_else(missing)
}

/// The text of a string; the empty text for other values.
fn string(value: &Value) -> String {
    let Value::String(text) = value else {
        return String::new();
    };
    text.to_string_lossy().into_owned()
}

/// `new $class(...$arguments)` of a service class of the component.
fn construct(class: &str, arguments: &PhpArray) -> Given {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let class = registry.class(&format!("{FORM}\\{class}")).unwrap();
    let constructor = class.constructor.clone().unwrap();
    constructor.call(arguments).map_err(to_thrown)
}

fn http_foundation_extension(handler: Value) -> Given {
    construct(
        "Extension\\HttpFoundation\\Type\\FormTypeHttpFoundationExtension",
        &php_array![handler],
    )
}

/// What `json_encode()` writes for `value`.
fn to_json(value: &Value) -> Json {
    match value {
        Value::Bool(value) => json!(value),
        Value::Array(array) if array.is_list() => array.values().map(to_json).collect(),
        Value::Array(array) => {
            let entry = |(key, value): (&Key, &Value)| (string(&key.to_value()), to_json(value));
            Json::Object(array.iter().map(entry).collect::<Map<_, _>>())
        }
        Value::String(_) => json!(string(value)),
        _ => Json::Null,
    }
}

fn attempt(given: Result<Json, Thrown>) -> Json {
    match given {
        Ok(value) => json!({ "gives": value }),
        Err(error) => json!({
            "class": error.class,
            "message": error.message.to_string_lossy(),
            "code": error.code,
        }),
    }
}

fn recorded(part: &str, case: &str) -> Json {
    let data: Json = serde_json::from_str(include_str!("../data/request_handlers.json")).unwrap();
    data[part][case].clone()
}

#[fixture]
fn handler() -> Value {
    Value::new_object(Own::ListHandler)
}

/// A factory whose forms have the handler.
#[fixture]
fn factory(handler: Value) -> Value {
    let extension = http_foundation_extension(handler).unwrap();
    let mut builder = forms::create_form_factory_builder();
    builder.add_type_extension(&form_type_extension_of(&extension).unwrap());
    let factory: FormFactoryRef = builder.get_form_factory();
    factory_value(&factory)
}

/// `createNamedBuilder($name, FormType::class)`.
fn builder(factory: &Value, name: &str) -> Value {
    call(
        factory,
        "createNamedBuilder",
        &[name.into(), FORM_TYPE.into()],
    )
    .unwrap()
}

fn answer(factory: &Value, request: Value) -> Result<Json, Thrown> {
    let builder = builder(factory, "order");
    call(&builder, "add", &["note".into(), TEXT_TYPE.into()])?;
    call(&builder, "add", &["picture".into(), FILE_TYPE.into()])?;
    let form = call(&builder, "getForm", &[])?;
    call(&form, "handleRequest", &[request])?;
    let errors = call(&form, "getErrors", &[true.into()])?;
    let errors = errors.as_object().unwrap().traverse().unwrap()?;
    let errors: Json = errors
        .iter()
        .map(|(_, error)| to_json(&call(error, "getMessage", &[]).unwrap()))
        .collect();
    Ok(json!({
        "data": to_json(&call(&form, "getData", &[])?),
        "submitted": to_json(&call(&form, "isSubmitted", &[])?),
        "errors": errors,
    }))
}

#[rstest]
#[case::submitted("submitted", order(&php_array!["note" => "Hello", "picture" => "file:a"]))]
#[case::partial("partial", order(&php_array!["note" => "Hello", "picture" => "file:partial"]))]
#[case::not_a_file("not_a_file", order(&php_array!["picture" => "text"]))]
#[case::own_exception("own_exception", order(&php_array!["picture" => "broken"]))]
#[case::other_form("other_form", php_array!["other" => php_array!["note" => "Hello"]].into())]
#[case::not_a_list("not_a_list", 5.into())]
fn an_own_request_handler_submits_the_form_as_in_php(
    factory: Value,
    #[case] name: &str,
    #[case] request: Value,
) {
    assert_eq!(
        attempt(answer(&factory, request)),
        recorded("requests", name)
    );
}

fn order(data: &PhpArray) -> Value {
    php_array!["order" => data.clone()].into()
}

#[rstest]
#[case::a_type("PlainType")]
#[case::another_class("NotAType")]
#[case::missing("Missing")]
fn the_factory_makes_a_type_that_no_extension_knows(factory: Value, #[case] class: &str) {
    php::register_class("PlainType", || Value::new_object(Own::PlainType));
    class_table::declare_class(ClassInfo::new("NotAType"));
    let arguments = ["plain".into(), class.into(), "text".into()];
    let prefixes = call(&factory, "createNamed", &arguments).map(|form| {
        let view = call(&form, "createView", &[]).unwrap();
        let vars = view.as_object().unwrap().property(b"vars").unwrap();
        to_json(
            vars.as_array()
                .unwrap()
                .get(&"block_prefixes".into())
                .unwrap(),
        )
    });
    assert_eq!(attempt(prefixes), recorded("types", class));
}

#[rstest]
fn a_builder_gives_the_handler_of_the_application(factory: Value) {
    let given = call(&builder(&factory, "plain"), "getRequestHandler", &[]).unwrap();
    assert!(given.as_object().unwrap().downcast_ref::<Own>().is_some());
}

#[rstest]
fn a_builder_takes_another_handler(factory: Value) {
    let handler = construct(
        "Extension\\HttpFoundation\\HttpFoundationRequestHandler",
        &PhpArray::new(),
    );
    let builder = builder(&factory, "plain");
    call(&builder, "setRequestHandler", &[handler.unwrap()]).unwrap();
    let given = call(&builder, "getRequestHandler", &[]);
    let class = given.map(|handler| json!(handler.as_object().unwrap().class()));
    assert_eq!(attempt(class), recorded("errors", "set"));
}

#[rstest]
fn a_builder_refuses_another_object(factory: Value) {
    let wrong = Value::new_object(Own::NotAType);
    let given = call(&builder(&factory, "plain"), "setRequestHandler", &[wrong]);
    assert_eq!(
        attempt(given.map(|_| Json::Null)),
        recorded("errors", "wrong")
    );
}

#[test]
fn the_extension_refuses_another_object() {
    let given = http_foundation_extension(Value::new_object(Own::NotAType));
    assert_eq!(
        attempt(given.map(|_| Json::Null)),
        recorded("errors", "extension")
    );
}
