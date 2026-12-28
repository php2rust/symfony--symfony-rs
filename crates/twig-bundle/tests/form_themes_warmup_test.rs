//! Port of Symfony\Bundle\TwigBundle\Tests\Functional\FormThemesWarmupTest.php,
//! on the kernel of `functional.rs`, with what PHP gave
//! (`data/functional.json`).
//!
//! Upstream looks for the PHP files of the compiled templates. Here
//! templates are compiled when the program is built, so the form themes
//! that the warm-up compiles are those that its iterator lists, and a theme
//! picked at run time is known to work when the form is rendered with it.
//!
//! Upstream: symfony/twig-bundle Tests/Functional/FormThemesWarmupTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_twig_bundle::TemplateIterator;
use symfony_dependency_injection::kernel::KernelInterface as _;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::extension::core::types::text_type;
use symfony_form::form_view::view_object;
use symfony_http_kernel::kernel::AppKernel;

use crate::functional::{DATA, Test, TestKernel, call, service, with_kernel};

/// `warmUp()`: the booted kernel, warmed up.
fn warm_up(kernel: &Arc<AppKernel<TestKernel>>) {
    kernel.boot().expect("boot");
    let warmer = service(kernel, "test.twig.template_cache_warmer");
    let cache_dir = kernel.get_cache_dir();
    let build_dir = kernel.get_build_dir();
    call(
        &warmer,
        "warmUp",
        &[Value::from(cache_dir), Value::from(build_dir)],
    )
    .expect("warmUp");
}

/// `getCompiledFormThemes()`: the form themes that the warm-up compiles.
fn compiled_form_themes(kernel: &Arc<AppKernel<TestKernel>>) -> Vec<String> {
    let known: Vec<String> = symfony_twig_bridge::form::templates::templates()
        .iter()
        .map(|(name, ..)| String::from_utf8_lossy(name).into_owned())
        .collect();
    let iterator = service(kernel, "test.twig.template_iterator");
    let iterator = iterator
        .as_object()
        .and_then(|iterator| iterator.downcast_ref::<TemplateIterator>())
        .expect("a TemplateIterator");
    let mut themes: Vec<String> = iterator
        .get_iterator()
        .expect("getIterator")
        .into_iter()
        .filter(|name| known.contains(name))
        .collect();
    themes.sort();
    themes.dedup();
    themes
}

#[test]
fn testWarmUpCompilesReachableFormThemes() {
    with_kernel(Test::FormThemesWarmup, "form-themes", |kernel| {
        warm_up(kernel);

        let themes = compiled_form_themes(kernel);
        assert_eq!(
            [
                "bootstrap_5_horizontal_layout.html.twig",
                "bootstrap_5_layout.html.twig",
                "bootstrap_base_layout.html.twig",
                "form_div_layout.html.twig",
                "form_table_layout.html.twig",
                "tailwind_2_layout.html.twig",
            ]
            .as_slice(),
            themes
        );
        assert_eq!(
            DATA["tests"]["FormThemesWarmupTest"]["warmed"],
            serde_json::json!(themes)
        );
    });
}

#[test]
fn testFormThemePickedAtRuntimeIsCompiledOnFirstUse() {
    const THEME: &str = "bootstrap_4_layout.html.twig";
    with_kernel(Test::FormThemesWarmup, "form-theme-runtime", |kernel| {
        warm_up(kernel);
        let twig = service(kernel, "test.twig");

        assert!(
            !compiled_form_themes(kernel)
                .iter()
                .any(|name| name == THEME)
        );

        let factory = service(kernel, "test.form.factory");
        let form = form_factory_of(&factory)
            .expect("a form factory")
            .create_named("name", text_type::CLASS, Value::Null, PhpArray::new())
            .expect("createNamed");
        let view = form.create_view(None).expect("createView");
        let html = call(
            &twig,
            "render",
            &[
                Value::from("dynamic.html.twig"),
                Value::Array(php_array!["form" => view_object(&view), "theme" => THEME]),
            ],
        )
        .expect("render");
        let html = html.to_php_string().expect("a string");
        let html = html.to_string_lossy();

        assert!(html.contains("class=\"form-control\""), "{html}");
        assert_eq!(DATA["tests"]["FormThemesWarmupTest"]["html"], html.as_ref());
    });
}
