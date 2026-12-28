//! Port of Symfony\Component\Ldap\Security\MemberOfRoles.php: roles from
//! the groups an entry is a member of.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Security/MemberOfRoles.php

use php2rs_compatibility_tools::regex::Pcre;

use super::role_fetcher_interface::RoleFetcherInterface;
use crate::entry::Entry;

/// The default `$groupNameRegex`.
pub const DEFAULT_GROUP_NAME_REGEX: &str = "/^CN=(?P<group>[^,]+),ou.*$/i";

/// `final class MemberOfRoles`.
#[derive(Debug, Clone)]
pub struct MemberOfRoles {
    mapping: Vec<(String, String)>,
    attribute_name: String,
    group_name_regex: Option<Pcre>,
}

impl MemberOfRoles {
    /// `new MemberOfRoles($mapping, $attributeName, $groupNameRegex)`:
    /// group names to roles. A pattern PCRE refuses matches nothing, as
    /// `preg_match()` returns `false` for it.
    pub fn new(
        mapping: Vec<(String, String)>,
        attribute_name: &str,
        group_name_regex: &str,
    ) -> Self {
        Self {
            mapping,
            attribute_name: attribute_name.to_owned(),
            group_name_regex: Pcre::new(group_name_regex.as_bytes()).ok(),
        }
    }

    /// `new MemberOfRoles($mapping)`: the `ismemberof` attribute and the
    /// default pattern.
    pub fn with_mapping(mapping: Vec<(String, String)>) -> Self {
        Self::new(mapping, "ismemberof", DEFAULT_GROUP_NAME_REGEX)
    }

    fn get_group_name(&self, group: &str) -> String {
        let Some(regex) = &self.group_name_regex else {
            return group.to_owned();
        };
        let named = regex
            .group_names()
            .iter()
            .position(|name| *name == Some(b"group".as_slice()));
        let captures = regex.captures_from(group.as_bytes(), 0).ok().flatten();
        match (captures, named) {
            (Some(groups), Some(index)) => {
                groups
                    .get(index)
                    .copied()
                    .flatten()
                    .map_or_default(|(start, end)| {
                        String::from_utf8_lossy(&group.as_bytes()[start..end]).into_owned()
                    })
            }
            // The match has no "group" key: PHP reads null, which the
            // string return type makes an error; keep the group.
            _ => group.to_owned(),
        }
    }
}

impl RoleFetcherInterface for MemberOfRoles {
    fn fetch_roles(&self, entry: &Entry) -> Vec<String> {
        let Some(groups) = entry.get_attribute(&self.attribute_name, true) else {
            return Vec::new();
        };
        let mut roles: Vec<String> = Vec::new();
        for group in groups {
            let group_name = self.get_group_name(&group.to_string_lossy());
            if let Some((_, role)) = self.mapping.iter().find(|(name, _)| *name == group_name)
                && !roles.contains(role)
            {
                roles.push(role.clone());
            }
        }
        roles
    }
}
