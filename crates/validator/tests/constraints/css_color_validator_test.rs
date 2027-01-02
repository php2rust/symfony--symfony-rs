//! Port of CssColorValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CssColorValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{StdClass, StringableObject};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Names;
use php2rs_rustfony_validator::constraints::css_color::{
    CssColor, CssColorOptions, CssColorValidator,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

const STRINGABLE_VALUE: &str =
    "Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\StringableValue";

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CssColorValidator))
}

fn css_color(formats: impl Into<Names>, message: Option<&str>) -> CssColor {
    let options = CssColorOptions {
        formats: Some(formats.into()),
        message: message.map(str::to_owned),
        ..CssColorOptions::default()
    };
    match CssColor::new(options) {
        Ok(constraint) => constraint,
        Err(error) => panic!("{error:?}"),
    }
}

/// A provider value: a string, or `new StringableValue(...)`.
#[derive(Clone, Copy)]
enum Input {
    Str(&'static str),
    Stringable(&'static str),
}

impl Input {
    fn string(self) -> &'static str {
        match self {
            Self::Str(string) | Self::Stringable(string) => string,
        }
    }

    fn value(self) -> Value {
        match self {
            Self::Str(string) => Value::from(string),
            Self::Stringable(string) => {
                Value::new_object(StringableObject::new(STRINGABLE_VALUE, string))
            }
        }
    }
}

fn assert_valid(colors: &[Input], format: &str) -> Result<(), Error> {
    for color in colors {
        let mut test = test_case();
        test.validate(&color.value(), &css_color(format, None))?;
        test.assert_no_violation();
    }
    Ok(())
}

fn assert_invalid(colors: &[Input], formats: &[&str]) -> Result<(), Error> {
    for color in colors {
        let mut test = test_case();
        let constraint = css_color(
            Names::Many(formats.iter().map(|f| (*f).to_owned()).collect()),
            Some("myMessage"),
        );
        test.validate(&color.value(), &constraint)?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{}\"", color.string()).as_str())
            .set_code(CssColor::INVALID_FORMAT_ERROR)
            .assert_raised();
    }
    Ok(())
}

const NAMED: [&str; 4] = [
    CssColor::BASIC_NAMED_COLORS,
    CssColor::EXTENDED_NAMED_COLORS,
    CssColor::SYSTEM_COLORS,
    CssColor::KEYWORDS,
];

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &css_color(CssColor::HEX_LONG, None))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &css_color(CssColor::HEX_LONG, None))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &css_color(CssColor::HEX_LONG, None),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue { .. })
    ));
}

const VALID_ANY_COLOR: [Input; 13] = [
    Input::Str("#ABCDEF"),
    Input::Str("#ABCDEF00"),
    Input::Str("#F4B"),
    Input::Str("#F4B1"),
    Input::Str("black"),
    Input::Str("aliceblue"),
    Input::Str("Canvas"),
    Input::Str("transparent"),
    Input::Str("rgb(255, 255, 255)"),
    Input::Str("rgba(255, 255, 255, 0.3)"),
    Input::Str("hsl(0, 0%, 20%)"),
    Input::Str("hsla(0, 0%, 20%, 0.4)"),
    Input::Stringable("hsla(0, 0%, 20%, 0.4)"),
];

const VALID_HEX_LONG_COLORS: [Input; 5] = [
    Input::Str("#ABCDEF"),
    Input::Str("#abcdef"),
    Input::Str("#C0FFEE"),
    Input::Str("#c0ffee"),
    Input::Str("#501311"),
];

const VALID_HEX_LONG_COLORS_WITH_ALPHA: [Input; 5] = [
    Input::Str("#ABCDEF00"),
    Input::Str("#abcdef01"),
    Input::Str("#C0FFEE02"),
    Input::Str("#c0ffee03"),
    Input::Str("#501311FF"),
];

const VALID_HEX_SHORT_COLORS: [Input; 4] = [
    Input::Str("#F4B"),
    Input::Str("#FAB"),
    Input::Str("#f4b"),
    Input::Str("#fab"),
];

const VALID_HEX_SHORT_COLORS_WITH_ALPHA: [Input; 4] = [
    Input::Str("#F4B1"),
    Input::Str("#FAB1"),
    Input::Str("#f4b1"),
    Input::Str("#fab1"),
];

const VALID_BASIC_NAMED_COLORS: [Input; 32] = [
    Input::Str("black"),
    Input::Str("silver"),
    Input::Str("gray"),
    Input::Str("white"),
    Input::Str("maroon"),
    Input::Str("red"),
    Input::Str("purple"),
    Input::Str("fuchsia"),
    Input::Str("green"),
    Input::Str("lime"),
    Input::Str("olive"),
    Input::Str("yellow"),
    Input::Str("navy"),
    Input::Str("blue"),
    Input::Str("teal"),
    Input::Str("aqua"),
    Input::Str("BLACK"),
    Input::Str("SILVER"),
    Input::Str("GRAY"),
    Input::Str("WHITE"),
    Input::Str("MAROON"),
    Input::Str("RED"),
    Input::Str("PURPLE"),
    Input::Str("FUCHSIA"),
    Input::Str("GREEN"),
    Input::Str("LIME"),
    Input::Str("OLIVE"),
    Input::Str("YELLOW"),
    Input::Str("NAVY"),
    Input::Str("BLUE"),
    Input::Str("TEAL"),
    Input::Str("AQUA"),
];

const VALID_EXTENDED_NAMED_COLORS: [Input; 294] = [
    Input::Str("aliceblue"),
    Input::Str("antiquewhite"),
    Input::Str("aqua"),
    Input::Str("aquamarine"),
    Input::Str("azure"),
    Input::Str("beige"),
    Input::Str("bisque"),
    Input::Str("black"),
    Input::Str("blanchedalmond"),
    Input::Str("blue"),
    Input::Str("blueviolet"),
    Input::Str("brown"),
    Input::Str("burlywood"),
    Input::Str("cadetblue"),
    Input::Str("chartreuse"),
    Input::Str("chocolate"),
    Input::Str("coral"),
    Input::Str("cornflowerblue"),
    Input::Str("cornsilk"),
    Input::Str("crimson"),
    Input::Str("cyan"),
    Input::Str("darkblue"),
    Input::Str("darkcyan"),
    Input::Str("darkgoldenrod"),
    Input::Str("darkgray"),
    Input::Str("darkgreen"),
    Input::Str("darkgrey"),
    Input::Str("darkkhaki"),
    Input::Str("darkmagenta"),
    Input::Str("darkolivegreen"),
    Input::Str("darkorange"),
    Input::Str("darkorchid"),
    Input::Str("darkred"),
    Input::Str("darksalmon"),
    Input::Str("darkseagreen"),
    Input::Str("darkslateblue"),
    Input::Str("darkslategray"),
    Input::Str("darkslategrey"),
    Input::Str("darkturquoise"),
    Input::Str("darkviolet"),
    Input::Str("deeppink"),
    Input::Str("deepskyblue"),
    Input::Str("dimgray"),
    Input::Str("dimgrey"),
    Input::Str("dodgerblue"),
    Input::Str("firebrick"),
    Input::Str("floralwhite"),
    Input::Str("forestgreen"),
    Input::Str("fuchsia"),
    Input::Str("gainsboro"),
    Input::Str("ghostwhite"),
    Input::Str("gold"),
    Input::Str("goldenrod"),
    Input::Str("gray"),
    Input::Str("green"),
    Input::Str("greenyellow"),
    Input::Str("grey"),
    Input::Str("honeydew"),
    Input::Str("hotpink"),
    Input::Str("indianred"),
    Input::Str("indigo"),
    Input::Str("ivory"),
    Input::Str("khaki"),
    Input::Str("lavender"),
    Input::Str("lavenderblush"),
    Input::Str("lawngreen"),
    Input::Str("lemonchiffon"),
    Input::Str("lightblue"),
    Input::Str("lightcoral"),
    Input::Str("lightcyan"),
    Input::Str("lightgoldenrodyellow"),
    Input::Str("lightgray"),
    Input::Str("lightgreen"),
    Input::Str("lightgrey"),
    Input::Str("lightpink"),
    Input::Str("lightsalmon"),
    Input::Str("lightseagreen"),
    Input::Str("lightskyblue"),
    Input::Str("lightslategray"),
    Input::Str("lightslategrey"),
    Input::Str("lightsteelblue"),
    Input::Str("lightyellow"),
    Input::Str("lime"),
    Input::Str("limegreen"),
    Input::Str("linen"),
    Input::Str("magenta"),
    Input::Str("maroon"),
    Input::Str("mediumaquamarine"),
    Input::Str("mediumblue"),
    Input::Str("mediumorchid"),
    Input::Str("mediumpurple"),
    Input::Str("mediumseagreen"),
    Input::Str("mediumslateblue"),
    Input::Str("mediumspringgreen"),
    Input::Str("mediumturquoise"),
    Input::Str("mediumvioletred"),
    Input::Str("midnightblue"),
    Input::Str("mintcream"),
    Input::Str("mistyrose"),
    Input::Str("moccasin"),
    Input::Str("navajowhite"),
    Input::Str("navy"),
    Input::Str("oldlace"),
    Input::Str("olive"),
    Input::Str("olivedrab"),
    Input::Str("orange"),
    Input::Str("orangered"),
    Input::Str("orchid"),
    Input::Str("palegoldenrod"),
    Input::Str("palegreen"),
    Input::Str("paleturquoise"),
    Input::Str("palevioletred"),
    Input::Str("papayawhip"),
    Input::Str("peachpuff"),
    Input::Str("peru"),
    Input::Str("pink"),
    Input::Str("plum"),
    Input::Str("powderblue"),
    Input::Str("purple"),
    Input::Str("red"),
    Input::Str("rosybrown"),
    Input::Str("royalblue"),
    Input::Str("saddlebrown"),
    Input::Str("salmon"),
    Input::Str("sandybrown"),
    Input::Str("seagreen"),
    Input::Str("seashell"),
    Input::Str("sienna"),
    Input::Str("silver"),
    Input::Str("skyblue"),
    Input::Str("slateblue"),
    Input::Str("slategray"),
    Input::Str("slategrey"),
    Input::Str("snow"),
    Input::Str("springgreen"),
    Input::Str("steelblue"),
    Input::Str("tan"),
    Input::Str("teal"),
    Input::Str("thistle"),
    Input::Str("tomato"),
    Input::Str("turquoise"),
    Input::Str("violet"),
    Input::Str("wheat"),
    Input::Str("white"),
    Input::Str("whitesmoke"),
    Input::Str("yellow"),
    Input::Str("yellowgreen"),
    Input::Str("ALICEBLUE"),
    Input::Str("ANTIQUEWHITE"),
    Input::Str("AQUA"),
    Input::Str("AQUAMARINE"),
    Input::Str("AZURE"),
    Input::Str("BEIGE"),
    Input::Str("BISQUE"),
    Input::Str("BLACK"),
    Input::Str("BLANCHEDALMOND"),
    Input::Str("BLUE"),
    Input::Str("BLUEVIOLET"),
    Input::Str("BROWN"),
    Input::Str("BURLYWOOD"),
    Input::Str("CADETBLUE"),
    Input::Str("CHARTREUSE"),
    Input::Str("CHOCOLATE"),
    Input::Str("CORAL"),
    Input::Str("CORNFLOWERBLUE"),
    Input::Str("CORNSILK"),
    Input::Str("CRIMSON"),
    Input::Str("CYAN"),
    Input::Str("DARKBLUE"),
    Input::Str("DARKCYAN"),
    Input::Str("DARKGOLDENROD"),
    Input::Str("DARKGRAY"),
    Input::Str("DARKGREEN"),
    Input::Str("DARKGREY"),
    Input::Str("DARKKHAKI"),
    Input::Str("DARKMAGENTA"),
    Input::Str("DARKOLIVEGREEN"),
    Input::Str("DARKORANGE"),
    Input::Str("DARKORCHID"),
    Input::Str("DARKRED"),
    Input::Str("DARKSALMON"),
    Input::Str("DARKSEAGREEN"),
    Input::Str("DARKSLATEBLUE"),
    Input::Str("DARKSLATEGRAY"),
    Input::Str("DARKSLATEGREY"),
    Input::Str("DARKTURQUOISE"),
    Input::Str("DARKVIOLET"),
    Input::Str("DEEPPINK"),
    Input::Str("DEEPSKYBLUE"),
    Input::Str("DIMGRAY"),
    Input::Str("DIMGREY"),
    Input::Str("DODGERBLUE"),
    Input::Str("FIREBRICK"),
    Input::Str("FLORALWHITE"),
    Input::Str("FORESTGREEN"),
    Input::Str("FUCHSIA"),
    Input::Str("GAINSBORO"),
    Input::Str("GHOSTWHITE"),
    Input::Str("GOLD"),
    Input::Str("GOLDENROD"),
    Input::Str("GRAY"),
    Input::Str("GREEN"),
    Input::Str("GREENYELLOW"),
    Input::Str("GREY"),
    Input::Str("HONEYDEW"),
    Input::Str("HOTPINK"),
    Input::Str("INDIANRED"),
    Input::Str("INDIGO"),
    Input::Str("IVORY"),
    Input::Str("KHAKI"),
    Input::Str("LAVENDER"),
    Input::Str("LAVENDERBLUSH"),
    Input::Str("LAWNGREEN"),
    Input::Str("LEMONCHIFFON"),
    Input::Str("LIGHTBLUE"),
    Input::Str("LIGHTCORAL"),
    Input::Str("LIGHTCYAN"),
    Input::Str("LIGHTGOLDENRODYELLOW"),
    Input::Str("LIGHTGRAY"),
    Input::Str("LIGHTGREEN"),
    Input::Str("LIGHTGREY"),
    Input::Str("LIGHTPINK"),
    Input::Str("LIGHTSALMON"),
    Input::Str("LIGHTSEAGREEN"),
    Input::Str("LIGHTSKYBLUE"),
    Input::Str("LIGHTSLATEGRAY"),
    Input::Str("LIGHTSLATEGREY"),
    Input::Str("LIGHTSTEELBLUE"),
    Input::Str("LIGHTYELLOW"),
    Input::Str("LIME"),
    Input::Str("LIMEGREEN"),
    Input::Str("LINEN"),
    Input::Str("MAGENTA"),
    Input::Str("MAROON"),
    Input::Str("MEDIUMAQUAMARINE"),
    Input::Str("MEDIUMBLUE"),
    Input::Str("MEDIUMORCHID"),
    Input::Str("MEDIUMPURPLE"),
    Input::Str("MEDIUMSEAGREEN"),
    Input::Str("MEDIUMSLATEBLUE"),
    Input::Str("MEDIUMSPRINGGREEN"),
    Input::Str("MEDIUMTURQUOISE"),
    Input::Str("MEDIUMVIOLETRED"),
    Input::Str("MIDNIGHTBLUE"),
    Input::Str("MINTCREAM"),
    Input::Str("MISTYROSE"),
    Input::Str("MOCCASIN"),
    Input::Str("NAVAJOWHITE"),
    Input::Str("NAVY"),
    Input::Str("OLDLACE"),
    Input::Str("OLIVE"),
    Input::Str("OLIVEDRAB"),
    Input::Str("ORANGE"),
    Input::Str("ORANGERED"),
    Input::Str("ORCHID"),
    Input::Str("PALEGOLDENROD"),
    Input::Str("PALEGREEN"),
    Input::Str("PALETURQUOISE"),
    Input::Str("PALEVIOLETRED"),
    Input::Str("PAPAYAWHIP"),
    Input::Str("PEACHPUFF"),
    Input::Str("PERU"),
    Input::Str("PINK"),
    Input::Str("PLUM"),
    Input::Str("POWDERBLUE"),
    Input::Str("PURPLE"),
    Input::Str("RED"),
    Input::Str("ROSYBROWN"),
    Input::Str("ROYALBLUE"),
    Input::Str("SADDLEBROWN"),
    Input::Str("SALMON"),
    Input::Str("SANDYBROWN"),
    Input::Str("SEAGREEN"),
    Input::Str("SEASHELL"),
    Input::Str("SIENNA"),
    Input::Str("SILVER"),
    Input::Str("SKYBLUE"),
    Input::Str("SLATEBLUE"),
    Input::Str("SLATEGRAY"),
    Input::Str("SLATEGREY"),
    Input::Str("SNOW"),
    Input::Str("SPRINGGREEN"),
    Input::Str("STEELBLUE"),
    Input::Str("TAN"),
    Input::Str("TEAL"),
    Input::Str("THISTLE"),
    Input::Str("TOMATO"),
    Input::Str("TURQUOISE"),
    Input::Str("VIOLET"),
    Input::Str("WHEAT"),
    Input::Str("WHITE"),
    Input::Str("WHITESMOKE"),
    Input::Str("YELLOW"),
    Input::Str("YELLOWGREEN"),
];

const VALID_SYSTEM_COLORS: [Input; 51] = [
    Input::Str("Canvas"),
    Input::Str("CanvasText"),
    Input::Str("LinkText"),
    Input::Str("VisitedText"),
    Input::Str("ActiveText"),
    Input::Str("ButtonFace"),
    Input::Str("ButtonText"),
    Input::Str("ButtonBorder"),
    Input::Str("Field"),
    Input::Str("FieldText"),
    Input::Str("Highlight"),
    Input::Str("HighlightText"),
    Input::Str("SelectedItem"),
    Input::Str("SelectedItemText"),
    Input::Str("Mark"),
    Input::Str("MarkText"),
    Input::Str("GrayText"),
    Input::Str("canvas"),
    Input::Str("canvastext"),
    Input::Str("linktext"),
    Input::Str("visitedtext"),
    Input::Str("activetext"),
    Input::Str("buttonface"),
    Input::Str("buttontext"),
    Input::Str("buttonborder"),
    Input::Str("field"),
    Input::Str("fieldtext"),
    Input::Str("highlight"),
    Input::Str("highlighttext"),
    Input::Str("selecteditem"),
    Input::Str("selecteditemtext"),
    Input::Str("mark"),
    Input::Str("marktext"),
    Input::Str("graytext"),
    Input::Str("CANVAS"),
    Input::Str("CANVASTEXT"),
    Input::Str("LINKTEXT"),
    Input::Str("VISITEDTEXT"),
    Input::Str("ACTIVETEXT"),
    Input::Str("BUTTONFACE"),
    Input::Str("BUTTONTEXT"),
    Input::Str("BUTTONBORDER"),
    Input::Str("FIELD"),
    Input::Str("FIELDTEXT"),
    Input::Str("HIGHLIGHT"),
    Input::Str("HIGHLIGHTTEXT"),
    Input::Str("SELECTEDITEM"),
    Input::Str("SELECTEDITEMTEXT"),
    Input::Str("MARK"),
    Input::Str("MARKTEXT"),
    Input::Str("GRAYTEXT"),
];

const VALID_KEYWORDS: [Input; 2] = [Input::Str("transparent"), Input::Str("currentColor")];

const VALID_RGB: [Input; 13] = [
    Input::Str("rgb(0,      255,     243)"),
    Input::Str("rgb(255, 255, 255)"),
    Input::Str("rgb(0, 0, 0)"),
    Input::Str("rgb(0, 0, 255)"),
    Input::Str("rgb(255, 0, 0)"),
    Input::Str("rgb(122, 122, 122)"),
    Input::Str("rgb(66, 66, 66)"),
    Input::Str("rgb(255,255,255)"),
    Input::Str("rgb(0,0,0)"),
    Input::Str("rgb(0,0,255)"),
    Input::Str("rgb(255,0,0)"),
    Input::Str("rgb(122,122,122)"),
    Input::Str("rgb(66,66,66)"),
];

const VALID_RGBA: [Input; 22] = [
    Input::Str("rgba(255,0,0,1.00)"),
    Input::Str("rgba(   255,      255,     255,    0.3         )"),
    Input::Str("rgba(255,      255,     255,    0.3)"),
    Input::Str("rgba(255,      255,     255,    .3)"),
    Input::Str("rgba(255, 255, 255, 0.3)"),
    Input::Str("rgba(0, 0, 0, 0.3)"),
    Input::Str("rgba(0, 0, 255, 0.3)"),
    Input::Str("rgba(255, 0, 0, 0.3)"),
    Input::Str("rgba(122, 122, 122, 0.3)"),
    Input::Str("rgba(66, 66, 66, 0.3)"),
    Input::Str("rgba(255,255,255,0.3)"),
    Input::Str("rgba(0,0,0,0.3)"),
    Input::Str("rgba(0,0,255,0.3)"),
    Input::Str("rgba(255,0,0,0.3)"),
    Input::Str("rgba(122,122,122,0.3)"),
    Input::Str("rgba(66,66,66,0.3)"),
    Input::Str("rgba(255,255,255,1)"),
    Input::Str("rgba(0,0,0,0)"),
    Input::Str("rgba(0,0,255,1.0)"),
    Input::Str("rgba(255,0,0,0.3)"),
    Input::Str("rgba(122,122,122,.35)"),
    Input::Str("rgba(66,66,66,0.355)"),
];

const VALID_HSL: [Input; 10] = [
    Input::Str("hsl(0,    0%,   20%)"),
    Input::Str("hsl(     0,    0%,   20%     )"),
    Input::Str("hsl(0, 0%, 20%)"),
    Input::Str("hsl(0, 100%, 50%)"),
    Input::Str("hsl(147, 50%, 47%)"),
    Input::Str("hsl(46, 100%, 0%)"),
    Input::Str("hsl(0,0%,20%)"),
    Input::Str("hsl(0,100%,50%)"),
    Input::Str("hsl(147,50%,47%)"),
    Input::Str("hsl(46,100%,0%)"),
];

const VALID_HSLA: [Input; 17] = [
    Input::Str("hsla(120,50%,50%,1.000)"),
    Input::Str("hsla(   0,    0%,     20%,   0.4     )"),
    Input::Str("hsla(0,    0%,     20%,   0.4)"),
    Input::Str("hsla(0,    0%,     20%,   .4)"),
    Input::Str("hsla(0, 0%, 20%, 0.4)"),
    Input::Str("hsla(0, 100%, 50%, 0.4)"),
    Input::Str("hsla(147, 50%, 47%, 0.4)"),
    Input::Str("hsla(46, 100%, 0%, 0.4)"),
    Input::Str("hsla(0,0%,20%,0.4)"),
    Input::Str("hsla(0,100%,50%,0.4)"),
    Input::Str("hsla(147,50%,47%,0.4)"),
    Input::Str("hsla(46,100%,0%,0.4)"),
    Input::Str("hsla(0,0%,20%,1)"),
    Input::Str("hsla(0,100%,50%,0)"),
    Input::Str("hsla(147,50%,47%,1.0)"),
    Input::Str("hsla(46,100%,0%,.34)"),
    Input::Str("hsla(46,100%,0%,0.355)"),
];

const INVALID_HEX_COLORS: [Input; 15] = [
    Input::Str("ABCDEF"),
    Input::Str("abcdef"),
    Input::Str("#K0FFEE"),
    Input::Str("#k0ffee"),
    Input::Str("#_501311"),
    Input::Str("ABCDEF00"),
    Input::Str("abcdefcc"),
    Input::Str("#K0FFEE33"),
    Input::Str("#k0ffeecc"),
    Input::Str("#_50131100"),
    Input::Str("#FAℬ"),
    Input::Str("#Ⅎab"),
    Input::Str("#F4️⃣B"),
    Input::Str("#f(4)b"),
    Input::Str("#907;"),
];

const INVALID_SHORT_HEX_COLORS: [Input; 10] = [
    Input::Str("ABC"),
    Input::Str("ABCD"),
    Input::Str("abc"),
    Input::Str("abcd"),
    Input::Str("#K0F"),
    Input::Str("#K0FF"),
    Input::Str("#k0f"),
    Input::Str("#k0ff"),
    Input::Str("#_50"),
    Input::Str("#_501"),
];

const INVALID_NAMED_COLORS: [Input; 7] = [
    Input::Str("fabpot"),
    Input::Str("ngrekas"),
    Input::Str("symfony"),
    Input::Str("FABPOT"),
    Input::Str("NGREKAS"),
    Input::Str("SYMFONY"),
    Input::Stringable("SYMFONY"),
];

const INVALID_RGB: [Input; 4] = [
    Input::Str("rgb(999,999,999)"),
    Input::Str("rgb(-99,-99,-99)"),
    Input::Str("rgb(a,b,c)"),
    Input::Str("rgb(99 99, 9 99, 99 9)"),
];

const INVALID_RGBA: [Input; 5] = [
    Input::Str("rgba(255,0,0,1.01)"),
    Input::Str("rgba(999,999,999,999)"),
    Input::Str("rgba(-99,-99,-99,-99)"),
    Input::Str("rgba(a,b,c,d)"),
    Input::Str("rgba(99 99, 9 99, 99 9, . 9)"),
];

const INVALID_HSL: [Input; 5] = [
    Input::Str("hsl(1000, 1000%, 20000%)"),
    Input::Str("hsl(-100, -10%, -2%)"),
    Input::Str("hsl(a, b, c)"),
    Input::Str("hsl(a, b%, c%)"),
    Input::Str("hsl( 99 99% , 9 99% , 99 9%)"),
];

const INVALID_HSLA: [Input; 6] = [
    Input::Str("hsla(120,50%,50%,1.001)"),
    Input::Str("hsla(1000, 1000%, 20000%, 999)"),
    Input::Str("hsla(-100, -10%, -2%, 999)"),
    Input::Str("hsla(a, b, c, d)"),
    Input::Str("hsla(a, b%, c%, d)"),
    Input::Str("hsla( 9 99% , 99 9% , 9 %"),
];

#[test]
fn testValidAnyColor() -> Result<(), Error> {
    for color in VALID_ANY_COLOR {
        let mut test = test_case();
        let constraint = match CssColor::new(CssColorOptions::default()) {
            Ok(constraint) => constraint,
            Err(error) => panic!("{error:?}"),
        };
        test.validate(&color.value(), &constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidAnyColorWithNewLine() -> Result<(), Error> {
    for color in VALID_ANY_COLOR {
        let mut test = test_case();
        test.validate(
            &Value::from(format!("{}\n", color.string()).as_str()),
            &css_color(Names::Many(Vec::new()), Some("myMessage")),
        )?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{}\n\"", color.string()).as_str())
            .set_code(CssColor::INVALID_FORMAT_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testValidHexLongColors() -> Result<(), Error> {
    assert_valid(&VALID_HEX_LONG_COLORS, CssColor::HEX_LONG)
}

#[test]
fn testValidHexLongColorsWithAlpha() -> Result<(), Error> {
    assert_valid(
        &VALID_HEX_LONG_COLORS_WITH_ALPHA,
        CssColor::HEX_LONG_WITH_ALPHA,
    )
}

#[test]
fn testValidHexShortColors() -> Result<(), Error> {
    assert_valid(&VALID_HEX_SHORT_COLORS, CssColor::HEX_SHORT)
}

#[test]
fn testValidHexShortColorsWithAlpha() -> Result<(), Error> {
    assert_valid(
        &VALID_HEX_SHORT_COLORS_WITH_ALPHA,
        CssColor::HEX_SHORT_WITH_ALPHA,
    )
}

#[test]
fn testValidBasicNamedColors() -> Result<(), Error> {
    assert_valid(&VALID_BASIC_NAMED_COLORS, CssColor::BASIC_NAMED_COLORS)
}

#[test]
fn testValidExtendedNamedColors() -> Result<(), Error> {
    assert_valid(
        &VALID_EXTENDED_NAMED_COLORS,
        CssColor::EXTENDED_NAMED_COLORS,
    )
}

#[test]
fn testValidSystemColors() -> Result<(), Error> {
    assert_valid(&VALID_SYSTEM_COLORS, CssColor::SYSTEM_COLORS)
}

#[test]
fn testValidKeywords() -> Result<(), Error> {
    assert_valid(&VALID_KEYWORDS, CssColor::KEYWORDS)
}

#[test]
fn testValidRGB() -> Result<(), Error> {
    assert_valid(&VALID_RGB, CssColor::RGB)
}

#[test]
fn testValidRGBA() -> Result<(), Error> {
    assert_valid(&VALID_RGBA, CssColor::RGBA)
}

#[test]
fn testValidHSL() -> Result<(), Error> {
    assert_valid(&VALID_HSL, CssColor::HSL)
}

#[test]
fn testValidHSLA() -> Result<(), Error> {
    assert_valid(&VALID_HSLA, CssColor::HSLA)
}

#[test]
fn testInvalidHexColors() -> Result<(), Error> {
    assert_invalid(
        &INVALID_HEX_COLORS,
        &[CssColor::HEX_LONG, CssColor::HEX_LONG_WITH_ALPHA],
    )
}

#[test]
fn testInvalidShortHexColors() -> Result<(), Error> {
    assert_invalid(
        &INVALID_SHORT_HEX_COLORS,
        &[CssColor::HEX_SHORT, CssColor::HEX_SHORT_WITH_ALPHA],
    )
}

#[test]
fn testInvalidNamedColors() -> Result<(), Error> {
    assert_invalid(&INVALID_NAMED_COLORS, &NAMED)
}

#[test]
fn testInvalidRGB() -> Result<(), Error> {
    assert_invalid(&INVALID_RGB, &NAMED)
}

#[test]
fn testInvalidRGBA() -> Result<(), Error> {
    assert_invalid(&INVALID_RGBA, &NAMED)
}

#[test]
fn testInvalidHSL() -> Result<(), Error> {
    assert_invalid(&INVALID_HSL, &NAMED)
}

#[test]
fn testInvalidHSLA() -> Result<(), Error> {
    assert_invalid(&INVALID_HSLA, &NAMED)
}

/// `getInvalidFormats`: `'as string'` and `'as array'`.
#[test]
fn testUnknownFormatAsStringThrowsException() {
    let message = "The \"formats\" parameter value is not valid. It must contain one or more of the following values: \"hex_long, hex_long_with_alpha, hex_short, hex_short_with_alpha, basic_named_colors, extended_named_colors, system_colors, keywords, rgb, rgba, hsl, hsla\".";
    for formats in [
        Names::from("Unknown Format"),
        Names::Many(vec!["Unknown Format".to_owned()]),
    ] {
        let result = CssColor::new(CssColorOptions {
            formats: Some(formats),
            ..CssColorOptions::default()
        });
        let Err(error) = result else {
            panic!("expected an InvalidArgumentException");
        };
        assert!(matches!(error.class, Class::InvalidArgument));
        assert_eq!(error.message, message);
    }
}
