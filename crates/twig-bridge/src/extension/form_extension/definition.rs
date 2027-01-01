//! The compile-time part of Symfony\Bridge\Twig\Extension\FormExtension:
//! its functions, filters, tests and `form_theme` tag as the Twig
//! compiler sees them, with the nodes they make
//! (`SearchAndRenderBlockNode`, `RenderBlockNode`, `FormThemeNode`).
//!
//! This file uses only `twig`, so the build script that compiles the
//! form themes (`build.rs`) uses it too: a template is compiled with the
//! same definitions the program runs with. Compiled templates call the
//! runtime functions of [`super`] (`::symfony_twig_bridge::extension::form_extension::`).
//!
//! `SearchAndRenderBlockNode` changes the arguments of `form_label()` at
//! compile time; here a parser callable makes that change, and the node
//! stays a function call whose Rust function gets the block name suffix,
//! the variables, the variables merged at run time, and the label
//! expression (see [`search_and_render_block_node`]). A function call
//! keeps the function's `is_safe` option, as PHP's node class (a
//! `FunctionExpression`) does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/FormExtension.php Node/SearchAndRenderBlockNode.php Node/RenderBlockNode.php Node/FormThemeNode.php TokenParser/FormThemeTokenParser.php

#![expect(
    clippy::disallowed_types,
    reason = "twig shares token parsers and callables (Rc)"
)]

use std::rc::Rc;

use twig::compiler::Compiler;
use twig::node::expression;
use twig::node::statement::extension_node;
use twig::parser::Parser;
use twig::token::{Token, TokenType};
use twig::token_parser::{TokenParser, line_of};
use twig::util::callable_arguments::Parameter;
use twig::{Attr, Error, Key, Node, NodeClass, TwigCallable};

/// `FormExtension::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\FormExtension";

/// The path of the runtime functions in compiled templates.
const RUNTIME: &str = "::symfony_twig_bridge::extension::form_extension::";

/// `FormThemeNode::class`.
const FORM_THEME_NODE: &str = "Symfony\\Bridge\\Twig\\Node\\FormThemeNode";

fn runtime(name: &str) -> String {
    format!("{RUNTIME}{name}")
}

/// The function that a `SearchAndRenderBlockNode` calls: the view, the
/// block name suffix, the variables, the variables added at run time,
/// the label expression and whether there is one.
fn search_and_render_block_function(name: &str) -> Rc<TwigCallable> {
    Rc::new(
        TwigCallable::function(name, None)
            .rust(
                &runtime("search_and_render_block"),
                vec![
                    Parameter::optional_null("view"),
                    Parameter::optional_null("suffix"),
                    Parameter::optional_null("variables"),
                    Parameter::optional_null("runtime_variables"),
                    Parameter::optional_null("label"),
                    Parameter::optional_null("label_is_expression"),
                ],
            )
            .safe(&["html"]),
    )
}

/// A `RenderBlockNode` function: `renderBlock($view, $name, $variables)`.
fn render_block_function(name: &str, path: &str) -> TwigCallable {
    TwigCallable::function(name, None)
        .rust(
            &runtime(path),
            vec![
                Parameter::optional_null("view"),
                Parameter::optional_null("variables"),
            ],
        )
        .safe(&["html"])
}

/// A function of a view (`field_name()`, `form_parent()`...).
fn view_function(name: &str, callable: &str, path: &str) -> TwigCallable {
    TwigCallable::function(name, Some(callable))
        .rust(&runtime(path), vec![Parameter::required("view")])
}

/// `SearchAndRenderBlockNode::compile()` at parse time: the arguments of
/// the function call it compiles to.
///
#[must_use]
pub fn search_and_render_block_node(name: &str, arguments: &Node, line: i64) -> Node {
    // preg_match('/_([^_]+)$/', $name)
    let block_name_suffix = name.rsplit('_').next().unwrap_or_default().to_owned();
    let null = || expression::constant(Attr::Null, line);

    let view = arguments.node(Key::Int(0));
    let mut variables_node = None;
    let mut runtime_variables = None;
    let mut label_node = None;
    let mut label_is_expression = false;

    if view.is_some()
        && let Some(argument) = arguments.node(Key::Int(1))
    {
        if block_name_suffix == "label" {
            // The "label" function expects the label in the second and
            // the variables in the third argument
            let label = argument;
            let mut variables = arguments.node(Key::Int(2));
            let lineno = label.line();

            if label.is(NodeClass::ConstantExpression) {
                // If the label argument is given as a constant, we can either
                // strip it away if it is empty, or integrate it into the array
                // of variables at compile time.
                let value = label.attr("value").unwrap_or(Attr::Null);
                let empty = match &value {
                    Attr::Null | Attr::Bool(false) => true,
                    other => other.to_php_string().is_some_and(|s| s.is_empty()),
                };

                // Only insert the label into the array if it is not empty
                if !empty {
                    let original_variables = variables;
                    let array = expression::array(Vec::new(), lineno);
                    let label_key = expression::constant(Attr::str("label"), lineno);

                    if let Some(original) = original_variables {
                        if original.is(NodeClass::ArrayExpression) {
                            for (key, value) in original.key_value_pairs() {
                                // Don't copy the original label attribute over if it exists
                                if label_key.repr() != key.repr() {
                                    array.add_element(value, Some(key));
                                }
                            }
                        } else {
                            // Variables that are not a hash literal are merged at runtime, with the label argument taking precedence
                            runtime_variables = Some(original);
                        }
                    }

                    // Insert the label argument into the array
                    array.add_element(label, Some(label_key));
                    variables = Some(array);
                }
            } else {
                // The label argument is not a constant, but some kind of
                // expression. This expression needs to be evaluated at runtime.
                // Depending on the result (whether it is null or not), the
                // label in the arguments should take precedence over the label
                // in the attributes or not.
                label_is_expression = true;
                label_node = Some(label);
            }
            variables_node = variables;
        } else {
            // All other functions than "label" expect the variables
            // in the second argument
            variables_node = Some(argument);
        }
    }

    let has_view = view.is_some();
    let mut call_arguments = vec![
        (Key::Int(0), view.unwrap_or_else(null)),
        (
            Key::Int(1),
            expression::constant(Attr::str(block_name_suffix), line),
        ),
    ];
    if has_view {
        call_arguments.extend([
            (Key::Int(2), variables_node.unwrap_or_else(null)),
            (Key::Int(3), runtime_variables.unwrap_or_else(null)),
            (Key::Int(4), label_node.unwrap_or_else(null)),
            (
                Key::Int(5),
                expression::constant(Attr::Bool(label_is_expression), line),
            ),
        ]);
    }
    expression::function(
        NodeClass::FunctionExpression,
        search_and_render_block_function(name),
        Node::nodes(call_arguments, line),
        line,
    )
}

macro_rules! search_and_render_block {
    ($($name:ident),*) => {
        $(
            /// The parser callable of the function of the same name.
            fn $name(_parser: &mut Parser<'_>, _node: &Node, arguments: &Node, line: i64) -> Result<Node, Error> {
                Ok(search_and_render_block_node(stringify!($name), arguments, line))
            }
        )*
    };
}

search_and_render_block!(
    form_widget,
    form_errors,
    form_label,
    form_help,
    form_row,
    form_rest
);

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    let searched: [(&str, twig::callable::ParserCallable); 6] = [
        ("form_widget", form_widget),
        ("form_errors", form_errors),
        ("form_label", form_label),
        ("form_help", form_help),
        ("form_row", form_row),
        ("form_rest", form_rest),
    ];
    let mut functions: Vec<TwigCallable> = searched
        .into_iter()
        .map(|(name, parser)| {
            // The Rust function is that of the node which the parser makes,
            // for the list of `compile_functions()`.
            TwigCallable::clone(&search_and_render_block_function(name)).parser_callable(parser)
        })
        .collect();
    functions.extend([
        render_block_function("form", "render_block_form"),
        render_block_function("form_start", "render_block_form_start"),
        render_block_function("form_end", "render_block_form_end"),
        TwigCallable::function(
            "csrf_token",
            Some("Symfony\\Component\\Form\\FormRenderer::renderCsrfToken"),
        )
        .rust(&runtime("csrf_token"), vec![Parameter::required("tokenId")]),
        view_function(
            "form_parent",
            "Symfony\\Bridge\\Twig\\Extension\\twig_get_form_parent",
            "form_parent",
        ),
        view_function("field_name", "getFieldName", "field_name"),
        view_function("field_id", "getFieldId", "field_id"),
        view_function("field_value", "getFieldValue", "field_value"),
        view_function("field_label", "getFieldLabel", "field_label"),
        view_function("field_help", "getFieldHelp", "field_help"),
        view_function("field_errors", "getFieldErrors", "field_errors"),
        view_function("field_choices", "getFieldChoices", "field_choices"),
        view_function(
            "form_flow_total_steps",
            "getFormFlowTotalSteps",
            "form_flow_total_steps",
        ),
        view_function("form_flow_steps", "getFormFlowSteps", "form_flow_steps"),
        view_function(
            "form_flow_step_index",
            "getFormFlowStepIndex",
            "form_flow_step_index",
        ),
        view_function(
            "form_flow_current_step",
            "getFormFlowCurrentStep",
            "form_flow_current_step",
        ),
        view_function(
            "form_flow_next_step",
            "getFormFlowNextStep",
            "form_flow_next_step",
        ),
        view_function(
            "form_flow_previous_step",
            "getFormFlowPreviousStep",
            "form_flow_previous_step",
        ),
        view_function(
            "form_flow_first_step",
            "getFormFlowFirstStep",
            "form_flow_first_step",
        ),
        view_function(
            "form_flow_last_step",
            "getFormFlowLastStep",
            "form_flow_last_step",
        ),
        view_function(
            "form_flow_is_first_step",
            "isFormFlowFirstStep",
            "form_flow_is_first_step",
        ),
        view_function(
            "form_flow_is_last_step",
            "isFormFlowLastStep",
            "form_flow_is_last_step",
        ),
        view_function(
            "form_flow_can_move_next",
            "canFormFlowMoveNext",
            "form_flow_can_move_next",
        ),
        view_function(
            "form_flow_can_move_back",
            "canFormFlowMoveBack",
            "form_flow_can_move_back",
        ),
    ]);
    functions
}

/// `getFilters()`.
#[must_use]
pub fn filters() -> Vec<TwigCallable> {
    vec![
        TwigCallable::filter(
            "humanize",
            Some("Symfony\\Component\\Form\\FormRenderer::humanize"),
        )
        .rust(&runtime("humanize"), vec![Parameter::required("text")]),
        TwigCallable::filter(
            "form_encode_currency",
            Some("Symfony\\Component\\Form\\FormRenderer::encodeCurrency"),
        )
        .rust(
            &runtime("form_encode_currency"),
            vec![
                Parameter::required("text"),
                Parameter::with_default("widget", Attr::str("")),
            ],
        )
        .safe(&["html"]),
    ]
}

/// `getTests()`.
#[must_use]
pub fn tests() -> Vec<TwigCallable> {
    vec![
        TwigCallable::test(
            "selectedchoice",
            Some("Symfony\\Bridge\\Twig\\Extension\\twig_is_selected_choice"),
        )
        .rust(
            &runtime("is_selected_choice"),
            vec![
                Parameter::required("choice"),
                Parameter::required("selectedValue"),
            ],
        ),
        TwigCallable::test(
            "rootform",
            Some("Symfony\\Bridge\\Twig\\Extension\\twig_is_root_form"),
        )
        .rust(
            &runtime("is_root_form"),
            vec![Parameter::required("formView")],
        ),
    ]
}

/// `getTokenParsers()`.
#[must_use]
pub fn token_parsers() -> Vec<Rc<dyn TokenParser>> {
    vec![Rc::new(FormThemeTokenParser)]
}

/// `FormThemeTokenParser`: `{% form_theme form "SomeBundle::widgets.twig" %}`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FormThemeTokenParser;

impl TokenParser for FormThemeTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let lineno = line_of(token);

        let form = parser.parse_expression(0)?;
        let mut only = false;

        let resources = if parser.stream().test_value(TokenType::Name, b"with") {
            parser.stream_mut().next()?;
            let resources = parser.parse_expression(0)?;

            if parser
                .stream_mut()
                .next_if_value(TokenType::Name, b"only")?
                .is_some()
            {
                only = true;
            }
            resources
        } else {
            let resources = expression::array(Vec::new(), line_of(parser.stream().current()));
            loop {
                resources.add_element(parser.parse_expression(0)?, None);
                if parser.stream().test(TokenType::BlockEnd) {
                    break;
                }
            }
            resources
        };

        parser.stream_mut().expect(TokenType::BlockEnd)?;

        Ok(form_theme_node(form, resources, lineno, only))
    }

    fn tag(&self) -> &'static str {
        "form_theme"
    }
}

/// `new FormThemeNode($form, $resources, $lineno, $only)`.
#[must_use]
pub fn form_theme_node(form: Node, resources: Node, lineno: i64, only: bool) -> Node {
    extension_node(
        CLASS,
        FORM_THEME_NODE,
        vec![("form", form), ("resources", resources)],
        vec![("only", Attr::Bool(only))],
        lineno,
    )
}

/// `compile()` of the extension's statement nodes: `FormThemeNode`.
///
/// # Errors
///
/// A `LogicException` for a node of another class, and what compiling
/// the children gives.
pub fn compile_statement(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    check_class(node)?;
    compiler.add_debug_info(node);
    let form = compiler.expr(&node.get_node("form")?)?;
    let resources = compiler.expr(&node.get_node("resources")?)?;
    let use_default_themes = !node.attr_true("only");
    compiler.write_line(&format!(
        "{}(env, &{form}, {resources}, {use_default_themes})?;",
        runtime("set_theme")
    ));
    Ok(())
}

/// A `LogicException` for a node that is not this extension's statement.
///
/// # Errors
///
/// That exception.
pub(super) fn check_class(node: &Node) -> Result<(), Error> {
    if node.attr_bytes("class").as_deref() == Some(FORM_THEME_NODE.as_bytes()) {
        Ok(())
    } else {
        Err(Error::logic(format!(
            "The extension \"{CLASS}\" does not compile this node."
        )))
    }
}
