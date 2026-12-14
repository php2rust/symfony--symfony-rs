<?php

// Records how PHP 8.4's quoted_printable_encode() writes strings (as
// symfony/mime's QpContentEncoder calls it), for
// crates/mime/tests/php/quoted_printable_encode_test.rs. Prints JSON;
// inputs and outputs are base64.

$inputs = [
    '', 'a', 'message', "message\t", 'message ', "a =b", "\r\n", "\r", "\n", "a\rb", "a\nb", " \r\n", "\t\r\n",
    " \r", "a \rb", "\x00\x01\x7f\x80\xff", "=", "==", str_repeat('a', 75), str_repeat('a', 76), str_repeat('a', 150),
    str_repeat('a', 73)."=", str_repeat('a', 72)."=", str_repeat('a', 74)."é", str_repeat('a', 70)."é", str_repeat('a', 69)."€",
    str_repeat('a', 66)."😀", str_repeat('a', 67)."😀", str_repeat('é', 40), str_repeat('€', 30), str_repeat('😀', 20),
    str_repeat("a\r\n", 30), str_repeat('a', 74)."\r\nb", "\xf8\xf8\xf8", str_repeat('a', 70)."\xf5\xf5\xf5", str_repeat('a', 71)."\xc3",
    str_repeat("\xe2", 30), str_repeat('a', 74).' ', str_repeat('a', 75)." \r\n",
];
mt_srand(2026);
for ($i = 0; $i < 200; ++$i) {
    $s = '';
    $len = mt_rand(0, 300);
    for ($j = 0; $j < $len; ++$j) {
        $r = mt_rand(0, 9);
        $s .= match (true) {
            $r < 5 => chr(mt_rand(0x20, 0x7e)),
            $r < 6 => ["\r\n", "\r", "\n", "\t", ' '][mt_rand(0, 4)],
            $r < 8 => ['é', '€', '😀', 'ß'][mt_rand(0, 3)],
            default => chr(mt_rand(0, 255)),
        };
    }
    $inputs[] = $s;
}
$cases = [];
foreach ($inputs as $input) {
    $cases[] = ['input' => base64_encode($input), 'output' => base64_encode(quoted_printable_encode($input))];
}
echo json_encode($cases, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
