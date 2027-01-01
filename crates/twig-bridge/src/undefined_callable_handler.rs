//! Port of Symfony\Bridge\Twig\UndefinedCallableHandler.php: the
//! undefined filter and function callbacks that name the Symfony package
//! a filter or function comes from.
//!
//! PHP asks the install two things: whether `Symfony\Bundle\FullStack`
//! exists (symfony/symfony is installed) and which packages Composer
//! installed (`InstalledVersions::isInstalled()`). Here the caller says
//! ([`Install`]); a converted application's build knows its lock file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge UndefinedCallableHandler.php

use std::collections::BTreeSet;

use php2rs_compatibility_tools::value::{PhpString, Value};
use twig::TwigCallable;
use twig::error::Error;
use twig::interpreter::functions;
use twig::runtime::{Call, R};

/// `FILTER_COMPONENTS`.
const FILTER_COMPONENTS: &[(&str, &str)] = &[
    ("emojify", "emoji"),
    ("humanize", "form"),
    ("form_encode_currency", "form"),
    ("normalize", "serializer"),
    ("serialize", "serializer"),
    ("trans", "translation"),
    ("trans_html", "translation"),
    ("sanitize_html", "html-sanitizer"),
    ("yaml_encode", "yaml"),
    ("yaml_dump", "yaml"),
];

/// `FUNCTION_COMPONENTS`.
const FUNCTION_COMPONENTS: &[(&str, &str)] = &[
    ("asset", "asset"),
    ("asset_version", "asset"),
    ("importmap", "asset-mapper"),
    ("dump", "debug-bundle"),
    ("encore_entry_link_tags", "webpack-encore-bundle"),
    ("encore_entry_script_tags", "webpack-encore-bundle"),
    ("expression", "expression-language"),
    ("form_widget", "form"),
    ("form_errors", "form"),
    ("form_label", "form"),
    ("form_help", "form"),
    ("form_row", "form"),
    ("form_rest", "form"),
    ("form", "form"),
    ("form_start", "form"),
    ("form_end", "form"),
    ("csrf_token", "form"),
    ("form_parent", "form"),
    ("field_name", "form"),
    ("field_value", "form"),
    ("field_label", "form"),
    ("field_help", "form"),
    ("field_errors", "form"),
    ("field_choices", "form"),
    ("logout_url", "security-http"),
    ("logout_path", "security-http"),
    ("is_granted", "security-core"),
    ("is_granted_for_user", "security-core"),
    ("impersonation_path", "security-http"),
    ("impersonation_url", "security-http"),
    ("impersonation_exit_path", "security-http"),
    ("impersonation_exit_url", "security-http"),
    ("t", "translation"),
    ("link", "web-link"),
    ("preload", "web-link"),
    ("dns_prefetch", "web-link"),
    ("preconnect", "web-link"),
    ("prefetch", "web-link"),
    ("prerender", "web-link"),
    ("workflow_can", "workflow"),
    ("workflow_transitions", "workflow"),
    ("workflow_transition", "workflow"),
    ("workflow_has_marked_place", "workflow"),
    ("workflow_marked_places", "workflow"),
    ("workflow_metadata", "workflow"),
    ("workflow_transition_blockers", "workflow"),
];

/// `FULL_STACK_ENABLE`.
const FULL_STACK_ENABLE: &[(&str, &str)] = &[
    ("html-sanitizer", "enable \"html_sanitizer\""),
    ("form", "enable \"framework.form\""),
    ("security-core", "add the \"SecurityBundle\""),
    ("security-http", "add the \"SecurityBundle\""),
    ("web-link", "enable \"framework.web_link\""),
    ("workflow", "enable \"workflow\""),
];

fn lookup(table: &[(&str, &'static str)], name: &[u8]) -> Option<&'static str> {
    table
        .iter()
        .find(|(key, _)| key.as_bytes() == name)
        .map(|&(_, value)| value)
}

/// What the handler asks of the install.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Install {
    /// `class_exists(FullStack::class)`: symfony/symfony is installed.
    pub full_stack: bool,
    /// The Composer packages installed (`InstalledVersions::isInstalled()`).
    pub packages: BTreeSet<String>,
}

impl Install {
    /// An install with these packages, without symfony/symfony.
    #[must_use]
    pub fn with_packages<'a>(packages: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            full_stack: false,
            packages: packages.into_iter().map(str::to_owned).collect(),
        }
    }

    fn is_installed(&self, package: &str) -> bool {
        self.packages.contains(package)
    }
}

/// `UndefinedCallableHandler`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UndefinedCallableHandler;

/// The path of [`empty_string`] in compiled templates.
const EMPTY_STRING: &str = "::symfony_twig_bridge::undefined_callable_handler::empty_string";

impl UndefinedCallableHandler {
    /// `Symfony\Bridge\Twig\UndefinedCallableHandler`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\UndefinedCallableHandler";

    /// `onUndefinedFilter($name)`: `None` (PHP's `false`) for a filter of
    /// no known package, else the `SyntaxError` naming the package.
    pub fn on_undefined_filter(
        name: &[u8],
        install: &Install,
    ) -> Result<Option<TwigCallable>, Error> {
        let Some(component) = lookup(FILTER_COMPONENTS, name) else {
            return Ok(None);
        };

        Err(Error::syntax(
            on_undefined(name, "filter", component, install),
            -1,
            None,
        ))
    }

    /// `onUndefinedFunction($name)`: `None` (PHP's `false`) for a function
    /// of no known package; webpack-encore-bundle's functions give `''`;
    /// else the `SyntaxError` naming the package.
    pub fn on_undefined_function(
        name: &[u8],
        install: &Install,
    ) -> Result<Option<TwigCallable>, Error> {
        let Some(component) = lookup(FUNCTION_COMPONENTS, name) else {
            return Ok(None);
        };

        if component == "webpack-encore-bundle" {
            // No extension declares the function, so the list of the build
            // does not have it.
            functions::add(&[(EMPTY_STRING, empty_string)]);
            return Ok(Some(
                TwigCallable::function(name, None).rust(EMPTY_STRING, Vec::new()),
            ));
        }

        Err(Error::syntax(
            on_undefined(name, "function", component, install),
            -1,
            None,
        ))
    }
}

/// `onUndefined($name, $type, $component)`.
fn on_undefined(name: &[u8], kind: &str, component: &str, install: &Install) -> Vec<u8> {
    if install.full_stack
        && let Some(enable) = lookup(FULL_STACK_ENABLE, component.as_bytes())
    {
        let mut message = format!("Did you forget to {enable}? Unknown {kind} \"").into_bytes();
        message.extend_from_slice(name);
        message.extend_from_slice(b"\".");
        return message;
    }

    let mut missing_package = format!("symfony/{component}");

    if install.is_installed(&missing_package) {
        "symfony/twig-bundle".clone_into(&mut missing_package);
    }

    let mut message =
        format!("Did you forget to run \"composer require {missing_package}\"? Unknown {kind} \"")
            .into_bytes();
    message.extend_from_slice(name);
    message.extend_from_slice(b"\".");
    message
}

/// `static fn () => ''`: webpack-encore-bundle's functions when the bundle
/// is not installed. The signature is the one compiled templates call.
#[expect(
    clippy::unnecessary_wraps,
    reason = "every Rust callable of a compiled template returns R"
)]
pub fn empty_string(_call: &Call<'_>, _arguments: Vec<Value>) -> R {
    Ok(Value::String(PhpString::from("")))
}
