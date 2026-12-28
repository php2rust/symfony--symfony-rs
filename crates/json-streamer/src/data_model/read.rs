//! Port of the DataModel\Read namespace of symfony/json-streamer: one
//! [`Node`] enum for the node classes.
//!
//! An object node's property keeps its value transformers; upstream keeps
//! a closure that writes them around an accessor
//! ([`Property::accessor`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer DataModel/Read/DataModelNodeInterface.php DataModel/Read/BackedEnumNode.php DataModel/Read/CollectionNode.php DataModel/Read/CompositeNode.php DataModel/Read/ObjectNode.php DataModel/Read/ScalarNode.php

use php2rs_compatibility_tools::value::Key;
use symfony_type_info::Type;

use crate::mapping::ValueTransformerRef;
use crate::read::type_check;
use crate::{Error, Result};

const COMPOSITE_NODE: &str = "Symfony\\Component\\JsonStreamer\\DataModel\\Read\\CompositeNode";

/// An object node's property: `['name' => ..., 'value' => ..., 'accessor'
/// => ...]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    /// The PHP property name.
    pub name: String,
    /// The value's node.
    pub value: Node,
    /// The value transformers the accessor applies, in order.
    pub value_transformers: Vec<ValueTransformerRef>,
}

impl Property {
    /// `$property['accessor']($accessor)`: the PHP expression of the value
    /// once each transformer has been applied.
    ///
    /// Only the first transformer gets the decoded JSON value, which is not
    /// checked yet: it is checked against the type of a function's first
    /// parameter, for a property of `class`.
    pub fn accessor(&self, accessor: &str, class: &str) -> Result<String> {
        let mut accessor = accessor.to_owned();
        for (i, transformer) in self.value_transformers.iter().enumerate() {
            accessor = match transformer {
                ValueTransformerRef::Service(id) => format!(
                    "$transformers->get({})->transform({accessor}, $options)",
                    crate::php::var_export_string(id)
                ),
                ValueTransformerRef::Closure(closure) => {
                    if closure.is_anonymous() {
                        return Err(Error::runtime(format!(
                            "Cannot generate accessor for anonymous function \"{}\".",
                            closure.name()
                        )));
                    }
                    if i == 0
                        && let Some(check) =
                            closure.first_parameter_type().and_then(type_check::code)
                    {
                        // the first check assigns the value, so that the
                        // accessor is evaluated once
                        let check = check.replacen("$input", &format!("($input = {accessor})"), 1);
                        accessor = format!(
                            "({check} ? $input : throw new \\Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException(\\sprintf('Unexpected \"%s\" value for \"%s\".', \\get_debug_type($input), {})))",
                            crate::php::var_export_string(&format!("{class}::${}", self.name))
                        );
                    }
                    if closure.is_user_defined() {
                        format!("{}({accessor}, $options)", closure.function_name())
                    } else {
                        format!("{}({accessor})", closure.function_name())
                    }
                }
            };
        }
        Ok(accessor)
    }
}

/// A data model node (`DataModelNodeInterface`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// `ScalarNode`.
    Scalar(Type),
    /// `BackedEnumNode`.
    BackedEnum(Type),
    /// `CollectionNode`: its item node.
    Collection { ty: Type, item: Box<Self> },
    /// `ObjectNode`: properties by streamed name, and whether it is a mock.
    Object {
        ty: Type,
        properties: Vec<(Key, Property)>,
        mock: bool,
    },
    /// `CompositeNode`, sorted.
    Composite(Vec<Self>),
}

impl Node {
    /// `new CollectionNode($type, $item)`.
    pub fn collection(ty: Type, item: Self) -> Self {
        Self::Collection {
            ty,
            item: Box::new(item),
        }
    }

    /// `new ObjectNode($type, $properties)`.
    pub const fn object(ty: Type, properties: Vec<(Key, Property)>) -> Self {
        Self::Object {
            ty,
            properties,
            mock: false,
        }
    }

    /// `ObjectNode::createMock($type)`.
    pub const fn object_mock(ty: Type) -> Self {
        Self::Object {
            ty,
            properties: Vec::new(),
            mock: true,
        }
    }

    /// `new CompositeNode($nodes)`.
    pub fn composite(mut nodes: Vec<Self>) -> Result<Self> {
        if nodes.len() < 2 {
            return Err(Error::invalid_argument(format!(
                "\"{COMPOSITE_NODE}\" expects at least 2 nodes."
            )));
        }
        if nodes.iter().any(|n| matches!(n, Self::Composite(_))) {
            return Err(Error::invalid_argument(format!(
                "Cannot set \"{COMPOSITE_NODE}\" as a \"{COMPOSITE_NODE}\" node."
            )));
        }
        // lists before the other collections
        nodes.sort_by_key(|n| {
            std::cmp::Reverse((
                n.precision(),
                crate::read::php_generator::collection_is_list(n) == Some(true),
            ))
        });
        Ok(Self::Composite(nodes))
    }

    /// `NODE_PRECISION`: collections, then objects, backed enums and
    /// scalars.
    const fn precision(&self) -> u8 {
        match self {
            Self::Collection { .. } => 3,
            Self::Object { .. } => 2,
            Self::BackedEnum(_) => 1,
            Self::Scalar(_) | Self::Composite(_) => 0,
        }
    }

    /// `getType()`.
    pub fn get_type(&self) -> Type {
        match self {
            Self::Scalar(ty) | Self::BackedEnum(ty) | Self::Collection { ty, .. } => ty.clone(),
            Self::Object { ty, .. } => match ty {
                Type::Generic(generic) => generic.get_wrapped_type().clone(),
                other => other.clone(),
            },
            Self::Composite(nodes) => {
                let types: Vec<Type> = nodes.iter().map(Self::get_type).collect();
                Type::union(types.clone()).unwrap_or_else(|_| types[0].clone())
            }
        }
    }

    /// `getIdentifier()`: a composite node's is its nodes' identifiers,
    /// sorted and joined with `|`.
    pub fn identifier(&self) -> String {
        match self {
            Self::Object { ty, .. } => ty.to_string(),
            Self::Composite(nodes) => {
                let mut identifiers: Vec<String> = nodes.iter().map(Self::identifier).collect();
                identifiers.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
                identifiers.join("|")
            }
            other => other.get_type().to_string(),
        }
    }
}
