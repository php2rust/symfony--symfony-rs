<?php
// Records getimagesize() width, height and type for GIF, PNG, JPEG, BMP
// and WebP headers, the inputs it refuses, and a few of the other types,
// for crates/validator's ImageValidator port. Inputs are hex, so any byte
// can be in one.
//
//   php oracle/recorders/validator_getimagesize.php > crates/validator/tests/data/getimagesize.json

$le16 = fn (int $n) => pack('v', $n);
$le32 = fn (int $n) => pack('V', $n);
$be16 = fn (int $n) => pack('n', $n);
$be32 = fn (int $n) => pack('N', $n);
$le24 = fn (int $n) => substr(pack('V', $n), 0, 3);

$gif = fn (string $version, int $w, int $h) => 'GIF'.$version.$le16($w).$le16($h)."\x00\x00\x00;";
$png = fn (int $w, int $h) => "\x89PNG\r\n\x1a\n".$be32(13).'IHDR'.$be32($w).$be32($h)."\x08\x02\x00\x00\x00".$be32(0);
$segment = fn (int $marker, string $data) => "\xFF".chr($marker).$be16(strlen($data) + 2).$data;
$sof = fn (int $marker, int $w, int $h) => $segment($marker, "\x08".$be16($h).$be16($w)."\x03\x01\x22\x00\x02\x11\x01\x03\x11\x01");
$jpeg = fn (string ...$segments) => "\xFF\xD8".implode('', $segments)."\xFF\xD9";
$app0 = $segment(0xE0, "JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00");
$bmp = fn (int $headerSize, int $w, int $h) => 'BM'.$le32(1000).$le32(0).$le32(54).$le32($headerSize)
    .(12 === $headerSize ? $le16($w).$le16($h).$le16(1).$le16(24) : $le32($w).$le32($h).$le16(1).$le16(24).str_repeat("\x00", max(0, $headerSize - 16)));
$riff = fn (string $chunk) => 'RIFF'.$le32(strlen($chunk) + 4).'WEBP'.$chunk;
$vp8 = fn (int $w, int $h) => $riff('VP8 '.$le32(18)."\x30\x01\x00\x9d\x01\x2a".$le16($w).$le16($h).str_repeat("\x00", 8));
$vp8l = fn (int $w, int $h) => $riff('VP8L'.$le32(10)."\x2f".$le32((($w - 1) & 0x3FFF) | ((($h - 1) & 0x3FFF) << 14)).str_repeat("\x00", 5));
$vp8x = fn (int $w, int $h) => $riff('VP8X'.$le32(10)."\x00\x00\x00\x00".$le24($w - 1).$le24($h - 1));

$inputs = [
    '', 'GIF', 'GIF89a', 'GIF89a'.$le16(2), 'hello world', "\n", 'ccc', '<svg></svg>',
    $gif('89a', 2, 2), $gif('87a', 640, 480), $gif('89a', 0, 0), $gif('89a', 65535, 1), $gif('xyz', 3, 4),
    $gif('89a', 8292, 8292), 'GIF89a'.$le16(7).$le16(9),
    $png(1, 1), $png(1920, 1080), $png(0, 5), $png(70000, 3), substr($png(10, 10), 0, 20), substr($png(10, 10), 0, 24),
    "\x89PNG\r\n\x1a\n", "\x89PNG\r\n\x1a\nxxxxxxxx".$be32(5).$be32(6),
    $jpeg($app0, $sof(0xC0, 4, 3)), $jpeg($sof(0xC2, 100, 200)), $jpeg($app0, $sof(0xC1, 7, 9)),
    $jpeg($app0, $segment(0xFE, 'comment'), $sof(0xC0, 33, 44)), $jpeg($segment(0xC4, str_repeat("\x00", 17)), $sof(0xC0, 5, 6)),
    $jpeg($app0), "\xFF\xD8\xFF", "\xFF\xD8\xFF\xE0", $jpeg($app0, $sof(0xC3, 8, 8)), $jpeg($app0, $sof(0xCF, 11, 12)),
    $jpeg($app0, $sof(0xC8, 13, 14), $sof(0xC0, 15, 16)), $jpeg($app0, $sof(0xCC, 13, 14), $sof(0xC0, 15, 16)),
    "\xFF\xD8".$app0."\xFF\xFF\xFF\xC0".$be16(11)."\x08".$be16(3).$be16(2)."\x01\x01\x11\x00",
    $bmp(40, 16, 9), $bmp(40, 16, -9), $bmp(12, 300, 200), $bmp(108, 1, 1), $bmp(124, 2, 3), 'BM', substr($bmp(40, 16, 9), 0, 20),
    $vp8(16, 9), $vp8l(16, 9), $vp8x(16, 9), $vp8x(1, 1), $vp8l(1, 1), substr($vp8(16, 9), 0, 20), $riff('XXXX'.$le32(4).'abcd'),
    $bmp(13, 5, 6), $bmp(64, 5, 6), $bmp(65, 5, 6), $bmp(100, 5, 6), $bmp(125, 5, 6), $bmp(12, 300, 200).str_repeat("\x00", 8),
    $riff('VP8 '.$le32(18)."\x30\x01\x00\x00\x00\x00".$le16(16).$le16(9).str_repeat("\x00", 8)),
    $riff('VP8L'.$le32(10)."\x00".$le32(15 | (8 << 14)).str_repeat("\x00", 5)),
    $riff('VP8 '.$le32(18)."\x30\x01\x00\x9d\x01\x2a".$le16(0xC010).$le16(0x4009).str_repeat("\x00", 8)),
    'RIFF'.$le32(0).'WEBP', 'RIFF', $jpeg($app0, $segment(0xC0, "\x08")),
    $jpeg($app0, 'garbage', $sof(0xC0, 4, 3)), $jpeg($app0, "\x00\x00", $sof(0xC0, 4, 3)), $jpeg($app0, $segment(0xDA, 'scan'), $sof(0xC0, 4, 3)),
    "\xFF\xD8".$app0."\xFF\xD9".$sof(0xC0, 4, 3), "\xFF\xD8".$app0."\xFF\xD0".$sof(0xC0, 4, 3), "\xFF\xD8".$app0."\xFF\x01".$sof(0xC0, 4, 3),
    "\xFF\xD8".$app0."\xFF\x00".$sof(0xC0, 4, 3), "\xFF\xD8".$sof(0xC0, 4, 3), "\xFF\xD8\xFF\xC0", "\xFF\xD8".$segment(0xE1, str_repeat('x', 300)).$sof(0xC0, 1000, 2000),
    "\xFF\xD8\xFF\xE0\x00\x01".$sof(0xC0, 4, 3), "\xFF\xD8\xFF\xE0\x00\x00".$sof(0xC0, 4, 3), "\xFF\xD8\xFF\xE0\xFF\xFF".$sof(0xC0, 4, 3),
    "\x89PNG\r\n\x1a\n".$be32(13).'XXXX'.$be32(5).$be32(6)."\x08\x02\x00\x00\x00", $png(0x80000000, 0xFFFFFFFF), "\x89PNG\r\n\x1a\x00".$be32(13).'IHDR'.$be32(5).$be32(6)."\x08\x02\x00\x00\x00",
    $bmp(40, -16, 9), $bmp(40, 0, 0), $bmp(40, 5, -2147483648), $bmp(12, 65535, 65535).str_repeat("\x00", 8), 'BMxx',
    'RIFF'.$le32(30).'WAVE'.'VP8 '.$le32(18)."\x30\x01\x00\x9d\x01\x2a".$le16(16).$le16(9).str_repeat("\x00", 8),
    'RIFF'.$le32(30).'WEBP'.'VP8x'.$le32(10).str_repeat("\x00", 10), 'RIFF'.$le32(30).'WEBP'.'vp8 '.$le32(10).str_repeat("\x01", 10),
    $vp8x(16777216, 16777216), $vp8l(16384, 16384),
    // types the port refuses: SWF, PSD, WBMP, XBM
    'FWS'.str_repeat("\x01", 40), '8BPS'.str_repeat("\x01", 40), "\x00\x00\x02\x02".str_repeat("\x01", 40),
    "#define x_width 4\n#define x_height 2\nstatic char x_bits[] = {0x00};",
];
// Every prefix of one image of each kind: how many bytes each reads.
foreach ([$gif('89a', 2, 2), $png(3, 4), $jpeg($app0, $sof(0xC0, 4, 3)), $bmp(40, 16, 9), $bmp(12, 300, 200).str_repeat("\x00", 8), $vp8(16, 9), $vp8l(16, 9), $vp8x(16, 9)] as $image) {
    for ($length = 1; $length < strlen($image); ++$length) {
        $inputs[] = substr($image, 0, $length);
    }
}
$inputs = array_values(array_unique($inputs));

$dir = sys_get_temp_dir().'/getimagesize-recorder';
@mkdir($dir);
$out = [];
foreach ($inputs as $i => $input) {
    $path = $dir.'/'.$i;
    file_put_contents($path, $input);
    $size = @getimagesize($path);
    $out[] = [
        'input' => bin2hex($input),
        'size' => false === $size ? false : [$size[0], $size[1], $size[2]],
    ];
    unlink($path);
}
echo json_encode($out, JSON_PRETTY_PRINT), "\n";
