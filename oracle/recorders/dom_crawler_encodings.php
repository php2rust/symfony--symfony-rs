<?php
// Crawler::parseHtml5() on encoded bytes: the encoding of the document it
// builds and its text, for known and unknown charsets, byte order marks and
// <meta> elements.
// Plain PHP image; loads upstream/symfony/dom-crawler/Crawler.php only.
// Output: crates/dom-crawler/tests/data/encodings.json

require '/work/upstream/symfony/dom-crawler/Crawler.php';

use Symfony\Component\DomCrawler\Crawler;

$utf16le = static fn (string $html) => mb_convert_encoding($html, 'UTF-16LE', 'UTF-8');
$utf16be = static fn (string $html) => mb_convert_encoding($html, 'UTF-16BE', 'UTF-8');
$p = '<p><b>é中</b>';

$contents = [
    'utf-8' => $p,
    'utf-8 bom' => "\xEF\xBB\xBF".$p,
    'utf-16le' => $utf16le($p),
    'utf-16le bom' => "\xFF\xFE".$utf16le($p),
    'utf-16be' => $utf16be($p),
    'utf-16be bom' => "\xFE\xFF".$utf16be($p),
    'latin1' => "<p><i>\xE9</i>",
    'iso-2022-jp' => "<p>\e\$B\$\"\e(B<\e(Bb>x",
    'shift-jis' => "<p>\x82\xA0<b>\x83\x5C</b>",
    'meta' => "<meta charset=windows-1252><p>\xE9",
    'meta quoted' => "<meta charset = 'windows-1251' ><p>\xE9",
    'meta upper case' => "<META CHARSET=\"ISO-8859-2\"><p>\xB1",
    'meta http-equiv' => "<meta http-equiv=\"Content-Type\" content=\"text/html; charset=windows-1251\"><p>\xE9",
    'meta http-equiv last' => "<meta content='text/html; charset=windows-1251' http-equiv=content-type><p>\xE9",
    'meta content only' => "<meta content=\"text/html; charset=windows-1251\"><p>\xE9",
    'meta unknown then known' => "<meta charset=nope><meta charset=windows-1251><p>\xE9",
    'meta utf-16' => '<meta charset=utf-16><p>é',
    'meta x-user-defined' => "<meta charset=x-user-defined><p>\xE9",
    'meta in a comment' => "<!-- <meta charset=windows-1251> --><p>\xE9",
    'meta in an attribute' => "<p title='<meta charset=windows-1251>'>\xE9",
    'meta other element' => "<metadata charset=windows-1251><p>\xE9",
    'meta after 1000 bytes' => str_repeat(' ', 990)."<meta charset=windows-1251><p>\xE9",
    'meta after 1024 bytes' => str_repeat(' ', 1030)."<meta charset=windows-1251><p>\xE9",
    'bom and meta' => "\xEF\xBB\xBF<meta charset=windows-1251><p>é",
];
// what the parser finds in the first 1024 bytes when the charset is unknown
$metas = [
    "<meta charset=windows-1251>",
    "<meta charset=windows-1251",
    "<meta charset=windows-1251 ",
    "<meta charset='windows-1251",
    "<meta charset=' windows-1251 '>",
    "<meta/charset=windows-1251/>",
    "<meta\x00charset=windows-1251>",
    "<meta foo charset=windows-1251>",
    "<meta charset=nope>",
    "<meta charset=nope><meta charset=windows-1251>",
    "<meta charset><meta charset=windows-1251>",
    "<meta charset=''><meta charset=windows-1251>",
    "<meta foo=bar><meta charset=windows-1251>",
    "<meta http-equiv=content-type><meta charset=windows-1251>",
    "<meta http-equiv=content-type content='charset=windows-1251'>",
    "<meta http-equiv=content-type content='charset = windows-1251;x'>",
    "<meta http-equiv=content-type content='charset=\"windows-1251\"'>",
    "<meta http-equiv=content-type content='charset=\"windows-1251'>",
    "<meta http-equiv=content-type content='charset charset=windows-1251'>",
    "<meta http-equiv=content-type content='xcharset=windows-1251'>",
    "<meta http-equiv=content-type content='charset=windows-1251 x'>",
    "<meta http-equiv=refresh content='charset=windows-1251'>",
    "<meta http-equiv=content-type content='charset=nope'><meta charset=windows-1251>",
    "<meta http-equiv=content-type content='charset=windows-1251' charset=koi8-r>",
    "<meta charset=koi8-r http-equiv=content-type content='charset=windows-1251'>",
    "<meta charset=koi8-r charset=windows-1251>",
    "<meta content='charset=windows-1251'><meta http-equiv=content-type>",
    "<!--><meta charset=windows-1251>",
    "<!---><meta charset=windows-1251>",
    "<!-- > <meta charset=windows-1251>",
    "<!-- --!><meta charset=windows-1251>",
    "<!doctype html><meta charset=windows-1251>",
    "<!doctype '>'><meta charset=windows-1251>",
    "<?xml encoding='koi8-r'?><meta charset=windows-1251>",
    "</p a='>'><meta charset=windows-1251>",
    "</ ><meta charset=windows-1251>",
    "</1><meta charset=windows-1251>",
    "<p a=\"<meta charset=koi8-r>\"><meta charset=windows-1251>",
    "<p a=<meta charset=windows-1251>",
    "<1 a='<meta charset=windows-1251>'>",
    "<title><meta charset=windows-1251></title>",
    "<script>'<meta charset=windows-1251>'</script>",
    "<meta charset=utf-16be>x",
    "<meta charset=x-user-defined>",
    "<meta charset=replacement>",
    "<meta charset=iso-2022-kr>",
    "<META CHARSET=KOI8-R>",
    "<meta  charset  =  koi8-r  >",
    "<meta charset=\"koi8-r\"x>",
    "<meta charset=koi8-r\">",
    "<meta =charset charset=koi8-r>",
    "<meta a=b/charset=koi8-r>",
    "<meta\tcharset=koi8-r>",
    "<meta\ncharset=koi8-r>",
    "<meta\x0ccharset=koi8-r>",
    "<meta\x0bcharset=koi8-r>",
    "<metacharset=koi8-r>",
    "<meta",
    "<meta ",
    "<meta>",
    "<meta charset=koi8-r>"."\xEF\xBB\xBF",
    "<meta http-equiv='Content-Type ' content='charset=koi8-r'>",
    "<meta http-equiv=content-type content=\"text/html;charset='koi8-r'\">",
    "<meta http-equiv=content-type content=\"charset=koi8-r\" http-equiv=refresh>",
    "<meta content='charset=koi8-r' content='charset=windows-1251' http-equiv=content-type>",
    "<?xml version='1.0' encoding='koi8-r'?>x",
    "\x3c\x00\x3f\x00\x78\x00",
    "<!x><meta charset=koi8-r>",
    "<!-><meta charset=koi8-r>",
    "<! --><meta charset=koi8-r>",
    "<meta charset=koi8-r\x0b>",
    "<meta charset=koi8\0-r>",
    "<meta name='a>b' charset=koi8-r>",
    "<meta charset charset=koi8-r>",
    "<meta content='charset=windows-1251' charset=koi8-r>",
    "<meta charset=koi8-r content='charset=windows-1251'>",
    "<meta http-equiv=content-type content='charset=x' content='charset=koi8-r'>",
    "<meta http-equiv=content-type content='x' content='charset=koi8-r'>",
    "<meta http-equiv=refresh http-equiv=content-type content='charset=koi8-r'>",
    "<meta charset content='charset=koi8-r' http-equiv=content-type>",
    "<meta content='charset=koi8-r' http-equiv=content-type charset>",
    "<meta http-equiv=CONTENT-type content='CHARSET=koi8-r'>",
    "<meta http-equiv content='charset=koi8-r'>",
    "<meta http-equiv=content-type content='charset=koi8-r,x'>",
    "<meta http-equiv=content-type content='charset=\"\"'>x<meta charset=koi8-r>",
    "<meta http-equiv=content-type content='charset='><meta charset=koi8-r>",
    "<meta http-equiv=content-type content='charset=koi8-r;'>",
    "<meta charset=/koi8-r>",
    "<meta charset=>koi8-r>",
    "<meta charset = >",
    "<meta foo/charset=koi8-r>",
    "<meta foo / charset=koi8-r>",
    "<meta 'x' charset=koi8-r>",
    "<meta \" charset=koi8-r>",
    "<meta charset='koi8-r' ",
    "<meta charset='koi8-r'",
    "<meta charset='koi8-r'x",
    "<meta charset=koi8-r/>",
    "<meta charset=\"\tkoi8-r\n\">",
    "<meta charset=koi8-r  foo",
    "<meta foo>charset=koi8-r>",
    "<!x '<meta charset=koi8-r>'>",
    "</x '<meta charset=koi8-r>'>",
    "</ '<meta charset=koi8-r>'>",
    "<x/a='<meta charset=koi8-r>'>",
    "<x/<meta charset=koi8-r>",
    "<x<meta charset=koi8-r>",
    "<<meta charset=koi8-r>",
    "<!-- x --><meta charset=koi8-r>",
    "<!--x-><meta charset=koi8-r>",
    "<!-- x ><meta charset=koi8-r>-->",
    "<x\n'<meta charset=koi8-r>'>",
    "<METAX><meta charset=koi8-r>",
    "<meta\r\ncharset=koi8-r>",
    "<meta charset=><meta charset=koi8-r>",
    "<meta charset = ><meta charset=koi8-r>",
    "<meta content='charset=koi8-r' charset>",
    "<meta content='charset=koi8-r' charset=''>",
    "<meta charset content='charset=koi8-r'>",
    "<meta http-equiv=content-type content='charset=\"\"'><meta charset=koi8-r>",
];
// mb_convert_encoding() of bytes that are not valid, or that the WHATWG decoder reads in another way
$utf16 = ["\x00\xd8", "\x00\xd8A\0", "\x00\xdcA\0", "\x00\xd8\x00\xd8\x00\xdcA\0", 'A', "\x00\xd8A", "\xff\xffA\0", "\xfd\xffA\0", "\x00\xd8\x00"];
$iso2022jp = [
    "\x80A", "\xa0A", "\xa1\xdf\xe0\xff", "\e", "\eA", "\e\e(I1", "\e(A", "\e(", "\e(I1A\e(BA", "\e(J\\~A", "\e\$B\"", "\e\$B\$", "\e\$B\x7f!A",
    "\e\$B\$\"\n\$\"", "\e\$B\xa4A", "\e\$(D\$\"", "\e\$(D0!", "\e\$@0!", "\e\$(@0!", "\e\$(B0!", "\e\$(C0!", "\e\$(", "\e\$A0!", "\e\$", "\e&@0!",
    "\x0e1\x0fA", "\x0e1\e(BA", "\e\$B0!\x0e1\x0f0!", "\e(J\x0e1\x0f\\", "\e\$B  A", "\e\$B\e(B\e\$BA", "\x7f", "\e\$B\$\"<b>\e(B<b>", "\e(I !_`~\x7f", "\e(I\xa1",
    "\e(Ho", "\e(J\x80", "\e\$B0\xa1", "\e\$B0\e(B", "\e\$B0\n!", "\e\$B0!\x80", "\e\$B0\x7f!",
];
foreach (["\e\$B", "\e\$(D"] as $set) {
    for ($row = 0x21; $row < 0x7F; ++$row) {
        $pairs = '';
        for ($cell = 0x21; $cell < 0x7F; ++$cell) {
            $pairs .= \chr($row).\chr($cell);
        }
        $iso2022jp[] = $set.$pairs;
    }
}
$charsets = ['UTF-8', 'utf8', 'ISO-8859-1', 'windows-1252', 'UTF-16', 'UTF-16LE', 'UTF-16BE', 'ISO-2022-JP', 'Shift_JIS', 'nope', ''];

$cases = [];
foreach ($contents as $name => $content) {
    foreach ($charsets as $charset) {
        $cases[] = [$name, $content, $charset];
    }
}
foreach ($metas as $meta) {
    $cases[] = ['prescan', $meta."<p>\xE9\xC1", 'nope'];
}
foreach ($utf16 as $bytes) {
    $cases[] = ['invalid', $utf16le('<p>a').$bytes, 'UTF-16LE'];
}
foreach ($iso2022jp as $bytes) {
    $cases[] = ['iso-2022-jp', '<p>'.$bytes, 'ISO-2022-JP'];
}
for ($lead = 0x80; $lead <= 0xFF; ++$lead) {
    $cases[] = ['shift-jis', '<p>'.\chr($lead)."\x40 ".\chr($lead)."\x9F ".\chr($lead)."\xE8", 'Shift_JIS'];
}
foreach (['replacement', 'iso-2022-kr', 'x-user-defined', ' UTF-8 ', 'latin1', 'GB18030', 'big5', 'euc-kr', 'euc-jp'] as $charset) {
    $cases[] = ['label', "<p>a\x80\xC1\x30\xFF\x81<b>\xE9</b>\x8F", $charset];
}

$parse = new ReflectionMethod(Crawler::class, 'parseHtml5');
$out = [];
foreach ($cases as [$name, $content, $charset]) {
    $doc = $parse->invoke(new Crawler(), $content, $charset);
    $out[] = ['name' => $name, 'content' => base64_encode($content), 'charset' => $charset, 'encoding' => $doc->encoding, 'text' => $doc->documentElement->textContent];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
