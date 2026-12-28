//! Port of Symfony\Component\Security\Core\Authorization\Voter\RoleVoter.php
//! and `RoleHierarchyVoter` (a `RoleVoter` that reads the token's roles
//! through a role hierarchy).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authorization/Voter/RoleVoter.php Authorization/Voter/RoleHierarchyVoter.php

use php2rs_compatibility_tools::value::Value;

use super::voter_interface::{
    ACCESS_ABSTAIN, ACCESS_DENIED, ACCESS_GRANTED, CacheableVoterInterface, Vote, VoterInterface,
    add_reason,
};
use crate::authentication::token::TokenRef;
use crate::exception::Error;
use crate::role::RoleHierarchyInterface;

/// `RoleVoter::class`.
pub const ROLE_VOTER: &str = "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\RoleVoter";
/// `RoleHierarchyVoter::class`.
pub const ROLE_HIERARCHY_VOTER: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\Voter\\RoleHierarchyVoter";

/// `class RoleVoter`, and `class RoleHierarchyVoter extends RoleVoter`
/// when it has a role hierarchy.
pub struct RoleVoter {
    prefix: String,
    role_hierarchy: Option<Box<dyn RoleHierarchyInterface>>,
}

impl Default for RoleVoter {
    fn default() -> Self {
        Self::new("ROLE_")
    }
}

impl RoleVoter {
    /// `new RoleVoter($prefix)`.
    pub fn new(prefix: &str) -> Self {
        Self {
            prefix: prefix.to_owned(),
            role_hierarchy: None,
        }
    }

    /// `new RoleHierarchyVoter($roleHierarchy, $prefix)`.
    pub fn with_hierarchy(role_hierarchy: Box<dyn RoleHierarchyInterface>, prefix: &str) -> Self {
        Self {
            prefix: prefix.to_owned(),
            role_hierarchy: Some(role_hierarchy),
        }
    }

    /// `extractRoles($token)`.
    fn extract_roles(&self, token: &TokenRef) -> Vec<String> {
        let roles = token.get_role_names();
        match &self.role_hierarchy {
            Some(hierarchy) => hierarchy.get_reachable_role_names(&roles),
            None => roles,
        }
    }
}

impl VoterInterface for RoleVoter {
    fn vote(
        &self,
        token: &TokenRef,
        _subject: &Value,
        attributes: &[Value],
        mut vote: Option<&mut Vote>,
    ) -> Result<i32, Error> {
        let mut result = ACCESS_ABSTAIN;
        let roles = self.extract_roles(token);
        let mut missing_roles = Vec::new();

        for attribute in attributes {
            let Value::String(attribute) = attribute else {
                continue;
            };
            let attribute = attribute.to_string_lossy();
            if !attribute.starts_with(&self.prefix) {
                continue;
            }

            result = ACCESS_DENIED;

            if roles.iter().any(|role| *role == attribute) {
                add_reason(&mut vote, format!("The user has {attribute}."));

                return Ok(ACCESS_GRANTED);
            }

            missing_roles.push(attribute.into_owned());
        }

        if result == ACCESS_DENIED {
            add_reason(
                &mut vote,
                format!(
                    "The user doesn't have{} {}.",
                    if missing_roles.len() > 1 {
                        " any of"
                    } else {
                        ""
                    },
                    missing_roles.join(", ")
                ),
            );
        }

        Ok(result)
    }

    fn as_cacheable(&self) -> Option<&dyn CacheableVoterInterface> {
        Some(self)
    }

    fn name(&self) -> String {
        if self.role_hierarchy.is_some() {
            ROLE_HIERARCHY_VOTER
        } else {
            ROLE_VOTER
        }
        .to_owned()
    }
}

impl CacheableVoterInterface for RoleVoter {
    fn supports_attribute(&self, attribute: &str) -> bool {
        attribute.starts_with(&self.prefix)
    }

    fn supports_type(&self, _subject_type: &str) -> bool {
        true
    }
}
