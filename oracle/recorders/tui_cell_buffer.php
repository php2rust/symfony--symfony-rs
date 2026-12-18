<?php
// What symfony/tui's CellBuffer makes of ANSI lines, for
// crates/tui/tests/data/cell_buffer.json (scripts/record.sh tui-cell-buffer).
//
// Each case writes one or more batches of lines into a buffer and records
// toLines() and getCursorPosition(). The lines cover what the upstream
// tests leave open: every escape form (CSI with intermediates, malformed
// CSI, APC, OSC/DCS/PM/SOS with BEL, ST or no end, nF, Fe/Fp/Fs, a lone
// ESC), SGR codes (attributes on and off, 256 and true colors, missing
// fields, `:` separators, numbers that overflow an int), wide, combining
// and zero-width characters, invalid UTF-8, tabs and controls, offsets
// past the edges, and transparent writes over styled cells.
//
// A byte string is a JSON string when it is valid UTF-8, else
// {"hex": "<bytes in hex>"}. The file is a list of the cases, one per
// line.

if (!\extension_loaded('intl')) {
    fwrite(\STDERR, "the intl extension is required\n");
    exit(1);
}

$upstream = '/work/upstream/symfony';
spl_autoload_register(static function (string $name) use ($upstream): void {
    foreach (['Symfony\\Component\\Tui\\' => 'tui', 'Symfony\\Component\\String\\' => 'string'] as $prefix => $dir) {
        if (str_starts_with($name, $prefix) && is_file($file = $upstream.'/'.$dir.'/'.str_replace('\\', '/', substr($name, \strlen($prefix))).'.php')) {
            require_once $file;
        }
    }
});

use Symfony\Component\Tui\Render\CellBuffer;

function bytes(string $s): string|array
{
    return mb_check_encoding($s, 'UTF-8') ? $s : ['hex' => bin2hex($s)];
}

$lines = [
    'plain', "a\tb\tc", "\x00\x01x\x7fy\r\n", "\x1b", "a\x1b", "a\x1b[", "a\x1b[31", "a\x1b[1;2", "\x1b[ 31mx",
    "\x1b[31 mx", "\x1b[?25lx", "\x1b[2Jx", "\x1b[31\x01mx", "\x1b(Bx", "\x1b( x", "\x1b(", "\x1b%Gx", "\x1b7x\x1b8y",
    "\x1bMx", "\x1b\x80x", "\x1b\x1bx", "\x1b]0;title\x07x", "\x1b]0;title\x1b\\x", "\x1b]0;open x", "\x1bPq\x1b\\x",
    "\x1b^pm\x07x", "\x1bXsos\x07x", "\x1b_Gfoo\x07x", "\x1b_pi:c\x1b\\x", "\x1b_pi:cx", "\x1b_pi:", "ab\x1b_pi:c5\x07c",
    "\x1b[1mB\x1b[2mD\x1b[3mI\x1b[4mU\x1b[5mK\x1b[7mR\x1b[9mS\x1b[6m6\x1b[8m8", "\x1b[1;2;3;4;5;7;9mx\x1b[22my\x1b[23mz\x1b[24mw\x1b[25mv\x1b[27mu\x1b[29mt\x1b[26ms\x1b[28mr",
    "\x1b[31mr\x1b[39md\x1b[41mb\x1b[49mn\x1b[97mf\x1b[107mg\x1b[38mx\x1b[48my", "\x1b[38;5mx", "\x1b[38;5;mx", "\x1b[38;5;300mx",
    "\x1b[38;2;1;2mx", "\x1b[38;2;1;2;3mx\x1b[48;2;;;mx", "\x1b[38;2;1;2;3;4mx", "\x1b[38;3;1mx", "\x1b[38:2:1:2:3mx", "\x1b[3:1mx",
    "\x1b[;1mx", "\x1b[1;mx", "\x1b[;mx", "\x1b[00mx", "\x1b[0;31mx", "\x1b[31;0mx", "\x1b[0031mx",
    "\x1b[99999999999999999999mx", "\x1b[9223372036854775807mx", "\x1b[9223372036854775808mx", "\x1b[38;5;99999999999999999999mx",
    "\x1b[48;2;9223372036854775807;922337203685477580;9223372036854775800mx", "\x1b[38;5;92233720368547758079mx",
    "\x1b[18446744073709551647mx", "\x1b[92233720368547758071mx", "\x1b[0000000000000000000031mx",
    '漢字かな', 'A漢B', 'ab漢', "e\u{0301}\u{0302}x", "\u{0301}x", "a\u{200D}b", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}!",
    "\u{1F1EF}\u{1F1F5}x", "\u{FE0F}x", "x\u{FE0F}", "\u{2764}\u{FE0F}x", "a\u{200B}\u{200B}b", "\xff\xfe x", "caf\xc3", "\xc3\xa9\x80x",
    "\x80\x80x", "a\xe6\xbc", "\xe6\xbc\xa2\xe5", "\xf0\x9f\x98x", "\xed\xa0\x80x", "\xc0\xafx", "a\x1b[1m\u{0301}", "漢\x1b[31m字",
    "\x1b[41m  \x1b[0m  x", "\x1b[41m\t\x1b[0m\tx", '  ', "\t", "\x1b[1m \x1b[0m", "\x1b[42m漢\x1b[0m", "\x1b[7m\x1b[2m\x1b[22mx",
];

$cases = [];
foreach ([[1, 1], [3, 2], [6, 2], [10, 3]] as [$w, $h]) {
    foreach ($lines as $line) {
        foreach ([[0, 0], [0, 1], [1, 4], [-1, 0], [0, -2], [2, 9]] as [$row, $col]) {
            $cases[] = [$w, $h, [[[$line, 'second'], $row, $col, false]]];
        }
    }
}
$bases = [['漢字漢字漢', "\x1b[44m..........\x1b[0m"], ["\x1b[41;1mABCDEFGHIJ", "x\x1b[45m漢字\x1b[0m"]];
foreach ($bases as $base) {
    foreach ($lines as $line) {
        foreach ([[0, 0], [0, 1], [1, 3]] as [$row, $col]) {
            foreach ([false, true] as $transparent) {
                $cases[] = [10, 2, [[$base, 0, 0, false], [[$line], $row, $col, $transparent]]];
            }
        }
    }
}

echo "[\n";
foreach ($cases as $n => [$w, $h, $writes]) {
    $buffer = new CellBuffer($w, $h);
    foreach ($writes as [$batch, $row, $col, $transparent]) {
        $buffer->writeAnsiLines($batch, $row, $col, $transparent);
    }
    echo json_encode([
        'width' => $w,
        'height' => $h,
        'writes' => array_map(static fn ($write) => [array_map('bytes', $write[0]), $write[1], $write[2], $write[3]], $writes),
        'lines' => array_map('bytes', $buffer->toLines()),
        'cursor' => $buffer->getCursorPosition(),
    ], \JSON_UNESCAPED_UNICODE | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), $n === array_key_last($cases) ? "\n" : ",\n";
}
echo "]\n";
