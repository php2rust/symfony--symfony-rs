<?php
// asset-map:compile and debug:asset-map (scripts/record.sh
// asset-mapper-compile-debug): CommandTester's display and status code, and
// the files asset-map:compile writes, on a scratch project and the same
// assets as the port's test.
//
//   php asset_mapper_compile_debug.php

require '/demo/vendor/autoload.php';

use Symfony\Component\AssetMapper\AssetMapperInterface;
use Symfony\Component\AssetMapper\AssetMapperRepository;
use Symfony\Component\AssetMapper\Command\AssetMapperCompileCommand;
use Symfony\Component\AssetMapper\Command\DebugAssetMapperCommand;
use Symfony\Component\AssetMapper\CompiledAssetMapperConfigReader;
use Symfony\Component\AssetMapper\Event\PreAssetsCompileEvent;
use Symfony\Component\AssetMapper\ImportMap\ImportMapConfigReader;
use Symfony\Component\AssetMapper\ImportMap\ImportMapGenerator;
use Symfony\Component\AssetMapper\ImportMap\RemotePackageStorage;
use Symfony\Component\AssetMapper\MappedAsset;
use Symfony\Component\AssetMapper\Path\LocalPublicAssetsFilesystem;
use Symfony\Component\Console\Tester\CommandTester;
use Symfony\Component\EventDispatcher\EventDispatcher;

final class ListMapper implements AssetMapperInterface
{
    /** @param MappedAsset[] $assets */
    public function __construct(private array $assets)
    {
    }

    public function getAsset(string $logicalPath): ?MappedAsset
    {
        foreach ($this->assets as $asset) {
            if ($asset->logicalPath === $logicalPath) {
                return $asset;
            }
        }

        return null;
    }

    public function allAssets(): iterable
    {
        return $this->assets;
    }

    public function getAssetFromSourcePath(string $sourcePath): ?MappedAsset
    {
        foreach ($this->assets as $asset) {
            if ($asset->sourcePath === $sourcePath) {
                return $asset;
            }
        }

        return null;
    }

    public function getPublicPath(string $logicalPath): ?string
    {
        return $this->getAsset($logicalPath)?->publicPath;
    }
}

const LONG = 'lib/a-very-long-directory-name/for-the-shortening-check/module.js';

function project(): string
{
    $dir = sys_get_temp_dir().'/am-compile-'.bin2hex(random_bytes(4));
    foreach (['assets/app.js' => "console.log('app');\n", 'assets/styles/app.css' => "body {}\n", 'assets/vendor/lodash/lodash.index.js' => "export default {};\n", LONG => "export {};\n"] as $path => $contents) {
        mkdir(\dirname($dir.'/'.$path), 0777, true);
        file_put_contents($dir.'/'.$path, $contents);
    }
    file_put_contents($dir.'/importmap.php', "<?php return ['app' => ['path' => './assets/app.js', 'entrypoint' => true], 'lodash' => ['path' => './assets/vendor/lodash/lodash.index.js']];");

    return $dir;
}

function mapper(string $dir): ListMapper
{
    return new ListMapper([
        new MappedAsset('app.js', $dir.'/assets/app.js', '/assets/app.js', '/assets/app-abc123.js', "console.log('app');\n", 'abc123', isVendor: false),
        new MappedAsset('styles/app.css', $dir.'/assets/styles/app.css', '/assets/styles/app.css', '/assets/styles/app-def456.css', null, 'def456', isVendor: false),
        new MappedAsset('vendor/lodash/lodash.index.js', $dir.'/assets/vendor/lodash/lodash.index.js', '/assets/vendor/lodash/lodash.index.js', '/assets/vendor/lodash/lodash.index-789.js', "export default {};\n", '789', isVendor: true),
        new MappedAsset(LONG, $dir.'/'.LONG, '/assets/'.LONG, '/assets/'.substr(LONG, 0, -3).'-0a1.js', "export {};\n", '0a1', isVendor: false),
    ]);
}

/** Every file under $dir, relative, with its contents. */
function files(string $dir): array
{
    $files = [];
    $iterator = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($dir, FilesystemIterator::SKIP_DOTS));
    foreach ($iterator as $file) {
        $files[substr($file->getPathname(), \strlen($dir) + 1)] = file_get_contents($file->getPathname());
    }
    ksort($files);

    return $files;
}

$out = [];

foreach (['no debug' => [false, false], 'debug and a listener' => [true, true]] as $case => [$debug, $listener]) {
    $dir = project();
    $mapper = mapper($dir);
    $compiledConfigReader = new CompiledAssetMapperConfigReader($dir.'/public/assets');
    $importMapConfigReader = new ImportMapConfigReader($dir.'/importmap.php', new RemotePackageStorage($dir.'/assets/vendor'));
    $dispatcher = null;
    if ($listener) {
        $dispatcher = new EventDispatcher();
        $dispatcher->addListener(PreAssetsCompileEvent::class, static function (PreAssetsCompileEvent $event) {
            $event->getOutput()->writeln('The <info>listener</info> ran.');
        });
    }
    $command = new AssetMapperCompileCommand(
        $compiledConfigReader,
        $mapper,
        new ImportMapGenerator($mapper, $compiledConfigReader, $importMapConfigReader),
        new LocalPublicAssetsFilesystem($dir.'/public'),
        $dir,
        $debug,
        $dispatcher,
    );
    $tester = new CommandTester($command);
    $status = $tester->execute([]);
    $out['compile'][$case] = ['status' => $status, 'display' => $tester->getDisplay(true), 'files' => files($dir.'/public')];
}

$debugRuns = [
    'default' => [],
    'full' => ['--full' => true],
    'name app' => ['name' => 'app'],
    'name lib' => ['name' => 'lib'],
    'name none' => ['name' => 'zzz'],
    'ext css' => ['--ext' => 'css'],
    'ext none' => ['--ext' => 'json'],
    'vendor' => ['--vendor' => true],
    'no vendor' => ['--no-vendor' => true],
];
$dir = project();
foreach ($debugRuns as $case => $input) {
    $command = new DebugAssetMapperCommand(mapper($dir), new AssetMapperRepository(['assets' => '', 'lib' => 'lib'], $dir), $dir);
    $tester = new CommandTester($command);
    $status = $tester->execute($input);
    $out['debug'][$case] = ['input' => $input, 'status' => $status, 'display' => $tester->getDisplay(true)];
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
