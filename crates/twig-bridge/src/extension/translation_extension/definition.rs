//! Port of the compile-time part of
//! Symfony\Bridge\Twig\Extension\TranslationExtension.php: its `trans`
//! filter, `t()` function, `trans` and `trans_default_domain` tags, the
//! nodes they make (`TransNode`, `TransDefaultDomainNode`) and its node
//! visitors (`TranslationNodeVisitor`,
//! `TranslationDefaultDomainNodeVisitor` and its `Scope`), as the Twig
//! compiler sees them.
//!
//! This file uses only `twig` (and `twox-hash`), so the build script that
//! compiles the form themes and the tests' templates (`build.rs`) uses it
//! too: a template is compiled with the same definitions the program runs
//! with.
//!
//! A `TransNode` compiles to a call of
//! `::symfony_twig_bridge::extension::translation_extension::trans_node()`
//! with the message, the parameters (upstream's `array_merge()` of the
//! defaults and the `with` expression is done there), the domain, the
//! locale and the count; it writes what `trans()` returns.
//!
//! `TranslationNodeVisitor` reads a domain given as `constant('NAME')`
//! when the environment knows the constant (`constant()`'s constants:
//! PHP's built-in ones and the core options' `constants`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/TranslationExtension.php Node/TransNode.php Node/TransDefaultDomainNode.php TokenParser/TransTokenParser.php TokenParser/TransDefaultDomainTokenParser.php NodeVisitor/TranslationNodeVisitor.php NodeVisitor/TranslationDefaultDomainNodeVisitor.php NodeVisitor/Scope.php

#![expect(
    clippy::disallowed_types,
    reason = "twig shares token parsers, nodes and callables (Rc); a Scope has a parent, as PHP's"
)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use twig::compiler::Compiler;
use twig::node::expression::{self, constant, context_variable};
use twig::node::statement::{extension_node, set};
use twig::node_visitor::NodeVisitor;
use twig::parser::{EndTest, Parser};
use twig::runtime::core::php_constant;
use twig::token::{Token, TokenType};
use twig::token_parser::{TokenParser, line_of};
use twig::util::callable_arguments::Parameter;
use twig::{Attr, Environment, Error, Key, Node, NodeClass, TwigCallable};

/// `TranslationExtension::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension";

/// The callable of the `trans` filter.
pub const TRANS: &str = "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension::trans";

/// The callable of the `t()` function.
pub const CREATE_TRANSLATABLE: &str =
    "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension::createTranslatable";

/// `TransNode::class`.
pub const TRANS_NODE: &str = "Symfony\\Bridge\\Twig\\Node\\TransNode";

/// `TransDefaultDomainNode::class`.
pub const TRANS_DEFAULT_DOMAIN_NODE: &str = "Symfony\\Bridge\\Twig\\Node\\TransDefaultDomainNode";

/// The path of the runtime functions in compiled templates.
const RUNTIME: &str = "::symfony_twig_bridge::extension::translation_extension::";

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![TwigCallable::function("t", Some(CREATE_TRANSLATABLE)).rust(
        "::symfony_twig_bridge::extension::translation_extension::t",
        vec![
            Parameter::required("message"),
            Parameter::array_default("parameters"),
            Parameter::optional_null("domain"),
        ],
    )]
}

/// `getFilters()`.
#[must_use]
pub fn filters() -> Vec<TwigCallable> {
    vec![TwigCallable::filter("trans", Some(TRANS)).rust(
        "::symfony_twig_bridge::extension::translation_extension::trans",
        vec![
            Parameter::required("message"),
            Parameter::array_default("arguments"),
            Parameter::optional_null("domain"),
            Parameter::optional_null("locale"),
            Parameter::optional_null("count"),
        ],
    )]
}

/// `getTokenParsers()`.
#[must_use]
pub fn token_parsers() -> Vec<Rc<dyn TokenParser>> {
    vec![
        // {% trans %}Symfony is great!{% endtrans %}
        Rc::new(TransTokenParser),
        // {% trans_default_domain "foobar" %}
        Rc::new(TransDefaultDomainTokenParser),
    ]
}

/// `getNodeVisitors()`: the extension's `TranslationNodeVisitor` (shared
/// with the extractor) and a new `TranslationDefaultDomainNodeVisitor`.
#[must_use]
pub fn node_visitors(
    translation_node_visitor: &TranslationNodeVisitor,
) -> Vec<Box<dyn NodeVisitor>> {
    vec![
        Box::new(translation_node_visitor.clone()),
        Box::new(TranslationDefaultDomainNodeVisitor::new()),
    ]
}

/// Whether `node` is an extension node of the PHP class `class`.
fn is_class(node: &Node, class: &str) -> bool {
    node.is(NodeClass::ExtensionNode)
        && node.attr_bytes("class").as_deref() == Some(class.as_bytes())
}

/// The name of the filter of a `FilterExpression`: its `twig_callable`'s
/// name, else its `filter` node's value.
fn filter_name(node: &Node) -> Option<Vec<u8>> {
    match node.attr("twig_callable") {
        Some(Attr::Callable(callable)) => Some(callable.name().to_vec()),
        _ => node.node("filter")?.attr("value")?.to_php_string(),
    }
}

/// `$node instanceof FilterExpression && 'trans' === <its name>`.
fn is_trans_filter(node: &Node) -> bool {
    node.is(NodeClass::FilterExpression) && filter_name(node).as_deref() == Some(b"trans")
}

// ---- TransNode ----

/// `new TransNode($body, $domain, $count, $vars, $locale, $lineno)`.
#[must_use]
pub fn trans_node(
    body: Node,
    domain: Option<Node>,
    count: Option<Node>,
    vars: Option<Node>,
    locale: Option<Node>,
    lineno: i64,
) -> Node {
    let mut nodes = vec![("body", body)];
    if let Some(domain) = domain {
        nodes.push(("domain", domain));
    }
    if let Some(count) = count {
        nodes.push(("count", count));
    }
    if let Some(vars) = vars {
        nodes.push(("vars", vars));
    }
    if let Some(locale) = locale {
        nodes.push(("locale", locale));
    }
    extension_node(CLASS, TRANS_NODE, nodes, Vec::new(), lineno)
}

/// `TransNode::compile()`.
fn compile_trans_node(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    compiler.add_debug_info(node);

    let mut defaults = expression::array(Vec::new(), -1);
    let mut vars = None;
    if let Some(node_vars) = node.node("vars") {
        if node_vars.is(NodeClass::ArrayExpression) {
            defaults = node_vars;
        } else {
            vars = Some(node_vars);
        }
    }
    let (msg, defaults) = compile_string(node, &node.get_node("body")?, defaults, vars.is_some())?;
    let msg = compiler.expr(&msg)?;
    let defaults = compiler.expr(&defaults)?;
    let vars = match &vars {
        Some(vars) => format!("Some({})", compiler.expr(vars)?),
        None => "None".to_owned(),
    };
    let domain = match node.node("domain") {
        Some(domain) => compiler.expr(&domain)?,
        None => compiler.expr(&constant("messages", node.line()))?,
    };
    let locale = match node.node("locale") {
        Some(locale) => compiler.expr(&locale)?,
        None => "rt::Value::Null".to_owned(),
    };
    let count = match node.node("count") {
        Some(count) => compiler.expr(&count)?,
        None => "rt::Value::Null".to_owned(),
    };
    compiler.write_line(&format!(
        "{RUNTIME}trans_node(env, out, {msg}, {defaults}, {vars}, {domain}, {locale}, {count})?;"
    ));
    Ok(())
}

/// `TransNode::compileString()`: a constant message, its `%var%`
/// placeholders added to `vars` (the count node for `%count%`, else the
/// context variable), and `%%` unescaped; another body as is.
fn compile_string(
    trans: &Node,
    body: &Node,
    vars: Node,
    ignore_strict_check: bool,
) -> Result<(Node, Node), Error> {
    let msg = if body.is(NodeClass::ConstantExpression) {
        body.get_attr("value")?
    } else if body.is(NodeClass::TextNode) {
        body.get_attr("data")?
    } else {
        return Ok((body.clone(), vars));
    };
    let msg = msg.to_php_string().unwrap_or_default();
    let line = body.line();

    for var in placeholders(&msg) {
        let key = constant(Attr::Str([b"%".as_slice(), var, b"%"].concat()), line);
        if !vars.has_element(&key) {
            if var == b"count"
                && let Some(count) = trans.node("count")
            {
                vars.add_element(count, Some(key));
            } else {
                let var_expr = context_variable(var, line);
                var_expr.set_attr("ignore_strict_check", ignore_strict_check);
                vars.add_element(var_expr, Some(key));
            }
        }
    }

    let msg = str_replace(trim(&msg), b"%%", b"%");
    Ok((constant(Attr::Str(msg), line), vars))
}

/// `preg_match_all('/(?<!%)%([^%]+)%/', $msg)`: the names of group 1.
fn placeholders(msg: &[u8]) -> Vec<&[u8]> {
    let mut names = Vec::new();
    let mut i = 0;
    while i < msg.len() {
        if msg[i] == b'%' && (i == 0 || msg[i - 1] != b'%') {
            let start = i + 1;
            let end = msg[start..]
                .iter()
                .position(|&b| b == b'%')
                .map(|p| start + p);
            if let Some(end) = end
                && end > start
            {
                names.push(&msg[start..end]);
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    names
}

/// PHP's `trim()`: `" \t\n\r\0\x0B"` from both ends.
fn trim(s: &[u8]) -> &[u8] {
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | b'\x0B');
    let start = s.iter().position(|b| !is_space(b)).unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|b| !is_space(b))
        .map_or(start, |p| p + 1);
    &s[start..end]
}

/// `str_replace($search, $replace, $subject)`.
fn str_replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

/// `new TransDefaultDomainNode($expr, $lineno)`.
#[must_use]
pub fn trans_default_domain_node(expr: Node, lineno: i64) -> Node {
    extension_node(
        CLASS,
        TRANS_DEFAULT_DOMAIN_NODE,
        vec![("expr", expr)],
        Vec::new(),
        lineno,
    )
}

/// `compile()` of the extension's statement nodes: `TransNode`, and
/// `TransDefaultDomainNode` (nothing: it is a marker for
/// `TranslationDefaultDomainNodeVisitor`).
///
/// # Errors
///
/// A `LogicException` for a node of another class, and what compiling
/// the children gives.
pub fn compile_statement(compiler: &mut Compiler<'_>, node: &Node) -> Result<(), Error> {
    if is_class(node, TRANS_NODE) {
        compile_trans_node(compiler, node)
    } else if is_class(node, TRANS_DEFAULT_DOMAIN_NODE) {
        Ok(())
    } else {
        Err(Error::logic(format!(
            "The extension \"{CLASS}\" does not compile this node."
        )))
    }
}

// ---- token parsers ----

fn syntax(parser: &Parser<'_>, message: &str, line: i64) -> Error {
    Error::syntax(
        message,
        line,
        Some(parser.stream().source_context().clone()),
    )
}

/// `TransTokenParser`: `{% trans [count expr] [with vars] [from domain]
/// [into locale] %}message{% endtrans %}`.
#[derive(Debug, Default)]
pub struct TransTokenParser;

/// `decideTransFork()`.
fn decide_trans_fork(token: &Token) -> bool {
    token.test_name(b"endtrans")
}

impl TokenParser for TransTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let lineno = line_of(token);

        let mut count = None;
        let mut vars = expression::array(Vec::new(), lineno);
        let mut domain = None;
        let mut locale = None;

        if !parser.stream().test(TokenType::BlockEnd) {
            if parser.stream().test_value(TokenType::Name, b"count") {
                // {% trans count 5 %}
                parser.stream_mut().next()?;
                count = Some(parser.parse_expression(0)?);
            }

            if parser.stream().test_value(TokenType::Name, b"with") {
                // {% trans with vars %}
                parser.stream_mut().next()?;
                vars = parser.parse_expression(0)?;
            }

            if parser.stream().test_value(TokenType::Name, b"from") {
                // {% trans from "messages" %}
                parser.stream_mut().next()?;
                domain = Some(parser.parse_expression(0)?);
            }

            if parser.stream().test_value(TokenType::Name, b"into") {
                // {% trans into "fr" %}
                parser.stream_mut().next()?;
                locale = Some(parser.parse_expression(0)?);
            } else if !parser.stream().test(TokenType::BlockEnd) {
                let line = line_of(parser.current_token());
                return Err(syntax(
                    parser,
                    "Unexpected token. Twig was looking for the \"with\", \"from\", or \"into\" keyword.",
                    line,
                ));
            }
        }

        // {% trans %}message{% endtrans %}
        parser.stream_mut().expect(TokenType::BlockEnd)?;
        let body = parser.subparse(Some(EndTest::new("trans", decide_trans_fork)), true)?;

        if !body.is(NodeClass::TextNode) && !body.is_expression() {
            return Err(syntax(
                parser,
                "A message inside a trans tag must be a simple text.",
                body.line(),
            ));
        }

        parser.stream_mut().expect(TokenType::BlockEnd)?;

        Ok(trans_node(body, domain, count, Some(vars), locale, lineno))
    }

    fn tag(&self) -> &'static str {
        "trans"
    }
}

/// `TransDefaultDomainTokenParser`: `{% trans_default_domain expr %}`.
#[derive(Debug, Default)]
pub struct TransDefaultDomainTokenParser;

impl TokenParser for TransDefaultDomainTokenParser {
    fn parse(&self, parser: &mut Parser<'_>, token: &Token) -> Result<Node, Error> {
        let expr = parser.parse_expression(0)?;

        parser.stream_mut().expect(TokenType::BlockEnd)?;

        Ok(trans_default_domain_node(expr, line_of(token)))
    }

    fn tag(&self) -> &'static str {
        "trans_default_domain"
    }
}

// ---- Scope ----

struct ScopeData<T> {
    parent: Option<Scope<T>>,
    data: RefCell<HashMap<String, T>>,
    left: Cell<bool>,
}

/// `Scope`: data visible from a scope and its parents. A clone is the
/// same scope (a PHP object handle).
pub struct Scope<T>(Rc<ScopeData<T>>);

impl<T> Clone for Scope<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> std::fmt::Debug for Scope<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scope").finish_non_exhaustive()
    }
}

impl<T: Clone> Default for Scope<T> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl<T: Clone> Scope<T> {
    /// `new Scope($parent)`.
    #[must_use]
    pub fn new(parent: Option<Self>) -> Self {
        Self(Rc::new(ScopeData {
            parent,
            data: RefCell::new(HashMap::new()),
            left: Cell::new(false),
        }))
    }

    /// `enter()`: opens a new child scope.
    #[must_use]
    pub fn enter(&self) -> Self {
        Self::new(Some(self.clone()))
    }

    /// `leave()`: closes the scope and returns its parent.
    #[must_use]
    pub fn leave(&self) -> Option<Self> {
        self.0.left.set(true);
        self.0.parent.clone()
    }

    /// `set()`: stores data into the scope.
    ///
    /// # Errors
    ///
    /// A `LogicException` once the scope is left.
    pub fn set(&self, key: &str, value: T) -> Result<&Self, Error> {
        if self.0.left.get() {
            return Err(Error::logic("Left scope is not mutable."));
        }
        self.0.data.borrow_mut().insert(key.to_owned(), value);
        Ok(self)
    }

    /// `has()`: whether the data is visible from the scope.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        if self.0.data.borrow().contains_key(key) {
            return true;
        }
        self.0.parent.as_ref().is_some_and(|parent| parent.has(key))
    }

    /// `get()`: the data visible from the scope, else `default`.
    #[must_use]
    pub fn get(&self, key: &str, default: Option<T>) -> Option<T> {
        if let Some(value) = self.0.data.borrow().get(key) {
            return Some(value.clone());
        }
        match &self.0.parent {
            Some(parent) => parent.get(key, default),
            None => default,
        }
    }
}

// ---- TranslationDefaultDomainNodeVisitor ----

/// `TranslationDefaultDomainNodeVisitor`: the domain of
/// `trans_default_domain` given to the `trans` filters and tags that have
/// none.
#[derive(Debug)]
pub struct TranslationDefaultDomainNodeVisitor {
    scope: Scope<Node>,
}

impl Default for TranslationDefaultDomainNodeVisitor {
    fn default() -> Self {
        Self::new()
    }
}

impl TranslationDefaultDomainNodeVisitor {
    /// `new TranslationDefaultDomainNodeVisitor()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            scope: Scope::default(),
        }
    }

    /// `$this->scope = $this->scope->leave()`: a typed property, so PHP
    /// throws when the root scope is left.
    fn leave_scope(&mut self) -> Result<(), Error> {
        self.scope = self.scope.leave().ok_or_else(|| {
            Error::exception(
                "TypeError",
                "Cannot assign null to property Symfony\\Bridge\\Twig\\NodeVisitor\\TranslationDefaultDomainNodeVisitor::$scope of type Symfony\\Bridge\\Twig\\NodeVisitor\\Scope",
            )
        })?;
        Ok(())
    }
}

/// `isNamedArguments()`.
fn is_named_arguments(arguments: &Node) -> bool {
    arguments
        .children()
        .iter()
        .any(|(name, _)| !matches!(name, Key::Int(_)))
}

impl NodeVisitor for TranslationDefaultDomainNodeVisitor {
    fn enter_node(&mut self, node: Node, _env: &Environment) -> Result<Node, Error> {
        if node.is(NodeClass::BlockNode) || node.is(NodeClass::ModuleNode) {
            self.scope = self.scope.enter();
        }

        if is_class(&node, TRANS_DEFAULT_DOMAIN_NODE) {
            let expr = node.get_node("expr")?;
            if expr.is(NodeClass::ConstantExpression) {
                self.scope.set("domain", expr)?;

                return Ok(node);
            }

            let Some(template_name) = node.template_name() else {
                return Err(Error::logic(
                    "Cannot traverse a node without a template name.",
                ));
            };

            let var = format!(
                "__internal_trans_default_domain{:032x}",
                twox_hash::XxHash3_128::oneshot(template_name.as_bytes())
            );

            let line = node.line();
            let name = expression::assign_context_variable(var.as_bytes(), line)?;
            self.scope
                .set("domain", context_variable(var.as_bytes(), line))?;

            return set(
                false,
                Node::list(vec![name], line),
                Node::list(vec![expr], line),
                line,
            );
        }

        if !self.scope.has("domain") {
            return Ok(node);
        }
        let domain = || {
            self.scope
                .get("domain", None)
                .unwrap_or_else(|| Node::empty(0))
        };

        if is_trans_filter(&node) {
            let mut arguments = node.get_node("arguments")?;

            if arguments.is(NodeClass::EmptyNode) {
                arguments = Node::nodes(Vec::new(), 0);
                node.set_node("arguments", arguments.clone())?;
            }

            if is_named_arguments(&arguments) {
                if !arguments.has_node("domain") && !arguments.has_node(1i64) {
                    arguments.set_node("domain", domain())?;
                }
            } else if !arguments.has_node(1i64) {
                if !arguments.has_node(0i64) {
                    arguments.set_node(0i64, expression::array(Vec::new(), node.line()))?;
                }

                arguments.set_node(1i64, domain())?;
            }
        } else if is_class(&node, TRANS_NODE) && !node.has_node("domain") {
            node.set_node("domain", domain())?;
        }

        Ok(node)
    }

    fn leave_node(&mut self, node: Node, _env: &Environment) -> Result<Option<Node>, Error> {
        if is_class(&node, TRANS_DEFAULT_DOMAIN_NODE) {
            return Ok(None);
        }

        if node.is(NodeClass::BlockNode) || node.is(NodeClass::ModuleNode) {
            self.leave_scope()?;
        }

        Ok(Some(node))
    }

    fn priority(&self) -> i64 {
        -10
    }
}

// ---- TranslationNodeVisitor ----

/// A message of [`TranslationNodeVisitor::get_messages`]: the message and
/// its domain (`None` for `null`).
pub type Message = (Option<Vec<u8>>, Option<Vec<u8>>);

#[derive(Debug, Default)]
struct TranslationState {
    enabled: bool,
    messages: Vec<Message>,
}

/// `TranslationNodeVisitor`: extracts the messages of the `trans` filter,
/// `t()` and the `trans` tag while it is enabled. A clone is the same
/// visitor (the extension's, shared with the extractor).
#[derive(Clone, Debug, Default)]
pub struct TranslationNodeVisitor {
    state: Arc<Mutex<TranslationState>>,
}

/// The value of a constant expression, as a PHP string (`None` for null).
fn constant_value(node: &Node) -> Option<Vec<u8>> {
    match node.attr("value") {
        None | Some(Attr::Null) => None,
        Some(value) => value.to_php_string(),
    }
}

impl TranslationNodeVisitor {
    /// `TranslationNodeVisitor::UNDEFINED_DOMAIN`.
    pub const UNDEFINED_DOMAIN: &str = "_undefined";

    fn state(&self) -> MutexGuard<'_, TranslationState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `enable()`.
    pub fn enable(&self) {
        let mut state = self.state();
        state.enabled = true;
        state.messages.clear();
    }

    /// `disable()`.
    pub fn disable(&self) {
        let mut state = self.state();
        state.enabled = false;
        state.messages.clear();
    }

    /// `getMessages()`.
    #[must_use]
    pub fn get_messages(&self) -> Vec<Message> {
        self.state().messages.clone()
    }

    /// `getReadMessageFromArguments()`.
    fn read_message_from_arguments(arguments: &Node, index: i64) -> Option<Vec<u8>> {
        let argument = arguments
            .node("message")
            .or_else(|| arguments.node(index))?;
        // getReadMessageFromNode()
        if argument.is(NodeClass::ConstantExpression) {
            constant_value(&argument)
        } else {
            None
        }
    }

    /// `getReadDomainFromArguments()`.
    fn read_domain_from_arguments(
        arguments: &Node,
        index: i64,
        env: &Environment,
    ) -> Option<Vec<u8>> {
        let argument = arguments.node("domain").or_else(|| arguments.node(index))?;
        Self::read_domain_from_node(&argument, env)
    }

    /// `getReadDomainFromNode()`.
    fn read_domain_from_node(node: &Node, env: &Environment) -> Option<Vec<u8>> {
        if node.is(NodeClass::ConstantExpression) {
            return constant_value(node);
        }

        if node.is(NodeClass::FunctionExpression)
            && node.attr_bytes("name").as_deref() == Some(b"constant")
            && let Some(name) = node
                .node("arguments")
                .and_then(|arguments| arguments.child_nodes().into_iter().next())
                .filter(|first| first.is(NodeClass::ConstantExpression))
                .and_then(|first| constant_value(&first))
            && let Some(php_value::Value::String(value)) = php_constant(env, &name)
        {
            return Some(value.as_bytes().to_vec());
        }

        Some(Self::UNDEFINED_DOMAIN.as_bytes().to_vec())
    }

    /// `getConcatValueFromNode()`.
    fn concat_value_from_node(node: &Node, value: Option<Vec<u8>>) -> Option<Vec<u8>> {
        let mut value = value;
        if node.is(NodeClass::ConcatBinary) {
            for next_node in node.child_nodes() {
                if next_node.is(NodeClass::ConcatBinary) {
                    let next_value = Self::concat_value_from_node(&next_node, value.clone())?;
                    value.get_or_insert_with(Vec::new).extend(next_value);
                } else if next_node.is(NodeClass::ConstantExpression) {
                    value
                        .get_or_insert_with(Vec::new)
                        .extend(constant_value(&next_node).unwrap_or_default());
                } else {
                    // this is a node we cannot process (variable, or translation in translation)
                    return None;
                }
            }
        } else if node.is(NodeClass::ConstantExpression) {
            value
                .get_or_insert_with(Vec::new)
                .extend(constant_value(node).unwrap_or_default());
        }
        value
    }

    /// `enterNode()` while enabled.
    fn extract(&self, node: &Node, env: &Environment) -> Result<(), Error> {
        let message =
            if is_trans_filter(node) && node.get_node("node")?.is(NodeClass::ConstantExpression) {
                // extract constant nodes with a trans filter
                Some((
                    constant_value(&node.get_node("node")?),
                    Self::read_domain_from_arguments(&node.get_node("arguments")?, 1, env),
                ))
            } else if node.is(NodeClass::FunctionExpression)
                && node.attr_bytes("name").as_deref() == Some(b"t")
            {
                let arguments = node.get_node("arguments")?;
                arguments
                    .child_nodes()
                    .first()
                    .filter(|first| first.is(NodeClass::ConstantExpression))
                    .map(|_| {
                        (
                            Self::read_message_from_arguments(&arguments, 0),
                            Self::read_domain_from_arguments(&arguments, 2, env),
                        )
                    })
            } else if is_class(node, TRANS_NODE) {
                // extract trans nodes
                let message = node.get_node("body")?.get_attr("data")?;
                let message = match message {
                    Attr::Null => None,
                    message => message.to_php_string(),
                };
                let domain = match node.node("domain") {
                    Some(domain) => Self::read_domain_from_node(&domain, env),
                    None => None,
                };
                Some((message, domain))
            } else if is_trans_filter(node) && node.get_node("node")?.is(NodeClass::ConcatBinary) {
                // `&& $message = ...`: an empty string and "0" are falsy
                Self::concat_value_from_node(&node.get_node("node")?, None)
                    .filter(|message| !message.is_empty() && message.as_slice() != b"0")
                    .map(|message| {
                        Ok::<_, Error>((
                            Some(message),
                            Self::read_domain_from_arguments(&node.get_node("arguments")?, 1, env),
                        ))
                    })
                    .transpose()?
            } else {
                None
            };
        if let Some(message) = message {
            self.state().messages.push(message);
        }
        Ok(())
    }
}

impl NodeVisitor for TranslationNodeVisitor {
    fn enter_node(&mut self, node: Node, env: &Environment) -> Result<Node, Error> {
        if self.state().enabled {
            self.extract(&node, env)?;
        }
        Ok(node)
    }

    fn leave_node(&mut self, node: Node, _env: &Environment) -> Result<Option<Node>, Error> {
        Ok(Some(node))
    }

    fn priority(&self) -> i64 {
        0
    }
}
