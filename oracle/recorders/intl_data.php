<?php

// symfony/intl's Resources/data, converted to JSON for the Rust port
// (scripts/record.sh intl-data writes one file per bundle under
// src/Symfony/Component/Intl/Resources/data). Each <type>/<locale>.php
// file is loaded as PhpBundleReader loads it (`include`) and printed as
// one JSON object keyed "<type>/<locale>". PHP lists become JSON arrays and
// every other array a JSON object in the same order; the port's reader
// (src/bundle.rs) reads integer-like keys back as PHP's integer keys.
//
//   php intl_data.php /work/upstream/symfony/intl/Resources/data

$dir = $argv[1] ?? '/work/upstream/symfony/intl/Resources/data';
$out = [];
foreach (['currencies', 'languages', 'locales', 'regions', 'scripts', 'timezones'] as $type) {
    $files = glob("$dir/$type/*.php");
    sort($files, \SORT_STRING);
    foreach ($files as $file) {
        $out[$type.'/'.basename($file, '.php')] = include $file;
    }
}
echo json_encode($out, \JSON_UNESCAPED_UNICODE | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR | \JSON_PRESERVE_ZERO_FRACTION);
