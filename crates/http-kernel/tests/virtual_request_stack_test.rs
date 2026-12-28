//! `VirtualRequestStack`, replayed from `tests/data/virtual_request_stack.json`
//! (`oracle/recorders/http_kernel_virtual_request_stack.php`,
//! `scripts/record.sh http-kernel-virtual-request-stack`): each scenario's
//! steps give what PHP gave. Upstream has no test for the class.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Handle, Value};
use php2rs_rustfony_http_kernel::debug::virtual_request_stack::VirtualRequestStack;
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};

fn scenario(title: &str) -> Vec<Json> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/virtual_request_stack.json"
    ))
    .expect("tests/data/virtual_request_stack.json");
    let data: Json = serde_json::from_str(&text).expect("JSON");
    data[title].as_array().expect("scenario").clone()
}

/// A request named by its `_name` attribute; virtual when the name
/// starts with `v`.
fn request(name: &str) -> RequestHandle {
    let mut request = Request::default();
    request.attributes_mut().set("_name", Value::from(name));
    if name.starts_with('v') {
        request
            .attributes_mut()
            .set("_virtual_type", Value::from("request"));
    }
    Handle::new(request)
}

fn name(request: Option<RequestHandle>) -> Json {
    request.map_or(Json::Null, |r| {
        json!(
            r.with(|r| r.attributes().get("_name", Value::Null))
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned())
        )
    })
}

/// The outcomes of the steps, as the recorder writes them.
fn replay(steps: &[Json]) -> Vec<Json> {
    let decorated = RequestStack::default();
    let stack = VirtualRequestStack::new(decorated.clone());
    steps
        .iter()
        .map(|step| {
            let argument = step[1].as_str().unwrap_or_default();
            let outcome = match step[0].as_str().expect("step") {
                "push" => stack.push(request(argument)).map_or_else(
                    |e| json!([e.class().ancestry()[0], e.get_message().to_string_lossy()]),
                    |()| Json::Null,
                ),
                "decorated-push" => {
                    decorated.push(request(argument));
                    Json::Null
                }
                "pop" => name(stack.pop()),
                "current" => name(stack.get_current_request()),
                "main" => name(stack.get_main_request()),
                "parent" => name(stack.get_parent_request()),
                "decorated-current" => name(decorated.get_current_request()),
                other => panic!("unknown step {other}"),
            };
            json!([step[0], step[1], outcome])
        })
        .collect()
}

#[rstest]
#[case::virtual_after_http("virtual after http")]
#[case::virtual_only("virtual only")]
#[case::http_after_virtual("http after virtual")]
#[case::http_only("http only")]
#[case::decorated_filled("decorated filled")]
#[case::empty("empty")]
fn steps_give_what_php_gave(#[case] title: &str) {
    let steps = scenario(title);
    assert_eq!(steps, replay(&steps));
}
