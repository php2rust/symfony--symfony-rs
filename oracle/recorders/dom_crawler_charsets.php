<?php
// Crawler::addContent() keeps the charset of a <meta> tag when
// convertToHtmlEntities('charset=', $charset) returns 'charset=' (the
// code below is that method's body). Each mbstring encoding and alias,
// some iconv names and unknown names: [name, kept].
// Plain PHP image. Output: crates/dom-crawler/tests/data/charsets.json

error_reporting(E_ALL & ~E_DEPRECATED);

$names = [];
foreach (mb_list_encodings() as $e) {
    $names[] = $e;
    foreach (mb_encoding_aliases($e) as $a) {
        $names[] = $a;
    }
}
$names = array_merge($names, [
    'UTF16', 'UTF32', 'UCS2', 'UCS4', 'unicode', 'UnicodeLittle', 'utf-16le', 'utf-7',
    'UTF7', 'CP1200', 'UCS-2-INTERNAL', 'gbk', 'Shift_JIS', 'windows-1250', 'foobar', 'x',
]);
$out = [];
foreach (array_values(array_unique($names)) as $cs) {
    set_error_handler(static fn () => throw new \Exception());
    try {
        $r = mb_encode_numericentity('charset=', [0x80, 0x10FFFF, 0, 0x1FFFFF], $cs);
    } catch (\Exception|\ValueError) {
        try {
            $r = iconv($cs, 'UTF-8', 'charset=');
            $r = mb_encode_numericentity($r, [0x80, 0x10FFFF, 0, 0x1FFFFF], 'UTF-8');
        } catch (\Exception|\ValueError) {
            $r = 'charset=';
        }
    } finally {
        restore_error_handler();
    }
    $out[] = [$cs, 'charset=' === $r];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
