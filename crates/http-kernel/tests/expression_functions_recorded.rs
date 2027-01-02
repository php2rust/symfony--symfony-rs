//! The functions that a provider object of an application gives to the
//! expression language, as `oracle/recorders/http_kernel_expression_functions.php`
//! recorded them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_http_kernel::exception::{HttpArgs, HttpException, to_thrown};
use php2rs_rustfony_http_kernel::expression_functions::EXPRESSION_FUNCTION;
use php2rs_rustfony_http_kernel::expression_services::{
    EXPRESSION_LANGUAGE, ExpressionLanguageObject, register_classes,
};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_dependency_injection::class_metadata::ClassRegistry;

/// The registry of the component's classes.
fn classes() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    registry
}

/// `new $class(...$arguments)`.
fn construct(class: &str, arguments: &PhpArray) -> Value {
    let constructor = classes().class(class).unwrap().constructor.clone().unwrap();
    constructor.call(arguments).unwrap()
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

/// The functions of the recorder's `OwnProvider`.
fn functions() -> PhpArray {
    let compiler = Closure::throwing_object(|arguments| {
        let value = arguments[0]
            .to_php_string()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        Ok(format!("found({value})").into())
    });
    let evaluator = Closure::throwing_object(|arguments| {
        if !arguments[1].is_null() {
            return Ok(arguments[1].clone());
        }
        let names: Vec<String> = arguments[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|(name, _)| String::from_utf8(name.bytes().into_owned()).unwrap())
            .collect();
        let error = HttpException::not_found(HttpArgs {
            message: format!("Nothing in {}.", names.join(", ")).into(),
            ..HttpArgs::default()
        });
        Err(to_thrown(&error))
    });
    let found = construct(
        EXPRESSION_FUNCTION,
        &php_array!["found", compiler, evaluator],
    );
    let registry = classes();
    let class = registry.class(EXPRESSION_FUNCTION).unwrap();
    let (_, from_php) = registry.find_method(&class, "fromPhp").unwrap();
    let from_php = from_php.implementation.as_ref().unwrap();
    let upper = from_php.call(&php_array!["strtoupper", "upper"]).unwrap();
    php_array![found, upper]
}

#[derive(Debug)]
struct OwnProvider;

impl PhpObject for OwnProvider {
    fn class(&self) -> &'static str {
        "OwnProvider"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "OwnProvider",
            "Symfony\\Component\\ExpressionLanguage\\ExpressionFunctionProviderInterface",
        ]
        .contains(&class)
    }

    fn methods(&self) -> Vec<String> {
        vec!["getFunctions".to_owned()]
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "getFunctions").then(|| Ok(functions().into()))
    }
}

/// The cases that PHP recorded.
fn recorded(name: &str) -> Json {
    let cases: Json = serde_json::from_str(include_str!("data/expression_functions.json")).unwrap();
    cases[name].clone()
}

/// The JSON of a scalar value.
fn shown(value: &Value) -> Json {
    match value {
        Value::Int(number) => json!(number),
        other => json!(other.to_php_string().unwrap().to_string_lossy()),
    }
}

/// The PHP value of a recorded scalar.
fn given(value: &Json) -> Value {
    match value {
        Json::Null => Value::Null,
        Json::Number(number) => Value::Int(number.as_i64().unwrap()),
        other => Value::from(other.as_str().unwrap()),
    }
}

/// The recorded variables: names, or names with values.
fn variables(value: &Json) -> PhpArray {
    match value {
        Json::Array(names) => PhpArray::list(names.iter().map(given)),
        other => {
            let mut variables = PhpArray::new();
            for (name, value) in other.as_object().unwrap() {
                variables.insert(name.as_str(), given(value));
            }
            variables
        }
    }
}

/// What a call gives, or the class, the message and the HTTP status of the
/// exception that it throws.
fn outcome(result: Result<Value, Thrown>) -> Json {
    match result {
        Ok(value) => json!({"gives": shown(&value)}),
        Err(thrown) => {
            let status = thrown
                .object
                .as_ref()
                .and_then(|object| object.call_method("getStatusCode", &[]))
                .map(|status| shown(&status.unwrap()));
            json!({
                "throws": thrown.class,
                "message": thrown.message.to_string_lossy(),
                "status": status,
            })
        }
    }
}

#[rstest]
#[case::a_value("a_value")]
#[case::an_exception("an_exception")]
#[case::the_source("the_source")]
#[case::a_php_function("a_php_function")]
#[case::the_source_of_a_php_function("the_source_of_a_php_function")]
#[case::the_language_of_the_container("the_language_of_the_container")]
#[case::a_function_of_the_container("a_function_of_the_container")]
#[case::an_unknown_function("an_unknown_function")]
fn a_language_uses_the_functions_of_an_application_as_in_php(#[case] name: &str) {
    let case = recorded(name);
    let text = |key: &str| case[key].as_str().unwrap();
    let language = construct(text("class"), &PhpArray::new());
    call(
        &language,
        "registerProvider",
        &[Value::new_object(OwnProvider)],
    )
    .unwrap();
    let arguments = [
        text("expression").into(),
        variables(&case["variables"]).into(),
    ];
    let mut expected = case.clone();
    for key in ["class", "method", "expression", "variables"] {
        expected.as_object_mut().unwrap().remove(key);
    }
    assert_eq!(
        outcome(call(&language, text("method"), &arguments)),
        expected
    );
}

#[test]
fn a_function_gives_its_name_and_closures_as_in_php() {
    let functions = functions();
    let function = functions.values().next().unwrap();
    let invoke = |getter: &str, arguments: &[Value]| {
        shown(&call(&call(function, getter, &[]).unwrap(), "__invoke", arguments).unwrap())
    };
    let shown = json!({
        "name": shown(&call(function, "getName", &[]).unwrap()),
        "compiler": invoke("getCompiler", &["1".into()]),
        "evaluator": invoke("getEvaluator", &[PhpArray::new().into(), Value::Int(7)]),
    });
    assert_eq!(shown, recorded("the_function"));
}

/// The closures of the recorder's function `double`.
fn double() -> [Value; 2] {
    let compiler = Closure::throwing_object(|arguments| {
        let value = arguments[0].to_php_string().unwrap();
        Ok(format!("{}*2", value.to_string_lossy()).into())
    });
    let evaluator = Closure::throwing_object(|arguments| match arguments[1] {
        Value::Int(value) => Ok(Value::Int(value * 2)),
        _ => Ok(Value::Null),
    });
    [compiler, evaluator]
}

#[rstest]
#[case::registered("a_registered_function")]
#[case::of_the_clone("a_function_of_the_clone")]
#[case::of_the_clone_in_the_original("the_function_of_the_clone_in_the_original")]
#[case::after_an_evaluation("a_function_after_an_evaluation")]
#[case::of_the_clone_after_an_evaluation("a_function_of_the_clone_after_an_evaluation")]
fn a_language_and_its_clone_register_functions_as_in_php(#[case] name: &str) {
    let [compiler, evaluator] = double();
    let register = [Value::from("double"), compiler.clone(), evaluator.clone()];
    let evaluate = |language: &Value, expression: &str| {
        call(
            language,
            "evaluate",
            &[expression.into(), PhpArray::new().into()],
        )
    };
    let first = construct(EXPRESSION_LANGUAGE, &PhpArray::new());
    call(&first, "register", &register).unwrap();
    let second = ExpressionLanguageObject::cloned(&first).unwrap();
    let twice = construct(
        EXPRESSION_FUNCTION,
        &php_array!["twice", compiler, evaluator],
    );
    call(&second, "addFunction", &[twice]).unwrap();
    let third = construct(EXPRESSION_LANGUAGE, &PhpArray::new());
    evaluate(&third, "1").unwrap();
    let result = match name {
        "a_registered_function" => evaluate(&first, "double(4)"),
        "a_function_of_the_clone" => evaluate(&second, "twice(double(4))"),
        "the_function_of_the_clone_in_the_original" => evaluate(&first, "twice(4)"),
        "a_function_after_an_evaluation" => call(&third, "register", &register),
        _ => {
            let clone = ExpressionLanguageObject::cloned(&third).unwrap();
            call(&clone, "register", &register)
        }
    };
    assert_eq!(outcome(result), recorded("changes")[name]);
}
