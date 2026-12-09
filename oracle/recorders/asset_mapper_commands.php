<?php
// The output of the AssetMapper commands that need no kernel
// (scripts/record.sh asset-mapper-commands): CommandTester's display and
// status code for importmap:outdated, importmap:audit, importmap:remove and
// assets:compress, on mock HTTP responses and a scratch importmap.php.
//
//   php asset_mapper_commands.php

require '/demo/vendor/autoload.php';

use Symfony\Component\AssetMapper\Command\CompressAssetsCommand;
use Symfony\Component\AssetMapper\Command\ImportMapAuditCommand;
use Symfony\Component\AssetMapper\Command\ImportMapOutdatedCommand;
use Symfony\Component\AssetMapper\Command\ImportMapRemoveCommand;
use Symfony\Component\AssetMapper\AssetMapperInterface;
use Symfony\Component\AssetMapper\Compressor\CompressorInterface;
use Symfony\Component\AssetMapper\ImportMap\ImportMapAuditor;
use Symfony\Component\AssetMapper\ImportMap\ImportMapConfigReader;
use Symfony\Component\AssetMapper\ImportMap\ImportMapManager;
use Symfony\Component\AssetMapper\ImportMap\ImportMapUpdateChecker;
use Symfony\Component\AssetMapper\ImportMap\RemotePackageDownloader;
use Symfony\Component\AssetMapper\ImportMap\RemotePackageStorage;
use Symfony\Component\AssetMapper\ImportMap\Resolver\JsDelivrEsmResolver;
use Symfony\Component\Console\Command\Command;
use Symfony\Component\Console\Tester\CommandTester;
use Symfony\Component\HttpClient\MockHttpClient;
use Symfony\Component\HttpClient\Response\JsonMockResponse;
use Symfony\Component\HttpClient\Response\MockResponse;

/** A scratch directory with an importmap.php of the given entries. */
function scratch(array $entries): string
{
    $dir = sys_get_temp_dir().'/am-commands-'.bin2hex(random_bytes(4));
    mkdir($dir.'/assets/vendor', 0777, true);
    file_put_contents($dir.'/importmap.php', '<?php return '.var_export($entries, true).';');

    return $dir;
}

function config_reader(array $entries, ?string $dir = null): ImportMapConfigReader
{
    $dir ??= scratch($entries);

    return new ImportMapConfigReader($dir.'/importmap.php', new RemotePackageStorage($dir.'/assets/vendor'));
}

function run(Command $command, array $input): array
{
    $tester = new CommandTester($command);
    $status = $tester->execute($input);

    return ['status' => $status, 'display' => $tester->getDisplay(true)];
}

// importmap:outdated: the registry answers these latest versions
$latest = ['@hotwired/stimulus' => '4.0.1', 'json5' => '1.2.0', 'bootstrap' => '5.3.2', 'lodash' => '4.17.21'];
$registry = static fn ($method, $url) => isset($latest[$name = substr($url, \strlen('https://registry.npmjs.org/'))])
    ? new JsonMockResponse(['dist-tags' => ['latest' => $latest[$name]]])
    : new MockResponse('Not found', ['http_code' => 404]);
$outdatedEntries = [
    'app' => ['path' => './assets/app.js', 'entrypoint' => true],
    '@hotwired/stimulus' => ['version' => '3.2.1'],
    'json5' => ['version' => '1.0.0'],
    'bootstrap' => ['version' => '5.3.1'],
    'bootstrap/dist/css/bootstrap.min.css' => ['version' => '5.3.1', 'type' => 'css'],
    'lodash' => ['version' => '4.17.21'],
];
$outdated = static fn (array $entries) => new ImportMapOutdatedCommand(new ImportMapUpdateChecker(config_reader($entries), new MockHttpClient($registry)));

$out = [];
$out['outdated: no packages'] = run($outdated([]), []);
$out['outdated: no packages, json'] = run($outdated([]), ['--format' => 'json']);
$out['outdated: up to date'] = run($outdated(['lodash' => ['version' => '4.17.21']]), []);
$out['outdated: updates'] = run($outdated($outdatedEntries), []);
$out['outdated: updates, json'] = run($outdated($outdatedEntries), ['--format' => 'json']);
$out['outdated: one package'] = run($outdated($outdatedEntries), ['packages' => ['json5']]);

// importmap:audit
$advisory = static fn (string $severity, string $name, ?string $patched, ?string $cve) => [
    'ghsa_id' => 'GHSA-'.$severity,
    'cve_id' => $cve,
    'url' => 'https://github.com/advisories/GHSA-'.$severity,
    'summary' => 'A '.$severity.' issue in '.$name.'.',
    'severity' => $severity,
    'vulnerabilities' => [[
        'package' => ['ecosystem' => 'npm', 'name' => $name],
        'vulnerable_version_range' => '< 9.0.0',
        'first_patched_version' => $patched,
    ]],
];
$auditEntries = [
    'json5' => ['version' => '1.0.0'],
    'lodash' => ['version' => '4.17.21'],
    'bootstrap' => ['version' => '5.3.1'],
];
$audit = static fn (array $entries, $response) => new ImportMapAuditCommand(new ImportMapAuditor(config_reader($entries), new MockHttpClient($response)));
$advisories = [
    $advisory('high', 'json5', '9.0.0', 'CVE-2050-1'),
    $advisory('critical', 'lodash', null, null),
    $advisory('high', 'lodash', '9.0.0', 'CVE-2050-2'),
    $advisory('low', 'bootstrap', '9.0.1', null),
];
$out['audit: no vulnerabilities'] = run($audit($auditEntries, new JsonMockResponse([])), []);
$out['audit: no vulnerabilities, json'] = run($audit($auditEntries, new JsonMockResponse([])), ['--format' => 'json']);
$out['audit: vulnerabilities'] = run($audit($auditEntries, new JsonMockResponse($advisories)), []);
$out['audit: vulnerabilities, json'] = run($audit($auditEntries, new JsonMockResponse($advisories)), ['--format' => 'json']);
$out['audit: one vulnerability'] = run($audit(['json5' => ['version' => '1.0.0']], new JsonMockResponse([$advisories[0]])), []);
try {
    run($audit($auditEntries, new JsonMockResponse([])), ['--format' => 'xml']);
} catch (\InvalidArgumentException $e) {
    $out['audit: unknown format'] = ['class' => $e::class, 'message' => $e->getMessage()];
}

// importmap:remove
$remove = static function (array $packages) {
    $dir = scratch(['app' => ['path' => './assets/app.js'], 'lodash' => ['version' => '4.17.21'], 'json5' => ['version' => '1.0.0']]);
    $reader = config_reader([], $dir);
    $storage = new RemotePackageStorage($dir.'/assets/vendor');
    $resolver = new JsDelivrEsmResolver(new MockHttpClient());
    $mapper = new class implements AssetMapperInterface {
        public function getAsset(string $logicalPath): ?Symfony\Component\AssetMapper\MappedAsset { return null; }
        public function allAssets(): iterable { return []; }
        public function getAssetFromSourcePath(string $sourcePath): ?Symfony\Component\AssetMapper\MappedAsset { return null; }
        public function getPublicPath(string $logicalPath): ?string { return null; }
    };
    $manager = new ImportMapManager($mapper, $reader, new RemotePackageDownloader($storage, $reader, $resolver), $resolver);
    $result = run(new ImportMapRemoveCommand($manager), ['packages' => $packages]);
    $result['importmap.php'] = file_get_contents($dir.'/importmap.php');

    return $result;
};
$out['remove: one package'] = $remove(['lodash']);
$out['remove: two packages'] = $remove(['lodash', 'json5']);

// assets:compress
$compressor = new class implements CompressorInterface {
    public array $paths = [];

    public function compress(string $path): void
    {
        $this->paths[] = $path;
    }
};
$out['compress: one file'] = run(new CompressAssetsCommand($compressor), ['paths' => ['a.css']]);
$out['compress: two files'] = run(new CompressAssetsCommand($compressor), ['paths' => ['a.css', 'b.js']]);
$out['compress: two files']['compressed'] = $compressor->paths;

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
