//! The methods of an object as controllers, compared with PHP
//! (`oracle/recorders/http_kernel_object_controllers.php`). The object
//! lists its methods itself, as a service of PHP-style code does; no
//! `ClassRegistry` declares its class.
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, ParameterKind, Visibility,
};
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_http_kernel::controller::{ControllerResult, as_request, request_value};
use php2rs_rustfony_http_kernel::controller_metadata::{
    ArgumentMetadata, ArgumentMetadataFactory, ArgumentMetadataFactoryInterface,
};
use php2rs_rustfony_http_kernel::controller_resolver::{ClassRegistry, ControllerResolver};
use php2rs_rustfony_http_kernel::exception::{Throwable, message_of};
use rstest::{fixture, rstest};
use serde_json::{Value as Json, json};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::response_object::ResponseObject;
use symfony_type_info::class_table;

/// The recorder's `Pages`.
#[derive(Debug)]
struct Pages;

impl PhpObject for Pages {
    fn class(&self) -> &'static str {
        "Pages"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["switchAction", "__invoke", "fail"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let content = match name {
            "switchAction" => {
                assert!(as_request(&arguments[0]).is_some());
                let code = arguments[1].to_php_string().unwrap();
                format!("code: {}", code.to_string_lossy())
            }
            "__invoke" => "invoked".to_owned(),
            "fail" => return Some(Err(Thrown::new("LogicException", "It failed.", 0))),
            _ => return None,
        };
        let response =
            Response::new(Some(content.as_str()), 200, ResponseHeaderBag::empty()).unwrap();
        Some(Ok(ResponseObject::value(Handle::new(response))))
    }
}

fn declare() {
    static DECLARED: Once = Once::new();
    const RESPONSE: &str = r"Symfony\Component\HttpFoundation\Response";
    DECLARED.call_once(|| {
        let mut rest = ParameterInfo::new("rest").typed("mixed");
        rest.kind = ParameterKind::Variadic;
        class_table::declare_class(
            ClassInfo::new("Pages")
                .method(
                    MethodInfo::new("switchAction")
                        .parameter(
                            ParameterInfo::new("request")
                                .typed(r"Symfony\Component\HttpFoundation\Request"),
                        )
                        .parameter(
                            ParameterInfo::new("code")
                                .typed("?string")
                                .optional(Value::Null),
                        )
                        .parameter(
                            ParameterInfo::new("page")
                                .typed("int|string")
                                .optional(1.into()),
                        )
                        .parameter(rest)
                        .returns(RESPONSE),
                )
                .method(MethodInfo::new("__invoke").returns(RESPONSE))
                .method(MethodInfo::new("fail").returns("never"))
                .method(
                    MethodInfo::new("hidden")
                        .visibility(Visibility::Private)
                        .returns("void"),
                ),
        );
    });
}

#[fixture]
fn recorded() -> Json {
    serde_json::from_str(include_str!("data/object_controllers.json")).unwrap()
}

fn argument(metadata: &ArgumentMetadata) -> Json {
    let default = metadata.get_default_value().map_or(Json::Null, |value| {
        if let Value::Int(number) = value {
            json!(number)
        } else {
            Json::Null
        }
    });
    json!([
        metadata.get_name(),
        metadata.get_type(),
        metadata.is_variadic(),
        metadata.has_default_value(),
        default,
        metadata.is_nullable(),
        metadata.get_controller_name(),
    ])
}

/// What the recorder writes for `_controller`.
fn answer(controller: Value, one: &mut Json) -> Result<(), Throwable> {
    let request = Handle::new(Request::create("/").unwrap());
    request.with_mut(|request| {
        request.attributes_mut().set("_controller", controller);
    });
    let resolver = ControllerResolver::new(Arc::new(ClassRegistry::new()), None);
    let controller = resolver.resolve(&request)?.unwrap().controller;
    let arguments = ArgumentMetadataFactory.create_argument_metadata(&controller, None);
    one["arguments"] = arguments.iter().map(argument).collect();
    let given = match arguments.as_slice() {
        [] => Vec::new(),
        _ => vec![request_value(&request), "de".into()],
    };
    let ControllerResult::Response(response) = controller.call(&given)? else {
        panic!("not a response");
    };
    let content = response.with(|response| response.get_content().cloned());
    one["content"] = json!(content.unwrap().to_string_lossy());
    Ok(())
}

#[rstest]
#[case::method("switchAction")]
#[case::other_case("SWITCHACTION")]
#[case::invoke("__invoke")]
#[case::exception("fail")]
#[case::private("hidden")]
#[case::similar_name("switchActoin")]
#[case::unknown("unknown")]
#[case::invokable_object("object")]
fn a_controller_is_that_of_php(recorded: Json, #[case] method: &str) {
    declare();
    let pages = Value::new_object(Pages);
    let controller = match method {
        "object" => pages,
        method => php_array![pages, method].into(),
    };
    let mut given = json!({});
    if let Err(error) = answer(controller, &mut given) {
        given["error"] = json!(message_of(error.as_ref()).to_string_lossy());
    }
    assert_eq!(given, recorded[method]);
}
