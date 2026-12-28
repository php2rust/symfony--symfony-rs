//! Port of Symfony\Component\Security\Http\Attribute\CurrentUser.php:
//! indicates that a controller argument should receive the current logged
//! user.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Attribute/CurrentUser.php

use php2rs_compatibility_tools::value::Value;
use symfony_http_kernel::argument_resolver::ValueResolver;

use crate::controller::user_value_resolver::USER_VALUE_RESOLVER;

/// `CurrentUser::class`.
pub const CURRENT_USER: &str = "Symfony\\Component\\Security\\Http\\Attribute\\CurrentUser";

/// `#[CurrentUser($disabled, $resolver)]`: a `ValueResolver` attribute of
/// class `CurrentUser`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CurrentUser {
    /// Whether this value resolver is disabled.
    pub disabled: bool,
}

impl CurrentUser {
    /// `new CurrentUser()`: resolved by `UserValueResolver`.
    pub const fn new() -> Self {
        Self { disabled: false }
    }

    /// The attribute as `ValueResolver` (its parent class) builds it.
    pub fn value_resolver(self) -> ValueResolver {
        ValueResolver {
            class: CURRENT_USER.to_owned(),
            ..ValueResolver::new(USER_VALUE_RESOLVER, self.disabled)
        }
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        self.value_resolver().object()
    }
}
