<?php
// importmap:require and importmap:update with a real ImportMapVersionChecker
// (scripts/record.sh asset-mapper-version-problems): CommandTester's display
// and status code, the version problems they print, and the exception of a
// failed metadata request. The manager is stubbed, as in upstream's tests;
// the registry is a MockHttpClient and the importmap a scratch directory.
//
//   php asset_mapper_version_problems.php

require '/demo/vendor/autoload.php';

// the messages name the console program: the one of an application
$_SERVER['PHP_SELF'] = $_SERVER['SCRIPT_FILENAME'] = 'bin/console';
unset($_SERVER['SYMFONY_CLI_CONSOLE_COMMAND'], $_SERVER['SYMFONY_CLI_CONSOLE_SCRIPT']);

use Symfony\Component\AssetMapper\Command\ImportMapRequireCommand;
use Symfony\Component\AssetMapper\Command\ImportMapUpdateCommand;
use Symfony\Component\AssetMapper\ImportMap\ImportMapConfigReader;
use Symfony\Component\AssetMapper\ImportMap\ImportMapEntries;
use Symfony\Component\AssetMapper\ImportMap\ImportMapEntry;
use Symfony\Component\AssetMapper\ImportMap\ImportMapManager;
use Symfony\Component\AssetMapper\ImportMap\ImportMapType;
use Symfony\Component\AssetMapper\ImportMap\ImportMapVersionChecker;
use Symfony\Component\AssetMapper\ImportMap\RemotePackageDownloader;
use Symfony\Component\AssetMapper\ImportMap\RemotePackageStorage;
use Symfony\Component\AssetMapper\ImportMap\Resolver\JsDelivrEsmResolver;
use Symfony\Component\Console\Command\Command;
use Symfony\Component\Console\Tester\CommandTester;
use Symfony\Component\HttpClient\MockHttpClient;
use Symfony\Component\HttpClient\Response\JsonMockResponse;
use Symfony\Component\HttpClient\Response\MockResponse;

/** The registry: these package metadata by URL path, else a 404. */
function registry(array $metadata): MockHttpClient
{
    return new MockHttpClient(static function ($method, $url) use ($metadata) {
        $path = substr($url, \strlen('https://registry.npmjs.org/'));

        return isset($metadata[$path])
            ? new JsonMockResponse($metadata[$path])
            : new MockResponse('{"error":"Not found"}', ['http_code' => 404]);
    });
}

/** A version checker on a scratch importmap.php and installed.php. */
function checker(array $metadata): ImportMapVersionChecker
{
    $dir = sys_get_temp_dir().'/am-versions-'.bin2hex(random_bytes(4));
    mkdir($dir.'/assets/vendor', 0777, true);
    file_put_contents($dir.'/importmap.php', '<?php return '.var_export([
        'app' => ['path' => './assets/app.js', 'entrypoint' => true],
        'foo' => ['version' => '1.0.0'],
        'bar' => ['version' => '1.5.0'],
        'baz' => ['version' => '2.0.0', 'package_specifier' => 'baz-package'],
        'local' => ['path' => './assets/local.js'],
    ], true).';');
    file_put_contents($dir.'/assets/vendor/installed.php', '<?php return '.var_export([
        'foo' => ['version' => '1.0.0', 'dependencies' => ['bar', 'qux', 'local']],
        'bar' => ['version' => '1.5.0', 'dependencies' => ['baz', 'missing']],
        'baz' => ['version' => '2.0.0', 'dependencies' => []],
    ], true).';');
    $storage = new RemotePackageStorage($dir.'/assets/vendor');
    $reader = new ImportMapConfigReader($dir.'/importmap.php', $storage);
    $resolver = new JsDelivrEsmResolver(new MockHttpClient());

    return new ImportMapVersionChecker($reader, new RemotePackageDownloader($storage, $reader, $resolver), registry($metadata));
}

/** A manager whose requirePackages() and update() return these entries. */
function manager(array $entries): ImportMapManager
{
    return new class($entries) extends ImportMapManager {
        public function __construct(private array $entries)
        {
        }

        public function requirePackages(array $packagesToRequire, ImportMapEntries $importMapEntries): array
        {
            return $this->entries;
        }

        public function update(array $packages = []): array
        {
            return $this->entries;
        }
    };
}

function remote(string $name, string $version): ImportMapEntry
{
    return ImportMapEntry::createRemote($name, ImportMapType::JS, '/project/assets/vendor/'.$name.'/'.$name.'.index.js', $version, $name, false);
}

function run(Command $command, array $input): array
{
    $tester = new CommandTester($command);
    try {
        $status = $tester->execute($input);
    } catch (\Throwable $e) {
        return ['class' => $e::class, 'message' => $e->getMessage()];
    }

    return ['status' => $status, 'display' => $tester->getDisplay(true)];
}

$problems = [
    'foo/1.0.0' => ['dependencies' => ['bar' => '^2.0.0'], 'peerDependencies' => ['qux' => '^1.0', 'local' => '^3']],
    'bar/1.5.0' => ['dependencies' => ['baz-package' => '~2.0', 'missing' => 'latest']],
];
$satisfied = [
    'foo/1.0.0' => ['dependencies' => ['bar' => '1.x || 2.x', 'qux' => 'next']],
    'bar/1.5.0' => ['peerDependencies' => ['baz-package' => '2.0.0 - 3']],
];
$numbers = [
    'foo/1.0.0' => ['dependencies' => ['bar' => 1]],
    'bar/1.5.0' => ['dependencies' => ['baz-package' => 'v2.x']],
];
$failing = [
    'bar/1.5.0' => ['dependencies' => ['baz-package' => '^1']],
];

$out = [];
$out['require: problems'] = run(new ImportMapRequireCommand(manager([remote('lodash', '4.17.21')]), checker($problems), '/project'), ['packages' => ['lodash'], '--dry-run' => true]);
$out['require: verbose'] = (static function () use ($problems) {
    $tester = new CommandTester(new ImportMapRequireCommand(manager([remote('lodash', '4.17.21'), remote('json5', '1.0.0')]), checker($problems), '/project'));
    $status = $tester->execute(['packages' => ['lodash', 'json5'], '--dry-run' => true], ['verbosity' => 64]);

    return ['status' => $status, 'display' => $tester->getDisplay(true)];
})();
$out['require: path with two packages'] = run(new ImportMapRequireCommand(manager([]), checker($problems), '/project'), ['packages' => ['a', 'b'], '--path' => './x.js']);
$out['require: invalid name'] = run(new ImportMapRequireCommand(manager([]), checker($problems), '/project'), ['packages' => ['@']]);
$out['update: all'] = run(new ImportMapUpdateCommand(manager([]), checker($satisfied)), []);
$out['update: one package'] = run(new ImportMapUpdateCommand(manager([remote('foo', '1.0.0')]), checker($satisfied)), ['packages' => ['foo']]);
$out['update: two packages'] = run(new ImportMapUpdateCommand(manager([remote('foo', '1.0.0'), remote('bar', '1.5.0')]), checker($numbers)), ['packages' => ['foo', 'bar']]);
$out['update: metadata error'] = run(new ImportMapUpdateCommand(manager([]), checker($failing)), []);

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
