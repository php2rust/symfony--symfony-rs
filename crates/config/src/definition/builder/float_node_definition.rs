//! Port of Symfony\Component\Config\Definition\Builder\FloatNodeDefinition.php:
//! the definition of a `FloatNode`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/Builder/FloatNodeDefinition.php

use crate::definition::base_node::Node;
use crate::definition::builder::node_definition::{Def, Definition, class};
use crate::definition::exception::Error;
use crate::definition::float_node::FloatNode;
use crate::definition::numeric_node;

/// `FloatNodeDefinition`.
pub type FloatNodeDefinition<P = ()> = Definition<class::Float, P>;

/// `instantiateNode()`.
pub(crate) fn instantiate_node(def: &Def) -> Result<Node, Error> {
    let parent = def.parent_node(numeric_node::CLASS)?;
    let (separator, n) = def.read(|s| (s.path_separator.clone(), s.numeric));
    FloatNode::with_separator(def.name_bytes(), parent.as_ref(), n.min, n.max, &separator)
}
