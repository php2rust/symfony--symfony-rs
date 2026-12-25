<?php

// Records whether PHP 8.4's PCRE matches symfony/mime's
// AbstractHeader::PHRASE_REGEX (as createPhrase() does),
// for crates/mime/tests/php/phrase_test.rs. php-pcre has no `(?1)`
// recursion, so the port matches the pattern by hand. Prints JSON; inputs
// are base64. `error` is set where preg_match() fails (backtrack limit).

spl_autoload_register(static function (string $class): void {
    $prefix = 'Symfony\\Component\\Mime\\';
    if (str_starts_with($class, $prefix)) {
        require __DIR__.'/../../upstream/symfony/mime/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
    }
});

$pattern = (new ReflectionClassConstant(Symfony\Component\Mime\Header\AbstractHeader::class, 'PHRASE_REGEX'))->getValue();

$inputs = [
    '', ' ', 'a', 'Fabien', 'Fabien Potencier', ' Fabien', 'Fabien ', "Fabien\tPotencier", 'Fabien  Potencier',
    '"Fabien"', '"Fab ien"', '"Fab\\"ien"', '"Fab\\\\"', '"unterminated', 'a"b"c', '"a" "b"', '"a"b', '""',
    '(comment)', 'a (comment)', '(comment) a', 'a (nested (comment)) b', 'a (unbalanced', 'a unbalanced)', 'a ()',
    'a (c\\)d)', "a\r\n b", "a\r\nb", "a\r\n", "\r\n a", "a \r\n\tb", "a\r\n \r\n b", 'J Doe (ACME)', 'Chris Corbyn, DHE',
    'Fabien Potencier, "from Symfony"', 'a.b', 'a,b', 'a;b', 'a:b', 'a<b>', 'a@b', 'a[b]', 'a\\b', "a\x00b", "a\x01b",
    "a\x7fb", "a\x80b", "\xc3\xa9", "\"\x01\"", "\"\x00\"", "\"\x7f\"", "\"\x80\"", '(a)(b)', 'a(b)c', '(a (b (c (d))))',
    "\"a[\x00-\x08\x0B\x0C\x0E-\x7F]b\"", "(a[\x00-\x08\x0B\x0C\x0E-\x7F]b)", "x (a[\x00-\x08\x0B\x0C\x0E-\x7F])", "\"[\x00-\x08\"",
    "(\x01)", "(\x00)", "(\\\x00)", '"a" (c) "b"', "!#\$%&'*+-/=?^_`{}|~", 'a  "b"  c', '(', ')', '"', '\\', "\t", "\r\n",
];
mt_srand(2026);
$alphabet = ['a', 'b', 'Z', '0', ' ', ' ', "\t", "\r\n", '(', ')', '"', '\\', '.', ',', '@', "\x01", "\x00", "\x7f", "\x80", '-', "\r", "\n"];
for ($i = 0; $i < 600; ++$i) {
    $s = '';
    $len = mt_rand(0, 16);
    for ($j = 0; $j < $len; ++$j) {
        $s .= $alphabet[mt_rand(0, count($alphabet) - 1)];
    }
    $inputs[] = $s;
}
// Mostly phrase pieces, so that many inputs match.
$pieces = ['Fab', 'ien', ' ', '  ', "\t", "\r\n ", '"q t"', '"a\\"b"', '(c)', '(c (d))', '(', ')', '"', ',', "\x01", '\\'];
for ($i = 0; $i < 400; ++$i) {
    $s = '';
    $len = mt_rand(1, 6);
    for ($j = 0; $j < $len; ++$j) {
        $s .= $pieces[mt_rand(0, count($pieces) - 1)];
    }
    $inputs[] = $s;
}
$cases = [];
foreach (array_unique($inputs) as $input) {
    // false (PCRE's backtrack limit) is "not a phrase" for createPhrase().
    $result = preg_match($pattern, $input);
    $cases[] = ['input' => base64_encode($input), 'match' => 1 === $result, 'error' => false === $result ? preg_last_error_msg() : null];
}
echo json_encode($cases, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
