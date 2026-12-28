//! Port of Symfony\Bundle\SecurityBundle\Debug\DebugRoleHierarchy.php:
//! the role
//! hierarchy with access to its inner configuration, for `debug:roles`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Debug/DebugRoleHierarchy.php

use symfony_security_core::role::{RoleHierarchy, RoleHierarchyInterface};

/// `DebugRoleHierarchy::class`.
pub const DEBUG_ROLE_HIERARCHY: &str = "Symfony\\Bundle\\SecurityBundle\\Debug\\DebugRoleHierarchy";

/// A tree of roles: each role with the roles it inherits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoleTree(pub Vec<(String, Self)>);

/// `final class DebugRoleHierarchy extends RoleHierarchy`.
#[derive(Debug, Clone)]
pub struct DebugRoleHierarchy(RoleHierarchy);

impl DebugRoleHierarchy {
    /// `new DebugRoleHierarchy($hierarchy)`.
    pub fn new(hierarchy: Vec<(String, Vec<String>)>) -> Self {
        Self(RoleHierarchy::new(hierarchy))
    }

    /// `getHierarchy($roles)`: the hierarchy tree, of `roles` only when
    /// there are any.
    pub fn get_hierarchy(&self, roles: &[String]) -> RoleTree {
        if roles.is_empty() {
            let main: Vec<String> = self
                .0
                .hierarchy()
                .iter()
                .map(|(role, _)| role.clone())
                .collect();
            return self.build_hierarchy(&main, &mut Vec::new());
        }
        self.build_hierarchy(roles, &mut Vec::new())
    }

    /// `getMap()`: the computed role map.
    pub fn get_map(&self) -> &[(String, Vec<String>)] {
        self.0.map()
    }

    /// `isPlaceholder($role)`: whether a role is processed as a
    /// placeholder.
    pub fn is_placeholder(&self, role: &str) -> bool {
        self.0.is_placeholder(role)
    }

    /// `buildHierarchy($roles, $ancestors)`.
    fn build_hierarchy(&self, roles: &[String], ancestors: &mut Vec<String>) -> RoleTree {
        let mut tree = RoleTree::default();
        for role in roles {
            if ancestors.contains(role) || tree.0.iter().any(|(known, _)| known == role) {
                continue;
            }

            let mut inherited = self.0.get_matching_placeholders(std::slice::from_ref(role));
            if let Some((_, children)) = self.0.hierarchy().iter().find(|(main, _)| main == role) {
                inherited.extend(children.iter().cloned());
            }
            ancestors.push(role.clone());
            let children = self.build_hierarchy(&inherited, ancestors);
            ancestors.pop();
            tree.0.push((role.clone(), children));
        }

        tree
    }
}

impl RoleHierarchyInterface for DebugRoleHierarchy {
    fn get_reachable_role_names(&self, roles: &[String]) -> Vec<String> {
        self.0.get_reachable_role_names(roles)
    }

    fn as_role_hierarchy(&self) -> Option<&RoleHierarchy> {
        Some(&self.0)
    }
}
