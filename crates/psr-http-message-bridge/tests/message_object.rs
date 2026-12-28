//! The PHP objects of PSR-7 messages.
//!
//! Upstream: none

use nyholm_psr7::Psr17Factory;
use php2rs_compatibility_tools::value::PhpObject;
use php2rs_rustfony_psr_http_message_bridge::{ResponseObject, ServerRequestObject};
use psr_http_factory::{ResponseFactoryInterface, ServerRequestFactoryInterface, UriArg};
use psr_http_message::{MESSAGE_INTERFACE, REQUEST_INTERFACE, RESPONSE_INTERFACE};

#[test]
fn message_objects_have_the_class_of_their_implementation() {
    let request = Psr17Factory
        .create_server_request(
            b"GET",
            UriArg::String("/".into()),
            php2rs_compatibility_tools::value::PhpArray::new(),
        )
        .unwrap();
    let response = Psr17Factory.create_response(200, None).unwrap();
    let request = ServerRequestObject::new(request);
    let response = ResponseObject::new(response);

    assert_eq!(
        (
            "Nyholm\\Psr7\\ServerRequest",
            true,
            true,
            false,
            "Nyholm\\Psr7\\Response",
            true,
            false
        ),
        (
            request.class(),
            request.instance_of(REQUEST_INTERFACE),
            request.instance_of(MESSAGE_INTERFACE),
            request.instance_of(RESPONSE_INTERFACE),
            response.class(),
            response.instance_of(MESSAGE_INTERFACE),
            response.instance_of(REQUEST_INTERFACE),
        )
    );
}
