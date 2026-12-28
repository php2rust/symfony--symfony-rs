//! Port of Symfony\Component\ExpressionLanguage\ConstantFunctionProvider.php:
//! the `constant()` and `enum()` functions for a list of allowed
//! constants.
//!
//! Each entry is a constant name, such as `PHP_EOL` or
//! `App\Security\Roles::ROLE_ADMIN`, in which `*` matches any sequence of
//! characters except `::`. `App\Security\Roles::ROLE_*` allows the
//! constants of that class whose name starts with `ROLE_`, and
//! `App\Enum\*::*` allows the cases of every enum in that namespace and in
//! its sub-namespaces. Names are matched case-sensitively, and `self::`,
//! `static::` and `parent::` are never allowed.
//!
//! PHP finds constants and classes by name at run time. Here the names are
//! looked up in a constants [`Registry`]. It knows its enums, the
//! interfaces of PHP's core, and the classes with a defined `X::class`
//! constant; another class name is not recognized as one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expression-language ConstantFunctionProvider.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::regex::{Pcre, PcreError, preg_quote};
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::exception::Exception;
use crate::expression_function::{ExpressionFunction, ExpressionFunctionProvider, constant};
use crate::php;
use crate::syntax_error::{Class, Error};

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\ExpressionLanguage\\ConstantFunctionProvider";

/// Provides `constant()` and `enum()`, restricted to a list of allowed
/// constants.
#[derive(Clone)]
pub struct ConstantFunctionProvider {
    allowed: Arc<Allowed>,
}

struct Allowed {
    regexp: Vec<u8>,
    pcre: Pcre,
    constants: Arc<Registry>,
}

impl fmt::Debug for ConstantFunctionProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConstantFunctionProvider")
            .field("regexp", &String::from_utf8_lossy(&self.allowed.regexp))
            .finish_non_exhaustive()
    }
}

impl ConstantFunctionProvider {
    /// `new ConstantFunctionProvider($allowedConstants)`, for the
    /// constants and classes of `constants`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for the name of a class.
    pub fn new(allowed_constants: &[&str], constants: Arc<Registry>) -> Result<Self, Error> {
        let mut patterns: Vec<Vec<u8>> = Vec::new();
        for constant in allowed_constants {
            if !constant.contains("::") && !constant.contains('*') && is_class(&constants, constant)
            {
                return Err(Error::component(
                    Exception::InvalidArgumentException,
                    format!(
                        "\"{constant}\" is a class name, use \"{constant}::*\" to allow its constants."
                    ),
                ));
            }
            let parts: Vec<Vec<u8>> = constant
                .trim_start_matches('\\')
                .split('*')
                .map(|part| preg_quote(part.as_bytes(), None))
                .collect();
            let mut pattern = parts.join(b"[^:]*".as_slice());
            if pattern.ends_with(b"[^:]*") {
                pattern.push(b'+');
            }
            patterns.push(pattern);
        }
        let regexp = if patterns.is_empty() {
            b"{(?!)}".to_vec()
        } else {
            [
                br"{^(?!\\?(?i:self|static|parent)::)\\?(?:".as_slice(),
                &patterns.join(b"|".as_slice()),
                b")$}D",
            ]
            .concat()
        };
        let pcre = Pcre::new(&regexp).map_err(|error| match error {
            PcreError::Compile(message) | PcreError::Unsupported(message) => {
                Error::new(Class::Unsupported, message)
            }
        })?;
        Ok(Self {
            allowed: Arc::new(Allowed {
                regexp,
                pcre,
                constants,
            }),
        })
    }
}

/// `class_exists($name) || interface_exists($name)`: an enum of the
/// registry, or an interface that PHP's core declares.
fn is_class(constants: &Registry, name: &str) -> bool {
    let name = name.trim_start_matches('\\');
    constants.enum_exists(name)
        || constants.constant(&format!("{name}::class")).is_some()
        || [
            "ArrayAccess",
            "BackedEnum",
            "Countable",
            "DateTimeInterface",
            "Iterator",
            "IteratorAggregate",
            "JsonSerializable",
            "Serializable",
            "Stringable",
            "Throwable",
            "Traversable",
            "UnitEnum",
        ]
        .iter()
        .any(|interface| interface.eq_ignore_ascii_case(name))
}

/// `sprintf('%s "%s" is not allowed.', $kind, $name)`.
fn not_allowed(kind: &str, name: &[u8]) -> Vec<u8> {
    [kind.as_bytes(), b" \"", name, b"\" is not allowed."].concat()
}

/// `The string "%s" is not the name of a valid enum case.`
pub(crate) fn not_an_enum_case(name: &[u8]) -> Vec<u8> {
    [
        b"The string \"".as_slice(),
        name,
        b"\" is not the name of a valid enum case.",
    ]
    .concat()
}

impl Allowed {
    /// `preg_match($this->regexp, $name)`.
    fn matches(&self, name: &[u8]) -> bool {
        self.pcre.is_match(name).unwrap_or(false)
    }

    /// `getConstant($name, $regexp)`.
    fn get_constant(&self, name: &[u8]) -> Result<Value, Error> {
        if !self.matches(name) {
            return Err(Error::runtime(not_allowed("Constant", name)));
        }
        constant(&self.constants, name)
    }

    /// `getEnumCase($name, $regexp)`.
    fn get_enum_case(&self, name: &[u8]) -> Result<Value, Error> {
        if !self.matches(name) {
            return Err(Error::runtime(not_allowed("Enum case", name)));
        }
        let value = constant(&self.constants, name)?;
        if let Value::Object(object) = &value
            && object.downcast_ref::<EnumCase>().is_some()
        {
            return Ok(value);
        }
        Err(Error::component(
            Exception::TypeError,
            not_an_enum_case(name),
        ))
    }

    /// `\…\ConstantFunctionProvider::$method($name, $regexp)`.
    fn compile_call(&self, method: &str, name: &[u8]) -> Vec<u8> {
        let mut out = format!("\\{CLASS}::{method}(").into_bytes();
        out.extend_from_slice(name);
        out.extend_from_slice(b", ");
        out.extend_from_slice(&export(&self.regexp));
        out.push(b')');
        out
    }

    fn compile_constant(&self, name: &[u8]) -> Vec<u8> {
        match parse_string_literal(name) {
            Some(literal) if self.matches(&literal) => {
                [b"\\constant(".as_slice(), name, b")"].concat()
            }
            Some(literal) => compile_not_allowed("Constant", &literal),
            None => self.compile_call("getConstant", name),
        }
    }

    fn compile_enum(&self, name: &[u8]) -> Vec<u8> {
        match parse_string_literal(name) {
            Some(literal) if self.matches(&literal) => [
                b"(\\constant(".as_slice(),
                name,
                b") instanceof \\UnitEnum ? \\constant(",
                name,
                b") : throw new \\",
                Exception::TypeError.name().as_bytes(),
                b"(",
                &export(&not_an_enum_case(&literal)),
                b"))",
            ]
            .concat(),
            Some(literal) => compile_not_allowed("Enum case", &literal),
            None => self.compile_call("getEnumCase", name),
        }
    }
}

/// `var_export($string, true)`.
fn export(string: &[u8]) -> Vec<u8> {
    php::var_export(&Value::String(PhpString::from(string.to_vec())))
}

/// The value of a string literal that `Compiler::string()` made; `None`
/// for other code.
fn parse_string_literal(code: &[u8]) -> Option<Vec<u8>> {
    let mut inner = code
        .strip_prefix(b"\"")?
        .strip_suffix(b"\"")?
        .iter()
        .copied();
    let mut out = Vec::new();
    while let Some(byte) = inner.next() {
        match byte {
            b'"' | b'$' => return None,
            b'\\' if inner.next() != Some(b'\\') => return None,
            byte => out.push(byte),
        }
    }
    Some(out)
}

/// `(throw new \…\RuntimeException('… is not allowed.'))`.
fn compile_not_allowed(kind: &str, name: &[u8]) -> Vec<u8> {
    [
        b"(throw new \\".as_slice(),
        Exception::RuntimeException.name().as_bytes(),
        b"(",
        &export(&not_allowed(kind, name)),
        b"))",
    ]
    .concat()
}

/// The only argument of `$method`, a PHP method with `first` parameters
/// before it.
fn argument<'a, T>(arguments: &'a [T], method: &str, before: usize) -> Result<&'a T, Error> {
    arguments.first().ok_or_else(|| {
        Error::new(
            Class::ArgumentCountError,
            format!(
                "Too few arguments to function {CLASS}::{method}(), {before} passed and exactly {} expected",
                before + 1
            ),
        )
    })
}

/// `$name` of `$method(array $arguments, string $name)`.
fn name_argument(arguments: &[Value], method: &str) -> Result<PhpString, Error> {
    let value = argument(arguments, method, 1)?;
    match value {
        Value::Null | Value::Array(_) => None,
        value => value.to_php_string(),
    }
    .ok_or_else(|| {
        Error::type_error(format!(
            "{CLASS}::{method}(): Argument #2 ($name) must be of type string, {} given",
            php::value_name(value)
        ))
    })
}

impl ExpressionFunctionProvider for ConstantFunctionProvider {
    fn functions(&self) -> Result<Vec<ExpressionFunction>, Error> {
        let allowed = [(); 4].map(|()| Arc::clone(&self.allowed));
        let [compile_constant, get_constant, compile_enum, get_enum] = allowed;
        Ok(vec![
            ExpressionFunction::new(
                "constant",
                move |arguments: &[PhpString]| {
                    let name = argument(arguments, "compileConstant", 0)?;
                    Ok(PhpString::from(
                        compile_constant.compile_constant(name.as_bytes()),
                    ))
                },
                move |_: &PhpArray, arguments: &[Value]| {
                    let name = name_argument(arguments, "evaluateConstant")?;
                    get_constant.get_constant(name.as_bytes())
                },
            ),
            ExpressionFunction::new(
                "enum",
                move |arguments: &[PhpString]| {
                    let name = argument(arguments, "compileEnum", 0)?;
                    Ok(PhpString::from(compile_enum.compile_enum(name.as_bytes())))
                },
                move |_: &PhpArray, arguments: &[Value]| {
                    let name = name_argument(arguments, "evaluateEnum")?;
                    get_enum.get_enum_case(name.as_bytes())
                },
            ),
        ])
    }
}
