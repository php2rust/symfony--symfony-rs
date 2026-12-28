//! Port of the DataModel\Write namespace of symfony/json-streamer: one
//! [`Node`] enum for the node classes, each with the PHP expression that
//! reads its value (its accessor).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer DataModel/Write/DataModelNodeInterface.php DataModel/Write/BackedEnumNode.php DataModel/Write/CollectionNode.php DataModel/Write/CompositeNode.php DataModel/Write/ObjectNode.php DataModel/Write/ScalarNode.php

use php2rs_compatibility_tools::value::Key;
use symfony_type_info::Type;

use crate::{Error, Result};

const COMPOSITE_NODE: &str = "Symfony\\Component\\JsonStreamer\\DataModel\\Write\\CompositeNode";

/// A data model node (`DataModelNodeInterface`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// `ScalarNode`: a builtin type.
    Scalar { accessor: String, ty: Type },
    /// `BackedEnumNode`.
    BackedEnum { accessor: String, ty: Type },
    /// `CollectionNode`: its item and key nodes.
    Collection {
        accessor: String,
        ty: Type,
        item: Box<Self>,
        key: Box<Self>,
    },
    /// `ObjectNode`: an object or generic type, its properties by streamed
    /// name, and whether it is a mock (a class already being generated).
    Object {
        accessor: String,
        ty: Type,
        properties: Vec<(Key, Self)>,
        mock: bool,
    },
    /// `CompositeNode`: its nodes, sorted.
    Composite { accessor: String, nodes: Vec<Self> },
}

impl Node {
    /// `new ScalarNode($accessor, $type)`.
    pub fn scalar(accessor: impl Into<String>, ty: Type) -> Self {
        Self::Scalar {
            accessor: accessor.into(),
            ty,
        }
    }

    /// `new BackedEnumNode($accessor, $type)`.
    pub fn backed_enum(accessor: impl Into<String>, ty: Type) -> Self {
        Self::BackedEnum {
            accessor: accessor.into(),
            ty,
        }
    }

    /// `new CollectionNode($accessor, $type, $item, $key)`.
    pub fn collection(accessor: impl Into<String>, ty: Type, item: Self, key: Self) -> Self {
        Self::Collection {
            accessor: accessor.into(),
            ty,
            item: Box::new(item),
            key: Box::new(key),
        }
    }

    /// `new ObjectNode($accessor, $type, $properties)`.
    pub fn object(accessor: impl Into<String>, ty: Type, properties: Vec<(Key, Self)>) -> Self {
        Self::Object {
            accessor: accessor.into(),
            ty,
            properties,
            mock: false,
        }
    }

    /// `ObjectNode::createMock($accessor, $type)`.
    pub fn object_mock(accessor: impl Into<String>, ty: Type) -> Self {
        Self::Object {
            accessor: accessor.into(),
            ty,
            properties: Vec::new(),
            mock: true,
        }
    }

    /// `new CompositeNode($accessor, $nodes)`: at least 2 nodes, none of
    /// them composite, sorted collections first, then objects and backed
    /// enums, subtypes before their supertypes, then scalars (a stable sort,
    /// as PHP's `usort()`).
    pub fn composite(accessor: impl Into<String>, mut nodes: Vec<Self>) -> Result<Self> {
        if nodes.len() < 2 {
            return Err(Error::invalid_argument(format!(
                "\"{COMPOSITE_NODE}\" expects at least 2 nodes."
            )));
        }
        if nodes.iter().any(|n| matches!(n, Self::Composite { .. })) {
            return Err(Error::invalid_argument(format!(
                "Cannot set \"{COMPOSITE_NODE}\" as a \"{COMPOSITE_NODE}\" node."
            )));
        }
        nodes.sort_by_key(|n| std::cmp::Reverse((n.precision(), n.count_ancestors())));
        Ok(Self::Composite {
            accessor: accessor.into(),
            nodes,
        })
    }

    /// `countAncestors()`: the parents and interfaces of a node's class.
    fn count_ancestors(&self) -> usize {
        if !matches!(self, Self::Object { .. } | Self::BackedEnum { .. }) {
            return 0;
        }
        self.get_type()
            .get_class_name()
            .and_then(symfony_type_info::class_table::get)
            .map_or(0, |entry| {
                entry.info.parents.len() + entry.info.interfaces.len()
            })
    }

    /// `NODE_PRECISION`: collections, then objects and backed enums, then
    /// scalars.
    const fn precision(&self) -> u8 {
        match self {
            Self::Collection { .. } => 3,
            Self::Object { .. } | Self::BackedEnum { .. } => 1,
            Self::Scalar { .. } | Self::Composite { .. } => 0,
        }
    }

    /// `getAccessor()`.
    pub fn accessor(&self) -> &str {
        match self {
            Self::Scalar { accessor, .. }
            | Self::BackedEnum { accessor, .. }
            | Self::Collection { accessor, .. }
            | Self::Object { accessor, .. }
            | Self::Composite { accessor, .. } => accessor,
        }
    }

    /// `getType()`: an object node's class type (a generic's wrapped
    /// type), a composite node's union.
    pub fn get_type(&self) -> Type {
        match self {
            Self::Scalar { ty, .. } | Self::BackedEnum { ty, .. } | Self::Collection { ty, .. } => {
                ty.clone()
            }
            Self::Object { ty, .. } => match ty {
                Type::Generic(generic) => generic.get_wrapped_type().clone(),
                other => other.clone(),
            },
            Self::Composite { nodes, .. } => {
                let types: Vec<Type> = nodes.iter().map(Self::get_type).collect();
                Type::union(types.clone()).unwrap_or_else(|_| types[0].clone())
            }
        }
    }

    /// `getIdentifier()`: the type's string (an object node's own type,
    /// generic types included).
    pub fn identifier(&self) -> String {
        match self {
            Self::Object { ty, .. } => ty.to_string(),
            other => other.get_type().to_string(),
        }
    }

    /// `withAccessor($accessor)`: an object node's properties have the
    /// old accessor replaced (`str_replace()`) in theirs.
    #[must_use]
    pub fn with_accessor(&self, new: &str) -> Self {
        match self {
            Self::Scalar { ty, .. } => Self::scalar(new, ty.clone()),
            Self::BackedEnum { ty, .. } => Self::backed_enum(new, ty.clone()),
            Self::Collection { ty, item, key, .. } => Self::Collection {
                accessor: new.to_owned(),
                ty: ty.clone(),
                item: item.clone(),
                key: key.clone(),
            },
            Self::Object {
                accessor,
                ty,
                properties,
                mock,
            } => Self::Object {
                accessor: new.to_owned(),
                ty: ty.clone(),
                properties: properties
                    .iter()
                    .map(|(name, property)| {
                        let replaced = str_replace(accessor, new, property.accessor());
                        (name.clone(), property.with_accessor(&replaced))
                    })
                    .collect(),
                mock: *mock,
            },
            Self::Composite { nodes, .. } => Self::Composite {
                accessor: new.to_owned(),
                nodes: nodes.iter().map(|n| n.with_accessor(new)).collect(),
            },
        }
    }
}

/// `str_replace($search, $replace, $subject)`.
pub(crate) fn str_replace(search: &str, replace: &str, subject: &str) -> String {
    if search.is_empty() {
        return subject.to_owned();
    }
    subject.replace(search, replace)
}
