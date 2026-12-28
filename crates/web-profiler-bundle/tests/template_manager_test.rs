//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Profiler\TemplateManagerTest.php.
//!
//! The stubbed `Profiler` and Twig loader are the [`ProfilerCollectors`]
//! and [`TemplateExists`] stubs below.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Profiler/TemplateManagerTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, php_array};
use rstest::{fixture, rstest};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::data_collector::DataCollectorInterface;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::collector::collector;
use symfony_http_kernel::profiler::{Profile, ProfiledCollector};
use symfony_web_profiler_bundle::profiler::TemplateManager;
use symfony_web_profiler_bundle::profiler::template_manager::{ProfilerCollectors, TemplateExists};

/// `$this->createStub(Profiler::class)`: `has()` answers with the
/// callback the test sets, else `false` (a stub's default for `bool`).
struct ProfilerStub {
    has: Option<fn(&str) -> bool>,
}

impl ProfilerCollectors for ProfilerStub {
    fn has(&self, name: &str) -> bool {
        self.has.is_some_and(|has| has(name))
    }
}

/// The stubbed loader: `exists()` returns `true`.
struct LoaderStub;

impl TemplateExists for LoaderStub {
    fn exists(&self, _name: &str) -> Result<bool, twig::Error> {
        Ok(true)
    }
}

/// `class DummyCollector extends DataCollector`.
#[derive(Clone)]
struct DummyCollector {
    name: String,
}

impl DataCollectorInterface for DummyCollector {
    fn collect(&mut self, _: &Request, _: &Response, _: Option<&Throwable>) {}

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn reset(&mut self) {}
}

impl ProfiledCollector for DummyCollector {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\WebProfilerBundle\\Tests\\Profiler\\DummyCollector"
    }

    fn serialize(&self) -> PhpArray {
        PhpArray::new()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn dummy_collector(name: &str) -> Box<dyn ProfiledCollector> {
    Box::new(DummyCollector {
        name: name.to_owned(),
    })
}

/// `profilerHasCallback($panel)`.
fn profiler_has_callback(panel: &str) -> bool {
    matches!(panel, "foo" | "bar")
}

/// `setUp()`: the manager over the stubbed profiler and environment.
fn template_manager(has: Option<fn(&str) -> bool>) -> TemplateManager {
    let templates = php_array![
        "data_collector.foo" => php_array!["foo", "@Foo/Collector/foo.html.twig"],
        "data_collector.bar" => php_array!["bar", "@Foo/Collector/bar.html.twig"],
        "data_collector.baz" => php_array!["baz", "@Foo/Collector/baz.html.twig"],
    ];
    TemplateManager::new(
        Arc::new(ProfilerStub { has }),
        Arc::new(LoaderStub),
        templates,
    )
}

#[fixture]
fn token() -> &'static str {
    "token"
}

#[rstest]
fn testGetNameOfInvalidTemplate(token: &str) {
    let error = template_manager(None)
        .get_name(&Profile::new(token), "notexistingpanel")
        .unwrap_err();

    assert_eq!(
        "Panel \"notexistingpanel\" is not registered in profiler or is not present in viewed profile.",
        error.to_string()
    );
    assert!(
        error
            .downcast_ref::<symfony_http_kernel::exception::HttpException>()
            .is_some_and(|e| e.class() == symfony_http_kernel::exception::HttpClass::NotFound)
    );
}

#[rstest]
fn testGetNameValidTemplate(token: &str) {
    let template_manager = template_manager(Some(profiler_has_callback));

    let profile = Profile::new(token);
    profile.add_collector(collector(dummy_collector("foo")));
    profile.add_collector(collector(dummy_collector("bar")));

    assert_eq!(
        PhpString::from("@Foo/Collector/foo.html.twig"),
        template_manager.get_name(&profile, "foo").unwrap()
    );
}
