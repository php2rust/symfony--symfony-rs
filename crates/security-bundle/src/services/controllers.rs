//! The controllers of `security_authenticator_oidc_login.php` and
//! `security_authenticator_access_token.php` as services, and as the
//! program that the controller resolver finds
//! (`symfony_http_kernel::controller_services`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_kernel::controller::Parameter;
use symfony_http_kernel::controller_resolver::Class;
use symfony_http_kernel::controller_services::{
    self, Action, ControllerObject, class, request, request_of, string,
};
use symfony_http_kernel::services::{arc_of, argument};

use super::{add, required};
#[cfg(feature = "oidc")]
use crate::controller::oidc_login_back_channel_logout_controller;
use crate::controller::{oidc_login_start_controller, protected_resource_metadata_controller};

/// `OidcLoginStartController::__invoke($request, $firewallName)`.
fn oidc_login_start_controller_class() -> Class {
    class(
        oidc_login_start_controller::CLASS,
        vec![Action {
            name: "__invoke",
            parameters: vec![request(), Parameter::new("firewallName").typed("string")],
            run: |controller: &oidc_login_start_controller::OidcLoginStartController, arguments| {
                controller.invoke(
                    &request_of(arguments)?,
                    &string(arguments, 1).unwrap_or_default(),
                )
            },
        }],
    )
}

/// `OidcLoginBackChannelLogoutController::__invoke($request, $firewallName)`.
#[cfg(feature = "oidc")]
fn oidc_login_back_channel_logout_controller_class() -> Class {
    class(
        oidc_login_back_channel_logout_controller::CLASS,
        vec![Action {
            name: "__invoke",
            parameters: vec![request(), Parameter::new("firewallName").typed("string")],
            run: |controller: &oidc_login_back_channel_logout_controller::OidcLoginBackChannelLogoutController, arguments| {
                controller.invoke(
                    &request_of(arguments)?,
                    &string(arguments, 1).unwrap_or_default(),
                )
            },
        }],
    )
}

/// `ProtectedResourceMetadataController::__invoke($request, $firewallName)`.
fn protected_resource_metadata_controller_class() -> Class {
    class(
        protected_resource_metadata_controller::CLASS,
        vec![Action {
            name: "__invoke",
            parameters: vec![request(), Parameter::new("firewallName").typed("string")],
            run: |controller: &protected_resource_metadata_controller::ProtectedResourceMetadataController, arguments| {
                controller.invoke(
                    &request_of(arguments)?,
                    &string(arguments, 1).unwrap_or_default(),
                )
            },
        }],
    )
}

/// Declares to `registry` the constructors of the controllers, and
/// installs their classes.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    controller_services::install(
        oidc_login_start_controller::CLASS,
        oidc_login_start_controller_class,
    );
    // `new OidcLoginStartController($authenticators)`.
    add(registry, oidc_login_start_controller::CLASS, |arguments| {
        let class = oidc_login_start_controller::CLASS;
        let authenticators = required(
            arguments,
            class,
            0,
            "authenticators",
            "Psr\\Container\\ContainerInterface",
            arc_of::<ServiceLocator>,
        )?;
        Ok(Value::new_object(ControllerObject {
            class,
            controller: oidc_login_start_controller::OidcLoginStartController::new(authenticators),
        }))
    });
    #[cfg(feature = "oidc")]
    {
        controller_services::install(
            oidc_login_back_channel_logout_controller::CLASS,
            oidc_login_back_channel_logout_controller_class,
        );
        // `new OidcLoginBackChannelLogoutController($backChannelLogouts)`.
        add(
            registry,
            oidc_login_back_channel_logout_controller::CLASS,
            |arguments| {
                let class = oidc_login_back_channel_logout_controller::CLASS;
                let logouts = required(
                    arguments,
                    class,
                    0,
                    "backChannelLogouts",
                    "Psr\\Container\\ContainerInterface",
                    arc_of::<ServiceLocator>,
                )?;
                Ok(Value::new_object(ControllerObject {
                    class,
                    controller: oidc_login_back_channel_logout_controller::OidcLoginBackChannelLogoutController::new(logouts),
                }))
            },
        );
    }
    controller_services::install(
        protected_resource_metadata_controller::CLASS,
        protected_resource_metadata_controller_class,
    );
    // `new ProtectedResourceMetadataController($metadata)`.
    add(
        registry,
        protected_resource_metadata_controller::CLASS,
        |arguments| {
            let metadata = argument(arguments, 0, "metadata");
            Ok(Value::new_object(ControllerObject {
                class: protected_resource_metadata_controller::CLASS,
                controller:
                    protected_resource_metadata_controller::ProtectedResourceMetadataController::new(
                        metadata.as_array().cloned().unwrap_or_default(),
                    ),
            }))
        },
    );
}
