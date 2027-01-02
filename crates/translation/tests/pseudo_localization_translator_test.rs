//! PseudoLocalizationTranslatorTest.php at symfony/translation v8.2.2.
//! Names and assertions are PHPUnit's; `mt_srand(987)` is php2rust-value's.
//!
//! Upstream: symfony/translation Tests/PseudoLocalizationTranslatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::random::mt_srand;
use php2rs_compatibility_tools::value::{PhpArray, Thrown};
use php2rs_rustfony_translation::IdentityTranslator;
use php2rs_rustfony_translation::pseudo_localization_translator::{
    Options, PseudoLocalizationTranslator,
};
use rstest::rstest;
use symfony_translation_contracts::TranslatorInterface;

type R = Result<(), Thrown>;

const IDENTITY_TRANSLATOR: &str = "Symfony\\Component\\Translation\\IdentityTranslator";

fn translator(options: Options) -> Result<PseudoLocalizationTranslator, Thrown> {
    PseudoLocalizationTranslator::with_translator(
        Arc::new(IdentityTranslator::new()),
        IDENTITY_TRANSLATOR,
        options,
    )
}

/// `getIsolatedOptions($options)`: every option off, factor 1.
fn isolated() -> Options {
    Options {
        parse_html: Some(false),
        localizable_html_attributes: Some(Vec::new()),
        accents: Some(false),
        expansion_factor: Some(1.0),
        brackets: Some(false),
    }
}

fn html(attributes: &[&str], accents: bool) -> Options {
    Options {
        parse_html: Some(true),
        localizable_html_attributes: Some(attributes.iter().map(|&a| a.to_owned()).collect()),
        accents: Some(accents),
        ..isolated()
    }
}

fn accents() -> Options {
    Options {
        accents: Some(true),
        ..isolated()
    }
}

fn expansion(factor: f64, brackets: bool) -> Options {
    Options {
        expansion_factor: Some(factor),
        brackets: Some(brackets),
        ..isolated()
    }
}

#[rstest]
// Test defaults
#[case::data_set_0("[ƒöö⭐\u{2003}≤þ≥ƁÅŔ≤⁄þ≥]", "foo⭐ <p>BAR</p>", Options::default())]
#[case::data_set_1(
    "before <div data-label=\"fcy\"><a href=\"#\" title=\"bar\" data-content=\"ccc\">foo</a></div> after",
    "before <div data-label=\"fcy\"><a href=\"#\" title=\"bar\" data-content=\"ccc\">foo</a></div> after",
    html(&[], false)
)]
#[case::data_set_2(
    "ƀéƒöŕé\u{2003}<div data-label=\"fcyéé\"><a href=\"#\" title=\"bar\" data-content=\"ccc\">ƒöö\u{2003}éé</a></div>\u{2003}åƒţéŕ",
    "before <div data-label=\"fcyéé\"><a href=\"#\" title=\"bar\" data-content=\"ccc\">foo éé</a></div> after",
    html(&[], true)
)]
#[case::data_set_3(
    "ƀéƒöŕé\u{2003}<div data-label=\"ƒçý\"><a href=\"#\" title=\"ƀåŕ\" data-content=\"ccc\">ƒöö</a></div>\u{2003}åƒţéŕ",
    "before <div data-label=\"fcy\"><a href=\"#\" title=\"bar\" data-content=\"ccc\">foo</a></div> after",
    html(&["data-label", "title"], true)
)]
#[case::data_set_4(
    "\u{2003}¡″♯€‰⅋´{}⁎⁺،‐·⁄⓪①②③④⑤⑥⑦⑧⑨∶⁏≤≂≥¿՞ÅƁÇÐÉƑĜĤÎĴĶĻṀÑÖÞǪŔŠŢÛṼŴẊÝŽ⁅∖⁆˄‿‵åƀçðéƒĝĥîĵķļɱñöþǫŕšţûṽŵẋýž(¦)˞",
    " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~",
    accents()
)]
#[case::data_set_5(
    "foo <p>bar</p> ~~~~~~~~~~ ~~",
    "foo <p>bar</p>",
    expansion(2.0, false)
)]
// Only the visible text length is expanded
#[case::data_set_6(
    "foo <p>bar</p> ~~~ ~~",
    "foo <p>bar</p>",
    Options { parse_html: Some(true), ..expansion(2.0, false) }
)]
// 6*1.35 = 8.1 but we round up to 9
#[case::data_set_7("foobar ~~", "foobar", expansion(1.35, false))]
#[case::data_set_8("<b><i></i></b><em></em>å", "<b><i></i></b><em></em>a", html(&[], true))]
#[case::data_set_9(
    "å<b>ƀ<i>ç</i>ð</b><em>é</em>ƒ",
    "a<b>b<i>c</i>d</b><em>e</em>f",
    html(&[], true)
)]
#[case::data_set_10(
    "å<span title=\"ƀ\u{2003}&quot;ç&quot;\u{2003}&amp;\u{2003}ð\" data-note=\"e\">ƒ</span>ĝ",
    "a<span title=\"b &quot;c&quot; &amp; d\" data-note=\"e\">f</span>g",
    html(&["title"], true)
)]
#[case::data_set_11(
    "<b>foo</b><i>bar</i> ~~~~~",
    "<b>foo</b><i>bar</i>",
    Options { parse_html: Some(true), ..expansion(2.0, false) }
)]
#[case::data_set_12("[foobar]", "foobar", Options { brackets: Some(true), ..isolated() })]
// The added brackets are taken into account in the expansion
#[case::data_set_13("[foobar ~~~]", "foobar", expansion(2.0, true))]
#[case::data_set_14(
    "<p data-foo=\"&quot;ççç&lt;å\">ƀåŕ</p>",
    "<p data-foo=\"&quot;ccc&lt;a\">bar</p>",
    html(&["data-foo"], true)
)]
#[case::data_set_15(
    "<p data-foo=\"ççéç&quot;&quot;\">ƀåéŕ</p>",
    "<p data-foo=\"ccéc&quot;&quot;\">baér</p>",
    html(&["data-foo"], true)
)]
#[case::data_set_16(
    "<p data-foo=\"ccc&quot;&quot;\">ƀåŕ</p>",
    "<p data-foo=\"ccc&quot;&quot;\">bar</p>",
    html(&[], true)
)]
#[case::data_set_17("<p>″≤″</p>", "<p>&quot;&lt;&quot;</p>", html(&[], true))]
#[case::data_set_18(
    "Symfony is an Open Source, community-driven project with thousands of contributors. ~~~~~~~ ~~ ~~~~ ~~~~~~~ ~~~~~~~ ~~ ~~~~ ~~~~~~~~~~~~~ ~~~~~~~~~~~~~ ~~~~~~~ ~~ ~~~",
    "Symfony is an Open Source, community-driven project with thousands of contributors.",
    expansion(2.0, false)
)]
#[case::data_set_19(
    "<p>👇👇👇👇👇👇👇</p>",
    "<p>👇👇👇👇👇👇👇</p>",
    Options { parse_html: Some(true), ..isolated() }
)]
#[case::data_set_20(
    "ƒöö<br>ƀåŕ\u{2003}<img src=\"a.png\" alt=\"ƀåŕ\">",
    "foo<br/>bar <img src=\"a.png\" alt=\"bar\">",
    Options {
        parse_html: Some(true),
        localizable_html_attributes: Some(vec!["alt".to_owned()]),
        accents: Some(true),
        ..isolated()
    }
)]
#[case::data_set_21(
    "ƒöö<wbr>ƀåŕ",
    "foo<wbr>bar",
    Options { parse_html: Some(true), accents: Some(true), ..isolated() }
)]
fn testTrans(#[case] expected: &str, #[case] input: &str, #[case] options: Options) -> R {
    mt_srand(987);
    let trans = translator(options)?.trans(Some(input.as_bytes()), &PhpArray::new(), None, None)?;
    assert_eq!(expected, trans.to_string_lossy());
    Ok(())
}

#[test]
fn testHtmlPartsDoNotAccumulateAcrossCalls() -> R {
    let translator = translator(Options {
        parse_html: Some(true),
        brackets: Some(false),
        ..Options::default()
    })?;
    let trans = |id: &str| translator.trans(Some(id.as_bytes()), &PhpArray::new(), None, None);

    assert_eq!(
        "<b>å<i>ƀ</i>ç</b>".repeat(64),
        trans(&"<b>a<i>b</i>c</b>".repeat(64))?.to_string_lossy()
    );
    assert_eq!("ð", trans("d")?.to_string_lossy());
    assert_eq!("", trans("")?.to_string_lossy());
    Ok(())
}

#[rstest]
#[case::data_set_0(0.0)]
#[case::data_set_1(0.99)]
#[case::data_set_2(-1.0)]
fn testInvalidExpansionFactor(#[case] expansion_factor: f64) {
    let options = Options {
        expansion_factor: Some(expansion_factor),
        ..Options::default()
    };
    let Err(e) = translator(options) else {
        panic!("expected InvalidArgumentException");
    };
    assert_eq!("InvalidArgumentException", e.class);
    assert_eq!(
        "The expansion factor must be greater than or equal to 1.",
        e.message.to_string_lossy()
    );
}

/// php2rust-dom-html loads no external entity or DTD, so the network
/// loader upstream hooks has nothing to see; the translation is a string.
#[test]
fn testTransDoesNotResolveExternalEntities() -> R {
    let translator = translator(Options {
        parse_html: Some(true),
        ..Options::default()
    })?;
    let output = translator.trans(
        Some(b"<!DOCTYPE html SYSTEM \"http://127.0.0.1:1/payload.dtd\"><p>hi</p>"),
        &PhpArray::new(),
        None,
        None,
    );
    assert!(output.is_ok(), "{output:?}");
    Ok(())
}
