//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Resources\PanelMacroCallsTest.php.
//!
//! The panels are the compiled `@WebProfiler/Collector/*.html.twig`
//! ([`ViewsLoader`]), rendered with `strict_variables`. Twig's
//! deprecation of a macro call without an argument that has no default
//! value is PHP's: a compiled template of the port does not trigger it.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Resources/PanelMacroCallsTest.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig environments and extensions are Rc"
)]

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_form::extension::core::types::{form_type, text_type};
use symfony_form::extension::data_collector::proxy::ResolvedTypeFactoryDataCollectorProxy;
use symfony_form::extension::data_collector::{
    FormDataCollector, FormDataCollectorRef, FormDataExtractor, data_collector_extension,
};
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_factory_interface::FormFactoryInterface;
use symfony_form::forms::create_form_factory_builder;
use symfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use symfony_http_kernel::data_collector::LateDataCollectorInterface;
use symfony_http_kernel::profiler::ProfiledCollector;
use symfony_http_kernel::profiler::collector::collector as shared_collector;
use symfony_translation::data_collector::TranslationDataCollector;
use symfony_translation::data_collector_translator::DataCollectorTranslator;
use symfony_translation::{ArrayLoader, Translator};
use symfony_translation_contracts::TranslatorInterface;
use symfony_web_profiler_bundle::controller::profiler_controller::collector_value;
use symfony_web_profiler_bundle::twig::web_profiler_extension::WebProfilerExtension;
use symfony_web_profiler_bundle::views::{ViewsLoader, declare_constants};
use twig::{Environment, EnvironmentOptions};

use crate::mailer_panel_test::names;

/// `renderPanel($template, $collector)`.
fn render_panel(template: &str, collector: Box<dyn ProfiledCollector>) -> String {
    let twig = Environment::with_options(
        vec![Rc::new(WebProfilerExtension::new(None))],
        EnvironmentOptions {
            strict_variables: true,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap();
    declare_constants(&twig);
    twig.set_loader(Rc::new(ViewsLoader));

    let panel = twig
        .load(template.as_bytes())
        .unwrap()
        .render_block(
            &twig,
            b"panel",
            php_array!["collector" => collector_value(shared_collector(collector))],
        )
        .unwrap();
    String::from_utf8(panel).unwrap()
}

#[test]
fn testFormPanelRendersTheDetailsOfChildForms() {
    let collector = Arc::new(Mutex::new(FormDataCollector::new(Arc::new(
        FormDataExtractor::new(),
    ))));
    let shared = || Arc::clone(&collector) as FormDataCollectorRef;
    let factory = create_form_factory_builder()
        .add_extension(Arc::new(data_collector_extension(shared())))
        .set_resolved_type_factory(Arc::new(ResolvedTypeFactoryDataCollectorProxy::new(
            Arc::new(ResolvedFormTypeFactory),
            shared(),
        )))
        .get_form_factory();

    let builder = factory
        .create_named_builder("user", form_type::CLASS, Value::Null, PhpArray::new())
        .unwrap();
    builder
        .add(
            BuilderChild::from("email"),
            Some(text_type::CLASS),
            PhpArray::new(),
        )
        .unwrap();
    builder.get_form().unwrap().create_view(None).unwrap();

    let data = collector
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .serialize();
    let panel = render_panel(
        "@WebProfiler/Collector/form.html.twig",
        Box::new(FormDataCollector::from_serialized(&data)),
    );

    assert!(panel.contains("id=\"user_email-details\""));
}

#[test]
fn testTranslationPanelRendersTheDefinedFallbackAndMissingMessages() {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    for (id, message, locale) in [
        ("defined_message", "Defined", "en"),
        ("fallback_message", "Fallback", "fr"),
    ] {
        let resource = Value::Array(php_array![id => message]);
        translator
            .add_resource("array", resource, locale, None)
            .unwrap();
    }
    translator.set_fallback_locales(&["fr"]).unwrap();

    let translator = Arc::new(DataCollectorTranslator::new(Arc::new(translator)));
    for id in ["defined_message", "fallback_message", "missing_message"] {
        translator
            .trans(Some(id.as_bytes()), &PhpArray::new(), None, None)
            .unwrap();
    }

    let mut collector = TranslationDataCollector::new(translator);
    LateDataCollectorInterface::late_collect(&mut collector);

    let panel = render_panel(
        "@WebProfiler/Collector/translation.html.twig",
        Box::new(collector),
    );

    assert!(panel.contains("defined_message"));
    assert!(panel.contains("fallback_message"));
    assert!(panel.contains("missing_message"));
}

#[test]
fn testTranslationPanelTogglesTheParametersOfTheRightMessage() {
    let translator = Translator::new("en", None, None, false, PhpArray::new()).unwrap();
    translator.add_loader("array", Arc::new(ArrayLoader));
    let resource = Value::Array(php_array!["defined_message" => "Defined"]);
    translator
        .add_resource("array", resource, "en", None)
        .unwrap();

    let translator = Arc::new(DataCollectorTranslator::new(Arc::new(translator)));
    for (id, parameters) in [
        ("defined_message", php_array!["%name%" => "Jane"]),
        ("missing_message", php_array!["%count%" => 3]),
    ] {
        translator
            .trans(Some(id.as_bytes()), &parameters, None, None)
            .unwrap();
    }

    let mut collector = TranslationDataCollector::new(translator);
    LateDataCollectorInterface::late_collect(&mut collector);

    let panel = render_panel(
        "@WebProfiler/Collector/translation.html.twig",
        Box::new(collector),
    );

    let selectors = names(&panel, "data-toggle-selector=\"#", "parameters-");
    let ids = names(&panel, "id=\"", "parameters-");

    assert_eq!(2, ids.iter().collect::<HashSet<_>>().len());
    assert_eq!(ids, selectors);
}
