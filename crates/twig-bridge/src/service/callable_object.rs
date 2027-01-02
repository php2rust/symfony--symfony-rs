//! `TwigFunction`, `TwigFilter` and `TwigTest` as PHP objects, which an
//! application's own extension class makes in `getFunctions()`,
//! `getFilters()` and `getTests()`.
//!
//! The options `node_class`, `parser_callable`, `is_safe_callback` and
//! `deprecation_info` are code that runs when a template is compiled. A
//! PHP object cannot give it here, so an environment refuses them.
//!
//! Upstream: twig/twig src/AbstractTwigCallable.php src/TwigFunction.php src/TwigFilter.php src/TwigTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value, ops};
use twig::TwigCallable;

use super::php_callable::with_callable;

/// `DeprecatedCallableInfo::class`.
const DEPRECATION: &str = "Twig\\DeprecatedCallableInfo";

const METHODS: [&str; 10] = [
    "getName",
    "getType",
    "getCallable",
    "needsCharset",
    "needsEnvironment",
    "needsContext",
    "needsIsSandboxed",
    "isAlwaysAllowedInSandbox",
    "isVariadic",
    "__toString",
];

/// The options that only a compiler can use.
const COMPILER_OPTIONS: [&str; 5] = [
    "node_class",
    "parser_callable",
    "is_safe_callback",
    "deprecation_info",
    "deprecated",
];

/// What an option that is on does to a callable.
type Switch = fn(TwigCallable) -> TwigCallable;

/// Which of the three classes an object has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallableKind {
    /// `TwigFunction`.
    Function,
    /// `TwigFilter`.
    Filter,
    /// `TwigTest`.
    Test,
}

impl CallableKind {
    /// The PHP class.
    #[must_use]
    pub const fn class(self) -> &'static str {
        match self {
            Self::Function => "Twig\\TwigFunction",
            Self::Filter => "Twig\\TwigFilter",
            Self::Test => "Twig\\TwigTest",
        }
    }

    /// `getType()`.
    const fn type_name(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Filter => "filter",
            Self::Test => "test",
        }
    }
}

/// A Twig callable that an application's code made.
#[derive(Debug, Clone)]
pub struct CallableObject {
    kind: CallableKind,
    name: PhpString,
    callable: Value,
    options: PhpArray,
}

impl CallableObject {
    /// `new TwigFunction($name, $callable = null, $options = [])`, and the
    /// same of the other two classes.
    ///
    /// # Errors
    ///
    /// The `TypeError` of a name that is no string, and upstream's
    /// `LogicException` for a wrong `deprecation_info`.
    pub fn construct(kind: CallableKind, arguments: &[Value]) -> Result<Value, Thrown> {
        let name = ops::to_string(arguments.first().unwrap_or(&Value::Null))?;
        let options = match arguments.get(2) {
            Some(Value::Array(options)) => options.clone(),
            _ => PhpArray::new(),
        };
        let object = Self {
            kind,
            name,
            callable: arguments.get(1).cloned().unwrap_or_default(),
            options,
        };
        let is_wrong = object.option("deprecation_info").is_some_and(|info| {
            info.as_object().is_none_or(|info| {
                !info.class().eq_ignore_ascii_case(DEPRECATION) && !info.instance_of(DEPRECATION)
            })
        });
        if is_wrong {
            return Err(Thrown::new(
                "LogicException",
                format!(
                    "The \"deprecation_info\" option must be an instance of \"{DEPRECATION}\"."
                ),
                0,
            ));
        }
        Ok(Value::new_object(object))
    }

    /// The callable a value holds, if it is of `kind`.
    #[must_use]
    pub fn of(kind: CallableKind, value: &Value) -> Option<&Self> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        (object.kind == kind).then_some(object)
    }

    /// The value of an option that is not empty.
    fn option(&self, name: &str) -> Option<&Value> {
        let value = self.options.get(&Key::from(name))?;
        value.is_truthy().then_some(value)
    }

    /// The texts of an option that is a list; `None` when it is not given.
    fn texts(&self, name: &str) -> Option<Vec<String>> {
        let list = self.options.get(&Key::from(name))?.as_array()?;
        let texts = list.values().filter_map(Value::to_php_string);
        Some(
            texts
                .map(|text| text.to_string_lossy().into_owned())
                .collect(),
        )
    }

    /// The name of the PHP callable (`Class::method`).
    fn callable_name(&self) -> Option<String> {
        let text = |value: &Value| match value {
            Value::Object(object) => object.class().to_owned(),
            other => other
                .to_php_string()
                .map_or_else(String::new, |text| text.to_string_lossy().into_owned()),
        };
        match &self.callable {
            Value::Null => None,
            Value::Array(parts) => Some(parts.values().map(text).collect::<Vec<_>>().join("::")),
            Value::Object(object) => Some(format!("{}::__invoke", object.class())),
            other => Some(text(other)),
        }
    }

    /// The callable as an environment has it. `extension` is the object
    /// that made it.
    ///
    /// # Errors
    ///
    /// A `LogicException` for an option that only a compiler can use.
    pub(super) fn twig_callable(&self, extension: &Value) -> Result<TwigCallable, twig::Error> {
        if let Some(option) = COMPILER_OPTIONS
            .iter()
            .find(|option| self.option(option).is_some())
        {
            return Err(twig::Error::logic(format!(
                "The \"{option}\" option of the Twig {} \"{}\" has no Rust counterpart.",
                self.kind.type_name(),
                self.name
            )));
        }
        let (name, callable) = (self.name.as_bytes(), self.callable_name());
        let callable = callable.as_deref();
        let mut twig = match self.kind {
            CallableKind::Function => TwigCallable::function(name, callable),
            CallableKind::Filter => TwigCallable::filter(name, callable),
            CallableKind::Test => TwigCallable::test(name, callable),
        };
        let switches: [(&str, Switch); 6] = [
            ("needs_environment", TwigCallable::needs_environment),
            ("needs_context", TwigCallable::needs_context),
            ("needs_charset", TwigCallable::needs_charset),
            ("needs_is_sandboxed", TwigCallable::needs_is_sandboxed),
            ("is_variadic", TwigCallable::variadic),
            (
                "always_allowed_in_sandbox",
                TwigCallable::always_allowed_in_sandbox,
            ),
        ];
        for (option, switch) in switches {
            if self.option(option).is_some() {
                twig = switch(twig);
            }
        }
        if let Some(strategies) = self.texts("is_safe") {
            twig = twig.safe(&strategies.iter().map(String::as_str).collect::<Vec<_>>());
        }
        if let Some(strategies) = self.texts("preserves_safety") {
            twig =
                twig.preserves_safety(&strategies.iter().map(String::as_str).collect::<Vec<_>>());
        }
        if let Some(strategy) = self.option("pre_escape").and_then(Value::to_php_string) {
            twig = twig.pre_escape(&strategy.to_string_lossy());
        }
        Ok(with_callable(twig, &self.callable, extension))
    }
}

impl PhpObject for CallableObject {
    fn class(&self) -> &'static str {
        self.kind.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            self.kind.class(),
            "Twig\\AbstractTwigCallable",
            "Twig\\TwigCallableInterface",
            "Stringable",
        ]
        .iter()
        .any(|name| name.eq_ignore_ascii_case(class))
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(format!("{}({})", self.class(), self.name).into())
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        let switch = |option: &str| Value::Bool(self.option(option).is_some());
        // A test never needs the environment, the context or the charset.
        let need = |option: &str| match self.kind {
            CallableKind::Test => Value::Bool(false),
            CallableKind::Function | CallableKind::Filter => switch(option),
        };
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::String(self.name.clone()),
            "gettype" => self.kind.type_name().into(),
            "getcallable" => self.callable.clone(),
            "needscharset" => need("needs_charset"),
            "needsenvironment" => need("needs_environment"),
            "needscontext" => need("needs_context"),
            "needsissandboxed" => switch("needs_is_sandboxed"),
            "isalwaysallowedinsandbox" => switch("always_allowed_in_sandbox"),
            "isvariadic" => switch("is_variadic"),
            "__tostring" => Value::String(self.to_php_string()?),
            _ => return None,
        }))
    }
}
