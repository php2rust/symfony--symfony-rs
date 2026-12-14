<?php

// What AbstractUnicodeString::ascii()'s last fallback gives each code
// point: iconv('UTF-8', 'ASCII//TRANSLIT', $c) in the "C" locale (the
// oracle's glibc), then ascii()'s own ltrim() of '`"^~ for results longer
// than one byte, and '?' for an empty one (scripts/record.sh string).
//
// Output TSV: "# " header lines, then one line per non-ASCII code point
// whose result is not '?': the code point in hex, a tab, the result.

setlocale(\LC_CTYPE, 'C');
echo '# glibc iconv ASCII//TRANSLIT in the C locale, PHP ', \PHP_VERSION, ', ', \ICONV_IMPL, ' ', \ICONV_VERSION, "\n";
for ($cp = 0x80; $cp <= 0x10FFFF; ++$cp) {
    if ($cp >= 0xD800 && $cp <= 0xDFFF) {
        continue;
    }
    $c = (string) @iconv('UTF-8', 'ASCII//TRANSLIT', mb_chr($cp, 'UTF-8'));
    $c = 1 < \strlen($c) ? ltrim($c, '\'`"^~') : ('' !== $c ? $c : '?');
    if ('?' !== $c) {
        printf("%X\t%s\n", $cp, $c);
    }
}
