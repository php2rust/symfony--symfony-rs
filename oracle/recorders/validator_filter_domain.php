<?php
// Records filter_var($s, FILTER_VALIDATE_DOMAIN) with and without
// FILTER_FLAG_HOSTNAME, which php-value's filter_var() does not support,
// for crates/validator's Hostname port. Inputs are hex, so any byte can
// be in one.
//
//   php oracle/recorders/validator_filter_domain.php > crates/validator/tests/data/filter_domain.json

$inputs = [
    '', '.', '..', 'a', 'a.', 'a..', '.a', 'a.b', 'a..b', 'a.b.', 'a.b..',
    '-', '-a', 'a-', 'a-b', 'a-.b', 'a.-b', 'a.b-', 'a.b-.', 'a--b', '-.a',
    '_', 'a_b', '_a', 'a_', 'a.b_c', '*', 'a*b', 'a b', ' a', 'a ', "a\x00b", "a\x00",
    '1', '1.2', '1.2.3.4', '0', '0.0', 'a1', '1a', '1-1',
    "\xc3\xa9", "a\xc3\xa9", "\xc3\xa9.com", "xn--bcher-kva.example", 'xn--', 'xn---',
    'example.com', 'www.example.com', 'my-site.co.uk', 'localhost', 'localhost.',
    'a.b.c.d.e.f', '.example.com', 'example..com', 'example.com.', 'example.com..',
    '-example.com', 'example-.com', 'exam_ple.com', 'example.c', 'example.123',
    '[::1]', '::1', '127.0.0.1', 'a:b', 'a/b', 'a@b', 'a%b', 'a!b',
    str_repeat('a', 63), str_repeat('a', 64), str_repeat('a', 63).'.com', str_repeat('a', 64).'.com',
    'com.'.str_repeat('a', 63), 'com.'.str_repeat('a', 64), str_repeat('a', 63).'.',
    str_repeat('a', 64).'.',
    implode('.', array_fill(0, 4, str_repeat('a', 63))).'.', // 255 with the final dot
    substr(implode('.', array_fill(0, 4, str_repeat('a', 63))), 0, 253),
    substr(implode('.', array_fill(0, 4, str_repeat('a', 63))), 0, 254),
    substr(implode('.', array_fill(0, 4, str_repeat('a', 63))), 0, 253).'.',
    substr(implode('.', array_fill(0, 4, str_repeat('a', 63))), 0, 254).'.',
    'A.B', 'ABC-def.GHI', 'a.b.-', 'a.b.c-', 'a.-.b', "a\tb", "a\nb", "\na", "a\n",
];

$out = [];
foreach ($inputs as $input) {
    $out[] = [
        'input' => bin2hex($input),
        'domain' => false !== filter_var($input, FILTER_VALIDATE_DOMAIN),
        'hostname' => false !== filter_var($input, FILTER_VALIDATE_DOMAIN, FILTER_FLAG_HOSTNAME),
    ];
}
echo json_encode($out, JSON_PRETTY_PRINT), "\n";
