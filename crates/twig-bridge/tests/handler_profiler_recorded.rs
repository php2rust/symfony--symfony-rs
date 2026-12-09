//! `UndefinedCallableHandler` and `ProfilerExtension` against real PHP
//! (`tests/data/handler_profiler.json`, `scripts/record.sh
//! twig-bridge-handler`): the handler's outcome for every name of its
//! tables and some others, with the demo's installed packages and with
//! symfony/symfony's `FullStack`; the profiles and stopwatch events of a
//! series of `enter()`/`leave()` calls.
//!
//! Upstream: symfony/twig-bridge UndefinedCallableHandler.php Extension/ProfilerExtension.php

#![expect(
    clippy::disallowed_types,
    reason = "the profiles and the stopwatch are shared handles"
)]

use std::rc::Rc;
use std::sync::Arc;

use serde_json::{Value as Json, json};
use symfony_stopwatch::Stopwatch;
use symfony_twig_bridge::extension::ProfilerExtension;
use symfony_twig_bridge::{Install, UndefinedCallableHandler};
use twig::TwigCallable;
use twig::error::Error;
use twig::extension::Extension;
use twig::profiler::Profile;

fn recorded() -> Json {
    serde_json::from_str(include_str!("data/handler_profiler.json")).expect("handler_profiler.json")
}

/// An outcome as the recorder writes it.
fn outcome(result: Result<Option<TwigCallable>, Error>, kind: &str) -> Json {
    match result {
        Ok(None) => json!(false),
        Ok(Some(callable)) => {
            let path = callable
                .rust_callable()
                .map_or_else(String::new, |r| r.path.clone());
            assert_eq!(
                path, "::symfony_twig_bridge::undefined_callable_handler::empty_string",
                "the callable returns ''"
            );
            json!([
                "callable",
                format!("Twig\\Twig{kind}"),
                String::from_utf8_lossy(callable.name()),
                ""
            ])
        }
        Err(error) => json!([
            "throws",
            error.class(),
            String::from_utf8_lossy(error.raw_message())
        ]),
    }
}

#[test]
fn undefined_callables_match_php() {
    let data = recorded();
    let packages: Vec<&str> = data["installed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    let composer = Install::with_packages(packages);
    let full_stack = Install {
        full_stack: true,
        ..composer.clone()
    };

    for (case, install) in [("composer", &composer), ("full_stack", &full_stack)] {
        for entry in data["handler"][case]["filter"].as_array().unwrap() {
            let name = entry[0].as_str().unwrap();
            let actual = outcome(
                UndefinedCallableHandler::on_undefined_filter(name.as_bytes(), install),
                "Filter",
            );
            assert_eq!(actual, entry[1], "{case}: filter {name}");
        }
        for entry in data["handler"][case]["function"].as_array().unwrap() {
            let name = entry[0].as_str().unwrap();
            let actual = outcome(
                UndefinedCallableHandler::on_undefined_function(name.as_bytes(), install),
                "Function",
            );
            assert_eq!(actual, entry[1], "{case}: function {name}");
        }
    }
}

fn tree(profile: &Profile) -> Json {
    Json::Array(
        profile
            .profiles()
            .iter()
            .map(|p| {
                json!([
                    String::from_utf8_lossy(p.template()),
                    String::from_utf8_lossy(p.kind()),
                    String::from_utf8_lossy(p.name()),
                    tree(p)
                ])
            })
            .collect(),
    )
}

#[test]
fn profiler_extension_matches_php() {
    let data = recorded();
    for (case, with_stopwatch) in [("stopwatch", true), ("no_stopwatch", false)] {
        let stopwatch = with_stopwatch.then(|| Arc::new(Stopwatch::new(false)));
        let root = Rc::new(Profile::root());
        let extension = ProfilerExtension::new(Rc::clone(&root), stopwatch.clone());
        let hooks = extension.profiler().expect("the profiler hooks");

        let profile =
            |template: &str, kind: &str, name: &str| Rc::new(Profile::new(template, kind, name));
        let index = profile("index.html.twig", Profile::TEMPLATE, "index.html.twig");
        hooks.enter(&index);
        let block = profile("index.html.twig", Profile::BLOCK, "body");
        hooks.enter(&block);
        let included = profile("_post.html.twig", Profile::TEMPLATE, "_post.html.twig");
        hooks.enter(&included);
        hooks.leave(&included);
        let label = profile("_post.html.twig", Profile::MACRO, "label");
        hooks.enter(&label);
        hooks.leave(&label);
        hooks.leave(&block);
        let again = profile("_post.html.twig", Profile::TEMPLATE, "_post.html.twig");
        hooks.enter(&again);
        hooks.leave(&again);
        hooks.leave(&index);

        let events: Vec<Json> = stopwatch.map_or_else(Vec::new, |stopwatch| {
            stopwatch
                .get_section_events("__root__")
                .into_iter()
                .map(|(name, event)| {
                    json!([
                        name,
                        event.get_category(),
                        event.get_periods().len(),
                        event.is_started()
                    ])
                })
                .collect()
        });

        let expected = &data["profiler"][case];
        assert_eq!(tree(&root), expected["tree"], "{case}");
        assert_eq!(
            root.end_time() > 0.0,
            expected["root_left"].as_bool().unwrap(),
            "{case}"
        );
        assert_eq!(Json::Array(events), expected["events"], "{case}");
        assert_eq!(extension.name(), ProfilerExtension::CLASS);
    }
}
