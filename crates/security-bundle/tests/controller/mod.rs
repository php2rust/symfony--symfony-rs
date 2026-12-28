//! Tests of the `Controller` namespace.
//!
//! Upstream: none

mod oidc_login_back_channel_logout_controller_test;
mod oidc_login_start_controller_test;
mod protected_resource_metadata_controller_test;

use php2rs_compatibility_tools::value::{Value, json};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::exception::{HttpException, Throwable};

/// `json_decode($response->getContent(), true)`.
fn decoded(response: &Response) -> Value {
    json::decode_assoc(response.get_content().unwrap().as_bytes(), 512, false).unwrap()
}

fn content(response: &Response) -> Option<String> {
    response
        .get_content()
        .map(|content| content.to_string_lossy().into_owned())
}

fn header(response: &Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name, None)
        .map(|value| value.to_string_lossy().into_owned())
}

/// `expectException(NotFoundHttpException::class)` with this message.
fn assert_not_found(result: Result<Response, Throwable>, message: &str) {
    let Err(error) = result else {
        panic!("no exception");
    };
    let error = error
        .downcast_ref::<HttpException>()
        .expect("a NotFoundHttpException");
    assert_eq!(404, error.get_status_code());
    assert_eq!(message, error.to_string());
}

/// `new ServiceLocator($services)`.
fn locator(
    services: Vec<(&str, Value)>,
) -> std::sync::Arc<symfony_dependency_injection::service_locator::ServiceLocator> {
    use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};

    std::sync::Arc::new(ServiceLocator::new(
        services
            .into_iter()
            .map(|(id, service)| {
                (
                    id.to_owned(),
                    LocatorEntry::new(move |_| Ok(service.clone())),
                )
            })
            .collect(),
    ))
}
