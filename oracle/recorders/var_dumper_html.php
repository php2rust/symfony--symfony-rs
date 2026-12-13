<?php
// What HtmlDumper writes (its JavaScript/CSS header included), for
// crates/var-dumper/tests/data/html_dumper.json
// (scripts/record.sh var-dumper-html).
//
// Each case is one HtmlDumper::dump($data, true) of a fresh dumper, with
// the random dump id written as sf-dump-ID. Only the official
// php:8.4.27-cli-bookworm image is needed: the classes are loaded from
// upstream/symfony/var-dumper.

spl_autoload_register(static function (string $class): void {
    $prefix = 'Symfony\\Component\\VarDumper\\';
    if (str_starts_with($class, $prefix)) {
        $file = __DIR__.'/../../upstream/symfony/var-dumper/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
        if (is_file($file)) {
            require $file;
        }
    }
});

use Symfony\Component\VarDumper\Cloner\VarCloner;
use Symfony\Component\VarDumper\Dumper\HtmlDumper;

$value = [
    'a' => "x\ny",
    'b' => [1, 2.5, null, true],
    'o' => (object) ['p' => 'q', 'r' => []],
    "\u{FEFF}" => "\x01tab\t",
    'long' => str_repeat('é', 5),
];
$cases = [
    'default' => static fn (HtmlDumper $d) => $d->dump((new VarCloner())->cloneVar($value), true),
    'light' => static function (HtmlDumper $d) use ($value) {
        $d->setTheme('light');

        return $d->dump((new VarCloner())->cloneVar($value), true);
    },
    'options' => static function (HtmlDumper $d) use ($value) {
        $d->setDisplayOptions(['fileLinkFormat' => 'test://%f:%l', 'maxDepth' => 2]);
        $d->setStyles(['num' => 'color:red', 'label' => 'color:blue']);

        return $d->dump((new VarCloner())->cloneVar($value), true, ['maxStringLength' => 3]);
    },
    'nonce' => static function (HtmlDumper $d) {
        $d->setNonce('n1', 'n2');

        return $d->dump((new VarCloner())->cloneVar('foo'), true);
    },
];
$out = [];
foreach ($cases as $name => $case) {
    $out[$name] = preg_replace('/sf-dump-\d+/', 'sf-dump-ID', $case(new HtmlDumper()));
}
echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
