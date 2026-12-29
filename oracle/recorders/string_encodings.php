<?php
// The encodings of mbstring and iconv that ByteString::toCodePointString()
// and AbstractString::toByteString() convert, as PHP answers them
// (scripts/record.sh string), for crates/string/tests/encodings.rs. JSON:
// "names": for each name whether mbstring knows it, and the text "aéжあ" in
// it (hexadecimal; null when iconv() fails).
// "encodings": for one name of each encoding
// - "one": the character of each byte, U+FFFD for an invalid one;
// - "two": for each first byte that is no character, the characters of that
//   byte with each second byte from 0x30;
// - "written": the bytes of each character up to U+2FFFF that is not
//   written as the first bytes above that are read as it, null if PHP has
//   none. Of the characters of four bytes only each 97th is there.
// "texts": whole texts in UTF-16 and UTF-32.

error_reporting(0);
mb_substitute_character('none');

$encodings = [
    ['ASCII', 'US-ASCII'],
    ['ISO-8859-1', 'ISO8859-1', 'latin1'],
    ['ISO-8859-2', 'ISO8859-2', 'latin2'],
    ['ISO-8859-3', 'ISO8859-3', 'latin3'],
    ['ISO-8859-4', 'ISO8859-4', 'latin4'],
    ['ISO-8859-5', 'ISO8859-5', 'cyrillic'],
    ['ISO-8859-6', 'ISO8859-6', 'arabic'],
    ['ISO-8859-7', 'ISO8859-7', 'greek'],
    ['ISO-8859-8', 'ISO8859-8', 'hebrew'],
    ['ISO-8859-9', 'ISO8859-9', 'latin5'],
    ['ISO-8859-10', 'ISO8859-10', 'latin6'],
    ['ISO-8859-11'],
    ['ISO-8859-13', 'ISO8859-13'],
    ['ISO-8859-14', 'ISO8859-14', 'latin8'],
    ['ISO-8859-15', 'ISO8859-15'],
    ['ISO-8859-16', 'ISO8859-16'],
    ['KOI8-R'], ['KOI8-U'], ['CP866', 'IBM866'], ['macintosh'], ['TIS-620'],
    ['windows-874', 'CP874'],
    ['windows-1250', 'CP1250'],
    ['windows-1251', 'CP1251'],
    ['windows-1252', 'CP1252'],
    ['windows-1253', 'CP1253'],
    ['windows-1254', 'CP1254'],
    ['windows-1256', 'CP1256'],
    ['windows-1257', 'CP1257'],
    ['Shift_JIS', 'SJIS'],
    ['CP932', 'SJIS-win', 'Windows-31J'],
    ['EUC-JP'], ['EUC-KR'],
    ['CP949', 'UHC'],
    ['GB2312', 'EUC-CN'],
    ['GBK', 'CP936'],
    ['GB18030'],
];
$wide = ['UTF-16', 'UTF-16BE', 'UTF-16LE', 'UTF-32', 'UTF-32BE', 'UTF-32LE'];

function known(string $name): bool
{
    try {
        mb_convert_encoding('a', $name, 'UTF-8');

        return true;
    } catch (ValueError) {
        return false;
    }
}

function read(string $bytes, string $name, bool $known): ?string
{
    if ($known) {
        return false === mb_detect_encoding($bytes, $name, true) ? null : mb_convert_encoding($bytes, 'UTF-8', $name);
    }
    $text = iconv($name, 'UTF-8', $bytes);

    return false === $text ? null : $text;
}

function written(string $text, string $name, bool $known): ?string
{
    $bytes = $known ? mb_convert_encoding($text, $name, 'UTF-8') : iconv('UTF-8', $name, $text);

    return false === $bytes || '' === $bytes ? null : bin2hex($bytes);
}

$out = ['names' => [], 'encodings' => [], 'texts' => []];
foreach ([...$encodings, ...array_map(static fn ($name) => [$name], $wide)] as $names) {
    foreach ($names as $name) {
        $out['names'][$name] = [known($name), written('aéжあ', $name, known($name))];
    }
}
foreach ($encodings as [$name]) {
    $known = known($name);
    $one = '';
    $two = $expected = $other = [];
    $add = static function (string $bytes) use ($name, $known, &$expected): string {
        $c = read($bytes, $name, $known);
        if (null === $c || 1 !== mb_strlen($c, 'UTF-8')) {
            return "\u{FFFD}";
        }
        $expected[$c] ??= bin2hex($bytes);

        return $c;
    };
    for ($i = 0; $i < 256; ++$i) {
        $one .= $add(chr($i));
    }
    for ($i = 0x80; $i < 256; ++$i) {
        if ("\u{FFFD}" !== mb_substr($one, $i, 1, 'UTF-8')) {
            continue;
        }
        $row = '';
        for ($j = 0x30; $j < 256; ++$j) {
            $row .= $add(chr($i).chr($j));
        }
        if ('' !== str_replace("\u{FFFD}", '', $row)) {
            $two[dechex($i)] = $row;
        }
    }
    for ($i = 0; $i < 0x30000; ++$i) {
        if ($i >= 0xD800 && $i < 0xE000) {
            continue;
        }
        $bytes = written($c = mb_chr($i, 'UTF-8'), $name, $known);
        if ($bytes !== ($expected[$c] ?? null) && (8 !== strlen($bytes ?? '') || 0 === $i % 97)) {
            $other[dechex($i)] = $bytes;
        }
    }
    $out['encodings'][$name] = ['one' => $one, 'two' => (object) $two, 'written' => (object) $other];
}
foreach ($wide as $name) {
    foreach (['', '0061', '6100', 'feff0061', 'fffe6100', 'd83dde00', '3dd800de', 'd83d', '00', '00000061', '61000000', '0000feff00000061', 'fffe000061000000', '0001f600', '00110000', '0000d800'] as $bytes) {
        $out['texts'][] = [$name, $bytes, read(hex2bin($bytes), $name, true)];
    }
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE), "\n";
