//! `recorded_classes`: class metadata recorded from PHP's reflection.
//!
//! Upstream: none

use php2rs_rustfony_dependency_injection::class_metadata::{ClassKind, Visibility};
use php2rs_rustfony_dependency_injection::recorded_classes;
use serde_json::json;

#[test]
fn recorded_classes_become_class_metadata() {
    let classes = json!([
        {"name": "Countable", "kind": "interface", "internal": true, "parent": null, "interfaces": []},
        {
            "name": "App\\Service",
            "kind": "class",
            "internal": false,
            "file": "ROOT/src/Service.php",
            "abstract": false,
            "final": true,
            "parent": null,
            "interfaces": ["Countable"],
            "traits": [],
            "doc": null,
            "attributes": [],
            "methods": [{
                "name": "count",
                "visibility": "protected",
                "static": false,
                "abstract": false,
                "parameters": [{"name": "mode", "type": "int", "default": ["unsupported", "x"], "optional": true}],
                "return": "int",
                "doc": null,
                "attributes": []
            }],
            "properties": [],
            "constants": [["A", ["unsupported", "closure"]]]
        },
        {"kind": "class"}
    ]);

    let registry = recorded_classes::registry(&classes, "/root");

    let countable = registry.class("Countable").unwrap();
    assert_eq!(ClassKind::Interface, countable.kind);
    assert!(countable.is_internal);
    let service = registry.class("App\\Service").unwrap();
    assert_eq!(Some("/root/src/Service.php"), service.file.as_deref());
    assert!(service.is_final);
    assert_eq!(vec!["Countable".to_owned()], service.interfaces);
    let count = &service.methods[0];
    assert_eq!(Visibility::Protected, count.visibility);
    assert_eq!(Some("int"), count.return_type.as_deref());
    assert_eq!(None, count.parameters[0].default);
    assert!(count.parameters[0].is_optional);
    assert_eq!(0, service.constants.len());
}

#[test]
fn only_the_missing_classes_are_added() {
    let of = |classes| recorded_classes::registry(&classes, "/root");
    let class = |name: &str, kind: &str| json!({"name": name, "kind": kind, "internal": true, "parent": null, "interfaces": []});
    let more = of(json!([
        class("Countable", "class"),
        class("Stringable", "interface")
    ]));
    let mut registry = of(json!([class("Countable", "interface")]));

    registry.add_missing_classes(&more);

    let kind = |name| registry.class(name).unwrap().kind;
    assert_eq!(ClassKind::Interface, kind("Countable"));
    assert_eq!(ClassKind::Interface, kind("Stringable"));
}

#[test]
fn recorded_versions_are_installed_versions() {
    let versions = json!({"symfony/console": "8.1.0.0", "root/project": null});

    // In any order: serde_json may sort an object's keys.
    let mut installed = recorded_classes::installed_versions(&versions);
    installed.sort();
    assert_eq!(
        vec![
            ("root/project".to_owned(), None),
            ("symfony/console".to_owned(), Some("8.1.0.0".to_owned())),
        ],
        installed
    );
}
