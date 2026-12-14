<?php

// Records PHP 8.4's strip_tags($html) (no allowed tags), which symfony/mime's
// DefaultHtmlToTextConverter calls, for crates/mime/tests/php/strip_tags_test.rs.
// Loads no package. Prints JSON: a list of {input, output}, both base64.

$inputs = [
    '', 'a < b', 'a<b', 'a <b>c</b> d', 'x<!-- c > d -->y', 'x<!-- c', 'x<?php echo 1; ?>y',
    '<a href=">">t</a>', "<a href='>'>t</a>", 'a > b', '<<b>>x', '<a<b>c>d', "<b\nc>x", 'x<!x>y',
    'x<! -- > y', '1<2 and 3>2', "<p>a</p\n>b", "<a title=\"x'y\">z</a>", 'x</ y>z', 'x< /y>z',
    "x<\ty>z", '<scr<script>ipt>', 'a<?x>b', '<!DOCTYPE html>t', '<a"b>c">d', "<a'b>c'>d", 'x<-y',
    'x<!--a--b-->y', 'x<!-->y', 'x<!--->y', '<a b="\\">">q', 'x<?xml y?>z', 'x<? y ?> z ?>w',
    '<b>a</b><', '<', '<b', "a\0b", '<head><meta charset="utf-8"></head><b>HTML</b><style>css</style>',
    "<p>Caf\xc3\xa9 &amp; <i>th\xc3\xa9</i></p>", "<a href=\"x\">link</a>\n<br/>line", '<? "?>" ?>x',
    "<?php '?>' ?>x", '<!-- "-->" -->x', "<a href=\"x\"\n title='y'>z</a>",
];
mt_srand(2026);
$alphabet = ['<', '<', '>', '>', '!', '?', '-', '-', '"', "'", ' ', "\t", "\n", "\r", "\0", '/', 'a', 'b', 'p', '=', '\\', 'x', "\xc3\xa9"];
for ($i = 0; $i < 4000; ++$i) {
    $s = '';
    $n = mt_rand(0, 16);
    for ($j = 0; $j < $n; ++$j) {
        $s .= $alphabet[mt_rand(0, count($alphabet) - 1)];
    }
    $inputs[] = $s;
}
foreach (['<!--', '-->', '<?', '?>', '<!', '<a ', '</', '<b>', '<br/>'] as $w) {
    for ($i = 0; $i < 200; ++$i) {
        $s = '';
        $n = mt_rand(1, 6);
        for ($j = 0; $j < $n; ++$j) {
            $s .= mt_rand(0, 2) ? $alphabet[mt_rand(0, count($alphabet) - 1)] : $w;
        }
        $inputs[] = $s;
    }
}

$out = [];
foreach (array_values(array_unique($inputs)) as $input) {
    $out[] = ['input' => base64_encode($input), 'output' => base64_encode(strip_tags($input))];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
