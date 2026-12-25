//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Twig\WebProfilerExtensionTest.php.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Twig/WebProfilerExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions and loader as Rc"
)]

use std::rc::Rc;

use php_value::{PhpArray, Value, php_array};
use rstest::rstest;
use symfony_var_dumper::cloner::abstract_cloner::ClonerInterface;
use symfony_var_dumper::cloner::var_cloner::VarCloner;
use symfony_web_profiler_bundle::twig::WebProfilerExtension;
use symfony_web_profiler_bundle::twig::web_profiler_extension::ResetSignal;
use twig::loader::CompiledArrayLoader;
use twig::runtime::Environment;

use super::support::templates::TEMPLATES;

const NEEDLE: &str = "window.Sfdump";

#[rstest]
#[case::data_set_0("Some message", php_array!["foo" => "foo", "bar" => "bar"], false, true)]
#[case::data_set_1(
    "Some message {@see some text}",
    php_array!["foo" => "foo", "bar" => "bar"],
    false,
    true
)]
#[case::data_set_2("Some message {foo}", php_array!["foo" => "foo", "bar" => "bar"], true, false)]
#[case::data_set_3("Some message {foo}", php_array!["bar" => "bar"], false, true)]
fn testDumpHeaderIsDisplayed(
    #[case] message: &str,
    #[case] context: PhpArray,
    #[case] dump1_has_header: bool,
    #[case] dump2_has_header: bool,
) {
    let twig_environment = Environment::new(Vec::new()).unwrap();
    let mut var_cloner = VarCloner::default();

    let web_profiler_extension = WebProfilerExtension::new(None);

    let dump1 = web_profiler_extension
        .dump_log(
            &twig_environment,
            message.as_bytes(),
            Some(&var_cloner.clone_var(&Value::Array(context))),
        )
        .unwrap();
    assert_eq!(dump1_has_header, dump1.to_string_lossy().contains(NEEDLE));

    let dump2 = web_profiler_extension
        .dump_data(
            &twig_environment,
            &var_cloner.clone_var(&Value::Array(PhpArray::new())),
            0,
        )
        .unwrap();
    assert_eq!(dump2_has_header, dump2.to_string_lossy().contains(NEEDLE));
}

/// How the extension is reset: its own `reset()`, or the `reset()` of the
/// service that made it.
#[rstest]
#[case::extension(false)]
#[case::service(true)]
fn testDumpHeaderIsDisplayedAfterResetFollowingATemplateError(#[case] by_service: bool) {
    let signal = ResetSignal::default();
    let extension = Rc::new(WebProfilerExtension::new(None).with_reset_signal(signal.clone()));
    let twig = Environment::new(vec![
        Rc::clone(&extension) as Rc<dyn twig::extension::Extension>
    ])
    .unwrap();
    twig.set_loader(Rc::new(CompiledArrayLoader {
        templates: TEMPLATES,
    }));
    let data = VarCloner::default().clone_var(&Value::Array(PhpArray::new()));
    let render = || {
        let context = php_array!["data" => data.to_value()];
        String::from_utf8(twig.render(b"dump", context).unwrap()).unwrap()
    };

    twig.render(b"error", PhpArray::new()).unwrap_err();
    render();
    assert!(!render().contains(NEEDLE));
    if by_service {
        signal.reset();
    } else {
        extension.reset();
    }

    assert!(render().contains(NEEDLE));
}
