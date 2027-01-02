//! Port of Tests/FormRendererTest.php.
//!
//! Upstream: symfony/form Tests/FormRendererTest.php

use std::cell::Cell;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_rustfony_form::abstract_renderer_engine::{AbstractRendererEngine, ResourceLoader};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_renderer::FormRenderer;
use php2rs_rustfony_form::form_renderer_engine_interface::FormRendererEngineInterface;
use php2rs_rustfony_form::form_view::{FormView, FormViewRef};

use crate::common::assert_exception;
use crate::fixtures::dummy_form_renderer_engine::DummyFormRendererEngine;

#[test]
fn testHumanize() {
    let renderer = FormRenderer::new(DummyFormRendererEngine::default());

    assert_eq!("Is active", renderer.humanize("is_active"));
    assert_eq!("Is active", renderer.humanize("isActive"));
}

#[test]
fn testRenderARenderedField() {
    let form_view = FormView::new(None);
    form_view.set_var("name", Value::from("foo"));
    form_view.set_rendered();

    let renderer = FormRenderer::new(DummyFormRendererEngine::default());
    let result = renderer.search_and_render_block(&form_view, "row", PhpArray::new());
    let Err(error) = &result else {
        panic!("expected an exception, got {result:?}");
    };
    assert_eq!(
        "Field \"foo\" has already been rendered, save the result of previous render call to a variable and output that instead.",
        error.message
    );
    assert_exception("BadMethodCallException", result);
}

type Render = Box<dyn Fn(&TestEngine, &FormViewRef, &str, PhpArray) -> Result<String, Error>>;

/// `new class extends AbstractRendererEngine`: the tests give its
/// `renderBlock()` and `loadResourceForBlockName()`.
struct TestEngine {
    engine: AbstractRendererEngine<()>,
    loader: Loader,
    render: Render,
    /// `$engine->fail`.
    fail: Cell<bool>,
}

/// `loadResourceForBlockName()`.
struct Loader {
    /// The blocks that exist; all of them without a list.
    blocks: Option<Vec<&'static str>>,
    /// `$engine->failToLoad`.
    fail: Cell<bool>,
}

fn runtime_exception(message: &str) -> Error {
    Error::php(Thrown::new("RuntimeException", message, 0))
}

impl ResourceLoader<()> for Loader {
    type Error = Error;

    fn load_resource_for_block_name(
        &self,
        engine: &AbstractRendererEngine<()>,
        cache_key: &str,
        _view: &FormViewRef,
        block_name: &str,
    ) -> Result<bool, Error> {
        if self.fail.get() {
            return Err(runtime_exception("The block could not be loaded."));
        }
        let exists = self
            .blocks
            .as_ref()
            .is_none_or(|blocks| blocks.contains(&block_name));
        engine.set_resource(cache_key, block_name, exists.then_some(()));
        Ok(exists)
    }
}

impl TestEngine {
    fn new(blocks: Option<Vec<&'static str>>, render: Render) -> Self {
        Self {
            engine: AbstractRendererEngine::new(Vec::new()),
            loader: Loader {
                blocks,
                fail: Cell::new(false),
            },
            render,
            fail: Cell::new(false),
        }
    }

    /// `createFailingEngine()`.
    fn failing() -> Self {
        Self::new(
            None,
            Box::new(|engine, _view, block_name, variables| {
                if engine.fail.get() {
                    return Err(runtime_exception("The rendering failed."));
                }
                let value = variables
                    .get(&Key::from("value"))
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                Ok(format!("{block_name}: {}", value.to_string_lossy()))
            }),
        )
    }
}

impl FormRendererEngineInterface for TestEngine {
    type Resource = ();
    type Error = Error;

    fn set_theme(
        &self,
        view: &FormViewRef,
        themes: Value,
        use_default_themes: bool,
    ) -> Result<(), Error> {
        self.engine.set_theme(view, themes, use_default_themes)
    }

    fn get_resource_for_block_name(
        &self,
        view: &FormViewRef,
        block_name: &str,
    ) -> Result<Option<()>, Error> {
        self.engine
            .get_resource_for_block_name(&self.loader, view, block_name)
    }

    fn get_resource_for_block_name_hierarchy(
        &self,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<()>, Error> {
        self.engine.get_resource_for_block_name_hierarchy(
            &self.loader,
            view,
            block_name_hierarchy,
            hierarchy_level,
        )
    }

    fn get_resource_hierarchy_level(
        &self,
        view: &FormViewRef,
        block_name_hierarchy: &[String],
        hierarchy_level: usize,
    ) -> Result<Option<usize>, Error> {
        self.engine.get_resource_hierarchy_level(
            &self.loader,
            view,
            block_name_hierarchy,
            hierarchy_level,
        )
    }

    fn render_block(
        &self,
        view: &FormViewRef,
        _resource: &(),
        block_name: &str,
        variables: PhpArray,
    ) -> Result<String, Error> {
        (self.render)(self, view, block_name, variables)
    }
}

/// `new FormView()` with `$view->vars`.
fn view(name: &str, unique_block_prefix: &str, prefixes: &[&str], cache_key: &str) -> FormViewRef {
    let view = FormView::new(None);
    let prefixes = PhpArray::list(prefixes.iter().map(|prefix| Value::from(*prefix)));
    view.set_var("name", Value::from(name));
    view.set_var("unique_block_prefix", Value::from(unique_block_prefix));
    view.set_var("block_prefixes", Value::from(prefixes));
    view.set_var("cache_key", Value::from(cache_key));
    view
}

/// `createFieldView($value)`.
fn field_view(value: &str) -> FormViewRef {
    let prefixes = ["form", "text", "_profile_email"];
    let view = view("email", "_profile_email", &prefixes, "_profile_email_text");
    view.set_var("value", Value::from(value));
    view
}

/// `renderWidgets($blocks, ...$blockPrefixes)`.
fn render_widgets(
    blocks: &[&'static str],
    block_prefixes: [&[&str]; 2],
) -> Result<[String; 2], Error> {
    let renderer = FormRenderer::new(TestEngine::new(
        Some(blocks.to_vec()),
        Box::new(|_, _, block_name, _| Ok(format!("[{block_name}]"))),
    ));
    let render = |prefixes| {
        let view = view("task", "_task", prefixes, "_task_task");
        renderer.search_and_render_block(&view, "widget", PhpArray::new())
    };
    let [first, second] = block_prefixes;
    Ok([render(first)?, render(second)?])
}

const ENTRY: &[&str] = &["form", "collection_entry", "task", "_task"];
const PROTOTYPE: &[&str] = &["form", "task", "_task"];

#[test]
fn testViewsSharingACacheKeyCanHaveDifferentBlockHierarchies() -> Result<(), Error> {
    for prefixes in [[ENTRY, PROTOTYPE], [PROTOTYPE, ENTRY]] {
        assert_eq!(
            ["[task_widget]", "[task_widget]"],
            render_widgets(&["task_widget"], prefixes)?
        );
    }
    Ok(())
}

#[test]
fn testViewsSharingACacheKeyFallBackAlongTheirOwnBlockHierarchy() -> Result<(), Error> {
    let blocks = ["form_widget", "collection_entry_widget"];

    assert_eq!(
        ["[collection_entry_widget]", "[form_widget]"],
        render_widgets(&blocks, [ENTRY, PROTOTYPE])?
    );
    assert_eq!(
        ["[form_widget]", "[collection_entry_widget]"],
        render_widgets(&blocks, [PROTOTYPE, ENTRY])?
    );
    Ok(())
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the engine holds functions that are not Sync"
)]
fn testSearchAndRenderBlockResumesEachRecursiveCallFromTheLevelOfTheCallingBlock()
-> Result<(), Error> {
    let renderer = std::rc::Rc::new_cyclic(|renderer: &std::rc::Weak<FormRenderer<TestEngine>>| {
        let renderer = renderer.clone();
        FormRenderer::new(TestEngine::new(
            None,
            Box::new(move |_, view, block_name, _| {
                if !block_name.starts_with('_') {
                    return Ok(format!("[{block_name}]"));
                }
                let renderer = renderer
                    .upgrade()
                    .ok_or_else(|| runtime_exception("no renderer"))?;
                let label = || renderer.search_and_render_block(view, "label", PhpArray::new());
                Ok(label()? + &label()?)
            }),
        ))
    });

    let prefixes = ["form", "text", "_profile_email"];
    let email = view("email", "_profile_email", &prefixes, "_profile_email_text");
    assert_eq!(
        "[text_label][text_label]",
        renderer.search_and_render_block(&email, "label", PhpArray::new())?
    );

    let prefixes = ["form", "_profile_name"];
    let name = view("name", "_profile_name", &prefixes, "_profile_name_form");
    assert_eq!(
        "[form_label][form_label]",
        renderer.search_and_render_block(&name, "label", PhpArray::new())?
    );
    Ok(())
}

#[test]
fn testSearchAndRenderBlockDoesNotKeepTheStateOfAFailedRendering() -> Result<(), Error> {
    let renderer = FormRenderer::new(TestEngine::failing());
    let render =
        |value| renderer.search_and_render_block(&field_view(value), "widget", PhpArray::new());

    renderer.get_engine().fail.set(true);
    assert_exception(r"\RuntimeException", render("alice@example.com"));

    renderer.get_engine().fail.set(false);
    assert_eq!("_profile_email_widget: ", render("")?);
    Ok(())
}

#[test]
fn testSearchAndRenderBlockDoesNotKeepTheStateWhenLoadingTheBlockFails() -> Result<(), Error> {
    let renderer = FormRenderer::new(TestEngine::failing());
    let render =
        |value| renderer.search_and_render_block(&field_view(value), "widget", PhpArray::new());

    renderer.get_engine().loader.fail.set(true);
    assert_exception(r"\RuntimeException", render("alice@example.com"));

    renderer.get_engine().loader.fail.set(false);
    assert_eq!("_profile_email_widget: ", render("")?);
    Ok(())
}

#[test]
fn testRenderBlockDoesNotKeepTheStateWhenMergingTheVariablesFails() -> Result<(), Error> {
    let renderer = FormRenderer::new(TestEngine::failing());
    let view = field_view("alice@example.com");
    view.set_var("attr", Value::from(PhpArray::new()));

    assert_exception(
        r"\TypeError",
        renderer.render_block(&view, "form", arr!["attr" => "invalid"]),
    );

    assert_eq!(
        "form: ",
        renderer.render_block(&field_view(""), "form", PhpArray::new())?
    );
    Ok(())
}

#[test]
fn testRenderBlockDoesNotKeepTheStateOfAFailedRendering() -> Result<(), Error> {
    let renderer = FormRenderer::new(TestEngine::failing());
    let render = |value| renderer.render_block(&field_view(value), "form", PhpArray::new());

    renderer.get_engine().fail.set(true);
    assert_exception(r"\RuntimeException", render("alice@example.com"));

    renderer.get_engine().fail.set(false);
    assert_eq!("form: ", render("")?);
    Ok(())
}

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the engine holds functions that are not Sync"
)]
fn testViewSharingACacheKeyCanBeRenderedFromTheBlockOfAnotherOne() -> Result<(), Error> {
    let sibling = std::rc::Rc::new(Cell::new(None::<FormViewRef>));
    let renderer = std::rc::Rc::new_cyclic(|renderer: &std::rc::Weak<FormRenderer<TestEngine>>| {
        let (renderer, sibling) = (renderer.clone(), std::rc::Rc::clone(&sibling));
        FormRenderer::new(TestEngine::new(
            None,
            Box::new(move |_, _, block_name, variables| {
                if let Some(sibling) = sibling.take() {
                    let renderer = renderer
                        .upgrade()
                        .ok_or_else(|| runtime_exception("no renderer"))?;
                    let render = |suffix| {
                        renderer.search_and_render_block(&sibling, suffix, PhpArray::new())
                    };
                    return Ok(render("label")?
                        + &render("widget")?
                        + &renderer.render_block(&sibling, "form_rows", PhpArray::new())?);
                }
                let value = variables
                    .get(&Key::from("value"))
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                Ok(format!("[{block_name} {}]", value.to_string_lossy()))
            }),
        ))
    });
    let expected = "[_profile_email_label bob@example.com][_profile_email_widget bob@example.com][form_rows bob@example.com]";

    sibling.set(Some(field_view("bob@example.com")));
    let alice = field_view("alice@example.com");
    assert_eq!(
        expected,
        renderer.search_and_render_block(&alice, "widget", PhpArray::new())?
    );

    sibling.set(Some(field_view("bob@example.com")));
    let alice = field_view("alice@example.com");
    assert_eq!(
        expected,
        renderer.render_block(&alice, "form_rows", PhpArray::new())?
    );
    Ok(())
}
