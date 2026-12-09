<?php
// RemotePackageDownloader's installed.php (scripts/record.sh
// asset-mapper-downloader): the file RemotePackageDownloaderTest's two
// download scenarios write, and var_export() of the values such a file
// may hold, for the port's var_export().
//
//   php asset_mapper_downloader.php

require '/demo/vendor/autoload.php';

use Symfony\Component\AssetMapper\ImportMap\ImportMapConfigReader;
use Symfony\Component\AssetMapper\ImportMap\ImportMapEntries;
use Symfony\Component\AssetMapper\ImportMap\ImportMapEntry;
use Symfony\Component\AssetMapper\ImportMap\ImportMapType;
use Symfony\Component\AssetMapper\ImportMap\RemotePackageDownloader;
use Symfony\Component\AssetMapper\ImportMap\RemotePackageStorage;
use Symfony\Component\AssetMapper\ImportMap\Resolver\PackageResolverInterface;
use Symfony\Component\Filesystem\Filesystem;

function downloader(string $root, ImportMapEntries $entries, array $contents): RemotePackageDownloader
{
    $storage = new RemotePackageStorage($root.'/assets/vendor');
    $reader = new class($entries, $storage) extends ImportMapConfigReader {
        public function __construct(private ImportMapEntries $entries, RemotePackageStorage $storage)
        {
            parent::__construct('/unused/importmap.php', $storage);
        }

        public function getEntries(): ImportMapEntries
        {
            return $this->entries;
        }
    };
    $resolver = new class($contents) implements PackageResolverInterface {
        public function __construct(private array $contents)
        {
        }

        public function resolvePackages(array $packagesToRequire): array
        {
            return [];
        }

        public function downloadPackages(array $importMapEntries, ?callable $progressCallback = null): array
        {
            return $this->contents;
        }
    };

    return new RemotePackageDownloader($storage, $reader, $resolver);
}

$fs = new Filesystem();
$out = [];

// testDownloadPackagesDownloadsEverythingWithNoInstalled
$root = sys_get_temp_dir().'/rpd1';
$fs->remove($root);
downloader($root, new ImportMapEntries([
    ImportMapEntry::createRemote('foo', ImportMapType::JS, '/any', '1.0.0', 'foo', false),
    ImportMapEntry::createRemote('bar.js/file', ImportMapType::JS, '/any', '1.0.0', 'bar.js/file', false),
    ImportMapEntry::createRemote('baz', ImportMapType::CSS, '/any', '1.0.0', 'baz', false),
    ImportMapEntry::createRemote('different_specifier', ImportMapType::JS, '/any', '1.0.0', 'custom_specifier', false),
]), [
    'foo' => ['content' => 'foo content', 'dependencies' => [], 'extraFiles' => ['/path/to/extra-file.woff' => 'extra file contents']],
    'bar.js/file' => ['content' => 'bar content', 'dependencies' => [], 'extraFiles' => []],
    'baz' => ['content' => 'baz content', 'dependencies' => ['foo'], 'extraFiles' => []],
    'different_specifier' => ['content' => 'different content', 'dependencies' => [], 'extraFiles' => []],
])->downloadPackages();
$out['nothing installed'] = file_get_contents($root.'/assets/vendor/installed.php');
$fs->remove($root);

// testPackagesWithCorrectInstalledVersionSkipped
$root = sys_get_temp_dir().'/rpd2';
$fs->remove($root);
$fs->dumpFile($root.'/assets/vendor/installed.php', '<?php return '.var_export([
    'foo' => ['version' => '1.0.0', 'dependencies' => [], 'extraFiles' => []],
    'bar.js/file' => ['version' => '1.0.0', 'dependencies' => [], 'extraFiles' => []],
    'baz' => ['version' => '1.0.0', 'dependencies' => [], 'extraFiles' => []],
], true).';');
$fs->dumpFile($root.'/assets/vendor/foo/foo.index.js', 'original foo content');
$fs->dumpFile($root.'/assets/vendor/baz/baz.index.css', 'original baz content');
downloader($root, new ImportMapEntries([
    ImportMapEntry::createRemote('foo', ImportMapType::JS, '/any', '1.0.0', 'foo', false),
    ImportMapEntry::createRemote('bar.js/file', ImportMapType::JS, '/any', '1.0.0', 'bar.js/file', false),
    ImportMapEntry::createRemote('baz', ImportMapType::CSS, '/any', '1.1.0', 'baz', false),
    ImportMapEntry::createRemote('has-missing-extra', ImportMapType::JS, '/any', '1.0.0', 'has-missing-extra', false),
]), [
    'bar.js/file' => ['content' => 'new bar content', 'dependencies' => [], 'extraFiles' => []],
    'baz' => ['content' => 'new baz content', 'dependencies' => [], 'extraFiles' => []],
    'has-missing-extra' => ['content' => 'new content', 'dependencies' => [], 'extraFiles' => ['/path/to/extra-file.woff' => 'extra file contents']],
])->downloadPackages();
$out['some installed'] = file_get_contents($root.'/assets/vendor/installed.php');
$fs->remove($root);

// var_export() of data
$out['var_export'] = var_export([
    "it's \\ a \0 string" => ['a', 1, -5, \PHP_INT_MIN, 1.5, 0.1, 1e100, -0.0, true, false, null, []],
    7 => ['nested' => ['deeper' => ['x' => 'y']]],
    '' => "quote ' and \\",
], true);

echo json_encode(array_map(static fn (string $s) => ['base64' => base64_encode($s)], $out), JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
