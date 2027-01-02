//! Port of Symfony\Component\Config\Definition\Dumper\JsonSchemaDumper.php:
//! a JSON Schema of a tree of nodes.
//!
//! A schema is a PHP array ([`PhpArray`]) with upstream's keys in upstream's
//! order; the caller encodes it, as upstream's callers do.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/Dumper/JsonSchemaDumper.php

use std::fmt;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value, php_array};

use crate::definition::array_shape_generator::alias_type;
use crate::definition::base_node::Node;
use crate::definition::exception::{Class, Error};
use crate::definition::numeric_node::number_value;
use crate::definition::{
    boolean_node, enum_node, integer_node, numeric_node, scalar_node, string_node, variable_node,
};
use crate::php;

pub const CLASS: &str = "Symfony\\Component\\Config\\Definition\\Dumper\\JsonSchemaDumper";

const REF: &str = "$ref";
const TYPE_ANY: &[u8] = b"any";
const TYPE_ARRAY: &[u8] = b"array";
const TYPE_BOOL: &[u8] = b"bool";
const VARIABLE_REF: &[u8] = b"#/$defs/types/variable";
const ARRAY_REF_PREFIX: &[u8] = b"#/$defs/types/array";
const OBJECT_REF_PREFIX: &[u8] = b"#/$defs/types/object";

/// `$resolveAlias`: the "$ref" pointer to the schema of the configuration
/// rooted at the given name, or `None` when unknown.
pub type AliasResolver = Box<dyn Fn(&[u8]) -> Option<Vec<u8>> + Send + Sync>;

/// `final class JsonSchemaDumper`.
pub struct JsonSchemaDumper {
    parameter_schemas: Vec<Value>,
    resolve_alias: Option<AliasResolver>,
    type_defs: PhpArray,
}

impl fmt::Debug for JsonSchemaDumper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JsonSchemaDumper")
            .field("parameter_schemas", &self.parameter_schemas)
            .finish_non_exhaustive()
    }
}

impl Default for JsonSchemaDumper {
    fn default() -> Self {
        Self::new(Vec::new(), None)
    }
}

fn list<I: IntoIterator<Item = V>, V: Into<Value>>(items: I) -> Value {
    Value::Array(PhpArray::list(items.into_iter().map(Into::into)))
}

/// `['$ref' => $ref]`.
fn reference(target: impl AsRef<[u8]>) -> PhpArray {
    php_array![REF => Value::from(PhpString::from(target.as_ref()))]
}

/// `['anyOf' => $schemas]`.
fn any_of(schemas: Vec<PhpArray>) -> PhpArray {
    php_array!["anyOf" => list(schemas.into_iter().map(Value::Array))]
}

fn get<'a>(schema: &'a PhpArray, key: &str) -> Option<&'a Value> {
    schema.get(&Key::from(key)).filter(|v| !v.is_null())
}

/// `$schema[$key] ?? []`.
fn sub_array(schema: &PhpArray, key: &str) -> PhpArray {
    match get(schema, key) {
        Some(Value::Array(a)) => a.clone(),
        _ => PhpArray::new(),
    }
}

/// `$schema['$ref'] ?? ''`.
fn ref_of(schema: &PhpArray) -> &[u8] {
    match get(schema, REF) {
        Some(Value::String(s)) => s.as_bytes(),
        _ => b"",
    }
}

/// `$schema['anyOf'] ?? [$schema]`.
fn forms(schema: &PhpArray) -> Vec<PhpArray> {
    match get(schema, "anyOf") {
        Some(Value::Array(forms)) => forms
            .values()
            .filter_map(|form| match form {
                Value::Array(form) => Some(form.clone()),
                _ => None,
            })
            .collect(),
        _ => vec![schema.clone()],
    }
}

/// `$left + $right`: the keys of the left array win.
fn union(mut left: PhpArray, right: &PhpArray) -> PhpArray {
    for (k, v) in right.iter() {
        if !left.contains_key(k) {
            left.insert(k.clone(), v.clone());
        }
    }
    left
}

/// `[...$left, ...$right]` for string keys.
fn spread(mut left: PhpArray, right: &PhpArray) -> PhpArray {
    for (k, v) in right.iter() {
        left.insert(k.clone(), v.clone());
    }
    left
}

/// `'^'.preg_quote($singular).'$'`.
fn singular_pattern(singular: &[u8]) -> Key {
    Key::from_bytes(
        &[
            b"^",
            php2rs_compatibility_tools::regex::preg_quote(singular, None).as_slice(),
            b"$",
        ]
        .concat(),
    )
}

/// `PARAMETERIZABLE_DEFS`.
fn parameterizable_defs() -> PhpArray {
    let mut defs = PhpArray::new();
    for name in ["string", "boolean", "integer", "number"] {
        defs.insert(name, Value::Array(php_array!["type" => name]));
        defs.insert(
            format!("{name}_null").as_str(),
            Value::Array(php_array!["type" => list([name, "null"])]),
        );
    }
    defs
}

/// `STRUCTURAL_DEFS`.
fn structural_defs() -> PhpArray {
    php_array![
        "variable" => Value::Array(php_array![
            "type" => list(["array", "boolean", "null", "number", "object", "string"]),
        ]),
        "scalar" => Value::Array(php_array![
            "type" => list(["boolean", "null", "number", "string"]),
        ]),
        "array" => Value::Array(php_array!["type" => "array"]),
        "array_null" => Value::Array(php_array!["type" => list(["array", "null"])]),
        // PHP decodes an empty map and an empty list to the same array, so a map accepts an empty list
        "object" => Value::Array(php_array!["type" => list(["object", "array"]), "maxItems" => 0]),
        "object_null" => Value::Array(php_array![
            "type" => list(["object", "array", "null"]),
            "maxItems" => 0,
        ]),
    ]
}

impl JsonSchemaDumper {
    /// `new JsonSchemaDumper($parameterSchemas, $resolveAlias)`: additional
    /// JSON Schema fragments included as anyOf options for scalar and
    /// structural nodes.
    pub fn new(parameter_schemas: Vec<PhpArray>, resolve_alias: Option<AliasResolver>) -> Self {
        let parameter_schemas: Vec<Value> =
            parameter_schemas.into_iter().map(Value::Array).collect();
        Self {
            type_defs: build_type_defs(&parameter_schemas),
            parameter_schemas,
            resolve_alias,
        }
    }

    /// `getAllDefs()`: all shared definitions nested under "types". In a full
    /// schema, include this under "$defs" so that "$ref":
    /// "#/$defs/types/..." resolves correctly.
    pub fn get_all_defs(&self) -> PhpArray {
        let mut defs = spread(structural_defs(), &self.type_defs);

        // Array nodes can turn booleans into an empty array or accept false to unset the node.
        for name in ["array", "array_null", "object", "object_null"] {
            let own = sub_array(&defs, name);
            defs.insert(
                format!("{name}_or_false").as_str(),
                Value::Array(any_of(vec![own.clone(), php_array!["const" => false]])),
            );
            defs.insert(
                format!("{name}_or_true").as_str(),
                Value::Array(any_of(vec![own.clone(), php_array!["const" => true]])),
            );
            defs.insert(
                format!("{name}_or_boolean").as_str(),
                Value::Array(any_of(vec![own, php_array!["type" => "boolean"]])),
            );
        }

        php_array!["types" => Value::Array(defs)]
    }

    /// `dump($node, $meta)`: a full JSON Schema from the given root node,
    /// with additional attributes in the schema root.
    pub fn dump(&self, node: &Node, meta: &PhpArray) -> Result<PhpArray, Error> {
        let mut schema = spread(
            php_array!["$schema" => "https://json-schema.org/draft/2020-12/schema"],
            meta,
        );
        schema.insert("$defs", Value::Array(self.get_all_defs()));
        Ok(spread(schema, &self.dump_node(node)?))
    }

    /// `dumpNode($node)`.
    pub fn dump_node(&self, node: &Node) -> Result<PhpArray, Error> {
        self.dump_node_in(node, false)
    }

    /// `dumpNode()`, `in_list_item` being the `$inListItem` property.
    fn dump_node_in(&self, node: &Node, in_list_item: bool) -> Result<PhpArray, Error> {
        let elements_at_parent_level = children_with_elements_at_parent_level(node)?;
        let accepts_any_value = elements_at_parent_level.is_empty()
            && node.is_base_node()
            && node
                .get_normalized_types()
                .iter()
                .any(|t| t.as_bytes() == TYPE_ANY);
        let resolve = |alias: &[u8]| self.resolve_alias.as_ref().and_then(|f| f(alias));

        let mut schema = if let Some(target) = alias_type(node, Some(&resolve)) {
            reference(target)
        } else if accepts_any_value {
            // the closure can turn any value into a valid one
            reference(VARIABLE_REF)
        } else if node.is_prototyped_array_node() {
            self.dump_prototyped_array_node(node, in_list_item)?
        } else if node.is_array_node() {
            let mut schema = spread(
                reference(array_shape_type_ref(
                    node,
                    if node.is_nullable()? {
                        "object_null"
                    } else {
                        "object"
                    },
                    in_list_item,
                )?),
                &self.dump_array_node_properties(node, in_list_item)?,
            );

            if let Some(key) = wraps_arrays_into(node)? {
                let mut schemas = vec![schema.clone()];
                schemas.extend(dump_wrapped_arrays(node, &key, &schema)?);
                schema = any_of(schemas);
            }

            for child in &elements_at_parent_level {
                let mut schemas = vec![schema.clone()];
                schemas.extend(self.dump_elements_at_parent_level(
                    node,
                    child,
                    &schema,
                    in_list_item,
                )?);
                schema = any_of(schemas);
            }
            schema
        } else {
            self.dump_leaf_node(node)?
        };

        if node.is_base_node() {
            schema = describe(node, schema, accepts_any_value)?;
        }

        if let Some(Value::Array(types)) = get(&schema, "type")
            && types.len() == 1
            && let Some(only) = types.get(&Key::Int(0)).cloned()
        {
            schema.insert("type", only);
        }

        Ok(schema)
    }

    fn dump_prototyped_array_node(
        &self,
        node: &Node,
        in_list_item: bool,
    ) -> Result<PhpArray, Error> {
        let prototype_schema = Value::Array(self.dump_prototype(node, in_list_item)?);
        let nullable = node.is_nullable()?;
        let array_type = if nullable { "array_null" } else { "array" };
        let object_type = if nullable { "object_null" } else { "object" };
        let min = node.get_min_number_of_elements()?;

        if !has_key_attribute(node)? {
            let mut schema = reference(array_shape_type_ref(node, array_type, in_list_item)?);
            schema.insert("items", prototype_schema);
            if min != 0 {
                schema.insert("minItems", Value::Int(min));
            }
            return Ok(any_of(vec![schema, self.dump_map_of_items(node)?]));
        }

        let mut schema = reference(array_shape_type_ref(node, object_type, in_list_item)?);
        schema.insert("additionalProperties", prototype_schema.clone());

        if min != 0 {
            schema.insert("minProperties", Value::Int(min));
            schema.insert("minItems", Value::Int(min));
        }

        // A normalization closure rewrites the input before the key-attribute
        // rules apply, so such a map also accepts the equivalent list form.
        if node.has_normalization_closures() && !node.get_prototype()?.is_array_node() {
            let mut list_schema = reference(array_shape_type_ref(node, array_type, in_list_item)?);
            list_schema.insert("items", prototype_schema);
            if min != 0 {
                list_schema.insert("minItems", Value::Int(min));
            }
            return Ok(any_of(vec![schema, list_schema]));
        }

        let wrapped_types = attribute_strings(node, b"wraps_scalars_into_list");
        if !wrapped_types.is_empty() {
            // acceptAndWrap() wraps a scalar into a list of one item, so a list of such scalars is valid too
            let mut list_schema = reference(array_shape_type_ref(node, array_type, in_list_item)?);
            list_schema.insert("items", Value::Array(dump_types(&wrapped_types)?));
            return Ok(any_of(vec![schema, list_schema]));
        }

        Ok(schema)
    }

    /// The schema of a node that has no children and no prototype.
    fn dump_leaf_node(&self, node: &Node) -> Result<PhpArray, Error> {
        let typed = |name: &str| -> Result<PhpArray, Error> {
            Ok(reference(format!(
                "#/$defs/types/{name}{}",
                if node.is_nullable()? { "_null" } else { "" }
            )))
        };

        if node.is_instance_of(boolean_node::CLASS) {
            return typed("boolean");
        }
        if node.is_instance_of(string_node::CLASS) {
            return typed("string");
        }
        if node.is_instance_of(enum_node::CLASS) {
            let mut enum_values: Vec<Value> = Vec::new();
            for case in node.get_values()? {
                match enum_case(&case) {
                    Some(c) => {
                        enum_values.push(enum_tag(c));
                        if let Some(value) = c.value() {
                            enum_values.push(value.clone());
                        }
                    }
                    None => enum_values.push(case),
                }
            }
            if node.get_enum_fqcn()?.is_some() && !enum_values.iter().any(Value::is_null) {
                // a node bound to an enum FQCN accepts null and maps it to null
                enum_values.push(Value::Null);
            }
            let schema = php_array!["enum" => list(enum_values)];
            if self.parameter_schemas.is_empty() {
                return Ok(schema);
            }
            let mut schemas = vec![Value::Array(schema)];
            schemas.extend(self.parameter_schemas.iter().cloned());
            return Ok(php_array!["anyOf" => list(schemas)]);
        }
        if node.is_instance_of(numeric_node::CLASS) {
            let mut schema = typed(if node.is_instance_of(integer_node::CLASS) {
                "integer"
            } else {
                "number"
            })?;

            if let Some(min) = node.get_min()? {
                schema.insert("minimum", number_value(min));
            }

            if let Some(max) = node.get_max()? {
                schema.insert("maximum", number_value(max));
            }
            return Ok(schema);
        }
        if node.is_instance_of(scalar_node::CLASS) {
            return Ok(reference("#/$defs/types/scalar"));
        }
        if node.is_instance_of(variable_node::CLASS) {
            return Ok(reference(VARIABLE_REF));
        }
        Ok(php_array!["type" => list(["null"])])
    }

    /// `dumpPrototype()`.
    fn dump_prototype(&self, node: &Node, in_list_item: bool) -> Result<PhpArray, Error> {
        self.dump_node_in(
            &node.get_prototype()?,
            in_list_item || !has_key_attribute(node)?,
        )
    }

    /// `dumpArrayNodeProperties()`: describes the keys declared by the
    /// children of an array node.
    fn dump_array_node_properties(
        &self,
        node: &Node,
        in_list_item: bool,
    ) -> Result<PhpArray, Error> {
        let children = node.get_children()?;
        let find = |name: &Key| children.iter().find(|(k, _)| k == name).map(|(_, c)| c);
        let mut properties = PhpArray::new();
        let mut required: Vec<Value> = Vec::new();

        for (_, child) in &children {
            let name = child.get_name();
            properties.insert(
                Key::from(name.clone()),
                Value::Array(self.dump_node_in(child, in_list_item)?),
            );
            // another file can provide the child, except in the items of a list, which are never merged
            if in_list_item && child.is_required() {
                required.push(Value::String(name));
            }
        }

        let mut pattern_properties = PhpArray::new();
        for (singular, plural) in node.get_xml_remappings()? {
            let plural = Key::from(plural);
            let Some(child) = find(&plural) else {
                continue;
            };
            if find(&Key::from(singular.clone())).is_some() {
                continue;
            }

            // a pattern accepts the singular key without proposing it to completion
            let schema = if child.is_prototyped_array_node() && !has_key_attribute(child)? {
                let own = match properties.get(&plural) {
                    Some(Value::Array(own)) => own.clone(),
                    _ => PhpArray::new(),
                };
                any_of(vec![
                    self.dump_prototype(child, in_list_item)?,
                    without_map_forms(own),
                ])
            } else {
                reference(VARIABLE_REF)
            };
            pattern_properties.insert(singular_pattern(&singular), Value::Array(schema));
        }

        let mut schema = PhpArray::new();
        if !children.is_empty() {
            schema.insert("properties", Value::Array(properties));
        }
        if !required.is_empty() {
            schema.insert("required", list(required));
        }
        if !pattern_properties.is_empty() {
            schema.insert("patternProperties", Value::Array(pattern_properties));
        }
        if !children.is_empty() {
            schema.insert(
                "additionalProperties",
                Value::Bool(node.should_ignore_extra_keys()?),
            );
        }

        Ok(schema)
    }

    /// `dumpElementsAtParentLevel()`: describes the elements of the given
    /// child as the parent node accepts them. The keys of the elements are
    /// given next to the keys of the parent node, which a normalization
    /// closure rewrites into the elements of the child.
    fn dump_elements_at_parent_level(
        &self,
        node: &Node,
        child: &Node,
        schema: &PhpArray,
        in_list_item: bool,
    ) -> Result<Vec<PhpArray>, Error> {
        let element = child.get_prototype()?;
        // the key that names the elements is consumed by the child, so the elements cannot provide it
        let consumed = child.get_key_attribute()?;
        let consumed_key = consumed.clone().map(Key::from);

        let mut schemas = Vec::new();
        for mut element_schema in forms(&self.dump_prototype(child, in_list_item)?) {
            if get(&element_schema, "properties").is_none() {
                if ref_of(&element_schema) != VARIABLE_REF || !element.is_array_node() {
                    // the elements have no key that can be given in the parent node
                    continue;
                }

                // the elements accept any value, but the node still declares the keys of the shape
                element_schema = self.dump_array_node_properties(&element, in_list_item)?;
            }

            let mut flat = schema.clone();
            let mut properties = get(schema, "properties").map(|_| sub_array(schema, "properties"));
            if let Some(properties) = &mut properties {
                properties.remove(&Key::from(child.get_name()));
            }
            let mut patterns =
                get(schema, "patternProperties").map(|_| sub_array(schema, "patternProperties"));

            for (singular, plural) in node.get_xml_remappings()? {
                if plural == child.get_name()
                    && let Some(patterns) = &mut patterns
                {
                    patterns.remove(&singular_pattern(&singular));
                }
            }

            for (name, property) in sub_array(&element_schema, "properties").iter() {
                // the keys that name the elements are consumed by the child
                if consumed_key.as_ref() != Some(name) {
                    properties
                        .get_or_insert_with(PhpArray::new)
                        .insert(name.clone(), property.clone());
                }
            }
            for (name, property) in sub_array(&element_schema, "patternProperties").iter() {
                patterns
                    .get_or_insert_with(PhpArray::new)
                    .insert(name.clone(), property.clone());
            }

            match properties {
                Some(properties) if !properties.is_empty() => {
                    flat.insert("properties", Value::Array(properties));
                }
                _ => {
                    flat.remove(&Key::from("properties"));
                }
            }
            if let Some(patterns) = patterns {
                flat.insert("patternProperties", Value::Array(patterns));
            }

            let consumed = consumed.clone().map(Value::String);
            let required: Vec<Value> = sub_array(&element_schema, "required")
                .values()
                .filter(|name| consumed.as_ref() != Some(*name))
                .cloned()
                .collect();
            if !required.is_empty() {
                let own = sub_array(&flat, "required");
                flat.insert("required", list(own.values().cloned().chain(required)));
            }

            flat.insert(
                "additionalProperties",
                get(&element_schema, "additionalProperties")
                    .cloned()
                    .unwrap_or(Value::Bool(false)),
            );

            schemas.push(flat);
        }

        Ok(schemas)
    }

    /// `dumpMapOfItems()`: describes the map that a node without key
    /// attribute accepts in place of a list, as normalization keeps its keys.
    fn dump_map_of_items(&self, node: &Node) -> Result<PhpArray, Error> {
        // the items of a map are merged by key, so another file can provide their children
        let mut schema = reference(array_shape_type_ref(
            node,
            if node.is_nullable()? {
                "object_null"
            } else {
                "object"
            },
            false,
        )?);
        schema.insert(
            "additionalProperties",
            Value::Array(self.dump_node_in(&node.get_prototype()?, false)?),
        );

        let min = node.get_min_number_of_elements()?;
        if min != 0 {
            schema.insert("minProperties", Value::Int(min));
            schema.insert("minItems", Value::Int(min));
        }

        Ok(schema)
    }
}

/// What `dumpNode()` adds for a `BaseNode`: the types its closures accept,
/// its default value, its texts and its deprecation.
fn describe(node: &Node, mut schema: PhpArray, accepts_any_value: bool) -> Result<PhpArray, Error> {
    let default = if node.has_default_value() {
        Some(node.get_default_value()?)
    } else {
        None
    };
    let is_scalar = node.is_instance_of(scalar_node::CLASS);
    let mut normalized_types: Vec<Vec<u8>> = node
        .get_normalized_types()
        .iter()
        .map(|t| t.to_vec())
        .chain(attribute_strings(node, b"_json_schema_accepted_types"))
        .filter(|t| t != TYPE_ANY && (is_scalar || t != TYPE_ARRAY))
        .collect();

    if get(&schema, "type").is_some() && default.as_ref().is_some_and(Value::is_null) {
        normalized_types.push(b"null".to_vec());
    }

    if !normalized_types.is_empty() && !accepts_any_value {
        let normalized_types_schema = dump_types(&normalized_types)?;
        if get(&schema, "anyOf").is_some() {
            let mut schemas = forms(&schema);
            schemas.push(normalized_types_schema);
            schema.insert("anyOf", list(schemas.into_iter().map(Value::Array)));
        } else {
            schema = any_of(vec![schema, normalized_types_schema]);
        }
    }

    if let Some(default) = default
        && !(node.is_array_node() && matches!(&default, Value::Array(a) if a.is_empty()))
    {
        schema.insert("default", dump_default_value(default));
    }

    if let Some(info) = node.hint() {
        schema.insert("description", Value::String(info));
    }

    let example = node.get_example();
    if php::truthy(&example) {
        schema.insert("examples", list([example]));
    }

    if node.is_deprecated() {
        schema.insert("deprecated", Value::Bool(true));
        let mut message = node.get_deprecation_message(Some(node))?;
        if let Some(rest) = message.strip_prefix(b"Since ") {
            message = [b"Deprecated since ", rest].concat();
        }
        if let Some(description) = get(&schema, "description") {
            message.extend_from_slice(b"\n\n");
            message.extend(php::to_bytes(description));
        }
        schema.insert("description", Value::from(PhpString::from(message)));
    }

    Ok(schema)
}

/// `if ($node->getKeyAttribute())`.
fn has_key_attribute(node: &Node) -> Result<bool, Error> {
    Ok(node
        .get_key_attribute()?
        .is_some_and(|k| php::truthy(&Value::String(k))))
}

/// An attribute that holds a list of strings.
fn attribute_strings(node: &Node, name: &[u8]) -> Vec<Vec<u8>> {
    match node.get_attribute(name, Value::Null) {
        Value::Array(types) => types.values().map(php::to_bytes).collect(),
        _ => Vec::new(),
    }
}

/// `arrayShapeTypeRef()`: the type of the array shape of a node, including
/// the booleans accepted by the node.
fn array_shape_type_ref(node: &Node, name: &str, in_list_item: bool) -> Result<String, Error> {
    // the type form of the schema already accepts booleans, as for canBeEnabled() nodes
    let accepts_booleans = node
        .get_normalized_types()
        .iter()
        .any(|t| t.as_bytes() == TYPE_BOOL)
        || attribute_strings(node, b"_json_schema_accepted_types")
            .iter()
            .any(|t| t == TYPE_BOOL);
    if accepts_booleans {
        return Ok(format!("#/$defs/types/{name}"));
    }

    // an empty array does not satisfy a minimum number of elements, nor the required children of a list item
    let rejects_empty_array = if node.is_prototyped_array_node() {
        node.get_min_number_of_elements()? > 0
    } else {
        in_list_item
            && node
                .get_children()?
                .iter()
                .any(|(_, child)| child.is_required())
    };

    let mut accepts_true = false;
    let mut accepts_false = php::truthy(&node.get_attribute(b"can_be_unset", Value::Null));
    if !rejects_empty_array {
        let equivalents = node.get_equivalent_values();
        let accepts = |boolean: bool| {
            equivalents.iter().any(|(from, to)| {
                matches!(from, Value::Bool(b) if *b == boolean)
                    && matches!(to, Value::Array(a) if a.is_empty())
            })
        };

        accepts_true = accepts(true);
        accepts_false = accepts_false || accepts(false);
    }
    let suffix = match (accepts_true, accepts_false) {
        (true, true) => "_or_boolean",
        (true, false) => "_or_true",
        (false, true) => "_or_false",
        (false, false) => "",
    };

    Ok(format!("#/$defs/types/{name}{suffix}"))
}

/// `dumpTypes()`.
fn dump_types(types: &[Vec<u8>]) -> Result<PhpArray, Error> {
    let mut names: Vec<&str> = Vec::new();
    for t in types {
        let own: &[&str] = match t.as_slice() {
            b"int" => &["integer"],
            b"string" | b"backed-enum" => &["string"],
            TYPE_BOOL => &["boolean"],
            TYPE_ARRAY => &["array", "object"],
            b"null" => &["null"],
            TYPE_ANY => {
                return Err(Error::new(
                    Class::UnexpectedValue,
                    "TYPE_ANY is not expected as normalized type.",
                ));
            }
            other => {
                return Err(Error::new(
                    Class::Other {
                        class: "UnhandledMatchError".to_owned(),
                        exception: false,
                    },
                    [b"Unhandled match case '", other, b"'"].concat(),
                ));
            }
        };
        for name in own {
            if !names.contains(name) {
                names.push(name);
            }
        }
    }
    Ok(php_array!["type" => list(names)])
}

/// `getChildrenWithElementsAtParentLevel()`: the children whose elements can
/// be given in this node instead of in the child.
fn children_with_elements_at_parent_level(node: &Node) -> Result<Vec<Node>, Error> {
    if !node.is_array_node() {
        return Ok(Vec::new());
    }
    Ok(node
        .get_children()?
        .into_iter()
        .map(|(_, child)| child)
        .filter(|child| {
            child.is_prototyped_array_node() && child.has_attribute(b"elements_at_parent_level")
        })
        .collect())
}

/// `dumpWrappedArrays()`: describes the arrays that normalization wraps into
/// the given child, as they do not set it.
fn dump_wrapped_arrays(node: &Node, key: &Key, schema: &PhpArray) -> Result<Vec<PhpArray>, Error> {
    let mut patterns = sub_array(schema, "patternProperties");
    let mut excluded_keys = vec![key.to_value()];
    for (singular, plural) in node.get_xml_remappings()? {
        if Key::from(plural) == *key {
            patterns.remove(&singular_pattern(&singular));
            excluded_keys.push(Value::String(singular));
        }
    }

    let mut properties = sub_array(schema, "properties");
    let wrapped = match properties.remove(key) {
        Some(Value::Array(wrapped)) => wrapped,
        _ => PhpArray::new(),
    };

    let wrapped_schemas = if get(&wrapped, "anyOf").is_none() && ref_of(&wrapped) == VARIABLE_REF {
        // a variable child takes a list or a map as is
        vec![reference(ARRAY_REF_PREFIX), reference(OBJECT_REF_PREFIX)]
    } else {
        forms(&wrapped)
    };

    let mut schemas = Vec::new();
    for mut wrapped_schema in wrapped_schemas {
        if ref_of(&wrapped_schema).starts_with(ARRAY_REF_PREFIX) {
            // a list goes into the child as a whole
            schemas.push(wrapped_schema);
        } else if ref_of(&wrapped_schema).starts_with(OBJECT_REF_PREFIX) {
            for name in ["default", "description", "examples", "deprecated"] {
                wrapped_schema.remove(&Key::from(name));
            }

            // the keys that name the other children are not wrapped
            let all = union(
                properties.clone(),
                &sub_array(&wrapped_schema, "properties"),
            );
            if !all.is_empty() {
                wrapped_schema.insert("properties", Value::Array(all));
            }

            let all = union(
                patterns.clone(),
                &sub_array(&wrapped_schema, "patternProperties"),
            );
            if !all.is_empty() {
                wrapped_schema.insert("patternProperties", Value::Array(all));
            }

            wrapped_schema.insert(
                "propertyNames",
                Value::Array(php_array![
                    "not" => Value::Array(php_array!["enum" => list(excluded_keys.clone())]),
                ]),
            );
            schemas.push(wrapped_schema);
        }
    }

    Ok(schemas)
}

/// `withoutMapForms()`: removes the map forms from the schema of a list, as
/// normalization wraps a map given to its singular key into a single item.
fn without_map_forms(mut schema: PhpArray) -> PhpArray {
    if get(&schema, "anyOf").is_none() {
        return schema;
    }

    let mut kept = forms(&schema);
    kept.retain(|form| !ref_of(form).starts_with(OBJECT_REF_PREFIX));
    schema.remove(&Key::from("anyOf"));

    if kept.len() == 1 {
        union(kept.remove(0), &schema)
    } else {
        union(any_of(kept), &schema)
    }
}

/// `wrapsArraysInto()`.
fn wraps_arrays_into(node: &Node) -> Result<Option<Key>, Error> {
    if let Some(key) = Key::from_value(&node.get_attribute(b"wraps_arrays_into", Value::Null))
        .filter(|_| node.has_attribute(b"wraps_arrays_into"))
    {
        return Ok(Some(key));
    }

    if !node.has_attribute(b"_json_schema_wraps_arrays_into") {
        return Ok(None);
    }
    let hint = node.get_attribute(b"_json_schema_wraps_arrays_into", Value::Null);
    let key = Key::from_value(&hint);

    if let Some(key) = &key
        && node.get_children()?.iter().any(|(name, _)| name == key)
    {
        return Ok(Some(key.clone()));
    }
    Err(Error::new(
        Class::Logic,
        php::Msg::new("The \"_json_schema_wraps_arrays_into\" hint cannot wrap arrays into \"")
            .b(&php::to_bytes(&hint))
            .s("\" as it is not a child of the node at path \"")
            .b(&node.get_path())
            .s("\"."),
    ))
}

fn enum_case(value: &Value) -> Option<&EnumCase> {
    value.as_object()?.downcast_ref::<EnumCase>()
}

/// `sprintf('!php/enum %s::%s', $case::class, $case->name)`.
fn enum_tag(case: &EnumCase) -> Value {
    Value::from(format!("!php/enum {}::{}", case.class(), case.name()))
}

/// `dumpDefaultValue()`.
fn dump_default_value(value: Value) -> Value {
    match value {
        Value::Array(array) => {
            let mut dumped = PhpArray::new();
            for (k, v) in array.iter() {
                dumped.insert(k.clone(), dump_default_value(v.clone()));
            }
            Value::Array(dumped)
        }
        value => match enum_case(&value) {
            Some(case) if case.value().is_none() => enum_tag(case),
            _ => value,
        },
    }
}

/// `buildTypeDefs()`.
fn build_type_defs(parameter_schemas: &[Value]) -> PhpArray {
    let mut defs = parameterizable_defs();
    if parameter_schemas.is_empty() {
        return defs;
    }

    let structural = structural_defs();
    for name in ["array", "array_null", "object", "object_null"] {
        defs.insert(name, Value::Array(sub_array(&structural, name)));
    }

    let mut extended = PhpArray::new();
    for (name, def) in defs.iter() {
        let mut schemas = vec![def.clone()];
        schemas.extend(parameter_schemas.iter().cloned());
        extended.insert(
            name.clone(),
            Value::Array(php_array!["anyOf" => list(schemas)]),
        );
    }
    extended
}
