//! Port of Test/FormLayoutTestCase.php (the base of the form layout
//! tests): a strict Twig environment over a compiled set of themes, the
//! form and translation extensions, and a `FormRenderer` runtime with a
//! `CsrfTokenManager`; the factory of `FormIntegrationTestCase` with the
//! `CsrfExtension` of `AbstractLayoutTestCase`.
//!
//! Upstream: symfony/twig-bridge Test/FormLayoutTestCase.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's environment, loaders and runtimes are shared (Rc)"
)]

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dom_crawler::{DomDocument, XPathValue};
use symfony_form::exception::Error;
use symfony_form::extension::csrf::csrf_extension;
use symfony_form::form_builder_interface::{BuilderChild, FormBuilderRef};
use symfony_form::form_factory_interface::FormFactoryRef;
use symfony_form::form_view::FormViewRef;
use symfony_form::forms;
use symfony_security_csrf::exception::Error as CsrfError;
use symfony_security_csrf::values::token_manager_value;
use symfony_security_csrf::{CsrfToken, CsrfTokenManager, CsrfTokenManagerInterface, Namespace};
use symfony_twig_bridge::extension::form_extension::{FORM_RENDERER, FormRendererRuntime};
use symfony_twig_bridge::extension::{FormExtension, TranslationExtension};
use symfony_twig_bridge::form::TwigRendererEngine;
use symfony_twig_bridge::form::twig_renderer_engine::EngineError;
use twig::loader::{CompiledArrayLoader, CompiledEntry};
use twig::runtime_loader::{FactoryRuntimeLoader, Runtime};
use twig::{Environment, EnvironmentOptions};

use super::alternating_row_type::AlternatingRowType;
use crate::engine;
use crate::form_extension_field_helpers_test::StubTranslator;

/// `Symfony\Component\Form\Extension\Core\Type\FormType`.
pub const FORM_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType";

/// A form layout: its compiled templates (the themes and the test
/// fixtures), the default themes and the Twig globals.
pub struct Layout {
    /// The templates of `getTemplatePaths()`, compiled.
    pub templates: fn() -> &'static [CompiledEntry],
    /// `getThemes()`.
    pub themes: &'static [&'static str],
    /// `getTwigGlobals()`.
    pub globals: fn() -> Vec<(&'static str, Value)>,
    /// The test of the widget's class that `assertWidgetMatchesXpath()`
    /// adds: [`CLASS_IS`], or [`CLASS_CONTAINS`] where the layout's test
    /// overrides it (`FormExtensionDaisyUi5LayoutTest`).
    pub widget_class: &'static str,
}

/// The class of the widget is `my&class` (`AbstractLayoutTestCase`).
pub const CLASS_IS: &str = "[@class=\"my&class\"]";

/// The class of the widget contains `my&class`
/// (`FormExtensionDaisyUi5LayoutTest::assertWidgetMatchesXpath()`).
pub const CLASS_CONTAINS: &str = "[contains(@class, \"my&class\")]";

/// `$this->createStub(CsrfTokenManagerInterface::class)`: tokens without
/// value (or the token of [`Self::will_return`]), and no token is valid.
#[derive(Debug, Default)]
pub struct StubCsrfTokenManager {
    token: Mutex<Option<CsrfToken>>,
}

impl StubCsrfTokenManager {
    /// `->method('getToken')->willReturn($token)`.
    pub fn will_return(&self, token: CsrfToken) {
        *self.token.lock().unwrap() = Some(token);
    }
}

impl CsrfTokenManagerInterface for StubCsrfTokenManager {
    fn get_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        let _ = token_id;
        Ok(self
            .token
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| CsrfToken::new("", None)))
    }

    fn refresh_token(&self, token_id: &str) -> Result<CsrfToken, CsrfError> {
        let _ = token_id;
        Ok(CsrfToken::new("", None))
    }

    fn remove_token(&self, token_id: &str) -> Result<Option<String>, CsrfError> {
        let _ = token_id;
        Ok(None)
    }

    fn is_token_valid(&self, token: &CsrfToken) -> Result<bool, CsrfError> {
        let _ = token;
        Ok(false)
    }
}

/// The state of a layout test: `$this->factory`, `$this->renderer` and
/// the environment the renderer's engine renders with.
pub struct Case {
    pub factory: FormFactoryRef,
    pub renderer: Rc<FormRendererRuntime>,
    /// The environment of the renderer's engine (which keeps it weakly).
    pub _environment: Rc<Environment>,
    /// `$this->csrfTokenManager`: the stub.
    pub csrf_stub: Arc<StubCsrfTokenManager>,
    /// [`Layout::widget_class`].
    pub widget_class: &'static str,
}

/// `new Environment($loader, ['strict_variables' => true])` with the
/// layout's templates, extensions and globals.
fn environment(layout: &Layout) -> Rc<Environment> {
    let extensions: Vec<Rc<dyn twig::extension::Extension>> = vec![
        Rc::new(TranslationExtension::new(Some(Arc::new(StubTranslator)))),
        Rc::new(FormExtension::new(None)),
    ];
    let environment = Environment::with_options(
        extensions,
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    engine::set_loader(
        &environment,
        Rc::new(CompiledArrayLoader {
            templates: (layout.templates)(),
        }),
    );
    for (name, value) in (layout.globals)() {
        environment.add_global(name, value).unwrap();
    }
    Rc::new(environment)
}

impl Case {
    /// `setUp()`: `\Locale::setDefault('en')`, the factory with a
    /// `CsrfExtension` over a stub token manager, and the renderer.
    pub fn new(layout: &Layout) -> Self {
        Self::with_charset(layout, None)
    }

    /// [`Case::new`] with `$environment->setCharset($charset)` (the
    /// `testMoneyWidgetInIso()` tests).
    pub fn with_charset(layout: &Layout, charset: Option<&[u8]>) -> Self {
        php2rs_compatibility_tools::intl::Locale::set_default("en");
        AlternatingRowType::register();

        let csrf_stub = Arc::new(StubCsrfTokenManager::default());
        let mut builder = forms::create_form_factory_builder();
        builder.add_extension(Arc::new(csrf_extension(
            token_manager_value(csrf_stub.clone()),
            None,
            None,
        )));
        let factory = builder.get_form_factory();

        let environment = environment(layout);
        if let Some(charset) = charset {
            environment.set_charset(charset);
        }
        let mut case = Self::with_environment(factory, environment, layout.themes, csrf_stub);
        case.widget_class = layout.widget_class;
        case
    }

    /// The renderer of `themes` over `environment`, registered as the
    /// environment's `FormRenderer` runtime
    /// (`registerTwigRuntimeLoader()`).
    pub fn with_environment(
        factory: FormFactoryRef,
        environment: Rc<Environment>,
        themes: &[&str],
        csrf_stub: Arc<StubCsrfTokenManager>,
    ) -> Self {
        let engine = TwigRendererEngine::new(
            themes.iter().map(|theme| Value::from(*theme)).collect(),
            &environment,
        );
        let renderer = Rc::new(FormRendererRuntime::with_csrf_token_manager(
            engine,
            Some(Arc::new(CsrfTokenManager::new(
                None,
                None,
                Namespace::default(),
            ))),
        ));
        let runtime = Rc::clone(&renderer);
        environment.add_runtime_loader(Rc::new(FactoryRuntimeLoader::new(vec![(
            FORM_RENDERER.to_owned(),
            Box::new(move || Ok(Rc::clone(&runtime) as Runtime)),
        )])));
        Self {
            factory,
            renderer,
            _environment: environment,
            csrf_stub,
            widget_class: CLASS_IS,
        }
    }

    /// `isRequiredPlaceholderHiddenByDefault()`: whether the
    /// `placeholder_attr` of a required `ChoiceType` field hides the
    /// placeholder.
    pub fn is_required_placeholder_hidden_by_default(&self) -> bool {
        let view = self
            .factory
            .create_named(
                "name",
                "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
                Value::Null,
                php_array![
                    "choices" => PhpArray::new(),
                    "required" => true,
                    "placeholder" => "placeholder",
                ],
            )
            .unwrap()
            .create_view(None)
            .unwrap();

        match view.var("placeholder_attr") {
            Value::Array(attr) => attr.get(&"hidden".into()).is_some_and(Value::is_truthy),
            _ => false,
        }
    }

    /// `assertMatchesXpath($html, $expression, $count)`.
    #[expect(clippy::unused_self, reason = "a method of the test case in PHP")]
    pub fn assert_matches_xpath(&self, html: &str, expression: &str, count: usize) {
        let dom = DomDocument::new();
        // Wrap in <root> node so we can load HTML with multiple tags at
        // the top level
        let loaded = dom.load_xml(format!("<root>{html}</root>").as_bytes());
        assert!(loaded, "Failed loading HTML:\n\n{html}");

        let length = match dom.xpath_evaluate(format!("/root{expression}").as_bytes(), None, &[]) {
            Ok(XPathValue::NodeList(nodes)) => Some(nodes.len()),
            Ok(_) => None,
            Err(e) => panic!("Invalid expression {expression}: {e:?}"),
        };
        // PHP: `$nodeList->length != $count` (no `length` is null).
        let matches = length.unwrap_or(0) == count;
        assert!(
            matches,
            "Failed asserting that \n\n{expression}\n\nmatches exactly {}. Matches {} in \n\n{html}",
            if count == 1 {
                "once".to_owned()
            } else {
                format!("{count} times")
            },
            match length {
                Some(1) => "once".to_owned(),
                Some(n) => format!("{n} times"),
                None => "0 times".to_owned(),
            },
        );
    }

    /// `assertWidgetMatchesXpath($view, $vars, $xpath)`: ampersands in the
    /// id and the class check the escaping.
    pub fn assert_widget_matches_xpath(
        &self,
        view: &FormViewRef,
        vars: &PhpArray,
        xpath: &str,
    ) -> Result<(), EngineError> {
        // include ampersands everywhere to validate escaping
        let mut merged = php_array!["id" => "my&id", "attr" => php_array!["class" => "my&class"]];
        for (key, value) in vars.iter() {
            merged.insert(key.clone(), value.clone());
        }
        let html = self.render_widget(view, merged)?;

        let mut xpath = xpath.to_owned();
        if !vars.contains_key(&"id".into()) {
            xpath = format!("{}\n    [@id=\"my&id\"]", xpath.trim());
        }

        let has_class = matches!(
            vars.get(&"attr".into()),
            Some(Value::Array(attr)) if attr.contains_key(&"class".into())
        );
        if !has_class {
            xpath.push_str("\n    ");
            xpath.push_str(self.widget_class);
        }

        self.assert_matches_xpath(&html, &xpath, 1);
        Ok(())
    }

    /// `renderForm($view, $vars)`.
    pub fn render_form(&self, view: &FormViewRef, vars: PhpArray) -> Result<String, EngineError> {
        self.renderer.render_block(view, "form", vars)
    }

    /// `renderLabel($view, $label, $vars)`.
    pub fn render_label(
        &self,
        view: &FormViewRef,
        label: Value,
        mut vars: PhpArray,
    ) -> Result<String, EngineError> {
        if !label.is_null() && !vars.contains_key(&"label".into()) {
            vars.insert("label", label);
        }

        self.renderer.search_and_render_block(view, "label", vars)
    }

    /// `renderHelp($view)`.
    pub fn render_help(&self, view: &FormViewRef) -> Result<String, EngineError> {
        self.renderer
            .search_and_render_block(view, "help", PhpArray::new())
    }

    /// `renderErrors($view)`.
    pub fn render_errors(&self, view: &FormViewRef) -> Result<String, EngineError> {
        self.renderer
            .search_and_render_block(view, "errors", PhpArray::new())
    }

    /// `renderWidget($view, $vars)`.
    pub fn render_widget(&self, view: &FormViewRef, vars: PhpArray) -> Result<String, EngineError> {
        self.renderer.search_and_render_block(view, "widget", vars)
    }

    /// `renderRow($view, $vars)`.
    pub fn render_row(&self, view: &FormViewRef, vars: PhpArray) -> Result<String, EngineError> {
        self.renderer.search_and_render_block(view, "row", vars)
    }

    /// `renderRest($view, $vars)`.
    pub fn render_rest(&self, view: &FormViewRef, vars: PhpArray) -> Result<String, EngineError> {
        self.renderer.search_and_render_block(view, "rest", vars)
    }

    /// `renderStart($view, $vars)`.
    pub fn render_start(&self, view: &FormViewRef, vars: PhpArray) -> Result<String, EngineError> {
        self.renderer.render_block(view, "form_start", vars)
    }

    /// `renderEnd($view, $vars)`.
    pub fn render_end(&self, view: &FormViewRef, vars: PhpArray) -> Result<String, EngineError> {
        self.renderer.render_block(view, "form_end", vars)
    }

    /// `setTheme($view, $themes, $useDefaultThemes)`.
    pub fn set_theme(
        &self,
        view: &FormViewRef,
        themes: PhpArray,
        use_default_themes: bool,
    ) -> Result<(), EngineError> {
        self.renderer
            .set_theme(view, Value::from(themes), use_default_themes)
    }
}

/// `date('Y')`: the current year.
pub fn this_year() -> String {
    php2rs_compatibility_tools::date::DateTimeImmutable::now().format("Y")
}

/// `$view[$name]`.
pub fn view_child(view: &FormViewRef, name: &str) -> FormViewRef {
    view.offset_get(name)
        .unwrap_or_else(|| panic!("no child view {name}"))
}

/// A builder's `->add($child, $type, $options)` that returns the builder,
/// as PHP's fluent `add()` does.
pub trait With {
    /// `->add($child, $type, $options)`.
    fn with(
        self,
        child: impl Into<BuilderChild>,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<FormBuilderRef, Error>;

    /// A configuration setter of the builder (`->setMethod()`...).
    fn config(
        self,
        f: impl FnOnce(&FormBuilderRef) -> Result<(), Error>,
    ) -> Result<FormBuilderRef, Error>;
}

impl With for FormBuilderRef {
    fn with(
        self,
        child: impl Into<BuilderChild>,
        type_: Option<&str>,
        options: PhpArray,
    ) -> Result<Self, Error> {
        self.add(child.into(), type_, options)?;
        Ok(self)
    }

    fn config(self, f: impl FnOnce(&Self) -> Result<(), Error>) -> Result<Self, Error> {
        f(&self)?;
        Ok(self)
    }
}
