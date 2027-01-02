//! Port of Symfony\Component\Validator\Constraints\CssColor.php and
//! CssColorValidator.php: a CSS color in one of the allowed formats.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/CssColor.php Constraints/CssColorValidator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::regex::preg_match;
use crate::constraints::{ClassName, Common, Names, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The named arguments of `new CssColor(...)`.
#[derive(Debug, Clone, Default)]
pub struct CssColorOptions {
    /// `array|string $formats = []`; `None` is the default `[]`.
    pub formats: Option<Names>,
    pub message: Option<String>,
    pub common: Common,
}

/// `CssColor`.
#[derive(Debug, Clone, PartialEq)]
pub struct CssColor {
    pub base: ConstraintBase,
    pub message: String,
    pub formats: Names,
}

impl CssColor {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\CssColor";

    pub const HEX_LONG: &'static str = "hex_long";
    pub const HEX_LONG_WITH_ALPHA: &'static str = "hex_long_with_alpha";
    pub const HEX_SHORT: &'static str = "hex_short";
    pub const HEX_SHORT_WITH_ALPHA: &'static str = "hex_short_with_alpha";
    pub const BASIC_NAMED_COLORS: &'static str = "basic_named_colors";
    pub const EXTENDED_NAMED_COLORS: &'static str = "extended_named_colors";
    pub const SYSTEM_COLORS: &'static str = "system_colors";
    pub const KEYWORDS: &'static str = "keywords";
    pub const RGB: &'static str = "rgb";
    pub const RGBA: &'static str = "rgba";
    pub const HSL: &'static str = "hsl";
    pub const HSLA: &'static str = "hsla";
    pub const INVALID_FORMAT_ERROR: &'static str = "454ab47b-aacf-4059-8f26-184b2dc9d48d";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_FORMAT_ERROR, "INVALID_FORMAT_ERROR")];

    /// `$validationModes`.
    const VALIDATION_MODES: [&'static str; 12] = [
        Self::HEX_LONG,
        Self::HEX_LONG_WITH_ALPHA,
        Self::HEX_SHORT,
        Self::HEX_SHORT_WITH_ALPHA,
        Self::BASIC_NAMED_COLORS,
        Self::EXTENDED_NAMED_COLORS,
        Self::SYSTEM_COLORS,
        Self::KEYWORDS,
        Self::RGB,
        Self::RGBA,
        Self::HSL,
        Self::HSLA,
    ];

    /// `new CssColor(...)`.
    pub fn new(options: CssColorOptions) -> Result<Self, Error> {
        let invalid = || {
            Error::new(
                Class::InvalidArgument,
                format!(
                    "The \"formats\" parameter value is not valid. It must contain one or more of the following values: \"{}\".",
                    Self::VALIDATION_MODES.join(", ")
                ),
            )
        };

        let all = || Names::Many(Self::VALIDATION_MODES.map(str::to_owned).to_vec());
        let formats = match options.formats {
            // `!$formats`: no formats, `[]`, `''` or `'0'`.
            None => all(),
            Some(Names::Many(formats)) if formats.is_empty() => all(),
            Some(Names::One(format)) if format.is_empty() || format == "0" => all(),
            Some(Names::Many(formats)) => {
                if !Self::VALIDATION_MODES
                    .iter()
                    .any(|mode| formats.iter().any(|format| format == mode))
                {
                    return Err(invalid());
                }
                Names::Many(formats)
            }
            Some(Names::One(format)) => {
                if !Self::VALIDATION_MODES.contains(&format.as_str()) {
                    return Err(invalid());
                }
                Names::Many(vec![format])
            }
        };

        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid CSS color.".to_owned()),
            formats,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("formats", self.formats.to_value());
        properties
    }
}

impl ClassName for CssColor {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(CssColor {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

const PATTERN_HEX_LONG: &str = r"/^#[0-9a-f]{6}$/iD";
const PATTERN_HEX_LONG_WITH_ALPHA: &str = r"/^#[0-9a-f]{8}$/iD";
const PATTERN_HEX_SHORT: &str = r"/^#[0-9a-f]{3}$/iD";
const PATTERN_HEX_SHORT_WITH_ALPHA: &str = r"/^#[0-9a-f]{4}$/iD";
const PATTERN_BASIC_NAMED_COLORS: &str = r"/^(black|silver|gray|white|maroon|red|purple|fuchsia|green|lime|olive|yellow|navy|blue|teal|aqua)$/iD";
const PATTERN_EXTENDED_NAMED_COLORS: &str = r"/^(aliceblue|antiquewhite|aqua|aquamarine|azure|beige|bisque|black|blanchedalmond|blue|blueviolet|brown|burlywood|cadetblue|chartreuse|chocolate|coral|cornflowerblue|cornsilk|crimson|cyan|darkblue|darkcyan|darkgoldenrod|darkgray|darkgreen|darkgrey|darkkhaki|darkmagenta|darkolivegreen|darkorange|darkorchid|darkred|darksalmon|darkseagreen|darkslateblue|darkslategray|darkslategrey|darkturquoise|darkviolet|deeppink|deepskyblue|dimgray|dimgrey|dodgerblue|firebrick|floralwhite|forestgreen|fuchsia|gainsboro|ghostwhite|gold|goldenrod|gray|green|greenyellow|grey|honeydew|hotpink|indianred|indigo|ivory|khaki|lavender|lavenderblush|lawngreen|lemonchiffon|lightblue|lightcoral|lightcyan|lightgoldenrodyellow|lightgray|lightgreen|lightgrey|lightpink|lightsalmon|lightseagreen|lightskyblue|lightslategray|lightslategrey|lightsteelblue|lightyellow|lime|limegreen|linen|magenta|maroon|mediumaquamarine|mediumblue|mediumorchid|mediumpurple|mediumseagreen|mediumslateblue|mediumspringgreen|mediumturquoise|mediumvioletred|midnightblue|mintcream|mistyrose|moccasin|navajowhite|navy|oldlace|olive|olivedrab|orange|orangered|orchid|palegoldenrod|palegreen|paleturquoise|palevioletred|papayawhip|peachpuff|peru|pink|plum|powderblue|purple|red|rosybrown|royalblue|saddlebrown|salmon|sandybrown|seagreen|seashell|sienna|silver|skyblue|slateblue|slategray|slategrey|snow|springgreen|steelblue|tan|teal|thistle|tomato|turquoise|violet|wheat|white|whitesmoke|yellow|yellowgreen)$/iD";
const PATTERN_SYSTEM_COLORS: &str = r"/^(Canvas|CanvasText|LinkText|VisitedText|ActiveText|ButtonFace|ButtonText|ButtonBorder|Field|FieldText|Highlight|HighlightText|SelectedItem|SelectedItemText|Mark|MarkText|GrayText)$/iD";
const PATTERN_KEYWORDS: &str = r"/^(transparent|currentColor)$/iD";
const PATTERN_RGB: &str = r"/^rgb\(\s*(0|255|25[0-4]|2[0-4]\d|1\d\d|0?\d?\d),\s*(0|255|25[0-4]|2[0-4]\d|1\d\d|0?\d?\d),\s*(0|255|25[0-4]|2[0-4]\d|1\d\d|0?\d?\d)\s*\)$/iD";
const PATTERN_RGBA: &str = r"/^rgba\(\s*(0|255|25[0-4]|2[0-4]\d|1\d\d|0?\d?\d),\s*(0|255|25[0-4]|2[0-4]\d|1\d\d|0?\d?\d),\s*(0|255|25[0-4]|2[0-4]\d|1\d\d|0?\d?\d),\s*(0|0?\.\d+|1(\.0+)?)\s*\)$/iD";
const PATTERN_HSL: &str = r"/^hsl\(\s*(0|360|35\d|3[0-4]\d|[12]\d\d|0?\d?\d),\s*(0|100|\d{1,2})%,\s*(0|100|\d{1,2})%\s*\)$/iD";
const PATTERN_HSLA: &str = r"/^hsla\(\s*(0|360|35\d|3[0-4]\d|[12]\d\d|0?\d?\d),\s*(0|100|\d{1,2})%,\s*(0|100|\d{1,2})%,\s*(0|0?\.\d+|1(\.0+)?)\s*\)$/iD";

/// `CssColorValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CssColorValidator;

impl CssColorValidator {
    /// `COLOR_PATTERNS`.
    const COLOR_PATTERNS: [(&'static str, &'static str); 12] = [
        (CssColor::HEX_LONG, PATTERN_HEX_LONG),
        (CssColor::HEX_LONG_WITH_ALPHA, PATTERN_HEX_LONG_WITH_ALPHA),
        (CssColor::HEX_SHORT, PATTERN_HEX_SHORT),
        (CssColor::HEX_SHORT_WITH_ALPHA, PATTERN_HEX_SHORT_WITH_ALPHA),
        (CssColor::BASIC_NAMED_COLORS, PATTERN_BASIC_NAMED_COLORS),
        (
            CssColor::EXTENDED_NAMED_COLORS,
            PATTERN_EXTENDED_NAMED_COLORS,
        ),
        (CssColor::SYSTEM_COLORS, PATTERN_SYSTEM_COLORS),
        (CssColor::KEYWORDS, PATTERN_KEYWORDS),
        (CssColor::RGB, PATTERN_RGB),
        (CssColor::RGBA, PATTERN_RGBA),
        (CssColor::HSL, PATTERN_HSL),
        (CssColor::HSLA, PATTERN_HSLA),
    ];
}

impl ConstraintValidatorInterface for CssColorValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<CssColor>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        let value = match value {
            Value::String(string) => string.clone(),
            Value::Object(object) if object.is_stringable() => {
                value.to_php_string_or_stringable().unwrap_or_default()
            }
            _ => return Err(Error::unexpected_value(value, "string")),
        };

        // `array_intersect_key(self::COLOR_PATTERNS, array_flip($formats))`
        // keeps the order of COLOR_PATTERNS.
        let formats = constraint.formats.as_slice();
        for (_, regex) in Self::COLOR_PATTERNS
            .iter()
            .filter(|(format, _)| formats.iter().any(|f| f == format))
        {
            if preg_match(regex, value.as_bytes())? == Some(true) {
                return Ok(());
            }
        }

        context
            .build_violation(constraint.message.as_str())?
            .set_parameter(
                "{{ value }}",
                format_value(&Value::String(value), Format::NONE),
            )
            .set_code(CssColor::INVALID_FORMAT_ERROR)
            .add_violation()?;
        Ok(())
    }
}
