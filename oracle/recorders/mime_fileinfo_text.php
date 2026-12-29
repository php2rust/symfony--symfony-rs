<?php
// Answers of PHP's finfo to short texts, for
// crates/mime/tests/data/fileinfo_text.tsv (scripts/record.sh
// mime-fileinfo-text): what is JSON, NDJSON and CSV, and which encodings are
// a text. Each line: the bytes in base64, the MIME type.

mt_srand(7);

/** $n parts of $alphabet. */
function parts(array $alphabet, int $n): string
{
    $s = '';
    for ($i = 0; $i < $n; ++$i) {
        $s .= $alphabet[mt_rand(0, count($alphabet) - 1)];
    }

    return $s;
}

/** Something like a JSON value. */
function json(int $depth): string
{
    $ws = [' ', "\n", '', '', '', "\t", "\r"][mt_rand(0, 6)];
    $items = static function (callable $item): string {
        $all = [];
        for ($n = mt_rand(0, 3); $n > 0; --$n) {
            $all[] = $item();
        }

        return implode(',', $all).(mt_rand(0, 8) ? '' : ',');
    };
    switch (mt_rand(0, $depth > 3 ? 5 : 8)) {
        case 0:
            return $ws.['1', '-1', '0', '01', '1.', '.5', '1e5', '1E-2', '-', '1.2.3', '--1', '+1', '1e', '-.5', '1.5e+3'][mt_rand(0, 14)];
        case 1:
            return $ws.['true', 'false', 'null', 'tru', 'nul', 'True', 'truefalse'][mt_rand(0, mt_rand(0, 1) ? 2 : 6)];
        case 2:
        case 3:
        case 4:
            return $ws.'"'.parts(['a', 'b', ' ', '\\n', '\\"', '\\\\', '\\u00e9', "\n", 'é', mt_rand(0, 6) ? 'x' : '\\x', mt_rand(0, 6) ? 'y' : '\\u12', mt_rand(0, 9) ? 'z' : "\0", mt_rand(0, 9) ? 'z' : "\x01", '/', '\\/'], mt_rand(0, 4)).'"'.$ws;
        case 5:
            return $ws;
        case 6:
        case 7:
            return $ws.'['.$items(static fn () => json($depth + 1)).']'.$ws;
        default:
            return $ws.'{'.$items(static fn () => (mt_rand(0, 15) ? '"k"' : 'k').$ws.(mt_rand(0, 15) ? ':' : '').json($depth + 1)).'}'.$ws;
    }
}

$texts = [
    '{}','[]','[1]','{"a":1}',' {"a":1} ',"\n[1,2]\n",'1','"abc"','true','null','{"a":1}{"b":2}',"{\"a\":1}\n{\"b\":2}\n","{\"a\":1}\n{\"b\":2}","{\"a\":1}\n\n{\"b\":2}\n","[1]\n[2]\n","{\"a\":1}\n2\n","{\"a\":1}\nx",'{"a":1,}','[1,]','[1,,2]','{"a"}','{a:1}',"{'a':1}",'[01]','[1.]','[.5]','[-1]','[+1]','[1e5]','[1e]','[1E+5]','[-]','[NaN]','["a\\"b"]','["\\u00e9"]','["\\u00"]','["\\x"]','["\\\\"]',"[\"a\nb\"]","[\"a\tb\"]","\xEF\xBB\xBF[1]","[\"\xC3\xA9\"]","[\"\xE9\"]","[\"\x01\"]","[\"\x00\"]",'[1','{"a":1','{"a":[1,2}','// c'."\n".'[1]','[1] // c','[true,false,null]','[tru]','[True]','[TRUE]','{"a":1 "b":2}','{"a" : 1 , "b" : [ ] }','{1:2}','{"a":1}}','[1]]','[1] ]',str_repeat('[',30).str_repeat(']',30),str_repeat('[',501).str_repeat(']',501),str_repeat('[',2000).str_repeat(']',2000),"[1]\r\n","[1]\r\n[2]\r\n","[1]\0","\0[1]","\t[1]","\v[1]","\f[1]","[1\v]",'["a","b"',"{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n{bad\n","{\"a\":\n1}\n{\"b\":2}\n","\n{\"a\":1}\n{\"b\":2}\n","[1][2]\n","[1] \n[2]\n","[1]\n [2]\n","[1]\n[2]\n[3","{\"a\":\"\x7f\"}","{\"\":1}",'{"a":1,"a":2}','[12345678901234567890123]','["\\/"]',"[\"\\\n\"]",mb_convert_encoding('[1]','UTF-16LE'),"\xff\xfe".mb_convert_encoding('[1]','UTF-16LE'),"a,b\n1,2\n","a,b\n","a,b\n1,2","a;b\n1;2\n","a,b\n1,2,3\n","\"a\",\"b\"\n\"1\",\"2\"\n","a\n1\n2\n","a,b\n1,2\n3\n","a,b\r\n1,2\r\n","a,b\n\"x\ny\",2\n","a,b\n1,2\n\n","\na,b\n1,2\n",",\n,\n","a,b\n1,2\n3,4\n5,6\n7,8\n9,1\n1,1\n1,1\n1,1\n1,1\n1,1\n1,1,1\n","a,\"b\"x\n1,2\n","<?php a,b\n1,2\n",
    "\xE9,b\n1,2\n","\x01,b\n1,2\n","\0,b\n1,2\n","\xEF\xBB\xBFa,b\n1,2\n","a,b\r1,2\r","a,b\n1,\"2\n","a,b\n1,\"2\"\"x\"\n","a,b\n 1,2\n","{\"a\":1}\n[2]","[1]\ntrue\n","[1]\n\"a\"","[1]\n{}\n","\"a\n\",b\n1,2\n","a,b\n1,2\n3,4\n5,6\n7,8\n9,1\n1,1\n1,1\n1,1\n1,1\n1,1,1\n","a,b\n1,2\n3,4\n5,6\n7,8\n9,1\n1,1\n1,1\n1,1\n1,1,1\n","a,b\n1,2\n3,4\n5,6\n7,8\n9,1\n1,1\n1,1\n1,1\n1,1","a,b\n1,2\n3,4","#include <x>,b\n#include <y>,c\n","[1.2.3]","[--1]","[1-2]","[0x1]","[1.e2]","[.]","[-.]","[1e5.2]","{,}","[,]","{\"a\":1,,}","{\"a\":,}","[\"a\"\"b\"]","[\"a\"b]","{\"a\"\n:\n1}","[1 2]","{\"a\":1}\r{\"b\":1}","{}[]","{}{","{} {} x","[\"\\u12G4\"]","{\"a\":tru}","[nulll]","[null1]","[\"\xff\xfe\"]","[\xff]","[1]\x1a","\"a\",[1]","-1","12","1.5","123456","[1]\n[2","[1]\n[","{}\n{}\n{","<?php\n[1];",'{"$schema": 1}','{% if %}',
    "caf\xE9 au lait\n", "\x80\x85\x9F", "a\x1Bb", "a\x7Fb", "a\x0Eb",
    "\xE9<html><body>x</body></html>", "<html>\xE9</html>", "<?php echo '\xE9';",
    "c x\n\nc y\n", "c x\r\nc y\r\n", "\tx\nc y", "c\n", "c x\nx",
    str_repeat("c x\n", 99)."x\n", str_repeat("c x\n", 100)."x\n",
    "\0\1".str_repeat("\1", 8), "\0\x14", "\0\x14abcdefghij", implode('', array_map('chr', range(0, 9))),
    "<?php echo '\x1F';", "<?php\n\necho 1;\x01", "<?php phpinfo();\0",
    "#!/bin/sh\necho \xE9\n", "\xE9\n<?xml version=\"1.0\"?>", "<?xml version=\"1.0\"?><a>\xE9</a>",
];
foreach (['UTF-16LE' => "\xFF\xFE", 'UTF-16BE' => "\xFE\xFF"] as $encoding => $mark) {
    foreach (['text', "a,b\n1,2\n", '<?php echo 1;', '<html><body>x</body></html>', "#!/bin/sh\necho", "\x01", 'é'] as $text) {
        $texts[] = $mark.mb_convert_encoding($text, $encoding, 'UTF-8');
        $texts[] = mb_convert_encoding($text, $encoding, 'UTF-8');
    }
}
foreach ([250, 251, 252] as $n) {
    $texts[] = str_repeat('[', $n).str_repeat(']', $n);
    $texts[] = str_repeat('{"a":', $n).'1'.str_repeat('}', $n);
}
foreach (["\n" => 'x', "\n  x" => "\n", ' ' => "y;\n"] as $first => $next) {
    foreach ([0, 5, 10, 12, 20, 60] as $n) {
        $texts[] = "class A {\n  x;\n}".$first.str_repeat($next, $n);
    }
}
$texts[] = 'class A {'.str_repeat("x\n", 5000)."}\n";
for ($i = 0; $i < 1500; ++$i) {
    $text = mt_rand(0, 1) ? '['.json(1).']' : json(0);
    $texts[] = match (mt_rand(0, 5)) {
        0 => $text."\n".json(0),
        1 => $text.$text,
        2 => $text."\n".$text."\n".json(0),
        default => $text,
    };
}
for ($i = 0; $i < 1000; ++$i) {
    $texts[] = parts(['a', 'b', '1', ',', ',', ',', ',', "\n", "\n", '"', '"', ' ', mt_rand(0, 3) ? 'c' : "\r\n", mt_rand(0, 8) ? 'x' : 'é', mt_rand(0, 8) ? 'x' : "\xE9", mt_rand(0, 20) ? 'x' : "\0", mt_rand(0, 20) ? 'x' : "\x01", mt_rand(0, 5) ? ',' : ';'], mt_rand(4, 16));
}
for ($i = 0; $i < 600; ++$i) {
    $columns = mt_rand(2, 3);
    $lines = [];
    for ($j = mt_rand(2, 12); $j > 0; --$j) {
        $fields = [];
        for ($n = $columns + (mt_rand(0, 25) ? 0 : 1); $n > 0; --$n) {
            $fields[] = ['a', '', '"x"', '"a,b"', "\"a\nb\"", 'a"b', '"a""b"', '"a"b', ' 1', ' "q"', 'é'][mt_rand(0, 10)];
        }
        $lines[] = implode(',', $fields);
    }
    $texts[] = implode(["\n", "\r\n"][mt_rand(0, 1)], $lines).(mt_rand(0, 3) ? "\n" : '');
}

$finfo = new finfo(FILEINFO_MIME_TYPE);
$path = tempnam(sys_get_temp_dir(), 'text');
echo '# PHP ', PHP_VERSION, ", scripts/record.sh mime-fileinfo-text\n";
foreach ($texts as $text) {
    file_put_contents($path, $text);
    echo base64_encode($text), "\t", $finfo->file($path), "\n";
}
unlink($path);
