//! `OutputWrapperTest`, with upstream's names, assertions and provider rows.
//!
//! The assertions on malformed UTF-8 are left out: a `&str` is UTF-8.
//!
//! Upstream: symfony/console Tests/Helper/OutputWrapperTest.php

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::helper::helper::Helper;
use php2rs_rustfony_console::helper::output_wrapper::OutputWrapper;

const BASE_TEXT_WITH_UTF8_AND_URL: &str = "Árvíztűrőtükörfúrógép https://github.com/symfony/symfony Lorem ipsum <comment>dolor</comment> sit amet, consectetur adipiscing elit. Praesent vestibulum nulla quis urna maximus porttitor. Donec ullamcorper risus at <error>libero ornare</error> efficitur.";

fn text_provider() -> Vec<(&'static str, &'static str, i64, bool, &'static str)> {
    vec![
        (
            "Default URL cut",
            BASE_TEXT_WITH_UTF8_AND_URL,
            20,
            false,
            "Árvíztűrőtükörfúrógé\np\nhttps://github.com/symfony/symfony\nLorem ipsum <comment>dolor</comment>\nsit amet,\nconsectetur\nadipiscing elit.\nPraesent vestibulum\nnulla quis urna\nmaximus porttitor.\nDonec ullamcorper\nrisus at <error>libero\nornare</error> efficitur.",
        ),
        (
            "Allow URL cut",
            BASE_TEXT_WITH_UTF8_AND_URL,
            20,
            true,
            "Árvíztűrőtükörfúrógé\np\nhttps://github.com/s\nymfony/symfony Lorem\nipsum <comment>dolor</comment> sit\namet, consectetur\nadipiscing elit.\nPraesent vestibulum\nnulla quis urna\nmaximus porttitor.\nDonec ullamcorper\nrisus at <error>libero\nornare</error> efficitur.",
        ),
        (
            "Width above the PCRE compiled-size limit",
            BASE_TEXT_WITH_UTF8_AND_URL,
            150,
            false,
            "Árvíztűrőtükörfúrógép https://github.com/symfony/symfony Lorem ipsum <comment>dolor</comment> sit amet, consectetur adipiscing elit. Praesent vestibulum nulla quis urna\nmaximus porttitor. Donec ullamcorper risus at <error>libero ornare</error> efficitur.",
        ),
        (
            "Width above the quantifier limit",
            BASE_TEXT_WITH_UTF8_AND_URL,
            100_000,
            false,
            BASE_TEXT_WITH_UTF8_AND_URL,
        ),
        (
            "Width above the PCRE compiled-size limit with URL cut",
            BASE_TEXT_WITH_UTF8_AND_URL,
            150,
            true,
            "Árvíztűrőtükörfúrógép https://github.com/symfony/symfony Lorem ipsum <comment>dolor</comment> sit amet, consectetur adipiscing elit. Praesent vestibulum nulla quis urna\nmaximus porttitor. Donec ullamcorper risus at <error>libero ornare</error> efficitur.",
        ),
    ]
}

#[test]
fn testBasicWrap() -> Result<(), ConsoleError> {
    for (name, text, width, allow_cut_urls, expected) in text_provider() {
        let wrapper = OutputWrapper::new(allow_cut_urls);
        assert_eq!(expected, wrapper.wrap(text, width, "\n")?, "{name}");
    }
    Ok(())
}

#[test]
fn testWrapWithCustomBreak() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);

    assert_eq!("November", wrapper.wrap("November", 80, "<br>")?);
    assert_eq!("one<br>November", wrapper.wrap("one November", 8, "<br>")?);
    assert_eq!("one <br>", wrapper.wrap("one <br>", 80, "<br>")?);
    assert_eq!("one$1two", wrapper.wrap("one two", 3, "$1")?);
    Ok(())
}

#[test]
fn testWrapTreatsCrlfAsALineBreak() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);

    assert_eq!("one\r\ntwo", wrapper.wrap("one\r\ntwo", 80, "\r\n")?);
    assert_eq!(
        "one<br><br>two",
        wrapper.wrap("one \r\n\r\ntwo", 80, "<br>")?
    );
    assert_eq!(
        "<info>one</info><br>https://example.com/<br>two",
        wrapper.wrap(
            "<info>one</info>\r\nhttps://example.com/\r\ntwo",
            80,
            "<br>"
        )?
    );
    assert_eq!("one\ntwo", wrapper.wrap("one\r\ntwo\r\n", 80, "\n")?);
    assert_eq!("one\rtwo", wrapper.wrap("one\rtwo", 80, "<br>")?);
    assert_eq!(
        "one\rtwo e\u{301}",
        wrapper.wrap("one\rtwo e\u{301}", 80, "<br>")?
    );
    Ok(())
}

#[test]
fn testWrapCountsWideCharactersAsTwoColumns() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);

    assert_eq!(
        "日本語\nテキス\nト",
        wrapper.wrap("日本語テキスト", 6, "\n")?
    );
    assert_eq!(
        "日本\n語テ\nキス\nト",
        wrapper.wrap("日本語テキスト", 5, "\n")?
    );
    assert_eq!("日\n本", wrapper.wrap("日本", 1, "\n")?);
    assert_eq!("abc\n日本語\ndef", wrapper.wrap("abc 日本語 def", 6, "\n")?);
    assert_eq!("a日本\nb", wrapper.wrap("a日本b", 5, "\n")?);
    assert_eq!(
        "<info>日本\n語</info>",
        wrapper.wrap("<info>日本語</info>", 5, "\n")?
    );
    assert_eq!(
        "日本\nhttps://日本語.example.com/",
        wrapper.wrap("日本 https://日本語.example.com/", 5, "\n")?
    );
    Ok(())
}

#[test]
fn testWrapKeepsGraphemeClustersTogether() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);
    // older versions of symfony/string measure an emoji sequence as the sum of its parts
    let emoji_width = i64::try_from(Helper::width("👍🏽")).unwrap_or(i64::MAX);

    assert_eq!("a👍🏽x", wrapper.wrap("a👍🏽x", emoji_width + 2, "\n")?);
    assert_eq!("a👍🏽\nx", wrapper.wrap("a👍🏽x", emoji_width + 1, "\n")?);
    assert_eq!(
        "a\n👩\u{200d}💻\nb",
        wrapper.wrap("a👩\u{200d}💻b", 2, "\n")?
    );
    assert_eq!("👩\u{200d}💻\nx", wrapper.wrap("👩\u{200d}💻x", 1, "\n")?);
    // PCRE2 before 10.44 joins an emoji to the emoji sequence before it, making a grapheme wider than the line
    assert!(
        !wrapper
            .wrap("👩\u{200d}💻❤\u{fe0f}\u{200d}🔥", 2, "\n")?
            .contains("\u{200d}\n")
    );
    assert_eq!(
        "e\u{301}e\u{301}\nx",
        wrapper.wrap("e\u{301}e\u{301}x", 2, "\n")?
    );
    assert_eq!(
        "<info>🇵🇱\nx</info>",
        wrapper.wrap("<info>🇵🇱x</info>", 2, "\n")?
    );
    assert_eq!("বাংলা\nবাংলা", wrapper.wrap("বাংলা বাংলা", 10, "\n")?);
    assert_eq!(
        "\u{1100}\u{1100}\u{1161}\nx",
        wrapper.wrap("\u{1100}\u{1100}\u{1161}x", 4, "\n")?
    );
    Ok(())
}

#[test]
fn testWrapKeepsNoncharactersOfTheText() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);

    assert_eq!(
        "aaaa\n\u{fdd0}bbb\nb",
        wrapper.wrap("aaaa\u{fdd0}bbbb", 4, "\n")?
    );
    assert_eq!("\u{fdd0}日本", wrapper.wrap("\u{fdd0}日本", 5, "\n")?);
    Ok(())
}

#[test]
fn testWrapKeepsEscapedTagDelimitersWithTheirBackslash() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);

    assert_eq!("aaaa\\<\nb", wrapper.wrap("aaaa\\<b", 5, "\n")?);
    assert_eq!("aaaa\\>\nb", wrapper.wrap("aaaa\\>b", 5, "\n")?);
    assert_eq!("aaa\\<b", wrapper.wrap("aaa\\<b", 5, "\n")?);
    assert_eq!("aaaa\\<\n/b\\>c", wrapper.wrap("aaaa\\</b\\>c", 5, "\n")?);
    Ok(())
}

#[test]
fn testWrapCountsEscapedTagsAsText() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);

    assert_eq!(
        "Expected\narray\\<int>\nhere",
        wrapper.wrap("Expected array\\<int> here", 12, "\n")?
    );
    assert_eq!(
        "Unexpected\n\\</foo\\> tag",
        wrapper.wrap("Unexpected \\</foo\\> tag", 12, "\n")?
    );
    assert_eq!(
        "aaaa\n\\<b><info>c</info> d",
        wrapper.wrap("aaaa \\<b><info>c</info> d", 8, "\n")?
    );

    let text = OutputFormatter::escape(&"array<int> ".repeat(10_000));
    assert_eq!(text, wrapper.wrap(&text, 120, "\n")?.replace('\n', " "));

    let text = format!("<info>foo</info> <a{}", " \\<b\\>".repeat(10_000));
    assert_eq!(text, wrapper.wrap(&text, 120, "\n")?.replace('\n', " "));
    Ok(())
}

#[test]
fn testWrapCountsEscapedTagDelimitersAsOneColumn() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);

    assert_eq!(
        "Expected array\\<int\\>\nhere",
        wrapper.wrap("Expected array\\<int\\> here", 19, "\n")?
    );
    assert_eq!(
        "\\<b\\>\\<b\\>\n\\<b\\>",
        wrapper.wrap("\\<b\\>\\<b\\>\\<b\\>", 6, "\n")?
    );
    assert_eq!("a\\\\<b\nc", wrapper.wrap("a\\\\<b c", 4, "\n")?);
    assert_eq!(
        "<info>a\\<b</info>\nc",
        wrapper.wrap("<info>a\\<b</info> c", 3, "\n")?
    );
    assert_eq!("日本\\<\nb", wrapper.wrap("日本\\<b", 5, "\n")?);
    assert_eq!(
        "Expected array\\<int\\> here",
        wrapper.wrap("Expected array\\<int\\> here", 5000, "\n")?
    );
    Ok(())
}

#[test]
fn testWrapDoesNotCountTagsInTheWidth() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);

    assert_eq!(
        "aaaa <info>bbbb</info> cccc",
        wrapper.wrap("aaaa <info>bbbb</info> cccc", 14, "\n")?
    );
    assert_eq!(
        "aaaa <info>bbbb</info>\ncccc",
        wrapper.wrap("aaaa <info>bbbb</info> cccc", 9, "\n")?
    );
    assert_eq!(
        "<href=https://symfony.com>aaaa</>\nbbbb",
        wrapper.wrap("<href=https://symfony.com>aaaa</> bbbb", 4, "\n")?
    );
    assert_eq!(
        "aaaa\n</>\n<info>",
        wrapper.wrap("aaaa\n</>\n<info>", 4, "\n")?
    );
    assert_eq!("<info>\\<\nb\n>\nc", wrapper.wrap("<info>\\<b>c", 1, "\n")?);
    assert_eq!(
        "<href=https://example.com>abcdefghij\nklmnopqrst\nuvwxyz</> end",
        wrapper.wrap(
            "<href=https://example.com>abcdefghijklmnopqrstuvwxyz</> end",
            10,
            "\n"
        )?
    );
    Ok(())
}

#[test]
fn testWrapCountsUrlsWithTheirWidthWithoutCuttingThem() -> Result<(), ConsoleError> {
    let wrapper = OutputWrapper::new(false);

    assert_eq!(
        "aaaa\nhttp://a.b",
        wrapper.wrap("aaaa http://a.b", 12, "\n")?
    );
    assert_eq!(
        "See\nhttps://symfony.com/doc/current/console.html\nfor more",
        wrapper.wrap(
            "See https://symfony.com/doc/current/console.html for more",
            10,
            "\n"
        )?
    );
    assert_eq!(
        "See\n<href=https://symfony.com>https://symfony.com/doc</>\nfor more",
        wrapper.wrap(
            "See <href=https://symfony.com>https://symfony.com/doc</> for more",
            10,
            "\n"
        )?
    );
    assert_eq!(
        "See\n(https://symfony.com/doc/current/console.html)\nfor more",
        wrapper.wrap(
            "See (https://symfony.com/doc/current/console.html) for more",
            10,
            "\n"
        )?
    );
    assert_eq!(
        "aaaaaaaaaa\naaahttps://symfony.com/doc",
        wrapper.wrap("aaaaaaaaaaaaahttps://symfony.com/doc", 10, "\n")?
    );
    assert_eq!(
        "<info>aaa</info>https://symfony.com/doc",
        wrapper.wrap("<info>aaa</info>https://symfony.com/doc", 5, "\n")?
    );
    assert_eq!(
        "a<info>b\n</info>https://symfony.com/doc",
        wrapper.wrap("a<info>b</info>https://symfony.com/doc", 5, "\n")?
    );
    assert_eq!(
        "See\nhttps://symfony.com/doc\n\nfor more",
        wrapper.wrap("See https://symfony.com/doc\n\nfor more", 10, "\n")?
    );
    Ok(())
}
