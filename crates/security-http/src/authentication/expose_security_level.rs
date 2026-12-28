//! Port of Symfony\Component\Security\Http\Authentication\ExposeSecurityLevel.php:
//! how much of an authentication failure a response may show.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Authentication/ExposeSecurityLevel.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Object, PhpObject, Value};

/// `ExposeSecurityLevel::class`.
pub const EXPOSE_SECURITY_LEVEL: &str =
    "Symfony\\Component\\Security\\Http\\Authentication\\ExposeSecurityLevel";

/// `enum ExposeSecurityLevel: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExposeSecurityLevel {
    /// `case None = 'none'`.
    None,
    /// `case AccountStatus = 'account_status'`.
    AccountStatus,
    /// `case All = 'all'`.
    All,
}

/// The enum's declaration.
static REGISTRY: LazyLock<Registry> = LazyLock::new(|| {
    let mut registry = Registry::empty();
    registry.define_enum(
        EXPOSE_SECURITY_LEVEL,
        ExposeSecurityLevel::CASES
            .into_iter()
            .map(|case| {
                EnumCase::new(
                    EXPOSE_SECURITY_LEVEL,
                    case.value_name(),
                    Some(Value::from(case.value())),
                )
            })
            .collect(),
    );
    registry
});

/// The cases as PHP objects: one object per case, as PHP's enum cases are
/// singletons (`===` compares them).
static CASES: LazyLock<[Object; 3]> = LazyLock::new(|| {
    let declared = REGISTRY.cases(EXPOSE_SECURITY_LEVEL).unwrap_or_default();
    let mut objects = declared.iter().cloned();
    let mut next = || {
        objects
            .next()
            .unwrap_or_else(|| Arc::new(EnumCase::new(EXPOSE_SECURITY_LEVEL, "None", None)))
    };
    [next(), next(), next()]
});

impl ExposeSecurityLevel {
    /// `ExposeSecurityLevel::cases()`.
    pub const CASES: [Self; 3] = [Self::None, Self::AccountStatus, Self::All];

    /// The enum's declaration, for a configuration node of the enum
    /// (`enumFqcn(ExposeSecurityLevel::class)`).
    pub fn registry() -> Registry {
        REGISTRY.clone()
    }

    /// The backing value (`->value`).
    pub const fn value(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::AccountStatus => "account_status",
            Self::All => "all",
        }
    }

    /// `ExposeSecurityLevel::tryFrom($value)`.
    pub fn try_from_str(value: &str) -> Option<Self> {
        Self::CASES.into_iter().find(|c| c.value() == value)
    }

    /// The case as a PHP value (always the same object).
    pub fn to_value(self) -> Value {
        Value::Object(Arc::clone(&CASES[self as usize]))
    }

    /// The case a PHP value holds.
    pub fn from_value(value: &Value) -> Option<Self> {
        let case = value.as_object()?.downcast_ref::<EnumCase>()?;
        (case.class() == EXPOSE_SECURITY_LEVEL)
            .then(|| {
                Self::CASES
                    .into_iter()
                    .find(|c| c.value_name() == case.name())
            })
            .flatten()
    }

    /// The case's name.
    const fn value_name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::AccountStatus => "AccountStatus",
            Self::All => "All",
        }
    }

    /// `ExposeSecurityLevel::cases()` as PHP values.
    pub fn case_values() -> Vec<Value> {
        Self::CASES.into_iter().map(Self::to_value).collect()
    }
}
