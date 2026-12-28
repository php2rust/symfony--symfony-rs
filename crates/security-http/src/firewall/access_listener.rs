//! Port of Symfony\Component\Security\Http\Firewall\AccessListener.php:
//! enforces access control rules.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/AccessListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_security_core::authentication::token::NullToken;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authorization::AccessDecision;
use symfony_security_core::authorization::access_decision_manager::{
    AccessDecisionManagerInterface, MultipleAttributes,
};
use symfony_security_core::authorization::voter::authenticated_voter::PUBLIC_ACCESS;
use symfony_security_core::exception::{Class, Error};

use crate::access_map::AccessMapInterface;
use crate::event::lazy_response_event::LazyResponseEvent;
use crate::firewall::firewall_listener_interface::FirewallListenerInterface;

/// `AccessListener::class`.
pub const ACCESS_LISTENER: &str = "Symfony\\Component\\Security\\Http\\Firewall\\AccessListener";

/// The request attribute `supports()` leaves for `authenticate()`.
const ACCESS_CONTROL_ATTRIBUTES: &str = "_access_control_attributes";

/// `class AccessListener extends AbstractListener`.
pub struct AccessListener {
    token_storage: Arc<dyn TokenStorageInterface>,
    access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
    map: Arc<dyn AccessMapInterface>,
}

/// `[AuthenticatedVoter::PUBLIC_ACCESS] === $attributes`.
fn is_public_access(attributes: &PhpArray) -> bool {
    Value::Array(attributes.clone())
        .identical(&Value::Array(PhpArray::list([Value::from(PUBLIC_ACCESS)])))
}

impl AccessListener {
    /// `new AccessListener($tokenStorage, $accessDecisionManager, $map,
    /// $exceptionOnNoToken)`.
    ///
    /// # Errors
    ///
    /// A `\LogicException` when `$exceptionOnNoToken` is set.
    pub fn new(
        token_storage: Arc<dyn TokenStorageInterface>,
        access_decision_manager: Arc<dyn AccessDecisionManagerInterface>,
        map: Arc<dyn AccessMapInterface>,
        exception_on_no_token: bool,
    ) -> Result<Self, Throwable> {
        if exception_on_no_token {
            return Err(PhpException::new(
                PhpClass::LogicException,
                format!(
                    "Argument $exceptionOnNoToken of \"{ACCESS_LISTENER}::__construct()\" must be set to \"false\"."
                ),
            )
            .throwable());
        }
        Ok(Self {
            token_storage,
            access_decision_manager,
            map,
        })
    }
}

impl FirewallListenerInterface for AccessListener {
    fn class(&self) -> &'static str {
        ACCESS_LISTENER
    }

    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable> {
        let (attributes, _) = self.map.get_patterns(request)?;
        let value = attributes.clone().map_or(Value::Null, Value::Array);
        request.with_mut(|r| r.attributes_mut().set(ACCESS_CONTROL_ATTRIBUTES, value));

        if let Some(attributes) = attributes
            && !attributes.is_empty()
            && !is_public_access(&attributes)
        {
            return Ok(Some(true));
        }

        Ok(None)
    }

    /// Handles access authorization: an `AccessDeniedException` when the
    /// token is not granted the attributes.
    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        let request = event.get_request().clone();

        let attributes = request.with_mut(|r| {
            let attributes = r.attributes().get(ACCESS_CONTROL_ATTRIBUTES, Value::Null);
            r.attributes_mut().remove(ACCESS_CONTROL_ATTRIBUTES);
            attributes
        });

        let attributes = match attributes {
            Value::Array(attributes) if !attributes.is_empty() => attributes,
            _ => return Ok(()),
        };
        if is_public_access(&attributes) && LazyResponseEvent::is_active() {
            return Ok(());
        }

        let token = self
            .token_storage
            .get_token()
            .map_err(|e| Arc::new(e) as Throwable)?
            .unwrap_or_else(NullToken::new_ref);
        let mut access_decision = AccessDecision::default();
        let list: Vec<Value> = attributes.values().cloned().collect();
        let subject = RequestObject::value(request);

        let granted = self
            .access_decision_manager
            .decide_allowing(
                &token,
                &list,
                &subject,
                Some(&mut access_decision),
                MultipleAttributes::Allow,
            )
            .map_err(|e| Arc::new(e) as Throwable)?;
        access_decision.is_granted = granted;
        if !granted {
            let mut e = Error::access_denied(access_decision.get_message());
            if let Class::AccessDenied(denied) = &mut e.class {
                denied.attributes = list;
                denied.subject = subject;
                denied.access_decision = Some(access_decision);
            }

            return Err(Arc::new(e));
        }
        Ok(())
    }

    fn get_priority(&self) -> i64 {
        -255
    }
}
