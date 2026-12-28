//! `FrameworkBundle`'s functional `TestBundle` controller `UidController`:
//! its actions as the program a kernel's controller resolver finds
//! (`symfony_http_kernel::program`). Each action answers the string of
//! its uid arguments. Without a uid value resolver the arguments are the
//! route's strings: PHP's engine throws the `TypeError` of the declared
//! parameter type, which the actions throw here.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/Bundle/TestBundle/Controller/UidController.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Handle, PhpString};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::program::Program;

/// `UidController::class`.
pub const UID_CONTROLLER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\UidController";

/// `TestCommentIdentifier::class` (`extends Ulid`).
const TEST_COMMENT_IDENTIFIER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\Controller\\TestCommentIdentifier";

/// `UuidV1::class`.
const UUID_V1: &str = "Symfony\\Component\\Uid\\UuidV1";

/// `Ulid::class`.
const ULID: &str = "Symfony\\Component\\Uid\\Ulid";

/// The action `method` of `UidController` with the uid parameters
/// `parameters` (name, class): `new Response()` of their strings, one a
/// line.
fn action(method: &str, parameters: &'static [(&'static str, &'static str)]) -> Method {
    let name = format!("{UID_CONTROLLER}::{method}");
    let message = format!("Non-static method {name}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&name)
    .with_parameters(
        parameters
            .iter()
            .map(|(parameter, class)| Parameter::new(*parameter).typed(*class)),
    );
    Method::new(method, unbound).with_this(move |_, arguments| {
        let mut lines = Vec::new();
        for (position, ((parameter, class), argument)) in
            parameters.iter().zip(arguments).enumerate()
        {
            let is_uid = argument
                .as_object()
                .is_some_and(|object| object.instance_of(class));
            if !is_uid {
                // The engine's check of the declared type.
                return Err(PhpException::new(
                    PhpClass::TypeError,
                    format!(
                        "{name}(): Argument #{} (${parameter}) must be of type {class}, {} given",
                        position + 1,
                        argument.debug_type()
                    ),
                )
                .throwable());
            }
            // `(string) $uid`.
            lines.push(
                argument
                    .as_object()
                    .and_then(|object| object.to_php_string())
                    .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
            );
        }
        let response = Response::new(
            Some(PhpString::from(lines.join("\n"))),
            200,
            ResponseHeaderBag::empty(),
        )
        .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(ControllerResult::Response(Handle::new(response)))
    })
}

/// The program `UidController` is.
pub fn uid_controller_program() -> Program {
    let mut classes = ClassRegistry::new();
    let declared = classes.declare_class(
        Class::new(UID_CONTROLLER)
            .with_method(action("anyFormat", &[("userId", UUID_V1)]))
            .with_method(action("specificFormatInAttribute", &[("id", ULID)]))
            .with_method(action("specificFormatInPath", &[("id", UUID_V1)]))
            .with_method(action(
                "manyUids",
                &[("postId", UUID_V1), ("commentId", TEST_COMMENT_IDENTIFIER)],
            )),
    );
    if let Err(error) = declared {
        panic!("UidController: {error:?}");
    }
    Program::new(
        classes,
        php2rs_compatibility_tools::value::constants::Registry::default(),
    )
}
