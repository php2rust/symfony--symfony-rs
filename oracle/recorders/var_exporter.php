<?php
// VarExporter::export() of values without objects, as vectors for
// crates/var-exporter/tests/data/export.json (scripts/record.sh
// var-exporter): each case is the value, serialize()d, and the code.

require '/demo/vendor/autoload.php';

use Symfony\Component\VarExporter\VarExporter;

$strings = [
    '', 'a', "it's", 'back\\slash', "\n", "a\n", "\na", "a\nb", "a\r\nb", "a\n\nb", "a\0b", "\0",
    "a\n\r\0b", "line1\nline2\nline3\n", "x\u{202E}y", "\u{2066}\u{2069}", "é\nè", "tab\there",
    "'\n'", "\\\n\\", "a\rb\n", "\r", "\n\n", 'zero', '0', '12', '-3', '1.5',
];
$cases = [null, true, false, 0, 1, -7, PHP_INT_MAX, 1.5, -0.0, 0.1, 1e100, [], [1, 2, 3], [1 => 'a', 2 => 'b'],
    [0 => 'a', 5 => 'b', 6 => 'c', 2 => 'd'], ['a' => 1, 'b' => [true, null]], range(1, 25), range(1, 20),
    array_fill_keys(range('a', 'z'), 1), [[1, 2], [3, [4, []]]], ['k' => ['x' => "multi\nline", 'y' => 'z']],
    ['12' => 'numeric key', '-5' => 'negative', '007' => 'zero-padded', '' => 'empty'],
    [
        'app' => ['path' => './assets/app.js', 'entrypoint' => true],
        '@hotwired/stimulus' => ['version' => '3.2.1'],
        'bootstrap/dist/css/bootstrap.min.css' => ['version' => '5.3.3', 'type' => 'css'],
        'chart.js/auto' => ['version' => '4.4.0', 'package_specifier' => 'chart.js/auto'],
    ],
];
foreach ($strings as $s) {
    $cases[] = $s;
    $cases[] = [$s => $s];
    $cases[] = ['nested' => [$s, 'x' => $s]];
}

$out = [];
foreach ($cases as $value) {
    $out[] = ['value' => serialize($value), 'code' => VarExporter::export($value)];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR | JSON_INVALID_UTF8_SUBSTITUTE), "\n";
