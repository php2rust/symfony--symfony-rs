<?php
// The files symfony/cache's PhpArrayAdapter::warmUp() writes, for
// crates/cache/tests/data/php_array_adapter.json (scripts/record.sh
// cache-php-array-adapter): each case is the values, serialize()d, the
// file, and what getItem() gives for each key, serialize()d; and
// hash('xxh128') of a few strings.

require '/demo/vendor/autoload.php';

use Symfony\Component\Cache\Adapter\NullAdapter;
use Symfony\Component\Cache\Adapter\PhpArrayAdapter;

$cases = [
    // PhpArrayAdapterTest::testStoredFile
    ['integer' => 42, 'float' => 42.42, 'boolean' => true, 'array_simple' => ['foo', 'bar'], 'array_associative' => ['foo' => 'bar', 'foo2' => 'bar2']],
    // null, the 'N;' string, and values shared by several keys
    ['null' => null, 'n' => 'N;', 'a' => 'x', 'b' => 'x', 'c' => ['x'], 'd' => ['x'], 'e' => null, 'f' => 'N;'],
    // integer keys and numeric string keys
    [50 => 'value-50', '7' => 7, '007' => 'zero-padded', -3 => false, 'k' => 0],
    // strings: quotes, backslashes, NUL bytes, new lines, UTF-8, empty
    ['quote' => "it's", 'slash' => 'back\\slash', 'nul' => "a\0b", 'nuls' => "\0\0", 'nl' => "a\nb", 'utf8' => 'é', 'empty' => '', "a\0b" => 123],
    // floats
    ['f1' => 0.1, 'f2' => -0.0, 'f3' => 1e100, 'f4' => 1.0, 'f5' => NAN, 'f6' => INF, 'f7' => -INF, 'f8' => -1.5],
    // nested and long arrays
    ['map' => ['b' => 'template2', 'a' => 'template1'], 'list' => range(1, 25), 'deep' => [[1, [2, []]], 'k' => ["multi\nline"]]],
    [],
];

$file = sys_get_temp_dir().'/php-array-adapter-oracle/cache.php';
$out = ['php' => PHP_VERSION, 'cases' => [], 'xxh128' => []];
foreach ($cases as $values) {
    @unlink($file);
    $adapter = new PhpArrayAdapter($file, new NullAdapter());
    $adapter->warmUp($values);
    $reader = new PhpArrayAdapter($file, new NullAdapter());
    $items = [];
    foreach ($values as $key => $value) {
        $item = $reader->getItem((string) $key);
        $items[] = ['key' => (string) $key, 'hit' => $item->isHit(), 'value' => serialize($item->get())];
    }
    $out['cases'][] = ['values' => serialize($values), 'file' => file_get_contents($file), 'items' => $items];
}
foreach (['', 'a', 'template1secret', 'template2secret', "'N;'", str_repeat('x', 300)] as $string) {
    $out['xxh128'][] = ['string' => $string, 'hash' => hash('xxh128', $string)];
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
