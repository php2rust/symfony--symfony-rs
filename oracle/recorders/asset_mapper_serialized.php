<?php
// serialize() of MappedAsset objects (scripts/record.sh
// asset_mapper_serialized): the content of CachedMappedAssetFactory's
// cache files, for the port's serialize/unserialize of MappedAsset.
//
//   php asset_mapper_serialized.php

require '/demo/vendor/autoload.php';

use Symfony\Component\AssetMapper\ImportMap\JavaScriptImport;
use Symfony\Component\AssetMapper\MappedAsset;
use Symfony\Component\Config\Resource\DirectoryResource;
use Symfony\Component\Config\Resource\FileExistenceResource;
use Symfony\Component\Config\Resource\FileResource;

$out = [];

$out['logical path only'] = serialize(new MappedAsset('app.js'));
$out['source and content'] = serialize(new MappedAsset('file1.css', '/src/file1.css', content: 'cached content'));
$out['every property'] = serialize(new MappedAsset(
    'images/foo.png',
    '/src/images/foo.png',
    '/assets/images/foo.png',
    '/assets/images/foo-d1g35t.png',
    "binary \0 content \u{e9}",
    'd1g35t',
    true,
    true,
));

$nested = new MappedAsset('file1.css', '/src/file1.css', content: 'cached content');
$dependency = new MappedAsset('d.js', '/src/d.js', '/assets/d.js', '/assets/d-123.js', null, '123', false, true);
$dependency->addJavaScriptImport(new JavaScriptImport('x', 'x.js', '/src/x.js', true, false));
$dependency->addJavaScriptImport(new JavaScriptImport('/assets/y.js', 'y.js', '/src/y.js', false, true));
$nested->addDependency($dependency);
$nested->addDependency($dependency);
$nested->addDependency(new MappedAsset('e.css', '/src/e.css'));
$nested->addFileDependency('/src/dir');
$nested->addFileDependency('/src/other.txt');
$out['dependencies, a repeated one, file dependencies and imports'] = serialize($nested);

$cached = new MappedAsset('file1.css', '/src/file1.css', content: 'cached content');
$cachedDependency = new MappedAsset('d.css', '/src/d.css');
$cached->addDependency($cachedDependency);
$cached->addDependency($cachedDependency);
$out['cache file'] = serialize([[
    new DirectoryResource('/usr'),
    new FileResource('/etc/passwd'),
    new FileExistenceResource('/src/missing.js'),
], $cached]);

echo json_encode(array_map(static fn (string $s) => ['base64' => base64_encode($s)], $out), JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
