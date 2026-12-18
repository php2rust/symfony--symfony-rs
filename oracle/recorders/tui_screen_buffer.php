<?php
// What symfony/tui's ScreenBuffer and ScreenBufferHtmlRenderer make of
// terminal output, for crates/tui/tests/data/screen_buffer.json
// (scripts/record.sh tui-screen-buffer). Needs the intl extension: the
// buffer reads graphemes with grapheme_extract().
//
// Each case writes its chunks to a new ScreenBuffer($width, $height) and
// records getLines(), getScrollback(), getScreen(), getStyledScreen(), the
// cells row by row in PHP's key order ([column, char, style]), and
// ScreenBufferHtmlRenderer::convert(). The inputs cover what the upstream
// tests leave open: invalid UTF-8 (grapheme_extract() moves a start that is
// not on a character to the next one, but reports the next offset from the
// start it was given), control characters, cut sequences, erased ranges and
// SGR parameters the renderer skips.
//
// A byte string is a JSON string when it is valid UTF-8, else
// {"hex": "<bytes in hex>"}.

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

use Symfony\Component\Tui\Ansi\ScreenBufferHtmlRenderer;
use Symfony\Component\Tui\Terminal\ScreenBuffer;

$cases = [
    // grapheme_extract() on invalid UTF-8
    'invalid byte between letters' => [20, 3, ["a\xffb"]],
    'invalid bytes in a row' => [20, 3, ["a\xff\xfe\xfdb"]],
    'invalid byte then a combining mark' => [20, 3, ["\xff\xcc\x81x"]],
    'invalid byte after a combining sequence' => [20, 3, ["e\xcc\x81\xffx"]],
    'truncated sequence' => [20, 3, ["\xe4\xbdb"]],
    'truncated sequence then a combining mark' => [20, 3, ["\xe4\xcc\x81b"]],
    'overlong lead byte' => [20, 3, ["\xc0\x80b"]],
    'surrogate' => [20, 3, ["\xed\xa0\x80b"]],
    'above U+10FFFF' => [20, 3, ["\xf4\x90\x80\x80b"]],
    'invalid byte before a newline' => [20, 3, ["a\xff\nb"]],
    'invalid byte before CR LF' => [20, 3, ["a\xff\r\nb"]],
    'invalid byte before an escape' => [20, 3, ["\xff\x1b[31mX"]],
    'invalid byte before DEL' => [20, 3, ["ab\xff\x7fZ"]],
    'invalid byte before a tab' => [20, 3, ["\xff\tX"]],
    'invalid byte before a control' => [20, 3, ["\xff\x01X"]],
    'invalid byte alone' => [20, 3, ["\xff"]],
    'invalid byte at the end' => [20, 3, ["ab\xff"]],
    'invalid byte between wide characters' => [20, 3, ["你\xff好"]],
    'invalid byte between wide characters at the end' => [20, 3, ["\xe4\xbd\xa0\xff\xe5\xa5\xbd"]],
    'invalid byte across chunks' => [20, 3, ["a\xe4", "\xbd\xa0b"]],
    'invalid UTF-8 in HTML' => [20, 3, ["\x1b[31ma\xffb<\x1b[0m"]],
    // graphemes
    'combining mark' => [20, 3, ["e\xcc\x81x"]],
    'zero width joiner sequence' => [20, 3, ["👨‍👩‍👧x"]],
    'flag' => [20, 3, ["🇯🇵x"]],
    'variation selector' => [20, 3, ["❤️x"]],
    'skin tone' => [20, 3, ["👍🏽x"]],
    'CR LF' => [20, 3, ["a\r\nb"]],
    'combining mark alone' => [20, 3, ["\xcc\x81x"]],
    // control characters
    'controls are skipped' => [20, 3, ["\x00a\x01b\x02"]],
    'tab' => [20, 3, ["ab\tc"]],
    'tab near the edge' => [10, 3, ["abcdefg\tX"]],
    'tab at the edge' => [8, 3, ["abcdefgh\tX"]],
    'DEL at column 0' => [20, 3, ["\x7fa"]],
    'DEL on a wide character' => [20, 3, ["你\x7f\x7fa"]],
    'backspace at column 0' => [20, 3, ["\x08a"]],
    // wide characters
    'wide character in a one-column buffer' => [1, 2, ['你a']],
    'wide character at the edge' => [3, 2, ['ab你c']],
    'zero width buffer' => [0, 2, ['abc']],
    'zero height buffer' => [10, 0, ["a\nb\x1b[2Kc"]],
    'overwrite half of two wide characters' => [20, 3, ['你好', "\x1b[1;2H世"]],
    // escape sequences
    'unterminated CSI' => [20, 3, ["ab\x1b[12"]],
    'escape at the end' => [20, 3, ["ab\x1b"]],
    'CSI with an intermediate byte' => [20, 3, ["a\x1b[2 qb"]],
    'OSC with ST' => [20, 3, ["a\x1b]0;title\x1b\\b"]],
    'OSC with BEL' => [20, 3, ["a\x1b]0;title\x07b"]],
    'unterminated OSC' => [20, 3, ["a\x1b]0;title"]],
    'unterminated nF' => [20, 3, ["a\x1b("]],
    'nF without a final byte' => [20, 3, ["a\x1b( \x01b"]],
    'escape then a control' => [20, 3, ["a\x1b\x01b"]],
    'escape then a high byte' => [20, 3, ["a\x1b\xc3\xa9b"]],
    'cursor position past the screen' => [5, 3, ["\x1b[9;9HX"]],
    'cursor position zero' => [5, 3, ["ab\x1b[0;0HX"]],
    'cursor column with text after the number' => [20, 3, ["\x1b[3x;2HX"]],
    'cursor forward past the edge' => [5, 3, ["\x1b[20CX"]],
    'huge repeat count' => [5, 3, ["\x1b[99999999999999999999BX"]],
    // erasing
    'erase below' => [10, 4, ["aa\nbb\ncc\x1b[2;2H\x1b[J"]],
    'erase above' => [10, 4, ["aa\nbb\ncc\x1b[2;1H\x1b[1J"]],
    'erase all' => [10, 4, ["aa\nbb\x1b[2J"]],
    'erase all and scrollback' => [10, 2, ["aa\nbb\ncc\x1b[3Jd"]],
    'erase with an unknown mode' => [10, 2, ["aa\x1b[5J\x1b[5Kb"]],
    'erase the line' => [10, 2, ["abcd\x1b[2Kx"]],
    'write after an erase to the end' => [20, 3, ['ABCDEF', "\x1b[1;3H\x1b[0K", "\x1b[1;6HZ"]],
    'write right of an erased range' => [20, 3, ['abcdefghij', "\x1b[1;5H\x1b[1K", "\x1b[1;13HX"]],
    'erase from the start on a continuation cell' => [20, 3, ['a你b', "\x1b[1;3H\x1b[1K"]],
    'DEL right of an erased range' => [20, 3, ['abcdef', "\x1b[1;3H\x1b[1K", "\x1b[1;5H\x7f"]],
    'erase in display from a continuation cell' => [20, 3, ['你好', "\x1b[1;2H\x1b[J"]],
    // SGR
    'SGR without parameters' => [20, 3, ["\x1b[1ma\x1b[mb"]],
    'SGR with an empty parameter' => [20, 3, ["\x1b[;1ma"]],
    'private SGR' => [20, 3, ["\x1b[?1ma"]],
    'reverse video' => [20, 3, ["\x1b[7ma\x1b[27mb"]],
    'reverse video with colors' => [20, 3, ["\x1b[31;42;7ma"]],
    'curly underline' => [20, 3, ["\x1b[4:3ma"]],
    'underline off with a colon' => [20, 3, ["\x1b[4:0ma"]],
    'colon color' => [20, 3, ["\x1b[38:2:1:2:3ma"]],
    'cut 256-color' => [20, 3, ["\x1b[38;5ma"]],
    'cut truecolor' => [20, 3, ["\x1b[38;2;1;2ma"]],
    '256-color out of range' => [20, 3, ["\x1b[38;5;256ma"]],
    'truecolor out of range' => [20, 3, ["\x1b[48;2;1;2;256ma"]],
    'unknown extended color mode' => [20, 3, ["\x1b[38;3;1;2;3ma"]],
    'underline color then reset' => [20, 3, ["\x1b[4;58;5;196ma\x1b[59mb"]],
    'strikethrough and underline' => [20, 3, ["\x1b[9;4ma"]],
    'dim then reset' => [20, 3, ["\x1b[2ma\x1b[0mb"]],
    'reset in the middle' => [20, 3, ["\x1b[1;0;3ma"]],
    'unknown codes' => [20, 3, ["\x1b[5;6;8;21;53ma"]],
    'bright colors' => [20, 3, ["\x1b[90;107ma"]],
    'html entities' => [40, 3, ["<a href=\"x\">'&amp;</a>"]],
    'styled spaces' => [20, 3, ["\x1b[41m  \x1b[0m"]],
    'styled screen of spaces' => [20, 3, ["a\n\x1b[41m  \x1b[0m"]],
    'scrollback with wide characters' => [10, 1, ["你好\nb"]],
    'scrollback of an erased row' => [10, 1, ["abc\x1b[1;2H\x1b[1K\nd"]],
];

function bytes(string $s): string|array
{
    return preg_match('//u', $s) ? $s : ['hex' => bin2hex($s)];
}

$out = [];
foreach ($cases as $name => [$width, $height, $chunks]) {
    $screen = new ScreenBuffer($width, $height);
    foreach ($chunks as $chunk) {
        $screen->write($chunk);
    }
    $cells = [];
    foreach ($screen->getCells() as $row => $columns) {
        $cells[] = [$row, array_map(static fn ($col, $cell) => [$col, bytes($cell['char']), bytes($cell['style'])], array_keys($columns), $columns)];
    }
    $out[] = [
        'name' => $name,
        'width' => $width,
        'height' => $height,
        'chunks' => array_map(bytes(...), $chunks),
        'lines' => array_map(bytes(...), $screen->getLines()),
        'scrollback' => array_map(bytes(...), $screen->getScrollback()),
        'screen' => bytes($screen->getScreen()),
        'styled' => bytes($screen->getStyledScreen()),
        'cells' => $cells,
        'html' => bytes(new ScreenBufferHtmlRenderer()->convert($screen)),
    ];
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
