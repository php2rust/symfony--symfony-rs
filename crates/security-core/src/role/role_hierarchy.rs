//! Port of Symfony\Component\Security\Core\Role\RoleHierarchy.php and its
//! interface.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Role/RoleHierarchy.php Role/RoleHierarchyInterface.php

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

/// Adds `value` to an ordered set (`$set[$value] = $value`).
fn add(set: &mut Vec<String>, value: &str) {
    if !set.iter().any(|v| v == value) {
        set.push(value.to_owned());
    }
}

/// `class RoleHierarchy`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleHierarchy {
    hierarchy: Vec<(String, Vec<String>)>,
    map: Vec<(String, Vec<String>)>,
}

impl RoleHierarchy {
    /// `new RoleHierarchy($hierarchy)`: each role with the roles it
    /// includes.
    pub fn new(hierarchy: Vec<(String, Vec<String>)>) -> Self {
        let mut role_hierarchy = Self {
            hierarchy,
            map: Vec::new(),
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
        let mut parent_roles = Vec::new();

        for role in roles {
            add(&mut parent_roles, role);

            for (parent, children) in &self.map {
                if children.contains(role) {
                    add(&mut parent_roles, parent);
                }
            }
        }

        parent_roles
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

        reachable_roles
    }
}
