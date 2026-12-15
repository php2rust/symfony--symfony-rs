//! Port of Symfony\Component\Security\Core\Dumper\MermaidDumper.php and
//! MermaidDirection.php: a Mermaid flowchart of a role hierarchy.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Dumper/MermaidDumper.php Dumper/MermaidDirection.php

use std::collections::{BTreeMap, HashMap};

use crate::role::RoleHierarchyInterface;

/// `enum MermaidDirection: string`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MermaidDirection {
    /// `TOP_TO_BOTTOM = 'TB'`.
    #[default]
    TopToBottom,
    /// `TOP_DOWN = 'TD'`.
    TopDown,
    /// `BOTTOM_TO_TOP = 'BT'`.
    BottomToTop,
    /// `RIGHT_TO_LEFT = 'RL'`.
    RightToLeft,
    /// `LEFT_TO_RIGHT = 'LR'`.
    LeftToRight,
}

impl MermaidDirection {
    /// The cases, in declaration order.
    pub const CASES: [Self; 5] = [
        Self::TopToBottom,
        Self::TopDown,
        Self::BottomToTop,
        Self::RightToLeft,
        Self::LeftToRight,
    ];

    /// `->value`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::TopToBottom => "TB",
            Self::TopDown => "TD",
            Self::BottomToTop => "BT",
            Self::RightToLeft => "RL",
            Self::LeftToRight => "LR",
        }
    }

    /// `MermaidDirection::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::CASES.into_iter().find(|case| case.value() == value)
    }
}

/// Ids that break the diagram: the Mermaid keywords, and the properties
/// every JavaScript object has, since the layout engine stores nodes in
/// plain objects keyed by id.
const RESERVED_IDS: [&str; 28] = [
    "call",
    "class",
    "classDef",
    "click",
    "end",
    "flowchart",
    "graph",
    "href",
    "interpolate",
    "linkStyle",
    "style",
    "subgraph",
    "_blank",
    "_parent",
    "_self",
    "_top",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
    "__proto__",
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
];

/// `class MermaidDumper`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MermaidDumper;

impl MermaidDumper {
    /// `new MermaidDumper()`.
    pub const fn new() -> Self {
        Self
    }

    /// `dump($roleHierarchy, $direction)`: the role hierarchy as a Mermaid
    /// flowchart.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "an instance method, as upstream's"
    )]
    pub fn dump(
        &self,
        role_hierarchy: &dyn RoleHierarchyInterface,
        direction: MermaidDirection,
    ) -> String {
        let hierarchy = Self::extract_hierarchy(role_hierarchy);

        if hierarchy.is_empty() {
            return format!(
                "graph {}\n    classDef default fill:#e1f5fe;",
                direction.value()
            );
        }

        let mut output = vec![format!("graph {}", direction.value())];
        let all_roles = Self::get_all_roles(hierarchy);
        let ids = Self::get_node_ids(&all_roles);

        for role in &all_roles {
            output.push(format!(
                "    {}",
                Self::dump_node(role, &ids[role.as_str()])
            ));
        }

        for (parent_role, child_roles) in hierarchy {
            for child_role in child_roles {
                output.push(format!(
                    "    {} --> {}",
                    ids[parent_role.as_str()],
                    ids[child_role.as_str()]
                ));
            }
        }

        output.join("\n")
    }

    /// The private `$hierarchy` of a `RoleHierarchy`; empty for any other
    /// `RoleHierarchyInterface`.
    fn extract_hierarchy(role_hierarchy: &dyn RoleHierarchyInterface) -> &[(String, Vec<String>)] {
        role_hierarchy
            .as_role_hierarchy()
            .map_or(&[], |hierarchy| hierarchy.hierarchy())
    }

    /// Every role, parents and children, once each in the order of first
    /// appearance (`array_unique`).
    fn get_all_roles(hierarchy: &[(String, Vec<String>)]) -> Vec<String> {
        let mut all_roles: Vec<String> = Vec::new();
        for (parent_role, child_roles) in hierarchy {
            for role in std::iter::once(parent_role).chain(child_roles) {
                if !all_roles.contains(role) {
                    all_roles.push(role.clone());
                }
            }
        }
        all_roles
    }

    /// Gives each role a node id that no other role uses.
    ///
    /// When several roles normalize to the same id, the role whose name is
    /// that id keeps it, or else the first of them by name. The other roles
    /// get the first free numbered suffix in the order of their names, so
    /// the ids do not depend on the order of the hierarchy. A reserved id
    /// is kept by no role.
    fn get_node_ids(roles: &[String]) -> HashMap<String, String> {
        // `$rolesById[$id][] = $role`, in the order the ids first appear.
        let mut roles_by_id: Vec<(String, Vec<String>)> = Vec::new();
        for role in roles {
            let id = Self::normalize_role_name(role);
            match roles_by_id.iter_mut().find(|(known, _)| *known == id) {
                Some((_, same_id_roles)) => same_id_roles.push(role.clone()),
                None => roles_by_id.push((id, vec![role.clone()])),
            }
        }

        let mut ids = HashMap::new();
        for (id, same_id_roles) in &roles_by_id {
            // `sort($sameIdRoles, SORT_STRING)`: byte order.
            let same_id_roles: BTreeMap<&[u8], &String> = same_id_roles
                .iter()
                .map(|role| (role.as_bytes(), role))
                .collect();
            let same_id_roles: Vec<&String> = same_id_roles.into_values().collect();

            if !RESERVED_IDS.contains(&id.as_str()) {
                let owner = if same_id_roles.contains(&id) {
                    id
                } else {
                    same_id_roles[0]
                };
                ids.insert(owner.clone(), id.clone());
            }

            let mut i = 0;
            for role in same_id_roles {
                if ids.contains_key(role.as_str()) {
                    continue;
                }

                let suffixed_id = loop {
                    i += 1;
                    let suffixed_id = format!("{id}_{i}");
                    if !roles_by_id.iter().any(|(known, _)| *known == suffixed_id) {
                        break suffixed_id;
                    }
                };

                ids.insert(role.clone(), suffixed_id);
            }
        }

        ids
    }

    /// A role whose node id is not its name (e.g. "ROLE_ADMIN-TEST") needs
    /// an explicit label.
    fn dump_node(role: &str, id: &str) -> String {
        if id == role {
            return id.to_owned();
        }

        // "#" goes first so that the entity inserted after it is not
        // escaped again
        format!(
            "{id}[\"{}\"]",
            role.replace('#', "#35;").replace('"', "#quot;")
        )
    }

    /// `preg_replace('/[^a-zA-Z0-9_]/', '_', $role)`: each other byte
    /// becomes an underscore (the pattern has no `u` flag).
    fn normalize_role_name(role: &str) -> String {
        role.bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() || byte == b'_' {
                    char::from(byte)
                } else {
                    '_'
                }
            })
            .collect()
    }
}
