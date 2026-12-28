//! Upstream: symfony/tui Tests/Widget/Figlet/FigletFontTest.php

use std::io::Write;
use std::path::{Path, PathBuf};

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::widget::figlet::FigletFont;
use rstest::rstest;

use crate::support::assert_not_contains;

fn fonts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/widget/figlet/fonts")
}

fn font_path(name: &str) -> PathBuf {
    fonts_dir().join(format!("{name}.flf"))
}

#[rstest]
#[case::big("big", 8)]
#[case::small("small", 5)]
#[case::slant("slant", 6)]
#[case::standard("standard", 6)]
#[case::mini("mini", 4)]
fn testLoadBundledFont(#[case] name: &str, #[case] expected_height: i64) {
    let font = FigletFont::load(&font_path(name)).unwrap();

    assert_eq!(expected_height, font.get_height());

    // Every bundled font must cover the full printable ASCII range
    for code in 32..=126_u8 {
        assert!(
            font.has_character(i64::from(code)),
            "Font \"{name}\" is missing character {code} ({})",
            char::from(code)
        );
    }
}

#[rstest]
#[case::big("big", &[160, 255, 0x0391, 0x03D6, -5])]
#[case::small("small", &[160, 255])]
#[case::slant("slant", &[160, 255])]
#[case::standard("standard", &[160, 255, 0x0100, 0x0CA0])]
#[case::mini("mini", &[160, 255])]
fn testLoadBundledFontNonAsciiCharacters(#[case] name: &str, #[case] code_tags: &[i64]) {
    let font = FigletFont::load(&font_path(name)).unwrap();

    for &code in [196, 214, 220, 228, 246, 252, 223].iter().chain(code_tags) {
        assert!(
            font.has_character(code),
            "Font \"{name}\" is missing character {code}"
        );
    }
}

#[test]
fn testDeutschCharactersFollowAsciiCharacters() {
    let font = FigletFont::load(&font_path("standard")).unwrap();

    assert_eq!(
        vec![
            b"   ___ ".to_vec(),
            b"  / _ \\".to_vec(),
            b" | |/ /".to_vec(),
            b" | |\\ \\".to_vec(),
            b" | ||_/".to_vec(),
            b" |_|   ".to_vec(),
        ],
        font.get_character(223)
    );
}

#[test]
fn testParseCodeTags() {
    let font = FigletFont::parse(&build_font(&[
        "Ä@@",
        "Ö@@",
        "Ü@@",
        "ä@@",
        "ö@@",
        "ü@@",
        "ß@@",
        "161  INVERTED EXCLAMATION MARK",
        "¡@@",
        "0x0100  LATIN CAPITAL LETTER A WITH MACRON",
        "Ā@@",
        "0X101",
        "ā@@",
        "0402",
        "Ă@@",
        "-0x2",
        "x@@",
        "-3",
        "y@@",
    ]))
    .unwrap();

    assert_eq!(vec!["Ä".as_bytes().to_vec()], font.get_character(196));
    assert_eq!(vec!["Ö".as_bytes().to_vec()], font.get_character(214));
    assert_eq!(vec!["Ü".as_bytes().to_vec()], font.get_character(220));
    assert_eq!(vec!["ä".as_bytes().to_vec()], font.get_character(228));
    assert_eq!(vec!["ö".as_bytes().to_vec()], font.get_character(246));
    assert_eq!(vec!["ü".as_bytes().to_vec()], font.get_character(252));
    assert_eq!(vec!["ß".as_bytes().to_vec()], font.get_character(223));
    assert_eq!(vec!["¡".as_bytes().to_vec()], font.get_character(161));
    assert_eq!(vec!["Ā".as_bytes().to_vec()], font.get_character(256));
    assert_eq!(vec!["ā".as_bytes().to_vec()], font.get_character(257));
    assert_eq!(vec!["Ă".as_bytes().to_vec()], font.get_character(258));
    assert_eq!(vec![b"x".to_vec()], font.get_character(-2));
    assert_eq!(vec![b"y".to_vec()], font.get_character(-3));
}

#[test]
fn testParseFontWithoutDeutschCharacters() {
    let font = FigletFont::parse(&build_font(&[])).unwrap();

    assert!(font.has_character(126));
    assert!(!font.has_character(196));
}

#[test]
fn testGetCharacterReturnsCorrectHeight() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let char_lines = font.get_character(65); // A

    assert_eq!(8, char_lines.len());
}

#[test]
fn testGetCharacterForUnknownCodepoint() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let char_lines = font.get_character(9999);

    assert_eq!(8, char_lines.len());
    for line in &char_lines {
        assert_eq!(b"", line.as_slice());
    }
}

#[test]
fn testHardblankIsReplacedWithSpace() {
    let font = FigletFont::load(&font_path("big")).unwrap();

    // Space character (ASCII 32); in the .flf file it uses $ (hardblank)
    let space_lines = font.get_character(32);

    // No $ should remain in the output
    for line in &space_lines {
        assert_not_contains("$", line);
    }
}

#[test]
fn testParseInvalidHeader() {
    let error = FigletFont::parse(b"not a figlet font\n").unwrap_err();

    assert!(matches!(error, Exception::InvalidArgument(_)));
    assert!(error.message().contains("missing flf2 signature"));
}

#[test]
fn testLoadNonExistentFile() {
    let error = FigletFont::load(Path::new("/nonexistent/path/to/font.flf")).unwrap_err();

    assert!(matches!(error, Exception::InvalidArgument(_)));
}

#[test]
fn testLoadZipRejectsOversizedDecompressedEntry() {
    let path = std::env::temp_dir().join(format!("flf_zip_{}.zip", std::process::id()));
    let file = std::fs::File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file("bomb.flf", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&vec![b'A'; 5 * 1024 * 1024]).unwrap();
    zip.finish().unwrap();

    let result = FigletFont::load(&path);
    let _ = std::fs::remove_file(&path);

    let error = result.unwrap_err();
    assert!(matches!(error, Exception::InvalidArgument(_)));
    // /too large/i
    assert!(error.message().to_lowercase().contains("too large"));
}

fn build_font(lines: &[&str]) -> Vec<u8> {
    let mut all = vec!["flf2a$ 1 1 4 0 0"];
    all.extend(std::iter::repeat_n("a@@", 95));
    all.extend_from_slice(lines);
    all.join("\n").into_bytes()
}
