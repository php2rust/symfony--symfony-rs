//! A template loader of an application's own class, a chain of loaders and
//! the methods of the loaders, checked against
//! `tests/data/loader_objects.json`, recorded by
//! `oracle/recorders/twig_loader_objects.php` (`scripts/record.sh
//! twig-loader-objects`). The loader and the files are those of the
//! recorder.
//!
//! Upstream: none

#![expect(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::path::{Path, PathBuf};

use php2rs_compatibility_tools::value::{
    PhpArray, PhpObject, PhpString, Thrown, Value, ops, php_array,
};
use rstest::{fixture, rstest};
use serde_json::{Map, Value as Json, json};
use symfony_twig_bridge::service::{
    ArrayLoaderObject, ChainLoaderObject, EnvironmentObject, FilesystemLoaderObject,
    LOADER_INTERFACE, SourceObject,
};

const THEME: [(&str, &str); 3] = [
    ("title.twig", "Theme {{ x }}"),
    (
        "themed_base.twig",
        "{% extends 'base.twig' %}{% block body %}theme {{ parent() }}{% endblock %}",
    ),
    ("bad.twig", "line\n{{ missing.name }}"),
];
const FILES: [(&str, &str); 5] = [
    ("title.twig", "File {{ x }}"),
    ("base.twig", "[{% block body %}base{% endblock %}]"),
    (
        "page.twig",
        "{{ include('title.twig') }}, {{ include('only_file.twig') }}, \
         {{ include(['no.twig', 'title.twig']) }}",
    ),
    ("only_file.twig", "only {{ x }}"),
    (
        "source.twig",
        "{{ source('title.twig') }}|{{ source('no.twig', true) }}",
    ),
];

fn text(value: &Value) -> String {
    let text = value.to_php_string().unwrap_or_default();
    text.to_string_lossy().into_owned()
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

/// The recorder's `ThemeLoader`.
#[derive(Debug)]
struct ThemeLoader(Value);

impl PhpObject for ThemeLoader {
    fn class(&self) -> &'static str {
        "ThemeLoader"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == LOADER_INTERFACE
    }

    fn call_method(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = text(&arguments[0]);
        let code = THEME.iter().find(|(known, _)| *known == name);
        Some(match (method, code, name.as_str()) {
            ("getSourceContext", _, "broken.twig") => {
                Err(Thrown::new("DomainException", "No templates today.", 7))
            }
            ("getCacheKey", _, "broken.twig") => Ok("broken".into()),
            ("exists", _, "broken.twig") | ("exists", Some(_), _) => Ok(true.into()),
            ("getSourceContext", Some((_, code)), _) => Ok(SourceObject::construct(&[
                Value::from(*code),
                name.as_str().into(),
                format!("/theme/{name}").into(),
            ])),
            ("getCacheKey", Some(_), _) => Ok(format!("theme:{name}").into()),
            ("isFresh", Some(_), _) => Ok((ops::to_int(&arguments[1]) > 100).into()),
            _ => call(&self.0, method, arguments),
        })
    }
}

/// The directory of the templates, which each test removes at its end.
struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[fixture]
fn directory() -> Directory {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let name = format!("twig-loader-objects-{}-{count}", std::process::id());
    let directory = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&directory).unwrap();
    for (name, code) in FILES {
        std::fs::write(directory.join(name), code).unwrap();
    }
    Directory(directory.canonicalize().unwrap())
}

/// The recorder's `$loaders`.
fn loader(name: &str, directory: &Path) -> Value {
    let path = directory.to_str().unwrap().to_owned();
    let file = Value::new_object(FilesystemLoaderObject::new(vec![path], None).unwrap());
    let array = array_loader();
    match name {
        "own" => Value::new_object(ThemeLoader(file)),
        "chain" => {
            let own = Value::new_object(ThemeLoader(file));
            Value::new_object(ChainLoaderObject::new(vec![array, own]))
        }
        "array" => array,
        _ => file,
    }
}

/// The recorder's `ArrayLoader`. The environment of these tests reads the
/// sources, so any compiled template can stand there.
fn array_loader() -> Value {
    let (_, _, template, _) = crate::service_test::templates()[0];
    let entry = |name: &'static [u8], code: &'static [u8]| (name, None, template, code);
    let entries = vec![
        entry(b"title.twig", b"Array {{ x }}"),
        entry(b"only_array.twig", b"only in the array"),
    ];
    Value::new_object(ArrayLoaderObject::new(entries.leak()))
}

/// What the recorder writes for an answer.
fn attempt(given: Result<Value, Thrown>, directory: &Directory) -> Json {
    let directory = directory.0.to_str().unwrap();
    let json = |value: &Value| match value {
        Value::Bool(value) => json!(value),
        value => json!(text(value).replace(directory, "{dir}")),
    };
    match given {
        Ok(value) if value.as_object().is_some() => {
            let parts = ["getCode", "getName", "getPath"];
            let parts = parts.map(|part| json(&call(&value, part, &[]).unwrap()));
            json!({"gives": parts})
        }
        Ok(value) => json!({"gives": json(&value)}),
        Err(error) => json!({
            "class": error.class,
            "message": error.message.to_string_lossy().replace(directory, "{dir}"),
        }),
    }
}

fn recorded(part: &str, case: &str) -> Json {
    let data: Json = serde_json::from_str(include_str!("data/loader_objects.json")).unwrap();
    data[part][case].clone()
}

#[rstest]
fn a_template_of_an_own_loader_renders_as_in_php(
    directory: Directory,
    #[values("own", "chain")] name: &str,
    #[values(
        "title",
        "page",
        "themed_base",
        "source",
        "only_array",
        "bad",
        "broken",
        "no"
    )]
    template: &str,
) {
    let options = php_array!["strict_variables" => true];
    let twig = EnvironmentObject::new(loader(name, &directory.0), options);
    let output = twig.with_environment(|twig| {
        twig.interpret_templates(true);
        let context = php_array!["x" => "<i>"];
        twig.render(format!("{template}.twig").as_bytes(), context)
    });
    let output = output
        .map(|output| PhpString::from(output).into())
        .map_err(|error| error.to_thrown());
    let case = format!("{name}.{template}");
    assert_eq!(attempt(output, &directory), recorded("rendered", &case));
}

#[rstest]
fn the_methods_of_a_loader_answer_as_in_php(
    directory: Directory,
    #[values("own", "chain", "array", "file")] name: &str,
    #[values("title.twig", "only_file.twig", "no.twig")] template: &str,
) {
    let loader = loader(name, &directory.0);
    let methods = ["getSourceContext", "getCacheKey", "isFresh", "exists"];
    let answers = methods.map(|method| {
        let given = call(&loader, method, &[template.into(), 50.into()]);
        (method.to_owned(), attempt(given, &directory))
    });
    let answers = Json::Object(answers.into_iter().collect::<Map<_, _>>());
    assert_eq!(answers, recorded("called", &format!("{name}.{template}")));
}

#[rstest]
fn an_environment_sees_a_path_that_is_added_later(directory: Directory) {
    let file = FilesystemLoaderObject::new(Vec::new(), None).unwrap();
    let file = Value::new_object(file);
    let own = Value::new_object(ThemeLoader(file.clone()));
    let twig = EnvironmentObject::new(own, PhpArray::new());
    twig.with_environment(|twig| {
        twig.interpret_templates(true);
        Ok(())
    })
    .unwrap();
    let path = directory.0.to_str().unwrap();
    call(&file, "addPath", &[path.into()]).unwrap();
    let render = |twig: &::twig::Environment| twig.render(b"only_file.twig", PhpArray::new());
    let output = twig.with_environment(render);
    assert_eq!(output.unwrap(), b"only ");
}
