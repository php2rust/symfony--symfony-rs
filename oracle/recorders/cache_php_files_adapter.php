<?php
// symfony/cache's PhpFilesAdapter files and its metadata wrapper, for
// crates/cache/tests/data/php_files_adapter.json (scripts/record.sh
// cache-php-files-adapter), on the install symfony/cache's own repository
// has (lib/upstream_install.php):
// - "files": for each mode (append-only or not), the files that saving a
//   few items with no expiry writes in the pool "sf-cache": the key, the
//   file's path under the pool's directory and its content (base64);
// - "wrappers": the ValueWrapper ("\xA9") of a value and metadata: the
//   value and metadata serialize()d, VarExporter::export() of the wrapper
//   (base64), and the metadata unserialize(serialize($wrapper)) gives.

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/cache');
// the wrapper class is in the classmap under its one-byte name
require_once '/work/upstream/symfony/cache/Traits/ValueWrapper.php';

use Symfony\Component\Cache\Adapter\PhpFilesAdapter;
use Symfony\Component\VarExporter\VarExporter;

$items = [
    'int' => 42,
    'negative' => -7,
    'float' => 42.42,
    'true' => true,
    'false' => false,
    'null' => null,
    'n' => 'N;',
    'string' => "it's a \\ test",
    'utf8' => 'é',
    'empty' => '',
    "a\0b" => 123,
    'nul-value' => "x\0y",
    'lines' => "a\nb\r\nc",
    '50' => 'value-50',
    'list' => [1, 2.5, 'three'],
    'map' => ['b' => ['nested' => true], 'a' => null],
    'weird' => [1234567890 => [1]],
    'dc2_REGION_key' => 'x',
    'key with space+%' => 'encoded',
];

$out = ['php' => PHP_VERSION, 'items' => [], 'files' => [], 'wrappers' => []];
foreach ($items as $key => $value) {
    $out['items'][] = ['key' => base64_encode((string) $key), 'value' => base64_encode(serialize($value))];
}
foreach (['default' => false, 'append_only' => true] as $mode => $appendOnly) {
    $dir = sys_get_temp_dir().'/php-files-adapter-oracle/'.$mode;
    $cache = new PhpFilesAdapter('sf-cache', 0, $dir, $appendOnly);
    foreach ($items as $key => $value) {
        $cache->save($cache->getItem((string) $key)->set($value));
    }
    $files = [];
    $root = $dir.'/sf-cache/';
    foreach (new RecursiveIteratorIterator(new RecursiveDirectoryIterator($root, FilesystemIterator::SKIP_DOTS)) as $file) {
        $content = file_get_contents($file);
        $files[] = ['path' => substr($file, strlen($root)), 'content' => base64_encode($content)];
    }
    usort($files, static fn ($a, $b) => strcmp($a['path'], $b['path']));
    $out['files'][$mode] = $files;
}

$wrappers = [
    ['bar', ['expiry' => 1796864345.25, 'ctime' => 999]],
    [42, ['expiry' => 1796864345, 'ctime' => 1]],
    [null, ['expiry' => 1796864345.9, 'ctime' => 0]],
    [['a' => [1, 2]], ['expiry' => 4102444800, 'ctime' => 2147483647]],
    ['x', ['expiry' => 0, 'ctime' => 65535]],
    ['x', ['expiry' => null, 'ctime' => 123456]],
    ["\0\n", ['expiry' => 1700000000.5, 'ctime' => 31]],
    ['tagged', ['expiry' => 1796864345, 'ctime' => 10, 'tags' => ['t1' => 't1', 'b' => 'b']]],
    [[1 => 'one'], ['expiry' => 1796864345, 'ctime' => 1000000]],
];
$class = "\xA9";
foreach ($wrappers as [$value, $metadata]) {
    $wrapper = new $class($value, $metadata);
    $out['wrappers'][] = [
        'value' => base64_encode(serialize($value)),
        'metadata' => base64_encode(serialize($metadata)),
        'code' => base64_encode(VarExporter::export($wrapper)),
        'unserialized' => base64_encode(serialize(unserialize(serialize($wrapper))->metadata)),
    ];
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
