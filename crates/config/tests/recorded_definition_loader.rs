//! Replays `tests/data/definition_loader.json`, recorded from PHP by
//! `oracle/recorders/config_definition_loader.php`:
//! `DefinitionFileLoader::supports()` over a corpus, loads of definition
//! files (the arguments their callables were given, the tree built, or
//! the exception), and `Configuration` over `ConfigurableInterface`
//! subjects that import definition files.
//!
//! Each scenario's files are created (empty) in a private directory, and
//! the Rust port of what the recorder wrote in each is registered under
//! its path. "{root}" in the recording is that directory's parent.
//!
//! Upstream: none
#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::{Arc, Mutex, PoisonError};

use common::fs::TempDir;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_config::definition::builder::tree_builder::CLASS as TREE_BUILDER;
use php2rs_rustfony_config::definition::builder::{ArrayNodeDefinition, TreeBuilder};
use php2rs_rustfony_config::definition::configurator::definition_configurator::CLASS as CONFIGURATOR;
use php2rs_rustfony_config::definition::loader::definition_file_loader::CLASS as LOADER;
use php2rs_rustfony_config::definition::loader::{
    Argument, DefinitionCallable, DefinitionFile, DefinitionFileLoader, Returned,
};
use php2rs_rustfony_config::definition::{
    ConfigurableInterface, Configuration, ConfigurationInterface, DefinitionConfigurator, Node,
};
use php2rs_rustfony_config::loader::LoaderInterface;
use php2rs_rustfony_config::{Class, Error, FileLocator};
use serde_json::{Value as Json, json};

use crate::common;

const FILE_LOADER: &str = "Symfony\\Component\\Config\\Loader\\FileLoader";

fn data() -> Json {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/definition_loader.json"
    );
    let text = std::fs::read_to_string(path).expect("tests/data/definition_loader.json");
    serde_json::from_str(&text).expect("valid JSON")
}

/// What the callables were given (the recorder's `seen()`).
type Seen = Arc<Mutex<Vec<String>>>;

fn seen(seen: &Seen, arguments: &[Argument]) {
    seen.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .extend(arguments.iter().map(|a| a.class().to_owned()));
}

/// `->children()->scalarNode($name)->end()->end()`.
fn scalar(root: &ArrayNodeDefinition<TreeBuilder>, name: &str) -> Result<(), Error> {
    root.children().scalar_node(name)?.end().end();
    Ok(())
}

fn tree_builder(arguments: &[Argument], i: usize) -> &TreeBuilder {
    arguments[i].as_tree_builder().expect("a TreeBuilder")
}

fn configurator(arguments: &[Argument], i: usize) -> &DefinitionConfigurator {
    arguments[i]
        .as_configurator()
        .expect("a DefinitionConfigurator")
}

/// `return function (TreeBuilder $treeBuilder) { [seen($treeBuilder);]
/// $treeBuilder->getRootNode()->children()->scalarNode($name)... };`
fn tree_builder_file(seen_by: Option<&Seen>, name: &'static str) -> DefinitionFile {
    let seen_by = seen_by.cloned();
    DefinitionFile::callable(DefinitionCallable::new(
        &[(Some(TREE_BUILDER), "treeBuilder")],
        move |arguments| {
            if let Some(s) = &seen_by {
                seen(s, arguments);
            }
            scalar(&tree_builder(arguments, 0).get_root_node(), name)
        },
    ))
}

/// `return function (DefinitionConfigurator $definition) { $definition->import(...)
/// for each import; then the scalar node, if any };`
fn importing_file(
    imports: &'static [(&'static str, Option<&'static [u8]>, bool)],
    name: Option<&'static str>,
) -> DefinitionFile {
    DefinitionFile::callable(DefinitionCallable::new(
        &[(Some(CONFIGURATOR), "definition")],
        move |arguments| {
            let definition = configurator(arguments, 0);
            for (resource, r#type, ignore_errors) in imports {
                definition.import(resource, *r#type, *ignore_errors)?;
            }
            match name {
                Some(name) => scalar(&definition.root_node(), name),
                None => Ok(()),
            }
        },
    ))
}

/// A callable whose parameters cannot all be resolved: its body never
/// runs.
fn unresolvable(parameters: &[(Option<&str>, &str)]) -> DefinitionFile {
    DefinitionFile::callable(DefinitionCallable::new(parameters, |_| {
        panic!("called with unresolvable parameters")
    }))
}

/// The Rust ports of the files the recorder wrote for a load scenario.
fn load_files(name: &str, s: &Seen) -> Vec<(&'static str, DefinitionFile)> {
    let s = s.clone();
    match name {
        "tree_builder" => vec![("node.php", tree_builder_file(Some(&s), "foo"))],
        "configurator" => vec![(
            "node.php",
            DefinitionFile::callable(DefinitionCallable::new(
                &[(Some(CONFIGURATOR), "definition")],
                move |arguments| {
                    seen(&s, arguments);
                    scalar(&configurator(arguments, 0).root_node(), "bar")
                },
            )),
        )],
        "all_parameters" => vec![(
            "node.php",
            DefinitionFile::callable(DefinitionCallable::new(
                &[
                    (Some(LOADER), "loader"),
                    (Some(FILE_LOADER), "fileLoader"),
                    (Some(TREE_BUILDER), "treeBuilder"),
                    (Some(CONFIGURATOR), "definition"),
                    (Some(TREE_BUILDER), "nullable"),
                ],
                move |arguments| {
                    seen(&s, arguments);
                    Ok(())
                },
            )),
        )],
        "no_parameters" => vec![(
            "node.php",
            DefinitionFile::callable(DefinitionCallable::new(&[], move |arguments| {
                seen(&s, arguments);
                Ok(())
            })),
        )],
        "invokable_object" => vec![("node.php", tree_builder_file(Some(&s), "baz"))],
        "untyped_parameter" => vec![("node.php", unresolvable(&[(None, "treeBuilder")]))],
        "union_parameter" => vec![("node.php", unresolvable(&[(None, "both")]))],
        "builtin_parameter" => vec![("node.php", unresolvable(&[(Some("string"), "name")]))],
        "other_class_parameter" => {
            vec![("node.php", unresolvable(&[(Some("\\stdClass"), "object")]))]
        }
        "namespaced_class_parameter" => vec![(
            "node.php",
            unresolvable(&[(Some("\\Symfony\\Component\\Config\\FileLocator"), "locator")]),
        )],
        "quote_in_match_case" => vec![(
            "node.php",
            unresolvable(&[(Some(TREE_BUILDER), "treeBuilder"), (Some("int"), "count")]),
        )],
        "second_parameter_untyped" => vec![(
            "node.php",
            unresolvable(&[(Some(TREE_BUILDER), "treeBuilder"), (None, "other")]),
        )],
        "returns_array" => vec![(
            "node.php",
            DefinitionFile::new(|_| {
                let mut array = PhpArray::new();
                array.insert(Key::from("foo"), Value::Bool(true));
                Ok(Returned::Other(Value::Array(array)))
            }),
        )],
        "returns_nothing" => vec![("node.php", DefinitionFile::new(|_| Ok(Returned::Nothing)))],
        "returns_string_callable" => vec![(
            "node.php",
            DefinitionFile::new(|_| Ok(Returned::Other(Value::string("strlen")))),
        )],
        "forced_type" => vec![("node.yml", tree_builder_file(None, "yml"))],
        "absolute_path" => vec![("node.php", tree_builder_file(None, "abs"))],
        "imports" => vec![
            (
                "main.php",
                importing_file(&[("sub/part.php", None, false)], Some("a")),
            ),
            (
                "sub/part.php",
                importing_file(&[("more.php", None, false)], Some("b")),
            ),
            ("sub/more.php", tree_builder_file(None, "c")),
        ],
        "import_glob" => vec![
            (
                "main.php",
                importing_file(&[("parts/*.php", None, false)], None),
            ),
            ("parts/one.php", tree_builder_file(None, "one")),
            ("parts/two.php", tree_builder_file(None, "two")),
        ],
        "import_forced_type" => vec![
            (
                "main.php",
                importing_file(&[("part.yml", Some(b"php"), false)], None),
            ),
            ("part.yml", tree_builder_file(None, "yml")),
        ],
        "import_missing" => vec![(
            "main.php",
            importing_file(&[("nope.php", None, false)], None),
        )],
        "import_missing_ignored" => vec![(
            "main.php",
            importing_file(&[("nope.php", None, true)], Some("kept")),
        )],
        "import_unsupported" => {
            vec![(
                "main.php",
                importing_file(&[("part.yml", None, false)], None),
            )]
        }
        "import_circular" => vec![
            ("a.php", importing_file(&[("b.php", None, false)], None)),
            ("b.php", importing_file(&[("a.php", None, false)], None)),
        ],
        "import_through_loader" => vec![
            (
                "main.php",
                DefinitionFile::callable(DefinitionCallable::new(
                    &[(Some(LOADER), "loader")],
                    |arguments| {
                        let loader = arguments[0].as_loader().expect("the loader");
                        loader.import(&Value::string("part.php"), None, false, None)?;
                        Ok(())
                    },
                )),
            ),
            ("part.php", tree_builder_file(None, "part")),
        ],
        "path_separator" => vec![(
            "node.php",
            DefinitionFile::callable(DefinitionCallable::new(
                &[(Some(CONFIGURATOR), "definition")],
                |arguments| {
                    let definition = configurator(arguments, 0);
                    definition.set_path_separator("/");
                    definition
                        .root_node()
                        .children()
                        .array_node("x", None)?
                        .children()
                        .scalar_node("y")?
                        .end()
                        .end()
                        .end()
                        .end();
                    Ok(())
                },
            )),
        )],
        "error_in_callable" => vec![(
            "node.php",
            DefinitionFile::callable(DefinitionCallable::new(
                &[(Some(TREE_BUILDER), "treeBuilder")],
                |_| Err(Error::new(Class::Runtime, "from the file")),
            )),
        )],
        _ => Vec::new(),
    }
}

/// Each node's path and short class, depth first (the recorder's
/// `tree()`).
fn tree(node: &Node, out: &mut Vec<Json>) {
    let class = node.class();
    let short = class.rsplit('\\').next().unwrap_or_default().to_owned();
    out.push(json!([
        String::from_utf8_lossy(node.get_path().as_bytes()),
        short
    ]));
    if node.is_array_node() {
        for (_, child) in node.get_children().expect("an array node's children") {
            tree(&child, out);
        }
    }
}

fn error(root: &str, e: &Error) -> Json {
    json!(
        format!(
            "{}: {}",
            e.class().name(),
            String::from_utf8_lossy(e.get_message())
        )
        .replace(root, "{root}")
    )
}

/// Creates the (empty) files a scenario names.
fn create(dir: &str, files: &Json) {
    for file in files.as_array().expect("file names") {
        let path = format!("{dir}/{}", file.as_str().expect("a file name"));
        let path = std::path::Path::new(&path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("a scenario directory");
        }
        std::fs::write(path, "").expect("a scenario file");
    }
}

fn json_value(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Int(n.as_i64().expect("an integer")),
        Json::String(s) => Value::string(s.as_str()),
        Json::Array(a) => Value::Array(PhpArray::list(a.iter().map(json_value))),
        Json::Object(_) => panic!("not a recorded resource: {json}"),
    }
}

#[test]
fn supports_as_in_php() {
    let loader = DefinitionFileLoader::new(
        TreeBuilder::new("test").expect("a TreeBuilder"),
        Arc::new(FileLocator::default()),
        None,
    );
    for case in data()["supports"].as_array().expect("supports") {
        let r#type = case[1].as_str().map(str::as_bytes);
        assert_eq!(
            case[2].as_bool(),
            Some(loader.supports(&json_value(&case[0]), r#type)),
            "{case}"
        );
    }
}

#[test]
fn loads_as_in_php() {
    let dir = TempDir::new();
    let root = String::from_utf8_lossy(&dir.path()).into_owned();
    for scenario in data()["loads"].as_array().expect("loads") {
        let name = scenario["name"].as_str().expect("a name");
        let scenario_dir = format!("{root}/{name}");
        std::fs::create_dir_all(&scenario_dir).expect("a scenario directory");
        create(&scenario_dir, &scenario["files"]);

        let s: Seen = Arc::default();
        let tree_builder = TreeBuilder::new("test").expect("a TreeBuilder");
        let loader = DefinitionFileLoader::new(
            tree_builder.clone(),
            Arc::new(FileLocator::new([scenario_dir.as_str()])),
            None,
        );
        for (file, port) in load_files(name, &s) {
            loader.register(format!("{scenario_dir}/{file}"), port);
        }
        let resource = scenario["resource"]
            .as_str()
            .expect("a resource")
            .replace("{root}", &root);
        let r#type = scenario["type"].as_str().map(str::as_bytes);

        let result = loader
            .load(&Value::string(resource), r#type)
            .and_then(|returned| Ok((returned, tree_builder.build_tree()?)));
        let seen_classes = s.lock().unwrap_or_else(PoisonError::into_inner).clone();
        assert_eq!(scenario["seen"], json!(seen_classes), "{name}");
        match result {
            Ok((returned, built)) => {
                assert!(
                    scenario.get("error").is_none(),
                    "{name}: {}",
                    scenario["error"]
                );
                assert_eq!(scenario["returned"], json!(null), "{name}");
                assert!(returned.is_null(), "{name}");
                let mut nodes = Vec::new();
                tree(&built, &mut nodes);
                assert_eq!(scenario["tree"], json!(nodes), "{name}");
            }
            Err(e) => assert_eq!(scenario["error"], error(&root, &e), "{name}"),
        }
    }
}

/// The recorder's `Subject_<name>` class.
struct Subject {
    file: String,
    imports: Vec<String>,
    files: Vec<(Vec<u8>, DefinitionFile)>,
}

impl ConfigurableInterface for Subject {
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), Error> {
        scalar(&definition.root_node(), "own")?;
        for import in &self.imports {
            definition.import(import, None, false)?;
        }
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        self.file.clone().into_bytes()
    }

    fn definition_files(&self) -> Vec<(Vec<u8>, DefinitionFile)> {
        self.files.clone()
    }
}

#[test]
fn configurations_as_in_php() {
    let dir = TempDir::new();
    let root = String::from_utf8_lossy(&dir.path()).into_owned();
    for scenario in data()["configurations"].as_array().expect("configurations") {
        let name = scenario["name"].as_str().expect("a name");
        let scenario_dir = format!("{root}/configuration_{name}");
        std::fs::create_dir_all(&scenario_dir).expect("a scenario directory");
        create(&scenario_dir, &scenario["files"]);
        let file = format!("{scenario_dir}/Subject_{name}.php");
        std::fs::write(&file, "").expect("the subject's class file");

        let ports: Vec<(&str, DefinitionFile)> = match name {
            "imports" => vec![(
                "config/definition.php",
                DefinitionFile::callable(DefinitionCallable::new(
                    &[(Some(CONFIGURATOR), "definition")],
                    |arguments| scalar(&configurator(arguments, 0).root_node(), "imported"),
                )),
            )],
            "imports_glob" => vec![
                ("config/one.php", tree_builder_file(None, "one")),
                ("config/two.php", tree_builder_file(None, "two")),
            ],
            _ => Vec::new(),
        };
        let subject = Subject {
            file,
            imports: scenario["imports"]
                .as_array()
                .expect("imports")
                .iter()
                .map(|i| i.as_str().expect("an import").to_owned())
                .collect(),
            files: ports
                .into_iter()
                .map(|(f, port)| (format!("{scenario_dir}/{f}").into_bytes(), port))
                .collect(),
        };

        let configuration = Configuration::new(
            Arc::new(subject),
            None,
            scenario["alias"].as_str().expect("an alias"),
        );
        match configuration
            .get_config_tree_builder()
            .and_then(|t| t.build_tree())
        {
            Ok(built) => {
                assert!(
                    scenario.get("error").is_none(),
                    "{name}: {}",
                    scenario["error"]
                );
                let mut nodes = Vec::new();
                tree(&built, &mut nodes);
                assert_eq!(scenario["tree"], json!(nodes), "{name}");
            }
            Err(e) => assert_eq!(scenario["error"], error(&root, &e), "{name}"),
        }
    }
}
