//! Port of Symfony\Component\ExpressionLanguage\ExpressionLanguage.php.
//!
//! Parsed expressions are cached in a [`CacheItemPool`] (PSR-6's
//! `getItem()`/`save()`); the default, [`ArrayCache`], keeps copies, as
//! symfony/cache's `ArrayAdapter` keeps serialized values. An instance
//! also keeps the last 1024 parsed expressions that it used. `constant()` and `enum()` read a constants
//! [`Registry`] (php-value), which the application fills.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expression-language ExpressionLanguage.php

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::compiler::Compiler;
use crate::constant_function_provider::{self, not_an_enum_case};
use crate::exception::Exception;
use crate::expression::ExpressionInput;
use crate::expression_function::{
    Deprecation, ExpressionFunction, ExpressionFunctionProvider, Functions, PhpFunctions, constant,
};
use crate::lexer::Lexer;
use crate::parsed_expression::ParsedExpression;
use crate::parser::Parser;
use crate::php;
use crate::syntax_error::{Class, Error};

/// A PSR-6 cache pool for parsed expressions.
pub trait CacheItemPool: Send + Sync {
    /// `getItem($key)->get()`: the cached value, if any.
    fn get_item(&self, key: &[u8]) -> Option<Arc<ParsedExpression>>;

    /// `$item->set($value)` and `save($item)`.
    fn save(&self, key: &[u8], value: Arc<ParsedExpression>) -> bool;
}

/// An in-memory pool that returns a copy of what was saved.
#[derive(Debug, Default)]
pub struct ArrayCache {
    items: Mutex<HashMap<Vec<u8>, ParsedExpression>>,
}

impl ArrayCache {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CacheItemPool for ArrayCache {
    fn get_item(&self, key: &[u8]) -> Option<Arc<ParsedExpression>> {
        let items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        items.get(key).map(|p| Arc::new(p.clone()))
    }

    fn save(&self, key: &[u8], value: Arc<ParsedExpression>) -> bool {
        let mut items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        items.insert(key.to_vec(), (*value).clone());
        true
    }
}

/// `MAX_PARSED_EXPRESSIONS`.
const MAX_PARSED_EXPRESSIONS: usize = 1024;

/// `$parsedExpressions`: the last used parsed expressions, by cache key.
#[derive(Clone, Default)]
struct ParsedExpressions {
    items: HashMap<Arc<[u8]>, (u64, Arc<ParsedExpression>)>,
    /// The keys, the least recently used one first.
    order: BTreeMap<u64, Arc<[u8]>>,
    last: u64,
}

impl ParsedExpressions {
    /// The parsed expression, which is then the most recently used one.
    fn get(&mut self, key: &[u8]) -> Option<Arc<ParsedExpression>> {
        let (position, parsed) = self.items.get_mut(key)?;
        self.last += 1;
        if let Some(key) = self.order.remove(position) {
            self.order.insert(self.last, key);
        }
        *position = self.last;
        Some(Arc::clone(parsed))
    }

    fn insert(&mut self, key: Vec<u8>, parsed: Arc<ParsedExpression>) {
        if self.items.len() >= MAX_PARSED_EXPRESSIONS
            && let Some((_, oldest)) = self.order.pop_first()
        {
            self.items.remove(&oldest);
        }
        self.last += 1;
        let key: Arc<[u8]> = Arc::from(key);
        self.order.insert(self.last, Arc::clone(&key));
        if let Some((replaced, _)) = self.items.insert(key, (self.last, parsed)) {
            self.order.remove(&replaced);
        }
    }
}

/// Compiles and evaluates expressions.
pub struct ExpressionLanguage {
    cache: Arc<dyn CacheItemPool>,
    parsed_expressions: Mutex<ParsedExpressions>,
    functions: Functions,
    constants: Arc<Registry>,
    php_functions: PhpFunctions,
    parser: OnceLock<Parser>,
    compiler_functions: OnceLock<Functions>,
}

/// `clone $language`: the functions that the copy registers later are its
/// own. The cache pool is the same one, as in PHP.
impl Clone for ExpressionLanguage {
    fn clone(&self) -> Self {
        let parsed = self.parsed_expressions.lock();
        let parsed = parsed.unwrap_or_else(PoisonError::into_inner).clone();
        Self {
            cache: Arc::clone(&self.cache),
            parsed_expressions: Mutex::new(parsed),
            functions: self.functions.clone(),
            constants: Arc::clone(&self.constants),
            php_functions: self.php_functions.clone(),
            parser: self.parser.clone(),
            compiler_functions: self.compiler_functions.clone(),
        }
    }
}

impl fmt::Debug for ExpressionLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExpressionLanguage")
            .field("functions", &self.functions)
            .finish_non_exhaustive()
    }
}

impl Default for ExpressionLanguage {
    fn default() -> Self {
        Self::new()
    }
}

/// The source `enum()` compiles to, around its argument.
const ENUM_COMPILED: (&str, &str) = (
    "(static fn ($v) => \\constant($v) instanceof \\UnitEnum ? \\constant($v) : throw new \\Symfony\\Component\\ExpressionLanguage\\Exception\\TypeError(\\sprintf('The string \"%s\" is not the name of a valid enum case.', $v)))(",
    ")",
);

impl ExpressionLanguage {
    /// `new ExpressionLanguage()`, with PHP's core constants
    /// ([`Registry::with_core`]).
    pub fn new() -> Self {
        Self::with_constants(None, Registry::with_core())
    }

    /// `new ExpressionLanguage($cache, $providers)`.
    pub fn with(
        cache: Option<Arc<dyn CacheItemPool>>,
        providers: &[&dyn ExpressionFunctionProvider],
    ) -> Result<Self, Error> {
        let mut language = Self::with_constants(cache, Registry::with_core());
        for provider in providers {
            language.register_provider(*provider)?;
        }
        Ok(language)
    }

    /// An instance whose `constant()` and `enum()` read `constants`.
    pub fn with_constants(cache: Option<Arc<dyn CacheItemPool>>, constants: Registry) -> Self {
        let constants = Arc::new(constants);
        let mut language = Self {
            cache: cache.unwrap_or_else(|| Arc::new(ArrayCache::new())),
            parsed_expressions: Mutex::default(),
            functions: Functions::new(),
            php_functions: PhpFunctions::builtin(Arc::clone(&constants)),
            constants,
            parser: OnceLock::new(),
            compiler_functions: OnceLock::new(),
        };
        language.register_functions();
        language
    }

    /// The PHP functions `ExpressionFunction::fromPhp()` finds for this
    /// instance (`constant()` reads its constants).
    pub fn php_functions(&self) -> &PhpFunctions {
        &self.php_functions
    }

    /// The registered functions.
    pub fn functions(&self) -> &Functions {
        &self.functions
    }

    /// `compile($expression, $names)`.
    pub fn compile(
        &self,
        expression: impl Into<ExpressionInput>,
        names: &PhpArray,
    ) -> Result<PhpString, Error> {
        let parsed = self.parse(expression, names, 0)?;
        let functions = self
            .compiler_functions
            .get_or_init(|| self.functions.clone())
            .clone();
        let mut compiler = Compiler::new(functions);
        compiler.compile(parsed.nodes())?;
        Ok(compiler.source())
    }

    /// `evaluate($expression, $values)`.
    pub fn evaluate(
        &self,
        expression: impl Into<ExpressionInput>,
        values: &PhpArray,
    ) -> Result<Value, Error> {
        let names = PhpArray::list(
            values
                .keys()
                .map(php2rs_compatibility_tools::value::Key::to_value),
        );
        self.parse(expression, &names, 0)?
            .nodes()
            .evaluate(&self.functions, values)
    }

    /// `parse($expression, $names, $flags)`.
    pub fn parse(
        &self,
        expression: impl Into<ExpressionInput>,
        names: &PhpArray,
        flags: u32,
    ) -> Result<Arc<ParsedExpression>, Error> {
        let source = match expression.into() {
            ExpressionInput::Parsed(parsed) => return Ok(parsed),
            ExpressionInput::Source(source) => source,
        };

        let mut sorted: Vec<(php2rs_compatibility_tools::value::Key, Value)> =
            names.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        // asort(): by value, stable
        let mut failure = None;
        sorted.sort_by(|(_, a), (_, b)| match php::compare(a, b) {
            Ok(c) => c.cmp(&0),
            Err(e) => {
                failure.get_or_insert(e);
                std::cmp::Ordering::Equal
            }
        });
        if let Some(e) = failure {
            return Err(e);
        }
        let mut items = Vec::new();
        let mut sorted_names = PhpArray::new();
        for (key, name) in &sorted {
            let name_text = php::to_string(name)?;
            items.push(match key {
                php2rs_compatibility_tools::value::Key::Int(_) => name_text.as_bytes().to_vec(),
                php2rs_compatibility_tools::value::Key::Str(k) => {
                    [k.as_bytes(), b":", name_text.as_bytes()].concat()
                }
            });
            sorted_names.insert(key.clone(), name.clone());
        }
        let mut key = source.as_bytes().to_vec();
        key.extend_from_slice(b"//");
        key.extend_from_slice(&items.join(b"|".as_slice()));
        if flags != 0 {
            key.extend_from_slice(format!("//{flags}").as_bytes());
        }

        let parsed = self.parsed_expressions().get(&key);
        if let Some(parsed) = parsed {
            return Ok(parsed);
        }

        let cache_key = rawurlencode(&key);
        let parsed = if let Some(parsed) = self.cache.get_item(&cache_key) {
            parsed
        } else {
            let stream = Lexer::new().tokenize(source.as_bytes())?;
            let nodes = self.parser().parse(stream, &sorted_names, flags)?;
            let parsed = Arc::new(ParsedExpression::new(source, nodes));
            self.cache.save(&cache_key, Arc::clone(&parsed));
            parsed
        };
        self.parsed_expressions().insert(key, Arc::clone(&parsed));
        Ok(parsed)
    }

    /// `lint($expression, $names, $flags)`.
    pub fn lint(
        &self,
        expression: impl Into<ExpressionInput>,
        names: &PhpArray,
        flags: u32,
    ) -> Result<(), Error> {
        let source = match expression.into() {
            ExpressionInput::Parsed(_) => return Ok(()),
            ExpressionInput::Source(source) => source,
        };
        let stream = Lexer::new().tokenize(source.as_bytes())?;
        self.parser().lint(stream, names, flags)
    }

    fn parsed_expressions(&self) -> MutexGuard<'_, ParsedExpressions> {
        self.parsed_expressions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn parser(&self) -> &Parser {
        self.parser
            .get_or_init(|| Parser::new(self.functions.clone()))
    }

    /// `register($name, $compiler, $evaluator)`.
    pub fn register(
        &mut self,
        name: impl Into<PhpString>,
        compiler: impl Fn(&[PhpString]) -> Result<PhpString, Error> + Send + Sync + 'static,
        evaluator: impl Fn(&PhpArray, &[Value]) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Result<(), Error> {
        self.add_function(ExpressionFunction::new(name, compiler, evaluator))
    }

    /// `addFunction($function)`.
    pub fn add_function(&mut self, function: ExpressionFunction) -> Result<(), Error> {
        if self.parser.get().is_some() {
            return Err(Error::component(
                Exception::LogicException,
                "Registering functions after calling evaluate(), compile() or parse() is not supported.",
            ));
        }
        self.functions.insert(function);
        Ok(())
    }

    /// `registerProvider($provider)`.
    pub fn register_provider(
        &mut self,
        provider: &dyn ExpressionFunctionProvider,
    ) -> Result<(), Error> {
        for function in provider.functions()? {
            self.add_function(function)?;
        }
        Ok(())
    }

    /// `registerFunctions()`: `constant()`, `min()`, `max()`,
    /// `count()` and `enum()`. The built-in `constant()` and `enum()` are
    /// deprecated: see
    /// [`ConstantFunctionProvider`](crate::ConstantFunctionProvider).
    fn register_functions(&mut self) {
        for name in ["constant", "min", "max", "count"] {
            if let Ok(function) = ExpressionFunction::from_php(name, None, &self.php_functions) {
                self.functions.insert(function);
            }
        }
        let constants = Arc::clone(&self.constants);
        self.functions.insert(ExpressionFunction::new(
            "enum",
            |arguments: &[PhpString]| {
                let Some(str) = arguments.first() else {
                    return Err(Error::new(
                        Class::ArgumentCountError,
                        "Too few arguments to function Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage::{closure:Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage::registerFunctions():168}(), 0 passed and exactly 1 expected",
                    ));
                };
                let mut out = ENUM_COMPILED.0.as_bytes().to_vec();
                out.extend_from_slice(str.as_bytes());
                out.extend_from_slice(ENUM_COMPILED.1.as_bytes());
                Ok(PhpString::from(out))
            },
            move |_values: &PhpArray, arguments: &[Value]| {
                let Some(str) = arguments.first() else {
                    return Err(Error::new(
                        Class::ArgumentCountError,
                        "Too few arguments to function Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage::{closure:Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage::registerFunctions():169}(), 1 passed and exactly 2 expected",
                    ));
                };
                let name = php::string_argument("constant", 1, "name", str)?;
                let value = constant(&constants, name.as_bytes())?;
                if let Value::Object(o) = &value
                    && o.downcast_ref::<EnumCase>().is_some()
                {
                    return Ok(value);
                }
                Err(Error::component(
                    Exception::TypeError,
                    not_an_enum_case(name.as_bytes()),
                ))
            },
        ));
        for name in ["constant", "enum"] {
            if let Some(function) = self.functions.get(name.as_bytes()) {
                let function = function.clone().deprecated(Deprecation {
                    package: "symfony/expression-language",
                    version: "8.2",
                    message: format!(
                        "Using the built-in \"{name}()\" expression function is deprecated, register a \"{}\" listing the allowed constants instead.",
                        constant_function_provider::CLASS
                    ),
                });
                self.functions.insert(function);
            }
        }
    }
}
