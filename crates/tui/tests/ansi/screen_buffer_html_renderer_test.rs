//! Upstream: symfony/tui Tests/Ansi/ScreenBufferHtmlRendererTest.php

use php2rs_rustfony_tui::ansi::ScreenBufferHtmlRenderer;
use php2rs_rustfony_tui::style::Color;
use php2rs_rustfony_tui::terminal::ScreenBuffer;
use rstest::rstest;

use crate::support::{assert_contains, assert_not_contains, contains};

fn convert(text: &str) -> Vec<u8> {
    let mut screen = ScreenBuffer::new(80, 24);
    screen.write(text.as_bytes());

    ScreenBufferHtmlRenderer::default().convert(&screen)
}

#[rstest]
#[case::foreground_color("\x1b[32mHello\x1b[0m", &["color: #00cd00"])]
#[case::bold_with_color("\x1b[1;32mHello\x1b[0m", &["font-weight: bold", "color: #00cd00"])]
#[case::background_color("\x1b[41mHello\x1b[0m", &["background-color: #cd0000"])]
#[case::bright_foreground("\x1b[91mHello\x1b[0m", &["color: #ff0000"])]
#[case::bright_background("\x1b[101mHello\x1b[0m", &["background-color: #ff0000"])]
#[case::_256_color_foreground("\x1b[38;5;196mHello\x1b[0m", &["color: #ff0000"])]
#[case::_256_color_background("\x1b[48;5;21mHello\x1b[0m", &["background-color:"])]
#[case::bold_italic_color(
    "\x1b[1;3;34mHello\x1b[0m",
    &["font-weight: bold", "font-style: italic", "color: #0000ee"]
)]
#[case::truecolor_foreground("\x1b[38;2;255;128;0mX\x1b[0m", &["color: #ff8000"])]
#[case::truecolor_foreground_black("\x1b[38;2;0;0;0mX\x1b[0m", &["color: #000000"])]
#[case::truecolor_foreground_white("\x1b[38;2;255;255;255mX\x1b[0m", &["color: #ffffff"])]
#[case::truecolor_background("\x1b[48;2;100;200;50mX\x1b[0m", &["background-color: #64c832"])]
#[case::truecolor_background_black("\x1b[48;2;0;0;0mX\x1b[0m", &["background-color: #000000"])]
#[case::truecolor_background_white(
    "\x1b[48;2;255;255;255mX\x1b[0m",
    &["background-color: #ffffff"]
)]
#[case::truecolor_fg_bg(
    "\x1b[38;2;255;0;0;48;2;0;0;255mX\x1b[0m",
    &["color: #ff0000", "background-color: #0000ff"]
)]
#[case::truecolor_with_bold(
    "\x1b[1;38;2;128;64;32mX\x1b[0m",
    &["font-weight: bold", "color: #804020"]
)]
#[case::curly_underline_with_bold_and_color(
    "\x1b[1;31;4:3mX\x1b[0m",
    &["font-weight: bold", "color: #cd0000", "text-decoration: underline"]
)]
fn testAnsiToHtmlConversion(#[case] ansi: &str, #[case] expected_css: &[&str]) {
    let html = convert(ansi);

    for css in expected_css {
        assert_contains(css, &html);
    }
}

/// `colorCodeMappingProvider()`: the xterm defaults of the standard and
/// bright colors (30-37, 40-47, 90-97, 100-107) and the 256-color palette.
fn color_code_mapping_provider() -> Vec<(String, String)> {
    let standard = [
        "#000000", "#cd0000", "#00cd00", "#cdcd00", "#0000ee", "#cd00cd", "#00cdcd", "#e5e5e5",
    ];
    let bright = [
        "#7f7f7f", "#ff0000", "#00ff00", "#ffff00", "#5c5cff", "#ff00ff", "#00ffff", "#ffffff",
    ];
    let mut cases = Vec::new();
    for (base, hexes, prop) in [
        (30, standard, "color"),
        (40, standard, "background-color"),
        (90, bright, "color"),
        (100, bright, "background-color"),
    ] {
        for (code, hex) in (base..).zip(hexes) {
            cases.push((format!("\x1b[{code}mX\x1b[0m"), format!("{prop}: {hex}")));
        }
    }
    for (ansi, css) in [
        // 256-color: standard (0-15)
        ("\x1b[38;5;0mX\x1b[0m", "color: #000000"),
        ("\x1b[38;5;15mX\x1b[0m", "color: #ffffff"),
        // 256-color: cube (16-231)
        ("\x1b[38;5;196mX\x1b[0m", "color: #ff0000"),
        ("\x1b[38;5;46mX\x1b[0m", "color: #00ff00"),
        ("\x1b[38;5;21mX\x1b[0m", "color: #0000ff"),
        // 256-color: grayscale (232-255)
        ("\x1b[38;5;232mX\x1b[0m", "color: #080808"),
        ("\x1b[38;5;255mX\x1b[0m", "color: #eeeeee"),
        ("\x1b[38;5;240mX\x1b[0m", "color: #585858"),
        // Colors written with colons
        ("\x1b[38:5:196mX\x1b[0m", "color: #ff0000"),
        ("\x1b[48:5:21mX\x1b[0m", "background-color: #0000ff"),
        ("\x1b[38:2::255:128:0mX\x1b[0m", "color: #ff8000"),
        ("\x1b[38:2:1:255:128:0mX\x1b[0m", "color: #ff8000"),
        ("\x1b[48:2:255:128:0mX\x1b[0m", "background-color: #ff8000"),
    ] {
        cases.push((ansi.to_owned(), css.to_owned()));
    }
    cases
}

#[test]
fn testColorCodeMapping() {
    let cases = color_code_mapping_provider();
    assert_eq!(45, cases.len());
    for (ansi, expected_css) in cases {
        let html = convert(&ansi);

        assert!(
            contains(&html, &expected_css),
            "{ansi:?}: {:?} does not contain {expected_css:?}",
            String::from_utf8_lossy(&html)
        );
    }
}

#[test]
fn testReverseVideo() {
    let html = convert("\x1b[7mX\x1b[0m");

    assert_contains("color: #1e1e1e", &html);
    assert_contains("background-color: #d4d4d4", &html);
}

#[test]
fn testReverseVideoWithCustomDefaults() {
    let mut screen = ScreenBuffer::new(40, 10);
    screen.write(b"\x1b[7mX\x1b[0m");

    let converter = ScreenBufferHtmlRenderer::new(
        Some(Color::hex("#ffffff").expect("a valid color")),
        Some(Color::hex("#000000").expect("a valid color")),
    );
    let html = converter.convert(&screen);

    assert_contains("color: #000000", &html);
    assert_contains("background-color: #ffffff", &html);
}

#[rstest]
#[case::italic("\x1b[3mHello\x1b[0m", "font-style: italic")]
#[case::double_underline("\x1b[21mHello\x1b[0m", "text-decoration: underline")]
#[case::underline("\x1b[4mHello\x1b[0m", "text-decoration: underline")]
#[case::line_through("\x1b[9mHello\x1b[0m", "text-decoration: line-through")]
#[case::dim("\x1b[2mHello\x1b[0m", "opacity: 0.7")]
fn testTextDecorations(#[case] ansi: &str, #[case] expected_css: &str) {
    let html = convert(ansi);

    assert_contains(expected_css, &html);
}

#[test]
fn testUnderlineAndStrikethrough() {
    let html = convert("\x1b[4;9mText\x1b[0m");

    assert_contains("text-decoration: underline line-through", &html);
}

#[test]
fn testResetProducesNoStyle() {
    let html = convert("\x1b[32mGreen\x1b[0m Plain");

    assert_contains("<span style=\"color: #00cd00;\">Green</span>", &html);
    assert_contains("Plain", &html);
    assert_not_contains(">Plain</span>", &html);
}

#[test]
fn testPlainTextNoSpans() {
    let html = convert("Hello World");

    assert_eq!(b"Hello World", &html[..]);
    assert_not_contains("<span", &html);
}

#[test]
fn testMultipleLines() {
    let mut screen = ScreenBuffer::new(40, 10);
    screen.write(b"Line 1\n\x1b[1mLine 2\x1b[0m\nLine 3");

    let converter = ScreenBufferHtmlRenderer::default();
    let html = converter.convert(&screen);

    let lines: Vec<&[u8]> = html.split(|&b| b == b'\n').collect();
    assert_eq!(3, lines.len());
    assert_eq!(b"Line 1", lines[0]);
    assert_contains("font-weight: bold", lines[1]);
    assert_contains("Line 2", lines[1]);
    assert_eq!(b"Line 3", lines[2]);
}

#[test]
fn testEmptyScreen() {
    let screen = ScreenBuffer::new(40, 10);

    let converter = ScreenBufferHtmlRenderer::default();
    let html = converter.convert(&screen);

    assert_eq!(b"", &html[..]);
}

#[test]
fn testTrailingWhitespaceOnlyLinesAreStripped() {
    let mut screen = ScreenBuffer::new(40, 10);
    screen.write(b"Hello\n     ");

    let converter = ScreenBufferHtmlRenderer::default();
    let html = converter.convert(&screen);

    assert_eq!(b"Hello", &html[..]);
}

#[test]
fn testHtmlEntitiesEscaped() {
    let html = convert("<script>alert(\"xss\")</script>");

    assert_contains("&lt;script&gt;", &html);
    assert_contains("&lt;/script&gt;", &html);
    assert_not_contains("<script>", &html);
}

#[test]
fn testWideCharactersRenderedCorrectly() {
    let html = convert("\x1b[31m你好\x1b[0m World");

    assert_contains("你好", &html);
    assert_contains("World", &html);
    assert_contains("color: #cd0000", &html);
    assert_not_contains("你好</span> </span>", &html);
}

#[rstest]
#[case::_256_color("\x1b[4;58;5;196mHello\x1b[0m", "#ff0000")]
#[case::truecolor("\x1b[4;58;2;255;128;0mHello\x1b[0m", "#ff8000")]
#[case::_256_color_with_colons("\x1b[4;58:5:196mHello\x1b[0m", "#ff0000")]
#[case::truecolor_with_colons("\x1b[4:3;58:2::255:128:0mHello\x1b[0m", "#ff8000")]
fn testUnderlineColor(#[case] ansi: &str, #[case] expected_decoration_color: &str) {
    let html = convert(ansi);

    assert_contains("text-decoration: underline", &html);
    assert_contains(
        format!("text-decoration-color: {expected_decoration_color}"),
        &html,
    );
}

#[test]
fn testUnderlineColorResetWithCode59() {
    let html = convert("\x1b[4;58;5;196mRed\x1b[59mDefault\x1b[0m");

    assert_contains("text-decoration-color: #ff0000", &html);
}

/// The sequences come from whatever program's output is being replayed, so
/// a parameter Color would reject must not fail the conversion.
#[rstest]
#[case::palette_index_above_255("\x1b[38;5;999m")]
#[case::background_palette_index_above_255("\x1b[48;5;300m")]
#[case::rgb_component_above_255("\x1b[38;2;300;0;0m")]
#[case::underline_color_out_of_range("\x1b[58;5;300m")]
#[case::palette_index_above_255_with_colons("\x1b[38:5:999m")]
#[case::rgb_component_above_255_with_colons("\x1b[38:2::300:0:0m")]
fn testAnOutOfRangeExtendedColorIsSkipped(#[case] sequence: &str) {
    let mut screen = ScreenBuffer::new(10, 2);
    screen.write(format!("{sequence}X").as_bytes());

    assert_eq!(
        b"X",
        &ScreenBufferHtmlRenderer::default().convert(&screen)[..]
    );
}

#[test]
fn testAnInRangeExtendedColorStillRenders() {
    let mut screen = ScreenBuffer::new(10, 2);
    screen.write(b"\x1b[38;5;120mX");

    assert_eq!(
        b"<span style=\"color: #87ff87;\">X</span>",
        &ScreenBufferHtmlRenderer::default().convert(&screen)[..]
    );
}

#[rstest]
#[case::background("\x1b[41m", "background-color: #cd0000;")]
#[case::background_with_colons("\x1b[48:5:21m", "background-color: #0000ff;")]
#[case::reverse("\x1b[7m", "color: #1e1e1e; background-color: #d4d4d4;")]
#[case::underline("\x1b[4m", "text-decoration: underline;")]
#[case::strikethrough("\x1b[9m", "text-decoration: line-through;")]
fn testTheLastRowsWhoseSpacesShowAreKept(#[case] style: &str, #[case] expected_css: &str) {
    let mut screen = ScreenBuffer::new(5, 4);
    screen.write(format!("a\r\n\r\n{style}   \x1b[0m\r\n \x1b[1m \x1b[0m").as_bytes());

    assert_eq!(
        format!("a\n\n<span style=\"{expected_css}\">   </span>").as_bytes(),
        ScreenBufferHtmlRenderer::default().convert(&screen)
    );
}
