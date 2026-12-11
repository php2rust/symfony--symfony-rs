//! Port of Symfony\Component\Validator\Constraints\Xml.php and
//! XmlValidator.php: a well-formed XML string, optionally valid against an
//! XSD schema.
//!
//! The document is read with php-dom's `loadXML()` (feature `xml`; without
//! it, `new Xml()` gives upstream's `LogicException` for the missing
//! `simplexml` extension). The schema is read from its file and checked
//! with php-dom's `schemaValidateSource()`: libxml's errors for a schema it
//! rejects name the schema file, which upstream reports as an invalid XSD
//! file; here a schema that does not parse is that case. php-dom never
//! reads the network, so `schemaFlags` (always with `LIBXML_NONET`) change
//! nothing. A document or schema php-dom does not support (a DTD, an
//! external entity) is refused with a `RuntimeException` naming why.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Xml.php Constraints/XmlValidator.php

use php_value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// libxml's `LIBXML_NOENT`.
pub const LIBXML_NOENT: i64 = 2;
/// libxml's `LIBXML_DTDLOAD`.
pub const LIBXML_DTDLOAD: i64 = 4;
/// libxml's `LIBXML_NONET`.
pub const LIBXML_NONET: i64 = 2048;

/// The named arguments of `new Xml(...)`.
#[derive(Debug, Clone, Default)]
pub struct XmlOptions {
    pub format_message: Option<String>,
    pub schema_message: Option<String>,
    pub too_large_message: Option<String>,
    pub schema_path: Option<String>,
    pub schema_flags: Option<i64>,
    pub max_size: Option<i64>,
    pub common: Common,
}

/// `Xml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Xml {
    pub base: ConstraintBase,
    pub format_message: String,
    pub schema_message: String,
    pub too_large_message: String,
    pub schema_path: Option<String>,
    pub schema_flags: i64,
    pub max_size: i64,
}

impl Xml {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Xml";

    pub const INVALID_XML_ERROR: &'static str = "0355230a-97b8-49da-b8cd-985bf3345bcf";
    pub const INVALID_SCHEMA_ERROR: &'static str = "1c2ab9d4-7d20-4f0c-83a3-3f2e6b34d7e1";
    pub const TOO_LARGE_ERROR: &'static str = "6f1aa7a3-7d4d-4f1b-9c45-1f9c2d8f3b9b";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::INVALID_XML_ERROR, "INVALID_XML_ERROR"),
        (Self::INVALID_SCHEMA_ERROR, "INVALID_SCHEMA_ERROR"),
        (Self::TOO_LARGE_ERROR, "TOO_LARGE_ERROR"),
    ];

    /// `new Xml(...)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` without the `xml` feature; a
    /// `ConstraintDefinitionException` for `LIBXML_NOENT` or
    /// `LIBXML_DTDLOAD` in the schema flags or a maximum size below 1; an
    /// `InvalidArgumentException` for a schema file that cannot be read.
    pub fn new(options: XmlOptions) -> Result<Self, Error> {
        if !cfg!(feature = "xml") {
            return Err(Error::new(
                Class::Logic,
                "The \"simplexml\" extension is required to use the Xml constraint.",
            ));
        }
        let schema_flags = options.schema_flags.unwrap_or(0);
        let max_size = options.max_size.unwrap_or(5 * 1024 * 1024);
        let definition = |message: &str| Error::new(Class::ConstraintDefinition, message);
        if schema_flags & LIBXML_NOENT != 0 {
            return Err(definition(
                "The \"schemaFlags\" option must not include LIBXML_NOENT as it enables XML external entity substitution.",
            ));
        }
        if schema_flags & LIBXML_DTDLOAD != 0 {
            return Err(definition(
                "The \"schemaFlags\" option must not include LIBXML_DTDLOAD as it enables loading of external DTDs.",
            ));
        }
        if max_size < 1 {
            return Err(definition(
                "The \"maxSize\" option must be a positive integer.",
            ));
        }

        let constraint = Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            format_message: options
                .format_message
                .unwrap_or_else(|| "This value is not valid XML.".to_owned()),
            schema_message: options.schema_message.unwrap_or_else(|| {
                "This value does not conform to the expected XSD schema.".to_owned()
            }),
            too_large_message: options.too_large_message.unwrap_or_else(|| {
                "This XML payload is too large ({{ size }} bytes): it exceeds the limit of {{ limit }} bytes."
                    .to_owned()
            }),
            schema_path: options.schema_path,
            schema_flags: schema_flags | LIBXML_NONET,
            max_size,
        };

        if let Some(schema_path) = &constraint.schema_path
            && php_value::path::to_path(schema_path.as_bytes())
                .is_none_or(|path| std::fs::File::open(path).is_err())
        {
            return Err(Error::new(
                Class::InvalidArgument,
                format!("The XSD schema file \"{schema_path}\" does not exist or is unreadable."),
            ));
        }
        Ok(constraint)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("formatMessage", Value::from(self.format_message.as_str()));
        properties.insert("schemaMessage", Value::from(self.schema_message.as_str()));
        properties.insert(
            "tooLargeMessage",
            Value::from(self.too_large_message.as_str()),
        );
        properties.insert(
            "schemaPath",
            self.schema_path.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert("schemaFlags", Value::Int(self.schema_flags));
        properties.insert("maxSize", Value::Int(self.max_size));
        properties
    }
}

impl ClassName for Xml {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Xml {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `XmlValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct XmlValidator;

impl ConstraintValidatorInterface for XmlValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Xml>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        let length = i64::try_from(value.len()).unwrap_or(i64::MAX);
        if length > constraint.max_size {
            context
                .build_violation(constraint.too_large_message.as_str())?
                .set_parameter("{{ size }}", Value::from(length.to_string()))
                .set_parameter("{{ limit }}", Value::from(constraint.max_size.to_string()))
                .set_code(Xml::TOO_LARGE_ERROR)
                .add_violation()?;
            return Ok(());
        }

        #[cfg(feature = "xml")]
        dom::validate(&value, constraint, context)?;
        #[cfg(not(feature = "xml"))]
        let _ = context;
        Ok(())
    }
}

#[cfg(feature = "xml")]
mod dom {
    use php_dom::{LoadError, LoadOptions, SchemaError, load_xml};
    use php_value::{PhpString, Value};

    use super::Xml;
    use crate::constraint_validator::{Format, format_value};
    use crate::context::execution_context::ExecutionContext;
    use crate::exception::{Class, Error};

    fn refused(what: &str, refusal: &impl std::fmt::Display) -> Error {
        Error::new(
            Class::Runtime,
            format!("{what} is not supported: {refusal}"),
        )
    }

    /// The well-formedness check and the schema validation.
    pub(super) fn validate(
        value: &PhpString,
        constraint: &Xml,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        // First, check if XML is well-formed
        let document = match load_xml(
            value.as_bytes(),
            LoadOptions {
                validate_on_parse: false,
            },
        ) {
            Ok(loaded) => loaded.document,
            Err(LoadError::Empty) => None,
            Err(LoadError::Refused(refusal)) => return Err(refused("This XML document", &refusal)),
        };
        let Some(document) = document else {
            context
                .build_violation(constraint.format_message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value.clone()), Format::NONE),
                )
                .set_code(Xml::INVALID_XML_ERROR)
                .add_violation()?;
            return Ok(());
        };

        // Second, validate against XML Schema if schemaPath provided
        let Some(schema_path) = constraint.schema_path.as_deref().filter(|p| !p.is_empty()) else {
            return Ok(());
        };
        let unreadable = |reason: &dyn std::fmt::Display| {
            Error::new(
                Class::Runtime,
                format!("The XSD schema file \"{schema_path}\" cannot be read: {reason}"),
            )
        };
        let Some(path) = php_value::path::to_path(schema_path.as_bytes()) else {
            return Err(unreadable(&"not a path"));
        };
        let schema_path = std::fs::canonicalize(&path).map_or_else(
            |_| schema_path.to_owned(),
            |real| String::from_utf8_lossy(&php_value::path::from_path(&real)).into_owned(),
        );
        let source = std::fs::read(&path).map_err(|e| unreadable(&e))?;
        let directory = path.parent().map(std::path::Path::to_path_buf);
        let mut resolve = |location: &str| {
            let directory = directory.as_ref()?;
            std::fs::read(directory.join(location)).ok()
        };
        let schema = match php_dom::Schema::parse(&source, &mut resolve) {
            Ok(schema) => schema,
            Err(SchemaError::Invalid(_)) => {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!("The XSD schema file \"{schema_path}\" is not valid."),
                ));
            }
            Err(SchemaError::Refused(refusal)) => {
                return Err(refused("This XSD schema", &refusal));
            }
        };
        let validation = schema
            .validate(&document, None)
            .map_err(|refusal| refused("This XML document", &refusal))?;
        if validation.valid {
            return Ok(());
        }
        for error in validation.errors {
            context
                .build_violation(constraint.schema_message.as_str())?
                .set_parameter("{{ error }}", Value::from(error.message.as_str()))
                .set_parameter("{{ line }}", Value::Int(i64::from(error.line)))
                .set_code(Xml::INVALID_SCHEMA_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
