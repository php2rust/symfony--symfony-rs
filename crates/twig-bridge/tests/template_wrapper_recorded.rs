//! The methods of a loaded template that PHP code calls, checked against
//! `tests/data/template_wrapper.json`, recorded by
//! `oracle/recorders/twig_template_wrapper.php` (`scripts/record.sh
//! twig-template-wrapper`). The templates are those of the recorder.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::slice;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, php_array};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_twig_bridge::service::{ArrayLoaderObject, EnvironmentObject};

const STRING: &str = "{% block title %}string {{ number }}{% endblock %}";

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

/// The recorder's environment. It reads the sources, so any compiled
/// template can stand there.
fn twig() -> Value {
    let (_, _, template, _) = crate::service_test::templates()[0];
    let entry = |name: &'static [u8], code: &'static [u8]| (name, None, template, code);
    let entries = vec![
        entry(
            b"base.twig",
            b"[{% block title %}base {{ shop }}{% endblock %}|{% block body %}{% endblock %}]",
        ),
        entry(
            b"mail.twig",
            b"{% extends 'base.twig' %}{% block title %}Order {{ number }} {{ shop }}{% endblock %}{% block extra %}{{ parent() }}{% endblock %}",
        ),
        entry(b"plain.twig", b"no blocks {{ number }}"),
        entry(
            b"dynamic.twig",
            b"{% extends layout %}{% block own %}own{% endblock %}",
        ),
    ];
    let loader = Value::new_object(ArrayLoaderObject::new(entries.leak()));
    let twig = EnvironmentObject::new(loader, php_array!["strict_variables" => true]);
    twig.with_environment(|twig| {
        twig.interpret_templates(true);
        twig.add_global("shop", Value::from("R&D"))
    })
    .unwrap();
    Value::Object(twig)
}

fn from_json(json: &Json) -> Value {
    match json {
        Json::String(text) => Value::from(text.as_str()),
        Json::Number(number) => Value::Int(number.as_i64().unwrap()),
        Json::Array(values) => PhpArray::list(values.iter().map(from_json)).into(),
        Json::Object(values) => values
            .iter()
            .map(|(key, value)| (Key::from(key.as_str()), from_json(value)))
            .collect::<PhpArray>()
            .into(),
        other => panic!("{other} is not in the record"),
    }
}

/// What the recorder writes for an answer.
fn to_json(value: &Value) -> Json {
    match value {
        Value::Bool(value) => json!(value),
        Value::Array(values) => values.values().map(to_json).collect(),
        value if value.as_object().is_some() => ["getCode", "getName", "getPath"]
            .iter()
            .map(|part| to_json(&call(value, part, &[]).unwrap()))
            .collect(),
        value => json!(value.to_php_string().unwrap().to_string_lossy()),
    }
}

/// The recorded calls of `part`, and what the port answers to them.
fn answers(part: &str, template: &str, method: &str) -> (Vec<Json>, Vec<Json>) {
    let recorded: Json = serde_json::from_str(include_str!("data/template_wrapper.json")).unwrap();
    let recorded: Vec<Json> = recorded[part]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["template"] == template && case["method"] == method)
        .cloned()
        .collect();
    assert_ne!(recorded, [] as [Json; 0]);
    let twig = twig();
    let mut object = if template == STRING {
        let arguments = [template.into(), "of a string".into()];
        call(&twig, "createTemplate", &arguments)
    } else {
        call(&twig, "load", &[template.into()])
    }
    .unwrap();
    if part == "template" {
        object = call(&object, "unwrap", slice::from_ref(&twig)).unwrap();
    }
    let answers = recorded
        .iter()
        .map(|case| {
            let arguments = case["arguments"].as_array().unwrap();
            let arguments: Vec<Value> = arguments.iter().map(from_json).collect();
            let mut answer = json!({
                "template": template, "method": method, "arguments": case["arguments"],
            });
            add_outcome(&mut answer, call(&object, method, &arguments));
            answer
        })
        .collect();
    (answers, recorded)
}

/// What the recorder writes for the outcome of a call.
fn add_outcome(answer: &mut Json, outcome: Result<Value, Thrown>) {
    match outcome {
        Ok(value) => answer["gives"] = to_json(&value),
        Err(error) => {
            answer["class"] = json!(error.class);
            answer["message"] = json!(error.message.to_string_lossy());
        }
    }
}

#[rstest]
fn a_method_of_a_loaded_template_answers_as_in_php(
    #[values("mail.twig", "plain.twig", "dynamic.twig", STRING)] template: &str,
    #[values(
        "render",
        "hasBlock",
        "getBlockNames",
        "renderBlock",
        "getSourceContext",
        "getTemplateName",
        "getDefaultEscapeStrategy"
    )]
    method: &str,
) {
    let (answers, recorded) = answers("wrapper", template, method);
    assert_eq!(answers, recorded);
}

/// The `Twig\Template` of `$wrapper->unwrap($twig)`.
#[rstest]
fn a_method_of_the_template_itself_answers_as_in_php(
    #[values("mail.twig", "plain.twig", "dynamic.twig", STRING)] template: &str,
    #[values(
        "render",
        "hasBlock",
        "getBlockNames",
        "renderBlock",
        "getSourceContext",
        "getTemplateName",
        "getDefaultEscapeStrategy",
        "isTraitable"
    )]
    method: &str,
) {
    let (answers, recorded) = answers("template", template, method);
    assert_eq!(answers, recorded);
}

#[rstest]
#[case::its_environment(0, "isOwnedBy", true)]
#[case::another_environment(1, "isOwnedBy", false)]
#[case::unwrapped_with_another_environment(2, "unwrap", false)]
fn a_template_belongs_to_its_environment(
    #[case] index: usize,
    #[case] method: &str,
    #[case] own: bool,
) {
    let recorded: Json = serde_json::from_str(include_str!("data/template_wrapper.json")).unwrap();
    let environment = twig();
    let wrapper = call(&environment, "load", &["plain.twig".into()]).unwrap();
    let argument = if own { environment } else { twig() };

    let mut answer = json!({});
    add_outcome(&mut answer, call(&wrapper, method, &[argument]));

    assert_eq!(answer, recorded["owned"][index]);
}
