//! Port of Symfony\Component\String\AbstractUnicodeString.php: what
//! `CodePointString` and `UnicodeString` share, as functions both call.
//!
//! The case functions use mbstring's mappings ([`crate::mb`]), the fixed
//! patterns of `camel()`, `snake()` and `title()` run on php-pcre, and
//! `trim()`'s character class is matched by hand (code points, with
//! upstream's `x..y` ranges). `ascii()` and the `locale*()` methods use
//! ext-intl's `Transliterator` from crates/icu-transliterator; `ascii()`'s
//! last fallback, glibc's `iconv('UTF-8', 'ASCII//TRANSLIT', $c)`, is a
//! table recorded from the oracle (`data/iconv_translit.tsv`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/string AbstractUnicodeString.php

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock};

use icu_transliterator::Transliterator;

use crate::abstract_string::{AbstractString, Needle, Replacement};
use crate::exception::{Error, Result};
use crate::intl::{self, Form};
use crate::preg::Regex;
use crate::{mb, php, tables};

/// `" \t\n\r\0\x0B\x0C\u{A0}\u{FEFF}"`, the Unicode classes' default
/// `trim()` list.
pub(crate) const TRIM_CHARS: &str = " \t\n\r\0\x0B\x0C\u{A0}\u{FEFF}";

/// The subset of folded case mappings that is not in lower case mappings
/// (`FOLD`), which `folded(false)` applies in one pass (`strtr()`).
#[rustfmt::skip]
const FOLD: [(&str, &str); 115] = [
    ("\u{130}", "i\u{307}"),
    ("\u{B5}", "\u{3BC}"),
    ("\u{17F}", "s"),
    ("\u{345}", "\u{3B9}"),
    ("\u{3C2}", "\u{3C3}"),
    ("\u{3D0}", "\u{3B2}"),
    ("\u{3D1}", "\u{3B8}"),
    ("\u{3D5}", "\u{3C6}"),
    ("\u{3D6}", "\u{3C0}"),
    ("\u{3F0}", "\u{3BA}"),
    ("\u{3F1}", "\u{3C1}"),
    ("\u{3F5}", "\u{3B5}"),
    ("\u{1E9B}", "\u{1E61}"),
    ("\u{1FBE}", "\u{3B9}"),
    ("\u{DF}", "ss"),
    ("\u{149}", "\u{2BC}n"),
    ("\u{1F0}", "\u{1F0}"),
    ("\u{390}", "\u{390}"),
    ("\u{3B0}", "\u{3B0}"),
    ("\u{587}", "\u{565}\u{582}"),
    ("\u{1E96}", "\u{1E96}"),
    ("\u{1E97}", "\u{1E97}"),
    ("\u{1E98}", "\u{1E98}"),
    ("\u{1E99}", "\u{1E99}"),
    ("\u{1E9A}", "a\u{2BE}"),
    ("\u{1E9E}", "ss"),
    ("\u{1F50}", "\u{1F50}"),
    ("\u{1F52}", "\u{1F52}"),
    ("\u{1F54}", "\u{1F54}"),
    ("\u{1F56}", "\u{1F56}"),
    ("\u{1F80}", "\u{1F00}\u{3B9}"),
    ("\u{1F81}", "\u{1F01}\u{3B9}"),
    ("\u{1F82}", "\u{1F02}\u{3B9}"),
    ("\u{1F83}", "\u{1F03}\u{3B9}"),
    ("\u{1F84}", "\u{1F04}\u{3B9}"),
    ("\u{1F85}", "\u{1F05}\u{3B9}"),
    ("\u{1F86}", "\u{1F06}\u{3B9}"),
    ("\u{1F87}", "\u{1F07}\u{3B9}"),
    ("\u{1F88}", "\u{1F00}\u{3B9}"),
    ("\u{1F89}", "\u{1F01}\u{3B9}"),
    ("\u{1F8A}", "\u{1F02}\u{3B9}"),
    ("\u{1F8B}", "\u{1F03}\u{3B9}"),
    ("\u{1F8C}", "\u{1F04}\u{3B9}"),
    ("\u{1F8D}", "\u{1F05}\u{3B9}"),
    ("\u{1F8E}", "\u{1F06}\u{3B9}"),
    ("\u{1F8F}", "\u{1F07}\u{3B9}"),
    ("\u{1F90}", "\u{1F20}\u{3B9}"),
    ("\u{1F91}", "\u{1F21}\u{3B9}"),
    ("\u{1F92}", "\u{1F22}\u{3B9}"),
    ("\u{1F93}", "\u{1F23}\u{3B9}"),
    ("\u{1F94}", "\u{1F24}\u{3B9}"),
    ("\u{1F95}", "\u{1F25}\u{3B9}"),
    ("\u{1F96}", "\u{1F26}\u{3B9}"),
    ("\u{1F97}", "\u{1F27}\u{3B9}"),
    ("\u{1F98}", "\u{1F20}\u{3B9}"),
    ("\u{1F99}", "\u{1F21}\u{3B9}"),
    ("\u{1F9A}", "\u{1F22}\u{3B9}"),
    ("\u{1F9B}", "\u{1F23}\u{3B9}"),
    ("\u{1F9C}", "\u{1F24}\u{3B9}"),
    ("\u{1F9D}", "\u{1F25}\u{3B9}"),
    ("\u{1F9E}", "\u{1F26}\u{3B9}"),
    ("\u{1F9F}", "\u{1F27}\u{3B9}"),
    ("\u{1FA0}", "\u{1F60}\u{3B9}"),
    ("\u{1FA1}", "\u{1F61}\u{3B9}"),
    ("\u{1FA2}", "\u{1F62}\u{3B9}"),
    ("\u{1FA3}", "\u{1F63}\u{3B9}"),
    ("\u{1FA4}", "\u{1F64}\u{3B9}"),
    ("\u{1FA5}", "\u{1F65}\u{3B9}"),
    ("\u{1FA6}", "\u{1F66}\u{3B9}"),
    ("\u{1FA7}", "\u{1F67}\u{3B9}"),
    ("\u{1FA8}", "\u{1F60}\u{3B9}"),
    ("\u{1FA9}", "\u{1F61}\u{3B9}"),
    ("\u{1FAA}", "\u{1F62}\u{3B9}"),
    ("\u{1FAB}", "\u{1F63}\u{3B9}"),
    ("\u{1FAC}", "\u{1F64}\u{3B9}"),
    ("\u{1FAD}", "\u{1F65}\u{3B9}"),
    ("\u{1FAE}", "\u{1F66}\u{3B9}"),
    ("\u{1FAF}", "\u{1F67}\u{3B9}"),
    ("\u{1FB2}", "\u{1F70}\u{3B9}"),
    ("\u{1FB3}", "\u{3B1}\u{3B9}"),
    ("\u{1FB4}", "\u{3AC}\u{3B9}"),
    ("\u{1FB6}", "\u{1FB6}"),
    ("\u{1FB7}", "\u{1FB6}\u{3B9}"),
    ("\u{1FBC}", "\u{3B1}\u{3B9}"),
    ("\u{1FC2}", "\u{1F74}\u{3B9}"),
    ("\u{1FC3}", "\u{3B7}\u{3B9}"),
    ("\u{1FC4}", "\u{3AE}\u{3B9}"),
    ("\u{1FC6}", "\u{1FC6}"),
    ("\u{1FC7}", "\u{1FC6}\u{3B9}"),
    ("\u{1FCC}", "\u{3B7}\u{3B9}"),
    ("\u{1FD2}", "\u{1FD2}"),
    ("\u{1FD6}", "\u{1FD6}"),
    ("\u{1FD7}", "\u{1FD7}"),
    ("\u{1FE2}", "\u{1FE2}"),
    ("\u{1FE4}", "\u{1FE4}"),
    ("\u{1FE6}", "\u{1FE6}"),
    ("\u{1FE7}", "\u{1FE7}"),
    ("\u{1FF2}", "\u{1F7C}\u{3B9}"),
    ("\u{1FF3}", "\u{3C9}\u{3B9}"),
    ("\u{1FF4}", "\u{3CE}\u{3B9}"),
    ("\u{1FF6}", "\u{1FF6}"),
    ("\u{1FF7}", "\u{1FF6}\u{3B9}"),
    ("\u{1FFC}", "\u{3C9}\u{3B9}"),
    ("\u{FB00}", "ff"),
    ("\u{FB01}", "fi"),
    ("\u{FB02}", "fl"),
    ("\u{FB03}", "ffi"),
    ("\u{FB04}", "ffl"),
    ("\u{FB05}", "st"),
    ("\u{FB06}", "st"),
    ("\u{FB13}", "\u{574}\u{576}"),
    ("\u{FB14}", "\u{574}\u{565}"),
    ("\u{FB15}", "\u{574}\u{56B}"),
    ("\u{FB16}", "\u{57E}\u{576}"),
    ("\u{FB17}", "\u{574}\u{56D}"),
];

/// `TRANSLIT`: the `latin-ascii` rule of `ascii()`, applied in one pass
/// (`strtr()`).
#[rustfmt::skip]
const TRANSLIT: [(&str, &str); 301] = [
    ("\u{C6}", "AE"),
    ("\u{D0}", "D"),
    ("\u{D8}", "O"),
    ("\u{DE}", "TH"),
    ("\u{DF}", "ss"),
    ("\u{E6}", "ae"),
    ("\u{F0}", "d"),
    ("\u{F8}", "o"),
    ("\u{FE}", "th"),
    ("\u{110}", "D"),
    ("\u{111}", "d"),
    ("\u{126}", "H"),
    ("\u{127}", "h"),
    ("\u{131}", "i"),
    ("\u{138}", "q"),
    ("\u{13F}", "L"),
    ("\u{140}", "l"),
    ("\u{141}", "L"),
    ("\u{142}", "l"),
    ("\u{149}", "'n"),
    ("\u{14A}", "N"),
    ("\u{14B}", "n"),
    ("\u{152}", "OE"),
    ("\u{153}", "oe"),
    ("\u{166}", "T"),
    ("\u{167}", "t"),
    ("\u{180}", "b"),
    ("\u{181}", "B"),
    ("\u{182}", "B"),
    ("\u{183}", "b"),
    ("\u{187}", "C"),
    ("\u{188}", "c"),
    ("\u{189}", "D"),
    ("\u{18A}", "D"),
    ("\u{18B}", "D"),
    ("\u{18C}", "d"),
    ("\u{190}", "E"),
    ("\u{191}", "F"),
    ("\u{192}", "f"),
    ("\u{193}", "G"),
    ("\u{195}", "hv"),
    ("\u{196}", "I"),
    ("\u{197}", "I"),
    ("\u{198}", "K"),
    ("\u{199}", "k"),
    ("\u{19A}", "l"),
    ("\u{19D}", "N"),
    ("\u{19E}", "n"),
    ("\u{1A2}", "OI"),
    ("\u{1A3}", "oi"),
    ("\u{1A4}", "P"),
    ("\u{1A5}", "p"),
    ("\u{1AB}", "t"),
    ("\u{1AC}", "T"),
    ("\u{1AD}", "t"),
    ("\u{1AE}", "T"),
    ("\u{1B2}", "V"),
    ("\u{1B3}", "Y"),
    ("\u{1B4}", "y"),
    ("\u{1B5}", "Z"),
    ("\u{1B6}", "z"),
    ("\u{1C4}", "DZ"),
    ("\u{1C5}", "Dz"),
    ("\u{1C6}", "dz"),
    ("\u{1E4}", "G"),
    ("\u{1E5}", "g"),
    ("\u{221}", "d"),
    ("\u{224}", "Z"),
    ("\u{225}", "z"),
    ("\u{234}", "l"),
    ("\u{235}", "n"),
    ("\u{236}", "t"),
    ("\u{237}", "j"),
    ("\u{238}", "db"),
    ("\u{239}", "qp"),
    ("\u{23A}", "A"),
    ("\u{23B}", "C"),
    ("\u{23C}", "c"),
    ("\u{23D}", "L"),
    ("\u{23E}", "T"),
    ("\u{23F}", "s"),
    ("\u{240}", "z"),
    ("\u{243}", "B"),
    ("\u{244}", "U"),
    ("\u{246}", "E"),
    ("\u{247}", "e"),
    ("\u{248}", "J"),
    ("\u{249}", "j"),
    ("\u{24C}", "R"),
    ("\u{24D}", "r"),
    ("\u{24E}", "Y"),
    ("\u{24F}", "y"),
    ("\u{253}", "b"),
    ("\u{255}", "c"),
    ("\u{256}", "d"),
    ("\u{257}", "d"),
    ("\u{25B}", "e"),
    ("\u{25F}", "j"),
    ("\u{260}", "g"),
    ("\u{261}", "g"),
    ("\u{262}", "G"),
    ("\u{266}", "h"),
    ("\u{267}", "h"),
    ("\u{268}", "i"),
    ("\u{26A}", "I"),
    ("\u{26B}", "l"),
    ("\u{26C}", "l"),
    ("\u{26D}", "l"),
    ("\u{271}", "m"),
    ("\u{272}", "n"),
    ("\u{273}", "n"),
    ("\u{274}", "N"),
    ("\u{276}", "OE"),
    ("\u{27C}", "r"),
    ("\u{27D}", "r"),
    ("\u{27E}", "r"),
    ("\u{280}", "R"),
    ("\u{282}", "s"),
    ("\u{288}", "t"),
    ("\u{289}", "u"),
    ("\u{28B}", "v"),
    ("\u{28F}", "Y"),
    ("\u{290}", "z"),
    ("\u{291}", "z"),
    ("\u{299}", "B"),
    ("\u{29B}", "G"),
    ("\u{29C}", "H"),
    ("\u{29D}", "j"),
    ("\u{29F}", "L"),
    ("\u{2A0}", "q"),
    ("\u{2A3}", "dz"),
    ("\u{2A5}", "dz"),
    ("\u{2A6}", "ts"),
    ("\u{2AA}", "ls"),
    ("\u{2AB}", "lz"),
    ("\u{1D00}", "A"),
    ("\u{1D01}", "AE"),
    ("\u{1D03}", "B"),
    ("\u{1D04}", "C"),
    ("\u{1D05}", "D"),
    ("\u{1D06}", "D"),
    ("\u{1D07}", "E"),
    ("\u{1D0A}", "J"),
    ("\u{1D0B}", "K"),
    ("\u{1D0C}", "L"),
    ("\u{1D0D}", "M"),
    ("\u{1D0F}", "O"),
    ("\u{1D18}", "P"),
    ("\u{1D1B}", "T"),
    ("\u{1D1C}", "U"),
    ("\u{1D20}", "V"),
    ("\u{1D21}", "W"),
    ("\u{1D22}", "Z"),
    ("\u{1D6B}", "ue"),
    ("\u{1D6C}", "b"),
    ("\u{1D6D}", "d"),
    ("\u{1D6E}", "f"),
    ("\u{1D6F}", "m"),
    ("\u{1D70}", "n"),
    ("\u{1D71}", "p"),
    ("\u{1D72}", "r"),
    ("\u{1D73}", "r"),
    ("\u{1D74}", "s"),
    ("\u{1D75}", "t"),
    ("\u{1D76}", "z"),
    ("\u{1D7A}", "th"),
    ("\u{1D7B}", "I"),
    ("\u{1D7D}", "p"),
    ("\u{1D7E}", "U"),
    ("\u{1D80}", "b"),
    ("\u{1D81}", "d"),
    ("\u{1D82}", "f"),
    ("\u{1D83}", "g"),
    ("\u{1D84}", "k"),
    ("\u{1D85}", "l"),
    ("\u{1D86}", "m"),
    ("\u{1D87}", "n"),
    ("\u{1D88}", "p"),
    ("\u{1D89}", "r"),
    ("\u{1D8A}", "s"),
    ("\u{1D8C}", "v"),
    ("\u{1D8D}", "x"),
    ("\u{1D8E}", "z"),
    ("\u{1D8F}", "a"),
    ("\u{1D91}", "d"),
    ("\u{1D92}", "e"),
    ("\u{1D93}", "e"),
    ("\u{1D96}", "i"),
    ("\u{1D99}", "u"),
    ("\u{1E9A}", "a"),
    ("\u{1E9C}", "s"),
    ("\u{1E9D}", "s"),
    ("\u{1E9E}", "SS"),
    ("\u{1EFA}", "LL"),
    ("\u{1EFB}", "ll"),
    ("\u{1EFC}", "V"),
    ("\u{1EFD}", "v"),
    ("\u{1EFE}", "Y"),
    ("\u{1EFF}", "y"),
    ("\u{A9}", "(C)"),
    ("\u{AE}", "(R)"),
    ("\u{20A0}", "CE"),
    ("\u{20A2}", "Cr"),
    ("\u{20A3}", "Fr."),
    ("\u{20A4}", "L."),
    ("\u{20A7}", "Pts"),
    ("\u{20BA}", "TL"),
    ("\u{20B9}", "Rs"),
    ("\u{210C}", "x"),
    ("\u{211E}", "Rx"),
    ("\u{33A7}", "m/s"),
    ("\u{33AE}", "rad/s"),
    ("\u{33C6}", "C/kg"),
    ("\u{33D7}", "pH"),
    ("\u{33DE}", "V/m"),
    ("\u{33DF}", "A/m"),
    ("\u{BC}", " 1/4"),
    ("\u{BD}", " 1/2"),
    ("\u{BE}", " 3/4"),
    ("\u{2153}", " 1/3"),
    ("\u{2154}", " 2/3"),
    ("\u{2155}", " 1/5"),
    ("\u{2156}", " 2/5"),
    ("\u{2157}", " 3/5"),
    ("\u{2158}", " 4/5"),
    ("\u{2159}", " 1/6"),
    ("\u{215A}", " 5/6"),
    ("\u{215B}", " 1/8"),
    ("\u{215C}", " 3/8"),
    ("\u{215D}", " 5/8"),
    ("\u{215E}", " 7/8"),
    ("\u{215F}", " 1/"),
    ("\u{3007}", "0"),
    ("\u{2018}", "'"),
    ("\u{2019}", "'"),
    ("\u{201A}", ","),
    ("\u{201B}", "'"),
    ("\u{201C}", "\""),
    ("\u{201D}", "\""),
    ("\u{201E}", ",,"),
    ("\u{201F}", "\""),
    ("\u{2032}", "'"),
    ("\u{2033}", "\""),
    ("\u{301D}", "\""),
    ("\u{301E}", "\""),
    ("\u{AB}", "<<"),
    ("\u{BB}", ">>"),
    ("\u{2039}", "<"),
    ("\u{203A}", ">"),
    ("\u{2010}", "-"),
    ("\u{2011}", "-"),
    ("\u{2012}", "-"),
    ("\u{2013}", "-"),
    ("\u{2014}", "-"),
    ("\u{2015}", "-"),
    ("\u{FE31}", "-"),
    ("\u{FE32}", "-"),
    ("\u{FE58}", "-"),
    ("\u{2016}", "||"),
    ("\u{2044}", "/"),
    ("\u{2045}", "["),
    ("\u{2046}", "]"),
    ("\u{204E}", "*"),
    ("\u{3001}", ","),
    ("\u{3002}", "."),
    ("\u{3008}", "<"),
    ("\u{3009}", ">"),
    ("\u{300A}", "<<"),
    ("\u{300B}", ">>"),
    ("\u{3014}", "["),
    ("\u{3015}", "]"),
    ("\u{3018}", "["),
    ("\u{3019}", "]"),
    ("\u{301A}", "["),
    ("\u{301B}", "]"),
    ("\u{FE11}", ","),
    ("\u{FE12}", "."),
    ("\u{FE39}", "["),
    ("\u{FE3A}", "]"),
    ("\u{FE3D}", "<<"),
    ("\u{FE3E}", ">>"),
    ("\u{FE3F}", "<"),
    ("\u{FE40}", ">"),
    ("\u{FE51}", ","),
    ("\u{FE5D}", "["),
    ("\u{FE5E}", "]"),
    ("\u{FF5F}", "(("),
    ("\u{FF60}", "))"),
    ("\u{FF61}", "."),
    ("\u{FF64}", ","),
    ("\u{D7}", "*"),
    ("\u{F7}", "/"),
    ("\u{2212}", "-"),
    ("\u{2215}", "/"),
    ("\u{2216}", "\\"),
    ("\u{2223}", "|"),
    ("\u{2225}", "||"),
    ("\u{226A}", "<<"),
    ("\u{226B}", ">>"),
    ("\u{2985}", "(("),
    ("\u{2986}", "))"),
];

/// What glibc's `iconv('UTF-8', 'ASCII//TRANSLIT', $c)` gives each code
/// point in the "C" locale, after `ascii()`'s `ltrim()` of ``'`"^~``: the
/// code points whose answer is not `?`
/// (`oracle/recorders/string_iconv_translit.php`).
static ICONV_TRANSLIT: LazyLock<HashMap<char, &'static str>> = LazyLock::new(|| {
    include_str!("../data/iconv_translit.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let (code, ascii) = line.split_once('\t')?;
            Some((char::from_u32(u32::from_str_radix(code, 16).ok()?)?, ascii))
        })
        .collect()
});

/// A rule of `ascii($rules)`: a rule name (a transliterator id or one of
/// `nfd`, `nfkd`, `latin-ascii`, `de-ascii`, `[:nonspacing mark:] remove`),
/// a `Transliterator` or a closure.
#[derive(Clone)]
pub enum AsciiRule {
    Rule(String),
    Transliterator(Transliterator),
    Closure(Arc<dyn Fn(&str) -> String + Send + Sync>),
}

impl std::fmt::Debug for AsciiRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rule(rule) => f.debug_tuple("Rule").field(rule).finish(),
            Self::Transliterator(t) => f.debug_tuple("Transliterator").field(&t.id()).finish(),
            Self::Closure(_) => f.write_str("Closure"),
        }
    }
}

impl AsciiRule {
    /// A rule name.
    pub fn rule(rule: &str) -> Self {
        Self::Rule(rule.to_owned())
    }

    /// A closure rule.
    pub fn closure(f: impl Fn(&str) -> String + Send + Sync + 'static) -> Self {
        Self::Closure(Arc::new(f))
    }

    /// PHP's truthiness of the rule: an empty or `"0"` name is false.
    fn is_truthy(&self) -> bool {
        !matches!(self, Self::Rule(rule) if rule.is_empty() || rule == "0")
    }
}

/// `ascii($rules)`: applies `nfd`, the rules, `latin-ascii`,
/// `any-latin/bgn` (`any-latin` where ICU has no such transliterator),
/// `nfkd` and `[:nonspacing mark:] remove` in turn while non-ASCII text
/// remains, keeping the ASCII prefix out of each rule but its last
/// character; once the rules run out (or an empty rule stops them), each
/// remaining character becomes iconv's transliteration.
pub(crate) fn ascii<S: AbstractString>(s: &S, rules: &[AsciiRule]) -> Result<S> {
    let mut rules: VecDeque<AsciiRule> = rules.iter().cloned().collect();
    rules.push_front(AsciiRule::rule("nfd"));
    rules.push_back(AsciiRule::rule("latin-ascii"));
    rules.push_back(AsciiRule::rule("any-latin/bgn"));
    rules.push_back(AsciiRule::rule("nfkd"));
    rules.push_back(AsciiRule::rule("[:nonspacing mark:] remove"));

    let mut out = String::new();
    let mut rest = text(s).to_owned();
    loop {
        let ascii_prefix = rest.bytes().take_while(u8::is_ascii).count();
        if ascii_prefix + 1 >= rest.len() {
            break;
        }
        if ascii_prefix > 1 {
            out.push_str(&rest[..ascii_prefix - 1]);
            rest.drain(..ascii_prefix - 1);
        }
        let rule = rules.pop_front().filter(AsciiRule::is_truthy);
        if rule.is_none() {
            // An empty rule interrupts the next ones
            rules.clear();
        }
        rest = match rule {
            Some(AsciiRule::Transliterator(t)) => t.transliterate(&rest),
            Some(AsciiRule::Closure(f)) => f(&rest),
            Some(AsciiRule::Rule(rule)) => apply_ascii_rule(&rest, &rule.to_lowercase())?,
            None => rest
                .chars()
                .map(|c| {
                    if c.is_ascii() {
                        c.to_string()
                    } else {
                        ICONV_TRANSLIT
                            .get(&c)
                            .map_or_else(|| "?".to_owned(), |&a| a.to_owned())
                    }
                })
                .collect(),
        };
    }
    out.push_str(&rest);
    Ok(s.with_string(out.into_bytes()))
}

/// One rule name of `ascii()` (lowercase).
fn apply_ascii_rule(s: &str, rule: &str) -> Result<String> {
    Ok(match rule {
        "nfd" => intl::normalized(s, Form::Nfd),
        "nfkd" => intl::normalized(s, Form::Nfkd),
        "[:nonspacing mark:] remove" => String::from_utf8_lossy(
            &Regex::new(b"/\\p{Mn}++/u", "preg_replace")?.replace(s.as_bytes(), b"", None)?,
        )
        .into_owned(),
        "latin-ascii" => {
            static MAP: LazyLock<HashMap<char, &'static str>> =
                LazyLock::new(|| char_map(&TRANSLIT));
            strtr(s, &MAP)
        }
        "de-ascii" => {
            let s = Regex::new(b"/([AUO])\\x{0308}(?=\\p{Ll})/u", "preg_replace")?.replace(
                s.as_bytes(),
                b"$1e",
                None,
            )?;
            let mut s = String::from_utf8_lossy(&s).into_owned();
            for (from, to) in [
                ("a\u{308}", "ae"),
                ("o\u{308}", "oe"),
                ("u\u{308}", "ue"),
                ("A\u{308}", "AE"),
                ("O\u{308}", "OE"),
                ("U\u{308}", "UE"),
            ] {
                s = s.replace(from, to);
            }
            s
        }
        _ => {
            let transliterator = match Transliterator::create(rule) {
                Some(t) => t,
                None if rule == "any-latin/bgn" => {
                    Transliterator::create("any-latin").ok_or_else(|| unknown_rule("any-latin"))?
                }
                None => return Err(unknown_rule(rule)),
            };
            transliterator.transliterate(s)
        }
    })
}

fn unknown_rule(rule: &str) -> Error {
    Error::invalid(format!("Unknown transliteration rule \"{rule}\"."))
}

/// `getLocaleTransliterator($locale, $id)`: the `<locale>-<id>`
/// transliterator, else its parent locale's (`nl_BE` -> `nl`).
fn locale_transliterator(locale: &str, id: &str) -> Option<Transliterator> {
    Transliterator::create(&format!("{locale}-{id}")).or_else(|| {
        let i = locale.find('_')?;
        Transliterator::create(&format!("{}-{id}", &locale[..i]))
    })
}

/// `localeLower($locale)`.
pub(crate) fn locale_lower<S: AbstractString>(s: &S, locale: &str) -> S {
    match locale_transliterator(locale, "Lower") {
        Some(t) => s.with_string(t.transliterate(text(s)).into_bytes()),
        None => s.lower(),
    }
}

/// `localeUpper($locale)`.
pub(crate) fn locale_upper<S: AbstractString>(s: &S, locale: &str) -> S {
    match locale_transliterator(locale, "Upper") {
        Some(t) => s.with_string(t.transliterate(text(s)).into_bytes()),
        None => s.upper(),
    }
}

/// `localeTitle($locale)`.
pub(crate) fn locale_title<S: AbstractString>(s: &S, locale: &str) -> S {
    let string = match locale_transliterator(locale, "Title") {
        Some(t) => t.transliterate(text(s)),
        None => mb::convert_case_title(text(s)),
    };
    s.with_string(string.into_bytes())
}

/// `localeLower($locale, $regexp)`.
pub(crate) fn locale_lower_matches<S: AbstractString>(
    s: &S,
    locale: &str,
    regexp: &[u8],
) -> Result<S> {
    match locale_transliterator(locale, "Lower") {
        Some(t) => convert_matches(s, regexp, |m| t.transliterate(m)),
        None => convert_matches(s, regexp, lower_text),
    }
}

/// `localeUpper($locale, $regexp)`.
pub(crate) fn locale_upper_matches<S: AbstractString>(
    s: &S,
    locale: &str,
    regexp: &[u8],
) -> Result<S> {
    match locale_transliterator(locale, "Upper") {
        Some(t) => convert_matches(s, regexp, |m| t.transliterate(m)),
        None => convert_matches(s, regexp, mb::strtoupper),
    }
}

/// `localeTitle($locale, $regexp)`.
pub(crate) fn locale_title_matches<S: AbstractString>(
    s: &S,
    locale: &str,
    regexp: &[u8],
) -> Result<S> {
    match locale_transliterator(locale, "Title") {
        Some(t) => convert_matches(s, regexp, |m| t.transliterate(m)),
        None => convert_matches(s, regexp, mb::convert_case_title),
    }
}

pub(crate) fn utf8(bytes: &[u8]) -> Result<&str> {
    std::str::from_utf8(bytes).map_err(|_| Error::invalid_utf8())
}

/// The string of a Unicode class (always valid UTF-8).
pub(crate) fn text<S: AbstractString>(s: &S) -> &str {
    std::str::from_utf8(s.as_bytes()).unwrap_or_default()
}

/// `fromCodePoints(...$codes)`: each code (modulo 0x200000) as UTF-8, then
/// `new static()`, which refuses what is not valid UTF-8.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
pub(crate) fn from_code_points<S: AbstractString>(codes: &[i64]) -> Result<S> {
    let mut string = Vec::new();
    for &code in codes {
        let code = code % 0x0020_0000;
        if code < 0x80 {
            string.push(code as u8);
        } else if code < 0x800 {
            string.extend([0xc0 | (code >> 6) as u8, 0x80 | (code & 0x3f) as u8]);
        } else if code < 0x10000 {
            string.extend([
                0xe0 | (code >> 12) as u8,
                0x80 | (code >> 6 & 0x3f) as u8,
                0x80 | (code & 0x3f) as u8,
            ]);
        } else {
            string.extend([
                0xf0 | (code >> 18) as u8,
                0x80 | (code >> 12 & 0x3f) as u8,
                0x80 | (code >> 6 & 0x3f) as u8,
                0x80 | (code & 0x3f) as u8,
            ]);
        }
    }
    S::create(&string)
}

/// `camel()`.
pub(crate) fn camel<S: AbstractString>(s: &S) -> Result<S> {
    // a letter keeps its combining marks; the other marks, like the variation selector of an emoji, are separators
    // (upstream skips the first alternative with (*SKIP)(*F); here the callback keeps it)
    let words = Regex::new(b"/(\\pL\\pM*+)|[^\\pL0-9]++/u", "preg_replace")?.replace_callback(
        s.as_bytes(),
        None,
        |m| {
            Ok(m.get(1)
                .copied()
                .flatten()
                .filter(|letter| !letter.is_empty())
                .unwrap_or(b" ")
                .to_vec())
        },
    )?;
    let words = String::from_utf8(words).unwrap_or_default();
    let mut parts = words.trim_matches(' ').split(' ');
    let first = parts.next().unwrap_or_default();

    // the first word starts lowercased unless an uppercase letter follows (XMLHttpRequest, iPhone), the other ones start uppercased
    let mut chars = first.chars();
    let mut out = if Regex::new(b"/^.\\pM*+\\p{Lu}/u", "preg_match")?
        .first(first.as_bytes(), 0)?
        .is_some()
    {
        first.to_owned()
    } else {
        match chars.next() {
            None => String::new(),
            Some('\u{130}') => format!("i\u{307}{}", chars.as_str()),
            Some(c) => mb::strtolower(c.encode_utf8(&mut [0; 4])) + chars.as_str(),
        }
    };
    for part in parts {
        let mut chars = part.chars();
        out.extend(chars.next().map(mb::title_char));
        out.push_str(chars.as_str());
    }
    Ok(s.with_string(out.into_bytes()))
}

/// `codePointsAt($offset)` (`AbstractUnicodeString`'s).
pub(crate) fn code_points_at<S: AbstractString>(s: &S, offset: i64) -> Vec<u32> {
    let str = s.slice(offset, Some(1));
    text(&str).chars().map(|c| c as u32).collect()
}

/// `folded($compat)`.
pub(crate) fn folded<S: AbstractString>(s: &S, compat: bool) -> S {
    static MAP: LazyLock<HashMap<char, &'static str>> = LazyLock::new(|| char_map(&FOLD));

    let t = text(s);
    if compat {
        return s.with_string(intl::normalize(t, Form::NfkcCf).into_bytes());
    }
    let string = strtr(&intl::normalize(t, Form::Nfc), &MAP);
    s.with_string(mb::strtolower(&string).into_bytes())
}

/// A `strtr()` table whose keys are single code points.
fn char_map(pairs: &'static [(&'static str, &'static str)]) -> HashMap<char, &'static str> {
    pairs
        .iter()
        .filter_map(|&(from, to)| Some((from.chars().next()?, to)))
        .collect()
}

/// `strtr($s, $map)` with [`char_map`]'s table.
fn strtr(s: &str, map: &HashMap<char, &'static str>) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match map.get(&c) {
            Some(to) if !c.is_ascii() => out.push_str(to),
            _ => out.push(c),
        }
    }
    out
}

/// `join($strings, $lastGlue)` (`AbstractUnicodeString`'s).
pub(crate) fn join<S: AbstractString>(
    s: &S,
    strings: &[&[u8]],
    last_glue: Option<&[u8]>,
) -> Result<S> {
    let joined = crate::byte_string::join_bytes(s.as_bytes(), strings, last_glue);
    utf8(&joined)?;
    Ok(s.with_string(joined))
}

/// `lower()`.
pub(crate) fn lower<S: AbstractString>(s: &S) -> S {
    s.with_string(lower_text(text(s)).into_bytes())
}

pub(crate) fn lower_text(s: &str) -> String {
    mb::strtolower(&s.replace('\u{130}', "i\u{307}"))
}

/// `replaceMatches($regexp, ...)` with `convert` on each whole match.
pub(crate) fn convert_matches<S: AbstractString>(
    s: &S,
    regexp: &[u8],
    convert: impl Fn(&str) -> String,
) -> Result<S> {
    s.replace_matches(
        regexp,
        Replacement::Callback(&mut |m| {
            let part = std::str::from_utf8(m[0].unwrap_or_default()).unwrap_or_default();
            convert(part).into_bytes()
        }),
    )
}

/// `upper()`.
pub(crate) fn upper<S: AbstractString>(s: &S) -> S {
    s.with_string(mb::strtoupper(text(s)).into_bytes())
}

/// `AbstractUnicodeString::normalize()`: `CodePointString`'s.
pub(crate) fn normalize<S: AbstractString>(s: &S, form: i64) -> Result<S> {
    let Some(form @ (Form::Nfc | Form::Nfd | Form::Nfkc | Form::Nfkd)) = Form::from_php(form)
    else {
        return Err(Error::invalid("Unsupported normalization form."));
    };
    Ok(s.with_string(intl::normalized(text(s), form).into_bytes()))
}

/// The `$padStr` checks of `padBoth()`, `padEnd()` and `padStart()`.
fn pad_string(pad: &[u8]) -> Result<()> {
    if pad.is_empty() {
        return Err(Error::invalid_utf8());
    }
    utf8(pad).map(|_| ())
}

/// `pad($len, $pad, $type)` after the `$padStr` checks.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
pub(crate) fn pad<S: AbstractString>(s: &S, len: i64, pad: &[u8], kind: php::PadType) -> Result<S> {
    pad_string(pad)?;
    let pad = s.with_string(pad.to_vec());
    let s_len = s.length() as i64;
    if len <= s_len {
        return Ok(s.cloned());
    }
    let pad_len = pad.length() as i64;
    let free_len = len - s_len;
    let piece = |n: i64| -> Vec<u8> {
        let rest = n % pad_len;
        let mut out = pad.as_bytes().repeat((n / pad_len) as usize);
        if rest != 0 {
            out.extend_from_slice(pad.slice(0, Some(rest)).as_bytes());
        }
        out
    };
    match kind {
        php::PadType::Right => s.append(&[&piece(free_len)]),
        php::PadType::Left => s.prepend(&[&piece(free_len)]),
        php::PadType::Both => {
            // $freeLen /= 2: ceil() to the right, floor() to the left
            let right = free_len - free_len / 2;
            let left = free_len / 2;
            s.append(&[&piece(right)])?.prepend(&[&piece(left)])
        }
    }
}

/// `replaceMatches()`'s check of a replacement string.
pub(crate) fn check_replacement(to: &[u8]) -> Result<()> {
    if !to.is_empty() {
        utf8(to)?;
    }
    Ok(())
}

/// `reverse()`: the graphemes in reverse order.
pub(crate) fn reverse<S: AbstractString>(s: &S) -> S {
    let t = text(s);
    let out: String = intl::str_split(t).into_iter().rev().collect();
    s.with_string(out.into_bytes())
}

/// `snake()`.
pub(crate) fn snake<S: AbstractString>(s: &S) -> Result<S> {
    let camel = s.camel()?;
    let first = Regex::new(
        b"/(\\p{Lu}\\pM*+)(?=\\p{Lu}\\pM*+\\p{Ll})/u",
        "preg_replace",
    )?
    .replace(camel.as_bytes(), b"\\1_", None)?;
    let second = Regex::new(b"/([\\p{Ll}0-9]\\pM*+)(\\p{Lu})/u", "preg_replace")?
        .replace(&first, b"\\1_\\2", None)?;
    Ok(s.with_string(mb::strtolower(utf8(&second)?).into_bytes()))
}

/// `title($allWords)`.
pub(crate) fn title<S: AbstractString>(s: &S, all_words: bool) -> Result<S> {
    let mut converted = false;
    // As with MB_CASE_TITLE, a combining mark or an apostrophe inside a word doesn't start a new one: "don't" gives "Don't"
    let out = Regex::new(
        // (upstream skips the first alternative with (*SKIP)(*F); here the callback keeps it)
        // \w and \b are spelled out as PCRE2 10.44 reads them under /u: php-regex counts every mark as \w
        b"/((?<=\\pL)\\pM++[\\p{L}\\p{N}\\p{Mn}\\p{Pc}]?)|(?<![\\p{L}\\p{M}]['\\x{2019}])(?:(?<![\\p{L}\\p{N}\\p{Mn}\\p{Pc}])(?=[\\p{L}\\p{N}\\p{Mn}\\p{Pc}])|(?<=[\\p{L}\\p{N}\\p{Mn}\\p{Pc}])(?![\\p{L}\\p{N}\\p{Mn}\\p{Pc}]))./u",
        "preg_replace_callback",
    )?
    .replace_callback(
        s.as_bytes(),
        None,
        |m| {
            let matched = m[0].unwrap_or_default();
            let skipped = m
                .get(1)
                .copied()
                .flatten()
                .is_some_and(|part| !part.is_empty());
            if skipped || (converted && !all_words) {
                return Ok(matched.to_vec());
            }
            converted = true;
            let c = std::str::from_utf8(matched).unwrap_or_default();
            Ok(c.chars()
                .map(mb::title_char)
                .collect::<String>()
                .into_bytes())
        },
    )?;
    Ok(s.with_string(out))
}

/// The code points a `trim()` list names: each one, and with `..` in the
/// list, `x..y` as the range from `x` to `y` (`quoteCharRanges()`).
fn char_class(chars: &[u8]) -> Result<Vec<(u32, u32)>> {
    let chars = std::str::from_utf8(chars).map_err(|_| Error::invalid("Invalid UTF-8 chars."))?;
    let list: Vec<char> = chars.chars().collect();
    if !chars.contains("..") {
        return Ok(list.iter().map(|&c| (c as u32, c as u32)).collect());
    }
    let mut class = Vec::new();
    let n = list.len();
    let mut i = 0;
    while i < n {
        if i + 3 < n && list[i + 1] == '.' && list[i + 2] == '.' && list[i] <= list[i + 3] {
            class.push((list[i] as u32, list[i + 3] as u32));
            i += 4;
            continue;
        }
        if list[i] != '.' || list.get(i + 1) != Some(&'.') {
            class.push((list[i] as u32, list[i] as u32));
        }
        i += 1;
    }
    Ok(class)
}

/// `trim()`, `trimStart()` and `trimEnd()`: `preg_replace()` of runs of the
/// listed code points at either end.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "mirrors the upstream PHP signature's bool parameters"
)]
pub(crate) fn trim<S: AbstractString>(
    s: &S,
    chars: Option<&[u8]>,
    left: bool,
    right: bool,
) -> Result<S> {
    let chars = chars.unwrap_or(TRIM_CHARS.as_bytes());
    if chars.is_empty() {
        return Ok(s.cloned());
    }
    let class = char_class(chars)?;
    let member = |c: char| {
        class
            .iter()
            .any(|&(lo, hi)| (lo..=hi).contains(&(c as u32)))
    };
    let mut t = text(s);
    if left {
        t = t.trim_start_matches(member);
    }
    if right {
        t = t.trim_end_matches(member);
    }
    Ok(s.with_string(t.as_bytes().to_vec()))
}

/// `AbstractUnicodeString::trimPrefix()` / `trimSuffix()` under `ignoreCase()`:
/// `preg_replace("{^(?:$prefix)}iuD", '')` with each prefix quoted.
pub(crate) fn trim_affix_ignore_case<S: AbstractString>(
    s: &S,
    affix: Needle,
    suffix: bool,
) -> Result<S> {
    let list: Vec<Vec<u8>> = match affix {
        Needle::One(a) => vec![a],
        Needle::Many(a) => a,
    };
    let alternatives: Vec<Vec<u8>> = list.iter().map(|a| php::preg_quote(a)).collect();
    let body = alternatives.join(&b'|');
    let pattern = if suffix {
        [b"{(?:".as_slice(), &body, b")$}iuD"].concat()
    } else {
        [b"{^(?:".as_slice(), &body, b")}iuD"].concat()
    };
    let out = Regex::new(&pattern, "preg_replace")?.replace(s.as_bytes(), b"", None)?;
    Ok(s.with_string(out))
}

/// `width($ignoreAnsiDecoration)`: the widest line, in terminal columns.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "PHP's int and float conversions, offsets and lengths, as upstream"
)]
pub(crate) fn width(string: &str, ignore_ansi_decoration: bool) -> usize {
    let mut s = string.to_owned();
    if ignore_ansi_decoration && s.contains('\x07') {
        s = remove_bel_osc(&s);
    }
    s.retain(|c| !matches!(c, '\x00' | '\x05' | '\x07'));
    if s.contains('\r') {
        s = s.replace("\r\n", "\n").replace('\r', "\n");
    }

    let mut width = 0;
    for line in s.split('\n') {
        let line = if ignore_ansi_decoration {
            remove_ansi(line)
        } else {
            line.replace(is_cc, "")
        };
        let line_width = wcswidth(&line);
        if line_width > width as i64 {
            width = line_width as usize;
        }
    }
    width
}

/// `\p{Cc}` or DEL: C0 and C1 controls.
fn is_cc(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1F}' | '\u{7F}'..='\u{9F}')
}

/// `preg_replace('/\x1B\][^\x07\x1B\n\r]*+\x07/', '', $s)`.
fn remove_bel_osc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find("\x1B]") {
        let body = &rest[at + 2..];
        let end = body
            .find(['\x07', '\x1B', '\n', '\r'])
            .filter(|&e| body[e..].starts_with('\x07'));
        if let Some(e) = end {
            out.push_str(&rest[..at]);
            rest = &body[e + 1..];
        } else {
            out.push_str(&rest[..at + 2]);
            rest = body;
        }
    }
    out.push_str(rest);
    out
}

/// The per-line `preg_replace()` of `width()`: escape sequences (CSI; DCS,
/// OSC, SOS, PM and APC up to ST; any other ESC with its intermediate and
/// final bytes) and runs of control characters.
fn remove_ansi(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut at = 0;
    let in_range = |b: u8, lo: u8, hi: u8| (lo..=hi).contains(&b);
    while at < bytes.len() {
        if bytes[at] == 0x1b {
            let next = at + 1;
            // \[ [\x30-\x3F]*+ [\x20-\x2F]*+ [\x40-\x7E]
            if bytes.get(next) == Some(&b'[') {
                let mut k = next + 1;
                while bytes.get(k).is_some_and(|&b| in_range(b, 0x30, 0x3f)) {
                    k += 1;
                }
                while bytes.get(k).is_some_and(|&b| in_range(b, 0x20, 0x2f)) {
                    k += 1;
                }
                if bytes.get(k).is_some_and(|&b| in_range(b, 0x40, 0x7e)) {
                    at = k + 1;
                    continue;
                }
            }
            // [P\]X^_] .*? \x1B\\
            if bytes.get(next).is_some_and(|b| b"P]X^_".contains(b))
                && let Some(end) = line[next + 1..].find("\x1B\\")
            {
                at = next + 1 + end + 2;
                continue;
            }
            // [\x20-\x2F]*+ [\x30-\x7E]?
            let mut k = next;
            while bytes.get(k).is_some_and(|&b| in_range(b, 0x20, 0x2f)) {
                k += 1;
            }
            if bytes.get(k).is_some_and(|&b| in_range(b, 0x30, 0x7e)) {
                k += 1;
            }
            at = k;
            continue;
        }
        let c = line[at..].chars().next().unwrap_or('\0');
        if !is_cc(c) {
            out.push(c);
        }
        at += c.len_utf8();
    }
    out
}

/// `EMOJI_REGEX` (PCRE2 10.40 and later): `[\p{ExtPict}\x{1F1E6}-\x{1F1FF}#*0-9]`.
pub(crate) fn is_emoji(c: char) -> bool {
    let cp = c as u32;
    matches!(c, '#' | '*' | '0'..='9')
        || (0x1f1e6..=0x1f1ff).contains(&cp)
        || in_table(tables::EXTPICT, cp)
}

pub(crate) fn in_table(table: &[(u32, u32)], cp: u32) -> bool {
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < cp {
                std::cmp::Ordering::Less
            } else if lo > cp {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// `wcswidth()`: -1 if a control character remains.
fn wcswidth(string: &str) -> i64 {
    let mut width = 0i64;
    let mut last_char: Option<char> = None;
    let mut last_width = 0;
    let mut joined = false;
    // A character after which ZWJ, VS16 or a skin tone joins: non-ASCII
    // (`1 < strlen($lastChar)`) and an emoji.
    let joinable = |c: Option<char>| c.is_some_and(|c| !c.is_ascii() && is_emoji(c));
    for c in string.chars() {
        if joined {
            joined = false;
            if !c.is_ascii() && is_emoji(c) {
                continue;
            }
        }
        let cp = c as u32;
        if (0x20..0x7f).contains(&cp) {
            width += 1;
            last_char = Some(c);
            last_width = 1;
            continue;
        }
        if cp == 0
            || cp == 0x034f
            || cp == 0x061c
            || (0x1160..=0x11ff).contains(&cp)
            || cp == 0x180e
            || (0x200b..=0x200f).contains(&cp)
            || cp == 0x2028
            || cp == 0x2029
            || (0x202a..=0x202e).contains(&cp)
            || (0x2060..=0x206f).contains(&cp)
            || (0xd7b0..=0xd7ff).contains(&cp)
            || cp == 0xfeff
            || (0xfff0..=0xfffb).contains(&cp)
        {
            joined = cp == 0x200d && joinable(last_char);
            continue;
        }
        if cp < 0xa0 {
            return -1;
        }
        if cp == 0xfe0f {
            if last_char.is_some_and(is_emoji) && last_width == 1 {
                width += 1;
                last_width = 2;
            }
            continue;
        }
        if cp > 0xffff {
            if (0x13430..=0x1343f).contains(&cp)
                || (0x1bca0..=0x1bca3).contains(&cp)
                || (0x1d173..=0x1d17a).contains(&cp)
                || (0xe0000..=0xe0fff).contains(&cp)
            {
                continue;
            }
            if (0x1f3fb..=0x1f3ff).contains(&cp) && joinable(last_char) {
                if last_width == 1 {
                    width += 1;
                    last_width = 2;
                }
                continue;
            }
        }
        if in_table(tables::ZERO, cp) {
            continue;
        }
        if in_table(tables::WIDE, cp) {
            width += 2;
            last_char = Some(c);
            last_width = 2;
            continue;
        }
        width += 1;
        last_char = Some(c);
        last_width = 1;
    }
    width
}
