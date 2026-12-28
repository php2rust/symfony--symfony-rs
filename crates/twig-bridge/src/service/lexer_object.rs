//! A Twig lexer as a container service (`setLexer()`).
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use twig::Environment;
use twig::lexer::Lexer;

/// What makes the lexer of an environment.
type Make = dyn Fn(&Environment) -> Lexer + Send + Sync;

/// A lexer service (`ComponentLexer`, ...): its class, and how to make
/// the lexer of the environment a thread builds.
pub struct LexerObject {
    class: String,
    make: Box<Make>,
}

impl fmt::Debug for LexerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LexerObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl LexerObject {
    /// The service of class `class`, whose lexers `make` makes.
    pub fn value(
        class: impl Into<String>,
        make: impl Fn(&Environment) -> Lexer + Send + Sync + 'static,
    ) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            make: Box::new(make),
        }))
    }

    /// The service a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<Self>> {
        super::downcast(value)
    }

    /// The lexer of `environment`.
    pub fn lexer(&self, environment: &Environment) -> Lexer {
        (self.make)(environment)
    }
}

impl PhpObject for LexerObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class) || class.eq_ignore_ascii_case("Twig\\Lexer")
    }
}
