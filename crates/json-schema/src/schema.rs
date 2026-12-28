//! Port of Symfony\Component\JsonSchema\Schema.php: a generated JSON
//! Schema, a root schema and the named definitions it references.
//!
//! Empty schemas are returned as `\ArrayObject` instances, so that
//! `json_encode()` turns them into JSON objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema Schema.php

use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value, php_array};
use symfony_php_call_stack::with_room;

use crate::Dialect;
use crate::array::{array, key_text, spread, unique};

const LITERAL_KEYWORDS: [&str; 7] = [
    "type", "enum", "const", "default", "example", "examples", "required",
];
const SCHEMA_LIST_KEYWORDS: [&str; 4] = ["allOf", "anyOf", "oneOf", "prefixItems"];
const SCHEMA_MAP_KEYWORDS: [&str; 5] = [
    "properties",
    "patternProperties",
    "$defs",
    "definitions",
    "dependentSchemas",
];
const ANNOTATION_KEYWORDS: [&str; 9] = [
    "title",
    "description",
    "default",
    "deprecated",
    "readOnly",
    "writeOnly",
    "example",
    "examples",
    "$comment",
];
const MERGEABLE_MAP_KEYWORDS: [&str; 3] = ["properties", "patternProperties", "dependentSchemas"];

/// The keywords whose meaning depends on other keywords of the same
/// schema.
fn adjacent_keywords(keyword: &str) -> &'static [&'static str] {
    match keyword {
        "additionalProperties" => &["properties", "patternProperties"],
        "items" => &["prefixItems"],
        "additionalItems" => &["items"],
        "minContains" | "maxContains" => &["contains"],
        "then" | "else" => &["if"],
        _ => &[],
    }
}

/// `\in_array($keyword, $keywords, true)`.
fn is_in(keyword: &Key, keywords: &[&str]) -> bool {
    matches!(keyword, Key::Str(_)) && keywords.contains(&key_text(keyword).as_str())
}

fn is_annotation(keyword: &str) -> bool {
    ANNOTATION_KEYWORDS.contains(&keyword) || keyword.starts_with("x-")
}

/// `Schema`.
#[derive(Debug, Clone, PartialEq)]
pub struct Schema {
    root: PhpArray,
    definitions: PhpArray,
    dialect: Dialect,
}

impl Schema {
    /// `new Schema($root, $definitions, $dialect)`.
    pub const fn new(root: PhpArray, definitions: PhpArray, dialect: Dialect) -> Self {
        Self {
            root,
            definitions,
            dialect,
        }
    }

    /// `getRoot()`: an array, or an empty `\ArrayObject`.
    pub fn get_root(&self) -> Value {
        encode_array(&self.root)
    }

    /// `getDefinitions()`: name to schema.
    pub fn get_definitions(&self) -> PhpArray {
        encode_all(&self.definitions)
    }

    /// `flatten()`: inlines every reference, except the ones closing a
    /// cycle: those keep their `$ref` and definition.
    #[must_use]
    pub fn flatten(&self) -> Self {
        let mut cyclic = PhpArray::new();
        let root = self.inline(&self.root, &PhpArray::new(), &mut cyclic);

        let mut definitions = PhpArray::new();
        loop {
            let name = cyclic
                .keys()
                .find(|name| !definitions.contains_key(name))
                .cloned();
            let Some(name) = name else {
                break;
            };
            let mut stack = PhpArray::new();
            stack.insert(name.clone(), Value::Bool(true));
            let definition = match self.definitions.get(&name) {
                Some(Value::Array(definition)) => self.inline(definition, &stack, &mut cyclic),
                _ => PhpArray::new(),
            };
            definitions.insert(name, definition.into());
        }

        Self::new(root, definitions, self.dialect.clone())
    }

    /// `toArray()`: the whole document, an array or an empty
    /// `\ArrayObject`.
    pub fn to_array(&self) -> Value {
        let mut document = PhpArray::new();
        if let Some(schema_uri) = &self.dialect.schema_uri {
            document.insert("$schema", schema_uri.as_str().into());
        }
        document.union(&self.root);

        if !self.definitions.is_empty() {
            let mut definitions = self.definitions.clone();
            for segment in self.definitions_path().iter().rev() {
                definitions = php_array![segment.as_str() => definitions];
            }
            document.union(&definitions);
        }

        encode_array(&document)
    }

    /// `jsonSerialize()`: what `json_encode($schema)` encodes.
    pub fn json_serialize(&self) -> Value {
        self.to_array()
    }

    /// `inline($schema, $stack, $cyclic)`.
    fn inline(&self, schema: &PhpArray, stack: &PhpArray, cyclic: &mut PhpArray) -> PhpArray {
        with_room(|| {
            let mut result = schema.clone();
            let mut definition = PhpArray::new();
            if let Some(name) = self.referenced_definition(schema) {
                if stack.contains_key(&name) {
                    cyclic.insert(name, Value::Bool(true));
                } else {
                    result.remove(&"$ref".into());
                    let mut stack = stack.clone();
                    stack.insert(name.clone(), Value::Bool(true));
                    if let Some(Value::Array(referenced)) = self.definitions.get(&name) {
                        definition = self.inline(referenced, &stack, cyclic);
                    }
                }
            }

            for (keyword, value) in schema {
                let Value::Array(value) = value else { continue };
                if is_in(keyword, &LITERAL_KEYWORDS) {
                    continue;
                }

                if !is_in(keyword, &SCHEMA_LIST_KEYWORDS) && !is_in(keyword, &SCHEMA_MAP_KEYWORDS) {
                    result.insert(keyword.clone(), self.inline(value, stack, cyclic).into());
                    continue;
                }

                let mut sub_schemas = value.clone();
                for (key, sub_schema) in value {
                    if let Value::Array(sub_schema) = sub_schema {
                        sub_schemas
                            .insert(key.clone(), self.inline(sub_schema, stack, cyclic).into());
                    }
                }
                result.insert(keyword.clone(), sub_schemas.into());
            }

            if definition.is_empty() {
                result
            } else {
                self.merge(definition, &result)
            }
        })
    }

    /// `merge($definition, $schema)`: merges a definition with the
    /// keywords next to the reference to it, since both apply.
    ///
    /// The annotations next to the reference override the ones of the
    /// definition. When merging would change what a keyword means, the
    /// definition is kept in an `allOf` instead.
    fn merge(&self, mut definition: PhpArray, schema: &PhpArray) -> PhpArray {
        if identical(&definition, schema) {
            return schema.clone();
        }

        if !self.can_merge(&definition, schema) {
            if schema
                .get(&"$ref".into())
                .is_some_and(|reference| !reference.is_null())
                && !self.dialect.supports_ref_siblings
            {
                return php_array!["allOf" => PhpArray::list([definition.into(), schema.clone().into()])];
            }

            let mut all_of = PhpArray::list([definition.into()]);
            if let Some(schemas) = array(schema, "allOf") {
                all_of = spread(&all_of, schemas);
            }
            let mut merged = php_array!["allOf" => all_of];
            merged.union(schema);
            return merged;
        }

        for (keyword, value) in schema {
            let merged = match (definition.get(keyword), value) {
                (Some(Value::Array(current)), Value::Array(value))
                    if !identical(current, value) && is_in(keyword, &["required"]) =>
                {
                    unique(current.values().chain(value.values()).cloned()).into()
                }
                (Some(Value::Array(current)), Value::Array(value))
                    if !identical(current, value) && is_in(keyword, &["allOf"]) =>
                {
                    spread(current, value).into()
                }
                (Some(Value::Array(current)), Value::Array(value))
                    if !identical(current, value) && is_in(keyword, &MERGEABLE_MAP_KEYWORDS) =>
                {
                    self.merge_maps(current, value).into()
                }
                _ => value.clone(),
            };
            definition.insert(keyword.clone(), merged);
        }

        definition
    }

    /// The schemas of two maps (`properties`, ...), merged by key.
    fn merge_maps(&self, definition: &PhpArray, schema: &PhpArray) -> PhpArray {
        let mut merged = definition.clone();
        for (key, sub_schema) in schema {
            let sub_schema = match (definition.get(key), sub_schema) {
                (Some(current), Value::Bool(true)) => current.clone(),
                (Some(Value::Bool(false)), _) => Value::Bool(false),
                (Some(Value::Array(current)), Value::Array(sub_schema)) => {
                    with_room(|| self.merge(current.clone(), sub_schema)).into()
                }
                _ => sub_schema.clone(),
            };
            merged.insert(key.clone(), sub_schema);
        }
        merged
    }

    /// `canMerge($definition, $schema)`.
    fn can_merge(&self, definition: &PhpArray, schema: &PhpArray) -> bool {
        let conflicts = schema.iter().any(|(keyword, value)| {
            definition
                .get(keyword)
                .is_some_and(|current| !current.identical(value))
                && !is_annotation(&key_text(keyword))
                && !is_in(keyword, &["required", "allOf"])
                && !is_in(keyword, &MERGEABLE_MAP_KEYWORDS)
        });
        if conflicts {
            return false;
        }

        [(definition, schema), (schema, definition)]
            .into_iter()
            .all(|(side, other_side)| {
                side.keys().all(|keyword| {
                    if is_in(keyword, &["$ref"]) {
                        return self.dialect.supports_ref_siblings || other_side.is_empty();
                    }
                    if is_in(keyword, &["unevaluatedProperties", "unevaluatedItems"]) {
                        return other_side.keys().all(|key| is_annotation(&key_text(key)));
                    }
                    let dependencies = adjacent_keywords(&key_text(keyword));
                    !other_side.keys().any(|key| is_in(key, dependencies))
                })
            })
    }

    /// `getReferencedDefinition($schema)`.
    fn referenced_definition(&self, schema: &PhpArray) -> Option<Key> {
        let Some(Value::String(reference)) = schema.get(&"$ref".into()) else {
            return None;
        };
        let name = reference
            .as_bytes()
            .strip_prefix(self.dialect.ref_path.as_bytes())?;
        let name = Key::from_bytes(name);
        self.definitions.contains_key(&name).then_some(name)
    }

    /// `getDefinitionsPath()`.
    fn definitions_path(&self) -> Vec<String> {
        self.dialect
            .ref_path
            .get(1..)
            .unwrap_or_default()
            .trim_matches('/')
            .split('/')
            // strtr(): one pass, so that "~01" is "~1"
            .map(|segment| {
                segment
                    .split("~0")
                    .map(|part| part.replace("~1", "/"))
                    .collect::<Vec<_>>()
                    .join("~")
            })
            .collect()
    }
}

/// `===` of two arrays.
fn identical(a: &PhpArray, b: &PhpArray) -> bool {
    Value::Array(a.clone()).identical(&Value::Array(b.clone()))
}

/// `encodeSchema($schema)`: empty schemas must be encoded as JSON objects,
/// never as empty JSON arrays.
fn encode_schema(schema: &Value) -> Value {
    match schema {
        Value::Array(schema) => with_room(|| encode_array(schema)),
        schema => schema.clone(),
    }
}

/// `array_map(self::encodeSchema(...), $schemas)`.
fn encode_all(schemas: &PhpArray) -> PhpArray {
    schemas
        .iter()
        .map(|(key, schema)| (key.clone(), encode_schema(schema)))
        .collect()
}

fn encode_array(schema: &PhpArray) -> Value {
    if schema.is_empty() {
        return array_object(PhpArray::new());
    }

    let mut encoded = schema.clone();
    for (keyword, value) in schema {
        let Value::Array(value) = value else { continue };
        // the values of literal keywords and of specification extensions
        // (x-*) are not schemas
        if is_in(keyword, &LITERAL_KEYWORDS) || key_text(keyword).starts_with("x-") {
            continue;
        }

        let value = if is_in(keyword, &SCHEMA_LIST_KEYWORDS) {
            encode_all(value).into()
        } else if is_in(keyword, &SCHEMA_MAP_KEYWORDS) {
            encode_map(encode_all(value))
        } else if is_in(keyword, &["dependentRequired"]) {
            encode_map(value.clone())
        } else if is_in(keyword, &["components"]) {
            let components: PhpArray = value
                .iter()
                .map(|(key, schemas)| {
                    let schemas = match schemas {
                        Value::Array(schemas) => encode_all(schemas).into(),
                        schemas => schemas.clone(),
                    };
                    (key.clone(), schemas)
                })
                .collect();
            components.into()
        } else {
            with_room(|| encode_array(value))
        };
        encoded.insert(keyword.clone(), value);
    }
    encoded.into()
}

/// `encodeMap($map)`: maps must be encoded as JSON objects, also when they
/// are empty or when their keys are 0, 1, 2...
fn encode_map(map: PhpArray) -> Value {
    if map.is_list() {
        array_object(map)
    } else {
        map.into()
    }
}

/// `new \ArrayObject($storage)`.
pub fn array_object(storage: PhpArray) -> Value {
    Value::new_object(ArrayObject::new(storage))
}

/// The generated schema as a PHP value: `\JsonSerializable`.
impl PhpObject for Schema {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonSchema\\Schema"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn json_serialize(&self) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(self.to_array()))
    }
}
