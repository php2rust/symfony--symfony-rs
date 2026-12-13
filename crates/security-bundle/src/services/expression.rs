//! The constructors of the expression services of `security.php`: the
//! security `ExpressionLanguage`, `ExpressionVoter` and the
//! `RoleHierarchy` it reads.
//!
//! `ExpressionLanguage`'s cache pool only keeps parsed expressions: the
//! language parses each one again without it.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_http_kernel::services::argument;
use symfony_security_core::authorization::expression_language::{
    EXPRESSION_LANGUAGE, ExpressionLanguageObject, expression_language,
};
use symfony_security_core::authorization::voter::VoterInterface;
use symfony_security_core::authorization::voter::expression_voter::{
    EXPRESSION_VOTER, ExpressionVoter,
};
use symfony_security_core::role::{RoleHierarchy, RoleHierarchyInterface};

use super::object::ServiceObject;
use super::{VOTER_INTERFACES, add, authorization_checker_of, optional, required, type_error};

/// `Symfony\Component\Security\Core\Role\RoleHierarchy`.
const ROLE_HIERARCHY: &str = "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy";

/// `Symfony\Component\Security\Core\Role\RoleHierarchyInterface`.
const ROLE_HIERARCHY_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Role\\RoleHierarchyInterface";

/// The role hierarchy a value holds.
pub fn role_hierarchy_of(value: &Value) -> Option<Arc<dyn RoleHierarchyInterface>> {
    ServiceObject::<dyn RoleHierarchyInterface>::of(value)
}

/// `array<string, list<string>>`: each role and the roles it includes.
fn hierarchy(value: &Value) -> Vec<(String, Vec<String>)> {
    let Some(array) = value.as_array() else {
        return Vec::new();
    };
    array
        .iter()
        .map(|(role, roles)| {
            let roles = roles.as_array().map_or_else(Vec::new, |roles| {
                roles
                    .values()
                    .map(|role| {
                        role.to_php_string()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect()
            });
            (String::from_utf8_lossy(&role.bytes()).into_owned(), roles)
        })
        .collect()
}

/// Declares the constructors to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, ROLE_HIERARCHY, |arguments| {
        let value = argument(arguments, 0, "hierarchy");
        if value.as_array().is_none() {
            return Err(type_error(ROLE_HIERARCHY, 0, "hierarchy", "array", &value));
        }
        Ok(ServiceObject::value(
            ROLE_HIERARCHY,
            &[ROLE_HIERARCHY_INTERFACE],
            Arc::new(RoleHierarchy::new(hierarchy(&value))) as Arc<dyn RoleHierarchyInterface>,
        ))
    });
    add(registry, EXPRESSION_LANGUAGE, |_| {
        let language = expression_language(None, &[]).map_err(|e| {
            Error::new(
                ErrorKind::Other(e.class().name().to_owned()),
                e.message().to_string_lossy().into_owned(),
            )
        })?;
        Ok(ExpressionLanguageObject::value(Arc::new(language)))
    });
    add(registry, EXPRESSION_VOTER, |arguments: &PhpArray| {
        let language = required(
            arguments,
            EXPRESSION_VOTER,
            0,
            "expressionLanguage",
            EXPRESSION_LANGUAGE,
            ExpressionLanguageObject::of,
        )?;
        let trust_resolver = argument(arguments, 1, "trustResolver");
        let trust_resolver = (!trust_resolver.is_null()).then_some(trust_resolver);
        let auth_checker = argument(arguments, 2, "authChecker");
        if authorization_checker_of(&auth_checker).is_none() {
            return Err(type_error(
                EXPRESSION_VOTER,
                2,
                "authChecker",
                "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
                &auth_checker,
            ));
        }
        let role_hierarchy = optional(
            arguments,
            EXPRESSION_VOTER,
            3,
            "roleHierarchy",
            ROLE_HIERARCHY_INTERFACE,
            role_hierarchy_of,
        )?;
        Ok(ServiceObject::value(
            EXPRESSION_VOTER,
            VOTER_INTERFACES,
            Arc::new(ExpressionVoter::new(
                language,
                trust_resolver,
                auth_checker,
                role_hierarchy,
            )) as Arc<dyn VoterInterface>,
        ))
    });
}
