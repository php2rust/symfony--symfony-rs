//! Compiles the bridge's form themes (`resources/views/Form`, with the
//! form and translation extensions: [`form_definition`],
//! [`translation_definition`]) for `symfony_twig_bridge::form::templates`,
//! the templates of the form engine tests (`tests/fixtures/form`), and
//! the templates of the `service` tests
//! (`tests/fixtures/service`), as an application compiles the templates
//! its container's `twig` service loads: the files under `templates/`
//! (main namespace) and `other/` (`@Other`), and the strings the tests
//! give `createTemplate()` (`strings.json`). The environment has the
//! tests' `runtime_value()` function (`tests/service_test.rs`).
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "build script: a panic is a build failure"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
use std::rc::Rc;
use std::{env, fs};

use twig::compiler::Compiler;
use twig::extension::Extension;
use twig::node_visitor::NodeVisitor;
use twig::profiler::node_visitor::ProfilerNodeVisitor;
use twig::token_parser::TokenParser;
use twig::{Environment, EnvironmentOptions, Error, Node, TwigCallable, compiler};

#[path = "src/extension/dump_extension/definition.rs"]
mod dump_definition;
#[path = "src/extension/expression_extension/definition.rs"]
mod expression_definition;
#[path = "src/extension/form_extension/definition.rs"]
mod form_definition;
#[path = "src/extension/html_sanitizer_extension/definition.rs"]
mod html_sanitizer_definition;
#[path = "src/extension/http_foundation_extension/definition.rs"]
#[expect(dead_code, reason = "the class name is not used to compile")]
mod http_foundation_definition;
#[path = "src/extension/logout_url_extension/definition.rs"]
#[expect(dead_code, reason = "the class name is not used to compile")]
mod logout_url_definition;
#[path = "src/extension/security_extension/definition.rs"]
#[expect(dead_code, reason = "the class name is not used to compile")]
mod security_definition;
#[path = "src/extension/serializer_extension/definition.rs"]
#[expect(dead_code, reason = "the class name is not used to compile")]
mod serializer_definition;
#[path = "src/extension/stopwatch_extension/definition.rs"]
mod stopwatch_definition;
#[path = "src/extension/translation_extension/definition.rs"]
#[allow(
    dead_code,
    reason = "the extractor's part of TranslationNodeVisitor is not used to compile"
)]
mod translation_definition;

/// `FormExtension`, as the compiler sees it.
struct FormExtension;

impl Extension for FormExtension {
    fn name(&self) -> &'static str {
        form_definition::CLASS
    }

    #[expect(
        clippy::disallowed_types,
        reason = "twig's Extension trait shares token parsers (Rc)"
    )]
    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        form_definition::token_parsers()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        form_definition::functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        form_definition::filters()
    }

    fn tests(&self) -> Vec<TwigCallable> {
        form_definition::tests()
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        form_definition::compile_statement(compiler, node)
    }
}

/// `TranslationExtension`, as the compiler sees it.
#[derive(Default)]
struct TranslationExtension {
    registry: translation_definition::TransDefaultDomainRegistry,
}

impl Extension for TranslationExtension {
    fn name(&self) -> &'static str {
        translation_definition::CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        translation_definition::functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        translation_definition::filters()
    }

    #[expect(
        clippy::disallowed_types,
        reason = "twig's Extension trait shares token parsers (Rc)"
    )]
    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        translation_definition::token_parsers(&self.registry)
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        translation_definition::node_visitors(
            &translation_definition::TranslationNodeVisitor::default(),
            &self.registry,
        )
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        translation_definition::compile_statement(compiler, node)
    }
}

/// An environment with the form and translation extensions
/// (`strict_variables` as given).
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn form_environment(strict_variables: bool) -> Environment {
    Environment::with_options(
        vec![
            Rc::new(FormExtension),
            Rc::new(TranslationExtension::default()),
        ],
        EnvironmentOptions {
            strict_variables,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap()
}

/// Compiles `templates` with the form environment into `OUT_DIR/{file}`.
fn compile_form_set(templates: &[(Vec<u8>, Vec<u8>)], file: &str) {
    compile_form_set_with(templates, file, false);
}

/// Compiles `templates` with the form environment into `OUT_DIR/{file}`
/// (`strict_variables` as given).
fn compile_form_set_with(templates: &[(Vec<u8>, Vec<u8>)], file: &str, strict_variables: bool) {
    let module = compiler::compile_set(&form_environment(strict_variables), templates)
        .unwrap_or_else(|e| panic!("{file}: {e}"));
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join(file), module).unwrap();
}

/// The form themes, and the template sets of the form engine tests
/// (`engine.json`: set name, then template name to code).
fn compile_form_templates() {
    let manifest = manifest_dir();
    let themes = manifest.join("resources/views/Form");
    println!("cargo:rerun-if-changed={}", themes.display());
    let mut sources = Vec::new();
    templates(&themes, "", &mut sources);
    compile_form_set(&sources, "form_themes.rs");

    let fixtures = manifest.join("tests/fixtures/form");
    if !fixtures.exists() {
        return;
    }
    println!("cargo:rerun-if-changed={}", fixtures.display());
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(fixtures.join("engine.json")).unwrap()).unwrap();
    for (set, templates) in json.as_object().unwrap() {
        let sources: Vec<(Vec<u8>, Vec<u8>)> = templates
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, code)| {
                (
                    name.as_bytes().to_vec(),
                    code.as_str().unwrap().as_bytes().to_vec(),
                )
            })
            .collect();
        compile_form_set(&sources, &format!("form_engine_{set}.rs"));
    }

    // The form layout tests (FormLayoutTestCase): a strict environment
    // with the themes and the fixture templates
    // (Tests/Extension/Fixtures/templates/form); and the themes with the
    // `label.html.twig` template of one test (its ArrayLoader).
    let mut layout = Vec::new();
    templates(&themes, "", &mut layout);
    let mut label = layout.clone();
    templates(&fixtures.join("templates"), "", &mut layout);
    compile_form_set_with(&layout, "form_layout.rs", true);
    templates(&fixtures.join("label"), "", &mut label);
    compile_form_set_with(&label, "form_layout_label.rs", true);
}

/// The templates of `NotificationEmail` (`Email/default` and
/// `Email/zurb_2`), under the names that `TwigBundle` gives them
/// (`@email/…`). The style sheets are in the set too: a template reads them
/// with `source()`.
#[cfg(feature = "email-templates")]
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn compile_email_templates() {
    let directory = manifest_dir().join("resources/views/Email");
    println!("cargo:rerun-if-changed={}", directory.display());
    let mut sources = Vec::new();
    templates(&directory, "@email/", &mut sources);
    let environment = Environment::new(vec![
        Rc::new(twig_cssinliner_extra::CssInlinerExtension),
        Rc::new(twig_inky_extra::InkyExtension),
        Rc::new(twig_markdown_extra::MarkdownExtension),
    ])
    .unwrap();
    let module =
        compiler::compile_set(&environment, &sources).unwrap_or_else(|e| panic!("Email: {e}"));
    let out = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out).join("email_templates.rs"), module).unwrap();
}

/// The tests' extension, as the compiler sees it: `runtime_value()`.
struct ServiceTestExtension;

impl Extension for ServiceTestExtension {
    fn name(&self) -> &'static str {
        "ServiceTestExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("runtime_value", None)
                .rust("crate::service_test::runtime_value", Vec::new()),
        ]
    }
}

/// The tests' extension of the Mime tests, as the compiler sees it:
/// `locale_switcher_locale()` (the `TwigFunction` of `BodyRendererTest`).
struct MimeTestExtension;

impl Extension for MimeTestExtension {
    fn name(&self) -> &'static str {
        "MimeTestExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![TwigCallable::function("locale_switcher_locale", None).rust(
            "crate::mime::body_renderer_test::locale_switcher_locale",
            Vec::new(),
        )]
    }
}

/// The templates of the Mime tests (`tests/fixtures/mime`): the
/// `ArrayLoader` templates of `BodyRendererTest` (`body_renderer.json`)
/// and the files of `WrappedTemplatedEmailTest` (`templates/`).
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn compile_mime_templates() {
    let root = manifest_dir().join("tests/fixtures/mime");
    println!("cargo:rerun-if-changed={}", root.display());
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("body_renderer.json")).unwrap())
            .unwrap();
    let array: Vec<(Vec<u8>, Vec<u8>)> = json["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry[0].as_str().unwrap().as_bytes().to_vec(),
                entry[1].as_str().unwrap().as_bytes().to_vec(),
            )
        })
        .collect();
    let mut files = Vec::new();
    templates(&root.join("templates"), "", &mut files);
    let out = env::var("OUT_DIR").unwrap();
    let out = Path::new(&out);
    let compile = |sources: &[(Vec<u8>, Vec<u8>)], file: &str| {
        let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(MimeTestExtension)];
        let environment = Environment::new(extensions).unwrap();
        let module = compiler::compile_set_with(&environment, sources, &[], false)
            .unwrap_or_else(|e| panic!("{e}"));
        fs::write(out.join(file), module).unwrap();
    };
    // The `ArrayLoader` templates share their names ("text", "html"), and
    // a set names its modules by template name: one set per template, and
    // `mime_array_templates.rs` lists them (`templates()`).
    let mut index = String::new();
    let mut lists = Vec::new();
    for (i, entry) in array.iter().enumerate() {
        let file = format!("mime_array_{i}.rs");
        compile(std::slice::from_ref(entry), &file);
        writeln!(
            index,
            "pub mod e{i} {{ include!(concat!(env!(\"OUT_DIR\"), \"/{file}\")); }}"
        )
        .unwrap();
        lists.push(format!("e{i}::TEMPLATES"));
    }
    writeln!(
        index,
        "pub fn templates() -> Vec<::twig::loader::CompiledEntry> {{ [{}].concat() }}",
        lists.join(", ")
    )
    .unwrap();
    fs::write(out.join("mime_array_templates.rs"), index).unwrap();
    compile(&files, "mime_file_templates.rs");
}

/// The templates of `TranslationExtensionTest`
/// (`tests/fixtures/translation/templates.json`: sets of template name to
/// code), each set compiled with the translation extension in a debug
/// environment; `translation_templates.rs` lists them by the code of
/// their `index` template (`SETS`).
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn compile_translation_templates() {
    let root = manifest_dir().join("tests/fixtures/translation");
    println!("cargo:rerun-if-changed={}", root.display());
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("templates.json")).unwrap()).unwrap();
    let out = env::var("OUT_DIR").unwrap();
    let out = Path::new(&out);
    let environment = Environment::with_options(
        vec![Rc::new(TranslationExtension::default())],
        EnvironmentOptions {
            debug: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    let mut index = String::new();
    let mut sets = Vec::new();
    for (i, set) in json.as_array().unwrap().iter().enumerate() {
        let sources: Vec<(Vec<u8>, Vec<u8>)> = set
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, code)| {
                (
                    name.as_bytes().to_vec(),
                    code.as_str().unwrap().as_bytes().to_vec(),
                )
            })
            .collect();
        let file = format!("translation_{i}.rs");
        let module =
            compiler::compile_set(&environment, &sources).unwrap_or_else(|e| panic!("{set}: {e}"));
        fs::write(out.join(&file), module).unwrap();
        writeln!(
            index,
            "pub mod t{i} {{ include!(concat!(env!(\"OUT_DIR\"), \"/{file}\")); }}"
        )
        .unwrap();
        sets.push(format!(
            "({:?}, t{i}::TEMPLATES)",
            set["index"].as_str().unwrap()
        ));
    }
    writeln!(
        index,
        "pub static SETS: &[(&str, &[::twig::loader::CompiledEntry])] = &[{}];",
        sets.join(", ")
    )
    .unwrap();
    fs::write(out.join("translation_templates.rs"), index).unwrap();
}

/// The files under `dir`, as `(prefix + relative name, code)`.
fn templates(dir: &Path, prefix: &str, out: &mut Vec<(Vec<u8>, Vec<u8>)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let name = format!("{prefix}{file}");
        if path.is_dir() {
            templates(&path, &format!("{name}/"), out);
        } else {
            out.push((name.into_bytes(), fs::read(&path).unwrap()));
        }
    }
}

/// `StopwatchExtension` with a stopwatch, as the compiler sees it.
struct StopwatchExtension;

impl Extension for StopwatchExtension {
    fn name(&self) -> &'static str {
        stopwatch_definition::CLASS
    }

    #[expect(
        clippy::disallowed_types,
        reason = "twig's Extension trait shares token parsers (Rc)"
    )]
    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        stopwatch_definition::token_parsers(true)
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        stopwatch_definition::compile_statement(compiler, node)
    }
}

/// `ProfilerExtension`, as the compiler sees it.
struct ProfilerExtension;

impl Extension for ProfilerExtension {
    fn name(&self) -> &'static str {
        PROFILER_EXTENSION
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        vec![Box::new(ProfilerNodeVisitor::new(PROFILER_EXTENSION))]
    }
}

/// `ProfilerExtension::class`.
const PROFILER_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\ProfilerExtension";

/// `ExpressionExtension`, as the compiler sees it.
struct ExpressionExtension;

impl Extension for ExpressionExtension {
    fn name(&self) -> &'static str {
        expression_definition::CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        expression_definition::functions()
    }
}

/// `HtmlSanitizerExtension`, as the compiler sees it.
struct HtmlSanitizerExtension;

impl Extension for HtmlSanitizerExtension {
    fn name(&self) -> &'static str {
        html_sanitizer_definition::CLASS
    }

    fn filters(&self) -> Vec<TwigCallable> {
        html_sanitizer_definition::filters()
    }
}

/// The functions and filters of `HttpFoundationExtension`,
/// `LogoutUrlExtension`, `SecurityExtension` and `SerializerExtension`, as
/// the compiler sees them.
struct CallablesExtension;

impl Extension for CallablesExtension {
    fn name(&self) -> &'static str {
        "CallablesExtension"
    }

    fn functions(&self) -> Vec<TwigCallable> {
        [
            http_foundation_definition::functions(),
            logout_url_definition::functions(),
            security_definition::functions(),
        ]
        .concat()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        [
            http_foundation_definition::filters(),
            serializer_definition::filters(),
        ]
        .concat()
    }
}

/// `DumpExtension`, as the compiler sees it.
struct DumpExtension;

impl Extension for DumpExtension {
    fn name(&self) -> &'static str {
        dump_definition::CLASS
    }

    #[expect(
        clippy::disallowed_types,
        reason = "twig's Extension trait shares token parsers (Rc)"
    )]
    fn token_parsers(&self) -> Vec<Rc<dyn TokenParser>> {
        dump_definition::token_parsers()
    }

    fn compile_statement(&self, compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
        dump_definition::compile_statement(compiler, node)
    }
}

/// The templates of `tests/fixtures/<fixture>/templates.json` (a JSON
/// object of name and source), compiled with the extension to
/// `OUT_DIR/<fixture>_templates.rs`.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn compile_json_templates(fixture: &str, extension: Rc<dyn Extension>) {
    compile_json_templates_with(fixture, vec![extension]);
}

/// Compiles `tests/fixtures/{fixture}/templates.json` (template name to
/// code) with the extensions into `OUT_DIR/{fixture}_templates.rs`.
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn compile_json_templates_with(fixture: &str, extensions: Vec<Rc<dyn Extension>>) {
    compile_json_templates_in(fixture, &Environment::new(extensions).unwrap());
}

/// [`compile_json_templates_with`], with the environment.
fn compile_json_templates_in(fixture: &str, environment: &Environment) {
    let root = manifest_dir().join("tests/fixtures").join(fixture);
    println!("cargo:rerun-if-changed={}", root.display());
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("templates.json")).unwrap()).unwrap();
    let sources: Vec<(Vec<u8>, Vec<u8>)> = json
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, code)| {
            (
                name.as_bytes().to_vec(),
                code.as_str().unwrap().as_bytes().to_vec(),
            )
        })
        .collect();
    let module =
        compiler::compile_set(environment, &sources).unwrap_or_else(|e| panic!("{fixture}: {e}"));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{fixture}_templates.rs")),
        module,
    )
    .unwrap();
}

#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    compile_form_templates();
    #[cfg(feature = "email-templates")]
    compile_email_templates();
    // The published crate has no tests, so it has no fixtures.
    if !manifest_dir().join("tests/fixtures").exists() {
        return;
    }
    compile_mime_templates();
    // StopwatchExtensionTest::getTimingTemplates(), with a stopwatch.
    compile_json_templates("stopwatch", Rc::new(StopwatchExtension));
    // ProfilerExtensionTest::testResetForgetsTheTemplatesThatFailed().
    let strict = EnvironmentOptions {
        strict_variables: true,
        ..EnvironmentOptions::default()
    };
    compile_json_templates_in(
        "profiler",
        &Environment::with_options(vec![Rc::new(ProfilerExtension)], strict).unwrap(),
    );
    // DumpExtensionTest::getDumpTags().
    compile_json_templates("dump", Rc::new(DumpExtension));
    // ExpressionExtensionTest::testExpressionCreation().
    compile_json_templates("expression", Rc::new(ExpressionExtension));
    // FormExtensionFlowHelpersTest::testFormFlowHelpersWiredAsTwigFunctions().
    compile_json_templates("form_flow", Rc::new(FormExtension));
    // TwigErrorRendererTest::testRenderCustomErrorTemplate().
    compile_json_templates_with("error_renderer", Vec::new());
    compile_json_templates_with("template_attribute", Vec::new());
    // HtmlSanitizerExtensionTest::testSanitizeHtml().
    compile_json_templates("html_sanitizer", Rc::new(HtmlSanitizerExtension));
    // HttpFoundationExtensionTest, LogoutUrlExtensionTest,
    // SecurityExtensionTest and SerializerExtensionTest.
    compile_json_templates("callables", Rc::new(CallablesExtension));
    compile_translation_templates();
    compile_functions();

    let root = manifest_dir().join("tests/fixtures/service");
    println!("cargo:rerun-if-changed={}", root.display());

    let mut sources = Vec::new();
    templates(&root.join("templates"), "", &mut sources);
    templates(&root.join("other"), "@Other/", &mut sources);
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("strings.json")).unwrap()).unwrap();
    let strings: Vec<(Option<Vec<u8>>, Vec<u8>)> = json["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| (None, code.as_str().unwrap().as_bytes().to_vec()))
        .collect();
    let extensions: Vec<Rc<dyn Extension>> = vec![Rc::new(ServiceTestExtension)];
    let environment = Environment::new(extensions).unwrap();
    let module = compiler::compile_set_with(&environment, &sources, &strings, false)
        .unwrap_or_else(|e| panic!("{e}"));
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("service_templates.rs");
    fs::write(out, module).unwrap();
}

/// The Rust functions of the extensions above, for the tests that read
/// their templates at run time (`tests/engine.rs`).
#[expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc, as PHP shares them"
)]
fn compile_functions() {
    let extensions: Vec<Rc<dyn Extension>> = vec![
        Rc::new(FormExtension),
        Rc::new(TranslationExtension::default()),
        Rc::new(ExpressionExtension),
        Rc::new(HtmlSanitizerExtension),
        Rc::new(CallablesExtension),
        Rc::new(ServiceTestExtension),
        Rc::new(MimeTestExtension),
        #[cfg(feature = "email-templates")]
        Rc::new(twig_cssinliner_extra::CssInlinerExtension),
        #[cfg(feature = "email-templates")]
        Rc::new(twig_inky_extra::InkyExtension),
        #[cfg(feature = "email-templates")]
        Rc::new(twig_markdown_extra::MarkdownExtension),
    ];
    let code = compiler::compile_functions(&Environment::new(extensions).unwrap());
    let out = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out).join("functions.rs"), code).unwrap();
}

/// The crate's directory, read when the script runs: a path compiled in
/// with `env!` would stay that of the checkout that built the script, which
/// a shared target directory reuses for other checkouts.
fn manifest_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"))
}
