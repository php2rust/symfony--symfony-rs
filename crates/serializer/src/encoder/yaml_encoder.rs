//! Port of Symfony\Component\Serializer\Encoder\YamlEncoder.php: encodes
//! YAML data with the YAML component's dumper and parser (feature `yaml`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Encoder/YamlEncoder.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_yaml::Flags;
use symfony_yaml::dumper::Dumper;
use symfony_yaml::inline::Environment;
use symfony_yaml::parser::Parser;

use super::{DecoderInterface, EncoderInterface};
use crate::exception::Error;
use crate::mapping::array_merge;
use crate::{Context, Result, SerializerComponent};

/// `YamlEncoder::FORMAT`.
pub const FORMAT: &str = "yaml";
/// `YamlEncoder::ALTERNATIVE_FORMAT`.
const ALTERNATIVE_FORMAT: &str = "yml";
/// `YamlEncoder::PRESERVE_EMPTY_OBJECTS`.
pub const PRESERVE_EMPTY_OBJECTS: &str = "preserve_empty_objects";
/// `YamlEncoder::YAML_INDENTATION`: the amount of spaces to indent nested
/// nodes; only in the constructor.
pub const YAML_INDENTATION: &str = "yaml_indentation";
/// `YamlEncoder::YAML_INLINE`.
pub const YAML_INLINE: &str = "yaml_inline";
/// `YamlEncoder::YAML_INDENT`: the initial indentation of the root.
pub const YAML_INDENT: &str = "yaml_indent";
/// `YamlEncoder::YAML_FLAGS`.
pub const YAML_FLAGS: &str = "yaml_flags";

/// `YamlEncoder`.
#[derive(Debug)]
pub struct YamlEncoder {
    dumper: Dumper,
    parser: Mutex<Parser>,
    default_context: PhpArray,
}

fn defaults() -> PhpArray {
    let mut defaults = PhpArray::new();
    defaults.insert(YAML_INLINE, Value::Int(0));
    defaults.insert(YAML_INDENT, Value::Int(0));
    defaults.insert(YAML_FLAGS, Value::Int(0));
    defaults
}

/// What the YAML component throws, as PHP code sees it.
fn yaml_error(class: &str, message: &str) -> Error {
    Error::php(Thrown::new(class, message, 0))
}

fn int(context: &Context, key: &str) -> i64 {
    context
        .get(&Key::from(key))
        .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "PHP's int flags"
)]
const fn flags(value: i64) -> Flags {
    Flags(value as u32)
}

impl YamlEncoder {
    /// `new YamlEncoder(null, null, $defaultContext)`: the default dumper
    /// (with `yaml_indentation` spaces when given) and parser.
    ///
    /// # Errors
    ///
    /// The dumper's `InvalidArgumentException` for an indentation below 1.
    pub fn new(default_context: &PhpArray) -> Result<Self> {
        let mut default_context = default_context.clone();
        // `new Dumper()` indents with 4 spaces.
        let indentation = default_context
            .remove(&Key::from(YAML_INDENTATION))
            .map_or(4, |indentation| {
                php2rs_compatibility_tools::value::ops::to_int(&indentation)
            });
        // PHP's `unserialize()` creates any declared class; here the
        // parser knows PHP's own `stdClass`.
        let mut environment = Environment::new();
        environment.classes.allow("stdClass");
        let environment = Arc::new(environment);
        let dumper = Dumper::with_environment(environment.clone(), indentation)
            .map_err(|e| yaml_error("InvalidArgumentException", &e.message))?;
        Ok(Self {
            dumper,
            parser: Mutex::new(Parser::with_environment(environment)),
            default_context: array_merge(&defaults(), &default_context),
        })
    }
}

impl EncoderInterface for YamlEncoder {
    fn encode(&self, data: &Value, _format: &str, context: &Context) -> Result<PhpString> {
        let context = array_merge(&self.default_context, context);
        let mut yaml_flags = int(&context, YAML_FLAGS);
        if crate::php::non_null(&context, PRESERVE_EMPTY_OBJECTS).is_some_and(Value::is_truthy) {
            yaml_flags |= i64::from(Flags::DUMP_OBJECT_AS_MAP.0);
        }
        let indent = usize::try_from(int(&context, YAML_INDENT)).unwrap_or(0);
        self.dumper
            .dump(data, int(&context, YAML_INLINE), indent, flags(yaml_flags))
            .map_err(|e| yaml_error(e.class(), e.message()))
    }

    fn supports_encoding(&self, format: &str, _context: &Context) -> bool {
        format == FORMAT || format == ALTERNATIVE_FORMAT
    }
}

impl DecoderInterface for YamlEncoder {
    fn decode(&self, data: &[u8], _format: &str, context: &Context) -> Result<Value> {
        let context = array_merge(&self.default_context, context);
        let mut parser = self.parser.lock().unwrap_or_else(PoisonError::into_inner);
        parser
            .parse(data, flags(int(&context, YAML_FLAGS)))
            .map_err(|e| {
                let message = e.get_message().to_string_lossy().into_owned();
                Error::not_encodable(message.as_str()).with_previous(yaml_error(
                    "Symfony\\Component\\Yaml\\Exception\\ParseException",
                    &message,
                ))
            })
    }

    fn supports_decoding(&self, format: &str, _context: &Context) -> bool {
        format == FORMAT || format == ALTERNATIVE_FORMAT
    }
}

impl SerializerComponent for YamlEncoder {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Encoder\\YamlEncoder".to_owned()
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }
}
