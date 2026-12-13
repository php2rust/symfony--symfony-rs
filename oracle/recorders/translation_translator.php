<?php
// symfony/translation's Translator, for
// crates/translation/tests/data/translator.json and
// crates/translation/Resources/data/parents.json
// (scripts/record.sh translation-translator): the locale parents data
// (Resources/data/parents.php, as JSON), the catalogue cache files a
// Translator with a cache directory writes (their names and bytes), the
// cache file name part of a few `cache_vary` arrays.
// The PHP image has no intl extension: the recorded fallback locales are
// ones where locale_parse() and strrpos() agree.

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/translation', ['symfony/config']);

use Symfony\Component\Translation\Loader\ArrayLoader;
use Symfony\Component\Translation\Translator;

$parents = require '/work/upstream/symfony/translation/Resources/data/parents.php';

$caches = [];
$scenarios = [
    'fallbacks' => ['fr_FR', ['fr', 'en'], [
        ['fr_FR', 'messages', ['foo' => 'foo (fr_FR)', "it's" => "c'est \\ \0 fin"]],
        ['fr_FR', 'messages+intl-icu', ['bar' => '{n} bar']],
        ['fr', 'messages', ['foo' => 'foo (fr)', 'nested' => ['a' => 'b', 'n' => null], 1 => 'one']],
        ['en', 'messages', ['foo' => 'foo (en)', 'baz' => 'baz']],
        ['en', 'other', ['x' => 'y', 'bar' => 'en bar']],
        ['en', 'other+intl-icu', ['bar' => 'icu bar']],
    ]],
    'empty' => ['de', [], []],
];
foreach ($scenarios as $name => [$locale, $fallbacks, $resources]) {
    $dir = sys_get_temp_dir().'/sf_translator_oracle/'.$name;
    $translator = new Translator($locale, null, $dir);
    $translator->setFallbackLocales($fallbacks);
    $translator->addLoader('array', new ArrayLoader());
    foreach ($resources as [$l, $domain, $messages]) {
        $translator->addResource('array', $messages, $l, $domain);
    }
    $translator->trans('foo');
    $files = [];
    foreach (glob($dir.'/*') as $file) {
        $files[basename($file)] = file_get_contents($file);
    }
    ksort($files);
    $caches[$name] = $files;
}

$vary = [];
foreach ([[], ['fallback_locales' => ['en']], ['fallback_locales' => ['fr', 'en']], ['scanned_directories' => ['/a', '/b'], 'alternate_locales' => ['fr']]] as $cacheVary) {
    $vary[] = [
        'cache_vary' => $cacheVary,
        'part' => strtr(substr(base64_encode(hash('xxh128', serialize($cacheVary), true)), 0, 7), '/', '_'),
    ];
}

echo json_encode([
    'php' => PHP_VERSION,
    'caches' => $caches,
    'cache_vary' => $vary,
    'parents' => $parents,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE), "\n";
