//! Class metadata recorded from PHP's reflection, for tests that build a
//! container on the classes a real install declares.
//!
//! A recorder (symfony-rs's `oracle/recorders/framework_bundle_kernel.php`
//! and the ones that copy it) writes each class PHP declared as JSON:
//! `name`, `kind` (`class`, `interface`, `trait`, `enum`), `internal`,
//! `parent`, `interfaces`; and, for a class PHP does not define, `file`
//! (from `ROOT`), `abstract`, `final`, `traits`, `doc`, `attributes`
//! (`[class, arguments]`), `methods` (`name`, `visibility`, `static`,
//! `abstract`, `parameters`, `return`, `returns`, `doc`, `attributes`),
//! `properties` and `constants` (`[name, value]`), and
//! `constant_attributes` (`[constant, attribute]`) if there are any. Values
//! are
//! php-value's recorded form; a value PHP could not encode is
//! `["unsupported", message]` and is left out.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::vectors::decode;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use serde_json::Value as Json;

use crate::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
    PropertyMetadata, Visibility,
};

fn text(json: &Json) -> Option<String> {
    json.as_str().map(str::to_owned)
}

fn strings(json: &Json) -> Vec<String> {
    json.as_array()
        .map_or_else(Vec::new, |a| a.iter().filter_map(text).collect())
}

fn list(json: &Json) -> impl Iterator<Item = &Json> {
    json.as_array().into_iter().flatten()
}

/// A recorded value, or `None` for one PHP could not encode.
fn value(json: &Json) -> Option<Value> {
    if json.is_null() || json.get(0).and_then(Json::as_str) == Some("unsupported") {
        return None;
    }
    decode(json).ok()
}

fn attribute(json: &Json) -> Option<AttributeMetadata> {
    Some(AttributeMetadata {
        class: text(&json[0])?,
        arguments: match value(&json[1]) {
            Some(Value::Array(arguments)) => arguments,
            _ => PhpArray::new(),
        },
    })
}

fn attributes(json: &Json) -> Vec<AttributeMetadata> {
    list(json).filter_map(attribute).collect()
}

fn visibility(json: &Json) -> Visibility {
    match json.as_str() {
        Some("protected") => Visibility::Protected,
        Some("private") => Visibility::Private,
        _ => Visibility::Public,
    }
}

fn flag(json: &Json) -> bool {
    json.as_bool().unwrap_or(false)
}

fn parameter(json: &Json) -> Option<ParameterMetadata> {
    Some(ParameterMetadata {
        name: text(&json["name"])?,
        type_: text(&json["type"]),
        default: value(&json["default"]),
        is_optional: flag(&json["optional"]),
        is_variadic: flag(&json["variadic"]),
        is_by_reference: flag(&json["reference"]),
        attributes: attributes(&json["attributes"]),
    })
}

fn method(json: &Json) -> Option<MethodMetadata> {
    Some(MethodMetadata {
        name: text(&json["name"])?,
        visibility: visibility(&json["visibility"]),
        is_static: flag(&json["static"]),
        is_abstract: flag(&json["abstract"]),
        parameters: list(&json["parameters"]).filter_map(parameter).collect(),
        return_type: text(&json["return"]),
        returns: value(&json["returns"]),
        doc_comment: text(&json["doc"]),
        attributes: attributes(&json["attributes"]),
        ..MethodMetadata::default()
    })
}

fn property(json: &Json) -> Option<PropertyMetadata> {
    Some(PropertyMetadata {
        name: text(&json["name"])?,
        visibility: visibility(&json["visibility"]),
        is_static: flag(&json["static"]),
        is_readonly: flag(&json["readonly"]),
        type_: text(&json["type"]),
        attributes: attributes(&json["attributes"]),
        default: value(&json["default"]),
        ..PropertyMetadata::default()
    })
}

/// One recorded class, its file's `ROOT` replaced by `root`; `None`
/// without a name.
pub fn class(json: &Json, root: &str) -> Option<ClassMetadata> {
    let mut class = ClassMetadata::class(&text(&json["name"])?);
    class.kind = match json["kind"].as_str() {
        Some("interface") => ClassKind::Interface,
        Some("trait") => ClassKind::Trait,
        Some("enum") => ClassKind::Enum,
        _ => ClassKind::Class,
    };
    class.is_internal = flag(&json["internal"]);
    class.parent = text(&json["parent"]);
    class.interfaces = strings(&json["interfaces"]);
    if class.is_internal {
        return Some(class);
    }
    class.file = text(&json["file"]).map(|f| f.replace("ROOT", root));
    class.is_abstract = flag(&json["abstract"]);
    class.is_final = flag(&json["final"]);
    class.traits = strings(&json["traits"]);
    class.doc_comment = text(&json["doc"]);
    class.attributes = attributes(&json["attributes"]);
    class.methods = list(&json["methods"]).filter_map(method).collect();
    class.properties = list(&json["properties"]).filter_map(property).collect();
    class.constants = list(&json["constants"])
        .filter_map(|c| Some((text(&c[0])?, value(&c[1])?)))
        .collect();
    class.constant_attributes = list(&json["constant_attributes"])
        .filter_map(|c| Some((text(&c[0])?, attribute(&c[1])?)))
        .collect();
    Some(class)
}

/// The recorded classes (a JSON list), files from `root`.
pub fn registry(classes: &Json, root: &str) -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    for entry in list(classes) {
        if let Some(class) = class(entry, root) {
            registry.add_class(class);
        }
    }
    registry
}

/// The recorded `installed.php` versions (a JSON object of package name
/// to normalized version or null, or to an object with that `version` and
/// `dev_requirement`), for
/// `symfony_config::composer::set_installed_versions()`.
pub fn installed_versions(versions: &Json) -> Vec<(String, Option<String>)> {
    versions.as_object().map_or_else(Vec::new, |versions| {
        versions
            .iter()
            .map(|(name, version)| {
                let version = version.get("version").unwrap_or(version);
                (name.clone(), text(version))
            })
            .collect()
    })
}
