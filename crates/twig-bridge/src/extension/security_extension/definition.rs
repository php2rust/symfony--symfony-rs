//! The callables of `SecurityExtension`, as the Twig compiler sees them (also
//! compiled by `build.rs`).
//!
//! Upstream: symfony/twig-bridge Extension/SecurityExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `SecurityExtension::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension";

/// A function of the extension, compiled as a call to `path`.
fn function(name: &str, method: &str, path: &str, parameters: Vec<Parameter>) -> TwigCallable {
    TwigCallable::function(
        name,
        Some(&format!(
            "Symfony\\Bridge\\Twig\\Extension\\SecurityExtension::{method}"
        )),
    )
    .rust(
        &format!("::symfony_twig_bridge::extension::security_extension::{path}"),
        parameters,
    )
}

/// `getFunctions()` with a user authorization checker; the functions
/// `*_for_user` are its.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    let mut functions = vec![
        function(
            "is_granted",
            "isGranted",
            "is_granted",
            vec![
                Parameter::required("role"),
                Parameter::optional_null("object"),
                Parameter::optional_null("field"),
                Parameter::optional_null("accessDecision"),
            ],
        ),
        function(
            "access_decision",
            "getAccessDecision",
            "access_decision",
            vec![
                Parameter::required("role"),
                Parameter::optional_null("object"),
                Parameter::optional_null("field"),
            ],
        ),
        function(
            "impersonation_exit_url",
            "getImpersonateExitUrl",
            "impersonation_exit_url",
            vec![Parameter::optional_null("exitTo")],
        ),
        function(
            "impersonation_exit_path",
            "getImpersonateExitPath",
            "impersonation_exit_path",
            vec![Parameter::optional_null("exitTo")],
        ),
        function(
            "impersonation_url",
            "getImpersonateUrl",
            "impersonation_url",
            vec![
                Parameter::required("identifier"),
                Parameter::optional_null("targetUri"),
            ],
        ),
        function(
            "impersonation_path",
            "getImpersonatePath",
            "impersonation_path",
            vec![
                Parameter::required("identifier"),
                Parameter::optional_null("targetUri"),
            ],
        ),
    ];
    functions.extend(impersonation_forms());
    functions.push(function(
        "is_granted_for_user",
        "isGrantedForUser",
        "is_granted_for_user",
        vec![
            Parameter::required("user"),
            Parameter::required("attribute"),
            Parameter::optional_null("subject"),
            Parameter::optional_null("field"),
            Parameter::optional_null("accessDecision"),
        ],
    ));
    functions.push(function(
        "access_decision_for_user",
        "getAccessDecisionForUser",
        "access_decision_for_user",
        vec![
            Parameter::required("user"),
            Parameter::required("attribute"),
            Parameter::optional_null("subject"),
            Parameter::optional_null("field"),
        ],
    ));
    functions
}

/// The functions of the impersonation forms and buttons.
fn impersonation_forms() -> Vec<TwigCallable> {
    vec![
        function(
            "impersonation_form",
            "getImpersonateForm",
            "impersonation_form",
            vec![
                Parameter::required("identifier"),
                Parameter::optional_null("targetUri"),
            ],
        ),
        function(
            "impersonation_exit_form",
            "getImpersonateExitForm",
            "impersonation_exit_form",
            vec![Parameter::optional_null("targetUri")],
        ),
        function(
            "impersonation_button",
            "renderImpersonateButton",
            "impersonation_button",
            vec![
                Parameter::required("env"),
                Parameter::required("label"),
                Parameter::required("identifier"),
                Parameter::optional_null("targetUri"),
                Parameter::array_default("attr"),
                Parameter::array_default("formAttr"),
            ],
        )
        .needs_environment()
        .safe(&["html"]),
        function(
            "impersonation_exit_button",
            "renderImpersonateExitButton",
            "impersonation_exit_button",
            vec![
                Parameter::required("env"),
                Parameter::with_default("label", twig::Attr::Str(b"Exit impersonation".to_vec())),
                Parameter::optional_null("targetUri"),
                Parameter::array_default("attr"),
                Parameter::array_default("formAttr"),
            ],
        )
        .needs_environment()
        .safe(&["html"]),
    ]
}
