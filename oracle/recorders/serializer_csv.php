<?php

// Records how PHP 8.4's fgetcsv() and fputcsv() (empty escape, as
// symfony/serializer's CsvEncoder calls them) read and write records, for
// crates/serializer/tests/php/csv_test.rs. Prints JSON.

$read = [
    "a,b\n1,2\n", "a,b", "a,b\r\n1,2\r\n", "a,b\r1,2\r", "\n", "\n\n", "", ",\n", "a,\n", ",a",
    "\"a\",\"b\"\n", "\"a\"\"b\"\n", "\"a\nb\",c\n", "\"a\r\nb\",c\r\n", "\"a\"x,b\n", "\"a\" ,b\n",
    "  \"a\",b\n", "  a  ,b\n", "\"unterminated\n", "\"unterminated\nmore\n", "\"a\nb", "a\"b,c\n",
    "\t\"a\",b\n", "\"\",\"\"\n", "\"\"\n", "\"a\n\"\n", "a;b\n", "\\\"a\\\",b\n", "\"\\\"\",x\n",
    "x\n\ny\n", "\"a\n\n\nb\"\n", "a\r\n\r\nb\r\n", "\"a\"\r\n", "\"a\"\r", "\"a\"\"\n", "\x00,b\n",
    "a,b,", "\"a,b\",c", "'a',b\n", "a\n\"b\nc\",d\ne\n",
];
$readOptions = [[',', '"'], [';', '"'], [',', "'"]];
$reads = [];
foreach ($read as $input) {
    foreach ($readOptions as [$delimiter, $enclosure]) {
        $handle = fopen('php://temp', 'r+');
        fwrite($handle, $input);
        rewind($handle);
        $rows = [];
        while (false !== $cols = fgetcsv($handle, 0, $delimiter, $enclosure, '')) {
            $rows[] = $cols;
        }
        fclose($handle);
        $reads[] = ['input' => $input, 'delimiter' => $delimiter, 'enclosure' => $enclosure, 'rows' => $rows];
    }
}

$write = [
    [], [''], ['a', 'b'], ['a b'], ["a\tb"], ["a\nb"], ["a\rb"], ['a,b'], ['a"b'], ['"'], ['\\'], ['\\"'],
    ['a;b'], ["a'b"], [1, 2.5, -0.0, 1.0E+25, 0.1, true, false, null], [' '], ["\x00"], ['é'], ['a\\b"c'],
];
$writeOptions = [[',', '"', "\n"], [';', "'", "\r\n"], [',', '"', '']];
$writes = [];
foreach ($write as $fields) {
    foreach ($writeOptions as [$delimiter, $enclosure, $eol]) {
        $handle = fopen('php://temp', 'w+');
        fputcsv($handle, $fields, $delimiter, $enclosure, '', $eol);
        rewind($handle);
        $writes[] = ['fields' => $fields, 'delimiter' => $delimiter, 'enclosure' => $enclosure, 'eol' => $eol, 'output' => stream_get_contents($handle)];
        fclose($handle);
    }
}

echo json_encode(['read' => $reads, 'write' => $writes], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), "\n";
