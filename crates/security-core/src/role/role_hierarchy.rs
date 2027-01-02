//! Port of Symfony\Component\Security\Core\Role\RoleHierarchy.php and its
//! interface.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Role/RoleHierarchy.php Role/RoleHierarchyInterface.php

use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::regex::{Pcre, preg_quote};
use php2rs_compatibility_tools::value::Value;

/// `interface RoleHierarchyInterface`.
pub trait RoleHierarchyInterface: Send + Sync {
    /// `getReachableRoleNames($roles)`.
    fn get_reachable_role_names(&self, roles: &[String]) -> Vec<String>;

    /// `$roleHierarchy instanceof RoleHierarchy`: the hierarchy as one,
    /// when it is.
    fn as_role_hierarchy(&self) -> Option<&RoleHierarchy> {
        None
    }
}

/// What reads the role hierarchy a PHP value holds: the code that makes
/// role hierarchy services registers it ([`register_role_hierarchy_of`]).
pub type RoleHierarchyOf = fn(&Value) -> Option<Arc<dyn RoleHierarchyInterface>>;

static ROLE_HIERARCHY_OF: RwLock<Vec<RoleHierarchyOf>> = RwLock::new(Vec::new());

/// Registers `of`, which [`role_hierarchy_of`] asks.
pub fn register_role_hierarchy_of(of: RoleHierarchyOf) {
    let mut readers = ROLE_HIERARCHY_OF
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    if !readers.iter().any(|r| std::ptr::fn_addr_eq(*r, of)) {
        readers.push(of);
    }
}

/// The role hierarchy a PHP value holds (`$hierarchy instanceof
/// RoleHierarchyInterface`), as a registered reader gives it.
pub fn role_hierarchy_of(value: &Value) -> Option<Arc<dyn RoleHierarchyInterface>> {
    ROLE_HIERARCHY_OF
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find_map(|of| of(value))
}

/// Adds `value` to an ordered set (`$set[$value] = $value`).
fn add(set: &mut Vec<String>, value: &str) {
    if !set.iter().any(|v| v == value) {
        set.push(value.to_owned());
    }
}

/// `class RoleHierarchy`.
///
/// A role of the hierarchy that holds a wildcard is a placeholder: it stands
/// for the roles that match it. A wildcard is a `*` after a `_` and before a
/// `_` or the end of the role.
#[derive(Debug, Clone)]
pub struct RoleHierarchy {
    hierarchy: Vec<(String, Vec<String>)>,
    map: Vec<(String, Vec<String>)>,
    /// `$rolePlaceholdersPatterns`: the regex that matches the roles each
    /// placeholder of the hierarchy stands for.
    role_placeholders_patterns: Vec<(String, Pcre)>,
}

/// `getPlaceholderPattern($role)`: the regex that matches the roles the
/// placeholder stands for, or `None` when the role has no valid wildcard.
fn placeholder_pattern(role: &str) -> Option<Pcre> {
    let mut pattern = b"/^".to_vec();
    let mut found = false;
    let mut literal_start = 0;
    for (index, _) in role.match_indices('*') {
        let after = role.as_bytes().get(index + 1);
        if index == 0 || role.as_bytes()[index - 1] != b'_' || !matches!(after, None | Some(b'_')) {
            continue;
        }
        pattern.extend(preg_quote(
            &role.as_bytes()[literal_start..index],
            Some(b'/'),
        ));
        pattern.extend(b".*");
        literal_start = index + 1;
        found = true;
    }
    if !found {
        return None;
    }
    pattern.extend(preg_quote(&role.as_bytes()[literal_start..], Some(b'/')));
    pattern.extend(b"$/");
    Pcre::new(&pattern).ok()
}

impl RoleHierarchy {
    /// `new RoleHierarchy($hierarchy)`: each role with the roles it
    /// includes.
    pub fn new(hierarchy: Vec<(String, Vec<String>)>) -> Self {
        let mut role_hierarchy = Self {
            hierarchy,
            map: Vec::new(),
            role_placeholders_patterns: Vec::new(),
        };
        role_hierarchy.build_role_map();
        role_hierarchy
    }

    /// The private `$hierarchy`, as reflection reads it: each role with
    /// the roles it includes, in the given order.
    pub fn hierarchy(&self) -> &[(String, Vec<String>)] {
        &self.hierarchy
    }

    fn children(&self, role: &str) -> Option<&Vec<String>> {
        self.hierarchy
            .iter()
            .find(|(main, _)| main == role)
            .map(|(_, roles)| roles)
    }

    /// `getParentRoleNames($roles)`.
    pub fn get_parent_role_names(&self, roles: &[String]) -> Vec<String> {
        let reachable_roles;
        let map = if self.role_placeholders_patterns.is_empty() {
            &self.map
        } else {
            reachable_roles = self.get_reachable_roles_of_hierarchy();
            &reachable_roles
        };
        let mut parent_roles = Vec::new();

        for role in roles {
            add(&mut parent_roles, role);

            for (parent, children) in map {
                if children.contains(role) {
                    add(&mut parent_roles, parent);
                }
            }
        }

        parent_roles
    }

    /// The protected `$map`: each role with the roles it reaches.
    pub fn map(&self) -> &[(String, Vec<String>)] {
        &self.map
    }

    /// `isset($this->rolePlaceholdersPatterns[$role])`.
    pub fn is_placeholder(&self, role: &str) -> bool {
        self.role_placeholders_patterns
            .iter()
            .any(|(placeholder, _)| placeholder == role)
    }

    /// `getMatchingPlaceholders($roles)`: the placeholders of the hierarchy
    /// that at least one of the roles matches.
    pub fn get_matching_placeholders(&self, roles: &[String]) -> Vec<String> {
        self.role_placeholders_patterns
            .iter()
            .filter(|(_, pattern)| {
                roles
                    .iter()
                    .any(|role| pattern.is_match(role.as_bytes()).unwrap_or(false))
            })
            .map(|(placeholder, _)| placeholder.clone())
            .collect()
    }

    /// `getReachableRolesOfHierarchy()`: the roles that each role named in
    /// the hierarchy reaches, placeholders included.
    ///
    /// The placeholders themselves are left out: they are patterns, not
    /// roles anyone can hold.
    fn get_reachable_roles_of_hierarchy(&self) -> Vec<(String, Vec<String>)> {
        let mut map: Vec<(String, Vec<String>)> = Vec::new();

        for (main, roles) in &self.map {
            for role in std::iter::once(main).chain(roles) {
                if !self.is_placeholder(role) && !map.iter().any(|(known, _)| known == role) {
                    let reachable = self.get_reachable_role_names(std::slice::from_ref(role));
                    map.push((role.clone(), reachable));
                }
            }
        }

        map
    }

    /// `addRolesMatchingPlaceholders($reachableRoles)`: adds the roles the
    /// matched placeholders stand for, and the ones those roles reach in
    /// turn. The placeholders themselves are never added.
    fn add_roles_matching_placeholders(&self, reachable_roles: &mut Vec<String>) {
        let mut visited: Vec<String> = Vec::new();

        loop {
            let placeholders: Vec<String> = self
                .get_matching_placeholders(reachable_roles)
                .into_iter()
                .filter(|placeholder| !visited.contains(placeholder))
                .collect();
            if placeholders.is_empty() {
                return;
            }
            for placeholder in placeholders {
                if let Some((_, map)) = self.map.iter().find(|(main, _)| *main == placeholder) {
                    for role in map {
                        add(reachable_roles, role);
                    }
                }
                visited.push(placeholder);
            }
        }
    }

    /// `buildRoleMap()`.
    fn build_role_map(&mut self) {
        let mut built = Vec::new();
        for (main, roles) in &self.hierarchy {
            let mut map = Vec::new();
            let mut visited: Vec<String> = Vec::new();
            let mut additional_roles = roles.clone();
            let mut index = 0;
            while let Some(role) = additional_roles.get(index).cloned() {
                add(&mut map, &role);
                index += 1;

                let Some(children) = self.children(&role) else {
                    continue;
                };

                visited.push(role);

                for role_to_add in children {
                    add(&mut map, role_to_add);
                }

                for additional_role in children {
                    if !visited.contains(additional_role) {
                        additional_roles.push(additional_role.clone());
                    }
                }
            }

            built.push((main.clone(), map));
        }
        self.map = built;
        self.role_placeholders_patterns = self
            .hierarchy
            .iter()
            .filter_map(|(main, _)| Some((main.clone(), placeholder_pattern(main)?)))
            .collect();
    }
}

impl RoleHierarchyInterface for RoleHierarchy {
    fn as_role_hierarchy(&self) -> Option<&RoleHierarchy> {
        Some(self)
    }

    fn get_reachable_role_names(&self, roles: &[String]) -> Vec<String> {
        let mut reachable_roles = Vec::new();

        for role in roles {
            add(&mut reachable_roles, role);

            let Some((_, map)) = self.map.iter().find(|(main, _)| main == role) else {
                continue;
            };

            for r in map {
                add(&mut reachable_roles, r);
            }
        }

        if !self.role_placeholders_patterns.is_empty() {
            self.add_roles_matching_placeholders(&mut reachable_roles);
        }

        reachable_roles
    }
}
