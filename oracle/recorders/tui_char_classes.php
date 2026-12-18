<?php
// How the oracle's PHP classifies each code point for symfony/tui, for
// crates/tui/tests/data/char_classes.tsv (scripts/record.sh tui-char-classes),
// from which scripts/gen-tui-tables.py writes crates/tui/src/tables.rs:
//
// - wide: mb_strwidth() of the code point is 2 (mbstring's own table);
// - mismeasured: AnsiUtils::MISMEASURED_BY_MB_STRWIDTH matches it;
// - punctuation: the class of AnsiUtils::isPunctuation() matches it;
// - whitespace: /\s/u matches it (AnsiUtils::isWhitespace());
// - word: /\w/u matches it;
// - cjk: TextWrapper::CJK_PATTERN matches it;
// - non_latin: KeyParser::isNonLatinLetterOrDigit() is true for it.
//
// Each line is "<class>\t<first>\t<last>", code points in hex, one line per
// range of consecutive code points. Surrogates are skipped (not UTF-8).
// The first line names the PCRE and Unicode versions.

$classes = [
    'wide' => static fn (string $c): bool => 2 === mb_strwidth($c, 'UTF-8'),
    'mismeasured' => static fn (string $c): bool => 1 === preg_match('/[\t\p{M}\p{Cf}\p{Cn}\x{1160}-\x{11FF}\x{2028}-\x{2029}\x{D7B0}-\x{D7FF}\x{1F3FB}-\x{1F3FF}]/u', $c),
    'punctuation' => static fn (string $c): bool => 1 === preg_match('/[(){}[\]<>.,;:\'"!?+\-=*\/\\\\|&%^$#@~`\p{Pd}\p{Ps}\p{Pe}\p{Pi}\p{Pf}\p{Po}]/u', $c),
    'whitespace' => static fn (string $c): bool => 1 === preg_match('/\s/u', $c),
    'word' => static fn (string $c): bool => 1 === preg_match('/\w/u', $c),
    'cjk' => static fn (string $c): bool => 1 === preg_match('/[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}\p{Bopomofo}]/u', $c),
    'non_latin' => static fn (string $c): bool => mb_ord($c, 'UTF-8') > 127 && 1 === preg_match('/^(?![\p{Latin}\p{Common}\p{Inherited}])[\p{L}\p{M}\p{N}]$/u', $c),
];

printf("# PCRE %s, mbstring %s\n", PCRE_VERSION, \defined('MB_ONIGURUMA_VERSION') ? 'oniguruma '.MB_ONIGURUMA_VERSION : 'without oniguruma');

foreach ($classes as $name => $test) {
    $start = null;
    for ($cp = 0; $cp <= 0x110000; ++$cp) {
        $in = $cp < 0x110000 && ($cp < 0xD800 || $cp > 0xDFFF) && $test(mb_chr($cp, 'UTF-8'));
        if ($in && null === $start) {
            $start = $cp;
        } elseif (!$in && null !== $start && ($cp < 0xD800 || $cp > 0xDFFF)) {
            printf("%s\t%X\t%X\n", $name, $start, $cp - 1);
            $start = null;
        }
    }
}
