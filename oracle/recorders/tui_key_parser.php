<?php
// What symfony/tui's KeyParser makes of terminal input, for
// crates/tui/tests/data/key_parser.json (scripts/record.sh tui-key-parser).
//
// Each input is parsed with the Kitty protocol off and on, and recorded with
// parse(), decodePrintable(), isKeyRelease(), isKeyRepeat() and the key ids
// of KEY_IDS that matches() accepts. The inputs cover what the upstream
// tests leave open: every byte and ESC + byte, CSI u and modifyOtherKeys
// sequences over many code points (surrogates, the private use area,
// overflowing numbers) and modifiers (none, 0, unnameable, lock keys), empty
// and missing fields, the function key forms, and a final "\n", which PCRE's
// `$` lets through.
//
// A byte string is a JSON string when it is valid UTF-8, else
// {"hex": "<bytes in hex>"}. The file holds the key ids, then the cases,
// one per line.

$upstream = '/work/upstream/symfony';
spl_autoload_register(static function (string $name) use ($upstream): void {
    $prefix = 'Symfony\\Component\\Tui\\';
    if (str_starts_with($name, $prefix) && is_file($file = $upstream.'/tui/'.str_replace('\\', '/', substr($name, \strlen($prefix))).'.php')) {
        require_once $file;
    }
});

use Symfony\Component\Tui\Input\KeyParser;

const KEY_IDS = [
    'escape', 'esc', 'ctrl+escape', 'alt+escape', 'shift+escape', 'ctrl+alt+escape',
    'space', 'ctrl+space', 'alt+space', 'shift+space', 'ctrl+alt+space',
    'tab', 'shift+tab', 'ctrl+tab', 'alt+tab',
    'enter', 'return', 'shift+enter', 'alt+enter', 'ctrl+enter', 'ctrl+shift+enter', 'shift+alt+enter',
    'backspace', 'alt+backspace', 'ctrl+backspace', 'shift+backspace',
    'insert', 'shift+insert', 'ctrl+insert', 'alt+insert',
    'delete', 'ctrl+delete', 'shift+delete', 'ctrl+alt+delete',
    'clear', 'ctrl+clear', 'shift+clear', 'alt+clear',
    'home', 'shift+home', 'ctrl+home', 'end', 'shift+end', 'ctrl+end',
    'page_up', 'page_down', 'ctrl+page_up', 'shift+page_down',
    'up', 'alt+up', 'shift+up', 'ctrl+up', 'ctrl+shift+up',
    'down', 'alt+down', 'shift+down', 'ctrl+down',
    'left', 'alt+left', 'ctrl+left', 'shift+left', 'ctrl+alt+left',
    'right', 'alt+right', 'ctrl+right', 'shift+right',
    'f1', 'f2', 'f3', 'f4', 'f5', 'f6', 'f7', 'f8', 'f9', 'f10', 'f11', 'f12',
    'ctrl+f1', 'shift+f2', 'ctrl+f3', 'alt+f3', 'shift+ctrl+f4', 'ctrl+f5', 'shift+f10', 'alt+f12',
    'a', 'A', 'shift+a', 'ctrl+a', 'ctrl+alt+a', 'alt+a', 'alt+shift+a', 'ctrl+shift+a',
    'alt+shift+p', 'alt+p', 'ctrl+shift+k', 'shift+ctrl+k', 'ctrl+k', 'ctrl+c', 'c', 'shift+c', 'z', 'ctrl+z', 'e', 'shift+e', 'ctrl+m', 'ctrl+i', 'ctrl+h',
    '1', 'shift+1', 'ctrl+1', 'alt+1', 'alt+shift+1', '0', '9',
    '+', 'ctrl++', 'shift+=', 'ctrl+shift+=', 'alt++', 'shift++', 'ctrl+=', '=',
    '-', 'ctrl+-', 'ctrl+[', 'ctrl+alt+[', 'ctrl+\\', 'ctrl+alt+\\', 'ctrl+]', 'ctrl+_', 'ctrl+/', 'ctrl+shift+/', 'alt+/',
    '?', 'shift+?', 'ctrl+?', '"', 'ctrl+"', 'alt+"', "'", "ctrl+'", "ctrl+shift+'",
    '.', 'alt+.', 'shift+alt+.', 'alt+>', '>', ',', 'alt+,', '`', 'ctrl+`', ';', 'ctrl+;', ':', 'ctrl+shift+:', '&', 'ctrl+shift+&', '~', '!',
    'CTRL+A', 'Ctrl+Shift+K', 'ALT+Left', 'Enter', 'F5',
    'ctrl+', '', '++', '+++', 'ctrl+alt+shift+x', 'ctrl+shift+alt+x', 'super+a', 'meta+a', 'x+y', 'é', 'ctrl+é',
];

$inputs = [];
for ($b = 0; $b < 256; ++$b) {
    $inputs[] = \chr($b);
    $inputs[] = "\x1b".\chr($b);
}
$codepoints = ['0', '1', '9', '13', '27', '32', '34', '43', '46', '47', '49', '61', '63', '65', '75', '97', '107', '122', '127', '155', '201', '233', '768', '769', '968', '1089', '1489', '1777', '3639', '55296', '57344', '57376', '57399', '57409', '57413', '57414', '57417', '57423', '57426', '63743', '63744', '1114111', '1114112', '99999999999999999999', '0097'];
$suffixes = ['u', ';u', ';1u', ';2u', ';3u', ';4u', ';5u', ';6u', ';7u', ';0u', ';9u', ';65u', ';69u', ';129u', ';1:2u', ';1:3u', ';5:3u', ';5:2u', ';5:1u', ';5:9u', ';5:u', ';99999999999999999999u'];
foreach ($codepoints as $cp) {
    foreach ($suffixes as $suffix) {
        $inputs[] = "\x1b[".$cp.$suffix;
    }
}
$shifted = [
    '97:65', '97:', '97::', '97::99', '1089::99', '1089:1057:99', '1083:1051:107', '61:43', '47:63', '46:62', '58:47:46', '38:49:49', '39:34', '107:75',
    '119::122', '122::119', '107::118', '47::91', '233::50', '246::59', '178::96', '769::39', '57376::99', '3639::110', '1777::49', '968::99', '97:200', '97:0',
    '57400::99', '1089::0', '1089::1114112', '1089::43', '1089::65',
];
foreach ($shifted as $prefix) {
    foreach (['u', ';2u', ';5u', ';6u', ';3u', ';4u', ';69u', ';70u', ';10u', ';1:3u', ';6:3u', ';4:2u'] as $suffix) {
        $inputs[] = "\x1b[".$prefix.$suffix;
    }
}
foreach (['0', '1', '2', '3', '4', '5', '6', '7', '9', '65', '99999999999999999999'] as $mod) {
    foreach (['9', '13', '27', '32', '34', '43', '45', '46', '61', '63', '65', '69', '75', '90', '97', '99', '101', '127', '155', '201', '1089', '55296', '1114112'] as $cp) {
        $inputs[] = "\x1b[27;$mod;$cp~";
    }
}
for ($n = 0; $n <= 30; ++$n) {
    $inputs[] = "\x1b[$n~";
    foreach (['1', '2', '5', '9', '129', '0'] as $mod) {
        $inputs[] = "\x1b[$n;$mod~";
        $inputs[] = "\x1b[$n;$mod:2~";
        $inputs[] = "\x1b[$n;$mod:3~";
    }
    $inputs[] = "\x1b[$n:3~";
}
foreach (str_split('ABCDHFPQRSEZu~') as $final) {
    $inputs[] = "\x1b[$final";
    $inputs[] = "\x1bO$final";
    foreach (['1', '2', '3', '5', '6', '9', '69', '0', ''] as $mod) {
        $inputs[] = "\x1b[1;$mod$final";
        $inputs[] = "\x1b[1;$mod:2$final";
        $inputs[] = "\x1b[1;$mod:3$final";
        $inputs[] = "\x1b[2;$mod$final";
    }
}
array_push(
    $inputs,
    '', "\x1b[[A", "\x1b[[5~", "\x1b[2$", "\x1b[3^", "\x1bOM", "\x1bOa", "\x1bOe", "\x1b[e", "\x1b[200~", "\x1b[201~",
    "\x1b[97u\n", "\x1b[1;5:3P\n", "\x1b[1;5:2P\n", "\x1b[27;5;13~\n", "\x1b[1;5D\n", "\x1b[15;5~\n", "\x1b[57400u\n", "\x1b[97u\n\n", "\x1b[97u\r",
    "\x1b[200~\x1b[1;5:3P", "\x1b[1;5:3P\x1b[200~", 'foo:3P', 'foo:2S', "\x1b[:3u", "\x1b[;:3u", "\x1b[:2~", "\x1b[1:3", "\x1b[1:3:3u",
    'a+b', '++', '+++', 'ab', 'AB', "\xc3\xa9", "\xff\xfe", "a\x1b", "\x1b\x1b\x1b", "\x1b[1:2:u", "\x1b[97::u", "\x1b[97:65:u", "\x1b[97;u",
    "\x1b[97;5;5u", "\x1b[97:65:99:1u", "\x1b[ 97u", "\x1b[+97u", "\x1b[-1u", "\x1b[97;-5u", "\x1b[1;5", "\x1b[", "\x1b[27;5;13", "\x1b[27;;13~", "\x1b[27;5;~",
    "\x1b[1;5:R", "\x1b[13;5:~", "\x1b[13;;~", "\x1b[13:~", "\x1b[13;5:3:3~", "\x1b[1;1:3P", "\x1b[1;1:2S", "\x1bP", "\x1bB", "\x1bF", "\x1b\r", "\x1b ",
);
$inputs = array_values(array_unique($inputs));

function bytes(string $s): string|array
{
    return preg_match('//u', $s) ? $s : ['hex' => bin2hex($s)];
}

$parser = new KeyParser();
$records = [];
foreach ($inputs as $input) {
    foreach ([false, true] as $kitty) {
        $parser->setKittyProtocolActive($kitty);
        $parsed = $parser->parse($input);
        $records[] = json_encode([
            'input' => bytes($input),
            'kitty' => $kitty,
            'parse' => null === $parsed ? null : [bytes($parsed['key']), array_map(bytes(...), $parsed['modifiers']), $parsed['event_type']],
            'printable' => $parser->decodePrintable($input),
            'release' => $parser->isKeyRelease($input),
            'repeat' => $parser->isKeyRepeat($input),
            'matches' => array_values(array_filter(KEY_IDS, static fn (string $keyId): bool => $parser->matches($input, $keyId))),
        ], \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR);
    }
}

echo '{"key_ids": ', json_encode(KEY_IDS, \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), ",\n\"cases\": [\n", implode(",\n", $records), "\n]}\n";
