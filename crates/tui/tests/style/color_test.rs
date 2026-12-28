//! Upstream: symfony/tui Tests/Style/ColorTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::style::{Color, ColorValue};
use rstest::rstest;

#[rstest]
#[case::black("black", "\x1b[30m", "\x1b[40m")]
#[case::red("red", "\x1b[31m", "\x1b[41m")]
#[case::green("green", "\x1b[32m", "\x1b[42m")]
#[case::yellow("yellow", "\x1b[33m", "\x1b[43m")]
#[case::blue("blue", "\x1b[34m", "\x1b[44m")]
#[case::magenta("magenta", "\x1b[35m", "\x1b[45m")]
#[case::cyan("cyan", "\x1b[36m", "\x1b[46m")]
#[case::white("white", "\x1b[37m", "\x1b[47m")]
#[case::default("default", "\x1b[39m", "\x1b[49m")]
#[case::bright_white("bright_white", "\x1b[97m", "\x1b[107m")]
#[case::case_insensitive("RED", "\x1b[31m", "\x1b[41m")]
fn testNamedColor(#[case] name: &str, #[case] expected_fg: &str, #[case] expected_bg: &str) {
    let color = Color::named(name).unwrap();
    assert_eq!(expected_fg, color.to_foreground_code());
    assert_eq!(expected_bg, color.to_background_code());
}

#[test]
#[expect(clippy::similar_names, reason = "the two spellings under test")]
fn testColorAliases() {
    let gray = Color::named("gray").unwrap();
    let grey = Color::named("grey").unwrap();
    assert_eq!(gray.to_foreground_code(), grey.to_foreground_code());
}

#[test]
fn testInvalidNamedColor() {
    assert!(matches!(
        Color::named("invalid_color"),
        Err(Exception::InvalidArgument(_))
    ));
}

#[rstest]
#[case::foreground_196(196, "\x1b[38;5;196m", None)]
#[case::background_236(236, "\x1b[38;5;236m", Some("\x1b[48;5;236m"))]
#[case::boundary_0(0, "\x1b[38;5;0m", None)]
#[case::boundary_255(255, "\x1b[38;5;255m", None)]
fn testPaletteColor(
    #[case] index: i64,
    #[case] expected_fg: &str,
    #[case] expected_bg: Option<&str>,
) {
    let color = Color::palette(index).unwrap();
    assert_eq!(expected_fg, color.to_foreground_code());
    if let Some(expected_bg) = expected_bg {
        assert_eq!(expected_bg, color.to_background_code());
    }
}

#[rstest]
#[case::negative(-1)]
#[case::too_high(256)]
fn testInvalidPaletteColor(#[case] index: i64) {
    assert!(matches!(
        Color::palette(index),
        Err(Exception::InvalidArgument(_))
    ));
}

#[test]
fn testHexColorForeground() {
    let color = Color::hex("#ff5500").unwrap();
    assert_eq!("\x1b[38;2;255;85;0m", color.to_foreground_code());
}

#[test]
fn testHexColorBackground() {
    let color = Color::hex("#ff5500").unwrap();
    assert_eq!("\x1b[48;2;255;85;0m", color.to_background_code());
}

#[rstest]
#[case::with_hash("#ff5500", "\x1b[38;2;255;85;0m")]
#[case::without_hash("ff5500", "\x1b[38;2;255;85;0m")]
#[case::short_form_with_hash("#f50", "\x1b[38;2;255;85;0m")]
#[case::short_form_without_hash("f50", "\x1b[38;2;255;85;0m")]
fn testHexColorParsing(#[case] hex: &str, #[case] expected_fg: &str) {
    assert_eq!(expected_fg, Color::hex(hex).unwrap().to_foreground_code());
}

#[rstest]
#[case::invalid_characters("#gg0000")]
#[case::invalid_length("#ff00")]
fn testInvalidHexColor(#[case] hex: &str) {
    assert!(matches!(
        Color::hex(hex),
        Err(Exception::InvalidArgument(_))
    ));
}

#[test]
fn testRgbColor() {
    let color = Color::rgb(255, 85, 0).unwrap();
    assert_eq!("\x1b[38;2;255;85;0m", color.to_foreground_code());
}

#[test]
fn testInvalidRgbColor() {
    assert!(matches!(
        Color::rgb(256, 0, 0),
        Err(Exception::InvalidArgument(_))
    ));
}

#[rstest]
#[case::integer_palette(ColorValue::Int(196), "\x1b[38;5;196m")]
#[case::hex_string(ColorValue::from("#ff5500"), "\x1b[38;2;255;85;0m")]
#[case::named_string(ColorValue::from("red"), "\x1b[31m")]
fn testFrom(#[case] input: ColorValue, #[case] expected_fg: &str) {
    assert_eq!(
        expected_fg,
        Color::from_value(input).unwrap().to_foreground_code()
    );
}

#[rstest]
#[case::named_red(Color::named("red").unwrap(), 205, 0, 0)]
#[case::hex_ff8000(Color::hex("#ff8000").unwrap(), 255, 128, 0)]
#[case::palette_basic_1_red(Color::palette(1).unwrap(), 205, 0, 0)]
#[case::palette_cube_first_16(Color::palette(16).unwrap(), 0, 0, 0)]
#[case::palette_cube_red_196(Color::palette(196).unwrap(), 255, 0, 0)]
#[case::palette_grayscale_first_232(Color::palette(232).unwrap(), 8, 8, 8)]
#[case::palette_grayscale_last_255(Color::palette(255).unwrap(), 238, 238, 238)]
fn testToRgb(#[case] color: Color, #[case] r: i64, #[case] g: i64, #[case] b: i64) {
    let rgb = color.to_rgb();

    assert_eq!(r, rgb.r);
    assert_eq!(g, rgb.g);
    assert_eq!(b, rgb.b);
}

#[rstest]
#[case::zero_returns_base(0, 255, 0, 0)]
#[case::hundred_returns_other(100, 0, 0, 255)]
#[case::fifty_is_halfway(50, 128, 0, 128)]
fn testMix(#[case] amount: i64, #[case] r: i64, #[case] g: i64, #[case] b: i64) {
    let color = Color::hex("#ff0000").unwrap();
    let mixed = color.mix("#0000ff", amount).unwrap();
    let rgb = mixed.to_rgb();

    assert_eq!(r, rgb.r);
    assert_eq!(g, rgb.g);
    assert_eq!(b, rgb.b);
}

#[test]
fn testMixAcceptsColorInstance() {
    let color = Color::hex("#ff0000").unwrap();
    let other = Color::hex("#00ff00").unwrap();
    let mixed = color.mix(other, 50).unwrap();
    let rgb = mixed.to_rgb();

    assert_eq!(128, rgb.r);
    assert_eq!(128, rgb.g);
    assert_eq!(0, rgb.b);
}

#[rstest]
#[case::over_100(101)]
#[case::negative(-1)]
fn testMixInvalidPercentageThrows(#[case] percentage: i64) {
    assert!(matches!(
        Color::hex("#ff0000").unwrap().mix("#000000", percentage),
        Err(Exception::InvalidArgument(_))
    ));
}

#[rstest]
#[case::lightens_color(50, "#ff0000", 255, 128, 128)]
#[case::zero_is_unchanged(0, "#336699", 51, 102, 153)]
#[case::hundred_is_white(100, "#336699", 255, 255, 255)]
fn testTint(
    #[case] amount: i64,
    #[case] hex: &str,
    #[case] r: i64,
    #[case] g: i64,
    #[case] b: i64,
) {
    let rgb = Color::hex(hex).unwrap().tint(amount).unwrap().to_rgb();

    assert_eq!(r, rgb.r);
    assert_eq!(g, rgb.g);
    assert_eq!(b, rgb.b);
}

#[rstest]
#[case::darkens_color(50, "#ff0000", 128, 0, 0)]
#[case::zero_is_unchanged(0, "#336699", 51, 102, 153)]
#[case::hundred_is_black(100, "#336699", 0, 0, 0)]
fn testShade(
    #[case] amount: i64,
    #[case] hex: &str,
    #[case] r: i64,
    #[case] g: i64,
    #[case] b: i64,
) {
    let rgb = Color::hex(hex).unwrap().shade(amount).unwrap().to_rgb();

    assert_eq!(r, rgb.r);
    assert_eq!(g, rgb.g);
    assert_eq!(b, rgb.b);
}

#[rstest]
#[case::positive_darkens_shade(50, "shade")]
#[case::negative_lightens_tint(-50, "tint")]
#[case::zero_is_unchanged(0, "shade")]
fn testScale(#[case] amount: i64, #[case] method: &str) {
    let color = Color::hex("#ff0000").unwrap();
    let scaled = color.scale(amount).unwrap();
    let expected = match method {
        "shade" => color.shade(amount.abs()),
        _ => color.tint(amount.abs()),
    }
    .unwrap();

    assert_eq!(expected.to_rgb(), scaled.to_rgb());
}
