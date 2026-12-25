//! Port of the `AnsiColorMode` tests.
//!
//! Upstream: symfony/console Tests/Output/AnsiColorModeTest.php

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::output::ansi_color_mode::AnsiColorMode;
use rstest::rstest;

type R = Result<(), ConsoleError>;

/// `provideColorsConversion()`: each color and its Ansi4 code.
#[rstest]
#[case::c606702("#606702", 0)]
#[case::f40502("#f40502", 1)]
#[case::c2a2a2a("#2a2a2a", 0)]
#[case::c57f70f("#57f70f", 2)]
#[case::eec7fa("#eec7fa", 7)]
#[case::a8a8a8("#a8a8a8", 7)]
#[case::c000000("#000000", 0)]
#[case::ffffff("#ffffff", 7)]
fn testColorsConversionToAnsi4(#[case] color_hex: &str, #[case] ansi4: i64) -> R {
    assert_eq!(
        ansi4.to_string(),
        AnsiColorMode::Ansi4.convert_from_hex_to_ansi_color_code(color_hex)?
    );
    Ok(())
}

/// `provideColorsConversion()`: each color and its Ansi8 code.
#[rstest]
#[case::c606702("#606702", 100)]
#[case::f40502("#f40502", 196)]
#[case::c2a2a2a("#2a2a2a", 235)]
#[case::c57f70f("#57f70f", 118)]
#[case::eec7fa("#eec7fa", 225)]
#[case::a8a8a8("#a8a8a8", 248)]
#[case::c000000("#000000", 16)]
#[case::ffffff("#ffffff", 231)]
fn testColorsConversionToAnsi8(#[case] color_hex: &str, #[case] ansi8: i64) -> R {
    assert_eq!(
        format!("8;5;{ansi8}"),
        AnsiColorMode::Ansi8.convert_from_hex_to_ansi_color_code(color_hex)?
    );
    Ok(())
}

#[test]
fn testColorsConversionWithoutSharp() -> R {
    assert_eq!(
        "8;5;102",
        AnsiColorMode::Ansi8.convert_from_hex_to_ansi_color_code("547869")?
    );
    Ok(())
}

#[test]
fn testColorsConversionWithout3Characters() -> R {
    assert_eq!(
        "8;5;241",
        AnsiColorMode::Ansi8.convert_from_hex_to_ansi_color_code("#666")?
    );
    Ok(())
}

#[test]
fn testInvalidHexCode() {
    for hex_color in ["#6666", "#gggggg", "#12345z"] {
        let error = AnsiColorMode::Ansi8
            .convert_from_hex_to_ansi_color_code(hex_color)
            .expect_err("InvalidArgumentException");

        assert!(matches!(error, ConsoleError::InvalidArgument(_)));
        assert_eq!(format!("Invalid \"{hex_color}\" color."), error.message());
    }
}
