<?php
// The whole HTML that symfony/asset-mapper's ImportMapRenderer writes for
// the configurations of ImportMapRendererTest (scripts/record.sh
// asset_mapper_renderer): upstream's tests check parts of it; the port
// compares all of it. The importmap data is what the tests' mocks return;
// the asset packages answer as the test's stub does.
//
//   php asset_mapper_renderer.php

require '/demo/vendor/autoload.php';

use Symfony\Component\Asset\Packages;
use Symfony\Component\AssetMapper\ImportMap\ImportMapGenerator;
use Symfony\Component\AssetMapper\ImportMap\ImportMapRenderer;

function generator(array $data): ImportMapGenerator
{
    return new class($data) extends ImportMapGenerator {
        public function __construct(private array $data)
        {
        }

        public function getImportMapData(array $entrypointNames, ?string $polyfillImportName = null): array
        {
            return $this->data;
        }
    };
}

function packages(bool $subdirectory): Packages
{
    return new class($subdirectory) extends Packages {
        public function __construct(private bool $subdirectory)
        {
        }

        public function getUrl(string $path, ?string $packageName = null): string
        {
            if (!$this->subdirectory) {
                return '';
            }
            if (str_starts_with($path, 'http') || str_starts_with($path, '/')) {
                return $path;
            }

            return '/subdirectory/'.$path;
        }
    };
}

$basicRender = [
    'app_js_preload' => ['path' => '/assets/app-preload-d1g35t.js', 'type' => 'js', 'preload' => true, 'integrity' => 'sha384-preload'],
    'app_js_no_preload' => ['path' => '/assets/app-nopreload-d1g35t.js', 'type' => 'js', 'integrity' => 'sha384-nopreload'],
    'app_css_preload' => ['path' => '/assets/styles/app-preload-d1g35t.css', 'type' => 'css', 'preload' => true],
    'app_css_no_preload' => ['path' => '/assets/styles/app-nopreload-d1g35t.css', 'type' => 'css'],
    'remote_js' => ['path' => 'https://cdn.example.com/assets/remote-d1g35t.js', 'type' => 'js'],
    'es-module-shim' => ['path' => 'https://ga.jspm.io/npm:es-module-shims', 'type' => 'js'],
    '/assets/implicitly-added' => ['path' => '/assets/implicitly-added-d1g35t.js', 'type' => 'js'],
];
$basic = [
    'app' => ['path' => 'app.js', 'type' => 'js'],
    'es-module-shims' => ['path' => 'https://polyfillUrl.example', 'type' => 'js'],
];
$preloadLinks = [
    'app_js_preload' => ['path' => '/assets/app-preload-d1g35t.js', 'type' => 'js', 'preload' => true],
    'app_css_preload' => ['path' => '/assets/styles/app-preload-d1g35t.css', 'type' => 'css', 'preload' => true],
    'app_css_no_preload' => ['path' => '/assets/styles/app-nopreload-d1g35t.css', 'type' => 'css'],
];
$loaders = [
    'app.css' => ['path' => '/assets/app.css', 'type' => 'css'],
    'app.json' => ['path' => '/assets/app.json', 'type' => 'json'],
    'odd.css' => ['path' => '/assets/it\'s `100%` #1 \ ${x}.css', 'type' => 'css'],
];

// name => [data, packages (null, false: the empty stub, true: subdirectory), polyfill, script attributes, entry point, attributes]
$cases = [
    'testBasicRender' => [$basicRender, true, 'es-module-shim', [], ['app'], []],
    'testNoPolyfill' => [$basic, null, false, [], [], []],
    'testDefaultPolyfillUsedIfNotInImportmap' => [[], false, 'es-module-shims', [], ['app'], []],
    'testCustomScriptAttributes' => [$basic, null, 'es-module-shims', ['something' => true, 'data-turbo-track' => 'reload'], [], []],
    'testPolyfillBodyIsStableAcrossRequestsWithDifferentNonces 1' => [$basic, null, 'es-module-shims', [], [], ['nonce' => 'aaaaaaaa']],
    'testPolyfillBodyIsStableAcrossRequestsWithDifferentNonces 2' => [$basic, null, 'es-module-shims', [], [], ['nonce' => 'bbbbbbbb']],
    'testWithEntrypoint application' => [$basic, null, false, [], 'application', []],
    'testWithEntrypoint application\'s' => [$basic, null, false, [], "application's", []],
    'testWithEntrypoint foo bar' => [$basic, null, false, [], ['foo', 'bar'], []],
    'testItAddsPreloadLinks' => [$preloadLinks, null, false, [], ['app'], []],
    'testLoadersCanBeInlinedInSingleQuotedJavaScriptStrings' => [$loaders, null, false, [], [], []],
    'testEmptyImportMapRendersAsJsonObject' => [[], null, false, [], [], []],
];

$out = [];
foreach ($cases as $name => [$data, $packages, $polyfill, $scriptAttributes, $entryPoint, $attributes]) {
    $renderer = new ImportMapRenderer(
        generator($data),
        null === $packages ? null : packages($packages),
        'UTF-8',
        $polyfill,
        $scriptAttributes,
    );
    $out[$name] = $renderer->render($entryPoint, $attributes);
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
