<?php
// Strings are base64 (most are not UTF-8).
//
// Records mb_detect_encoding($string, $encodings, true) for the strings and
// encoding lists of symfony/validator's CharsetValidatorTest and a spread of
// byte patterns, for crates/validator's php::mb_detect_encoding. A null
// encoding list is the default detect order. "error" is the class and
// message of a ValueError. "names" maps each encoding mbstring knows to
// its aliases, so unknown names can be told from known but unported ones.
//
//   php oracle/recorders/validator_mb_detect_encoding.php > crates/validator/tests/data/mb_detect_encoding.json

$strings = [
    // CharsetValidatorTest
    'my ascii string', 'my ûtf 8', 'string', 'my non-Äscîi string', '😊',
    // ASCII edge cases
    '', "\0", "a\0b", "\x7F", "tab\tand\nnewline", "\x1B[0m",
    // Latin-1 bytes that are not UTF-8
    "caf\xE9", "\xC0\xC1", "\xFF", "\x80", "\xA0nbsp", "na\xEFve \xE9t\xE9",
    // Valid UTF-8 of other lengths
    'Straße', '日本語', 'Привет', "\u{10FFFF}", "e\u{0301}",
    // Invalid UTF-8
    "\xC3", "ab\xFFcd", "\xE2\x82", "\xED\xA0\x80", "\xC0\xAF", "\xF4\x90\x80\x80",
    // Bytes that are valid both as UTF-8 and as Latin-1
    "\xC3\xA9", "\xC2\xA0", "\xE2\x82\xAC",
];
$lists = [
    null,
    'ASCII', 'UTF-8', 'ISO-8859-1', '7bit',
    ['ASCII'], ['UTF-8'], ['ISO-8859-1'], ['7bit'],
    ['ASCII', 'UTF-8'], ['UTF-8', 'ASCII'],
    ['ASCII', 'ISO-8859-1'], ['ISO-8859-1', 'ASCII'],
    ['UTF-8', 'ISO-8859-1'], ['ISO-8859-1', 'UTF-8'],
    ['7bit', 'UTF-8'], ['UTF-8', '7bit'], ['7bit', 'ASCII'], ['ASCII', '7bit'],
    ['ASCII', 'UTF-8', 'ISO-8859-1'], ['ISO-8859-1', 'UTF-8', 'ASCII'],
    'ASCII, UTF-8', 'utf8', 'us-ascii', 'latin1', 'Utf-8', '8bit',
    'no-such-encoding', [], '', ' utf-8 ,ascii', 'auto', ['auto'], 'pass', ['UTF-8', 'no-such-encoding'],
];

$names = [];
foreach (mb_list_encodings() as $name) {
    $names[$name] = mb_encoding_aliases($name);
}

$cases = [];
foreach ($lists as $list) {
    foreach ($strings as $string) {
        $case = ['string' => base64_encode($string), 'encodings' => $list];
        try {
            $case['result'] = $list === null ? mb_detect_encoding($string, strict: true) : mb_detect_encoding($string, $list, true);
        } catch (\Throwable $e) {
            $case['error'] = [$e::class, $e->getMessage()];
        }
        $cases[] = $case;
    }
}

echo json_encode(['php' => PHP_VERSION, 'detect_order' => mb_detect_order(), 'names' => $names, 'cases' => $cases], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), "\n";
