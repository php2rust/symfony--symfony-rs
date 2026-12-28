//! Upstream: symfony/tui Tests/Widget/Figlet/FigletRendererTest.php

use std::path::{Path, PathBuf};

use php2rs_rustfony_tui::widget::figlet::{FigletFont, FigletRenderer};

use crate::support::{assert_contains, contains};

fn font_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/widget/figlet/fonts")
        .join(format!("{name}.flf"))
}

#[test]
fn testRenderEmptyString() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    assert_eq!(Vec::<Vec<u8>>::new(), renderer.render(b"", None).unwrap());
}

#[test]
fn testRenderSingleCharacter() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let lines = renderer.render(b"A", None).unwrap();

    // big font is 8 tall, trailing blank lines stripped; should be ≤ 8 and ≥ 1
    assert_ne!(Vec::<Vec<u8>>::new(), lines);
    assert!(lines.len() <= 8);

    // Should contain the recognizable parts of 'A' in big font
    let joined = lines.join(&b"\n"[..]);
    assert_contains("/\\", &joined);
}

#[test]
fn testRenderNonAsciiCharacter() {
    let font = FigletFont::load(&font_path("standard")).unwrap();
    let renderer = FigletRenderer::new(&font);

    assert_eq!(
        vec![
            b"  _   _".to_vec(),
            b" (_)_(_)".to_vec(),
            b"   /_\\".to_vec(),
            b"  / _ \\".to_vec(),
            b" /_/ \\_\\".to_vec(),
        ],
        renderer.render("Ä".as_bytes(), None).unwrap()
    );
}

#[test]
fn testRenderMultipleCharacters() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let lines = renderer.render(b"Hi", None).unwrap();

    assert_ne!(Vec::<Vec<u8>>::new(), lines);
    assert!(lines.len() <= 8);

    // Each line should be wider than a single character
    let single_char_lines = renderer.render(b"H", None).unwrap();
    assert_ne!(Vec::<Vec<u8>>::new(), single_char_lines);
    assert!(max_line_length(&lines) > max_line_length(&single_char_lines));
}

#[test]
fn testTrailingWhitespaceIsStripped() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let lines = renderer.render(b"A", None).unwrap();

    for line in &lines {
        // rtrim()
        let trimmed = line
            .iter()
            .rposition(|b| !b" \t\n\r\0\x0B".contains(b))
            .map_or(&line[..0], |at| &line[..=at]);
        assert_eq!(
            line.as_slice(),
            trimmed,
            "Lines should not have trailing whitespace"
        );
    }
}

#[test]
fn testTrailingBlankLinesAreRemoved() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let lines = renderer.render(b"A", None).unwrap();

    // Last line should not be blank
    if let Some(last) = lines.last() {
        assert_ne!(
            b"",
            last.as_slice(),
            "Trailing blank lines should be removed"
        );
    }
}

#[test]
fn testRenderSpace() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let lines_with_space = renderer.render(b"A B", None).unwrap();
    let lines_without = renderer.render(b"AB", None).unwrap();

    // With space should be wider
    assert_ne!(Vec::<Vec<u8>>::new(), lines_without);
    assert_ne!(Vec::<Vec<u8>>::new(), lines_with_space);
    assert!(max_line_length(&lines_with_space) > max_line_length(&lines_without));
}

#[test]
fn testRenderWithNamedColor() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let lines = renderer.render(b"A", Some("red".into())).unwrap();

    assert_ne!(Vec::<Vec<u8>>::new(), lines);
    // Each non-empty line should start with ANSI escape and end with reset
    for line in &lines {
        if line.is_empty() {
            continue;
        }
        assert!(line.starts_with(b"\x1b["));
        assert!(line.ends_with(b"\x1b[0m"));
    }
}

#[test]
fn testRenderWithHexColor() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let lines = renderer.render(b"A", Some("#ff5500".into())).unwrap();

    assert_ne!(Vec::<Vec<u8>>::new(), lines);
    for line in &lines {
        if line.is_empty() {
            continue;
        }
        assert_contains("38;2;255;85;0", line);
    }
}

#[test]
fn testRenderWithColorPreservesContent() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let plain = renderer.render(b"A", None).unwrap();
    let colored = renderer.render(b"A", Some("red".into())).unwrap();

    assert_eq!(plain.len(), colored.len());

    // Stripping ANSI codes should give back the plain text
    for (i, line) in colored.iter().enumerate() {
        let stripped = strip_sgr(line);
        assert_eq!(plain[i], stripped);
    }
}

#[test]
fn testRenderWithColorEmptyLinesStayEmpty() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let lines = renderer.render(b"A", Some("cyan".into())).unwrap();

    // If any blank lines exist in the output, they should remain empty
    // (no color wrapping) so they stay transparent in Compositor
    for line in &lines {
        if !contains(line, b"\x1b") {
            assert_eq!(b"", line.as_slice());
        }
    }
}

#[test]
fn testRenderWithNullColorReturnsPlain() {
    let font = FigletFont::load(&font_path("big")).unwrap();
    let renderer = FigletRenderer::new(&font);

    let plain = renderer.render(b"A", None).unwrap();
    let with_null = renderer.render(b"A", None).unwrap();

    assert_eq!(plain, with_null);
}

/// `preg_replace('/\x1b\[[0-9;]*m/', '', $line)`.
fn strip_sgr(line: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(line.len());
    let mut at = 0;
    while at < line.len() {
        if line[at..].starts_with(b"\x1b[") {
            let params = line[at + 2..]
                .iter()
                .take_while(|b| b.is_ascii_digit() || **b == b';')
                .count();
            if line.get(at + 2 + params) == Some(&b'm') {
                at += 3 + params;
                continue;
            }
        }
        out.push(line[at]);
        at += 1;
    }
    out
}

fn max_line_length(lines: &[Vec<u8>]) -> usize {
    lines.iter().map(Vec::len).max().unwrap_or(0)
}
