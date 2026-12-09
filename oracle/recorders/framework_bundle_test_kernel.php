<?php
// A FrameworkBundle test kernel booted as upstream's tests boot it, on the
// install its package's own repository has (lib/upstream_install.php):
// symfony/asset-mapper's AssetMapperTestAppKernel (its
// Tests/Fixtures/AssetMapperTestAppKernel.php), in the test environment
// with debug, as KernelTestCase and the command tests create it.
// (scripts/record.sh framework-bundle-test-kernel)
//
// The checkout is mounted read-only, so the kernels write their cache and
// logs to /tmp/var (RecordedTestKernel), which ROOT/project/var stands for.
//
// Records:
// - "versions": the installed packages, their normalized versions and
//   whether only the root's require-dev reaches them;
// - "classes": every class PHP declared once the kernel booted and the
//   test got public.assets.packages (lib/declared_classes.php);
// - "container": the compiled container, as XmlDumper writes it;
// - "booted": the services the booted container holds, public
//   ($services) then private ($privates), in creation order;
// - "asset_url": public.assets.packages' URL of file1.css.
//
// Paths are written from ROOT: upstream/ is ROOT/vendor, the fixture
// directory ROOT/project.
//
// Output: crates/framework-bundle/tests/data/test_kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';

use Symfony\Component\AssetMapper\Tests\Fixtures\AssetMapperTestAppKernel;
use Symfony\Component\DependencyInjection\Container;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;

$versions = upstream_install('symfony/asset-mapper');
$projectDir = '/work/upstream/symfony/asset-mapper/Tests/Fixtures';
$root = static fn (string $s): string => str_replace(['/tmp/var', $projectDir, '/work/upstream'], ['ROOT/project/var', 'ROOT/project', 'ROOT/vendor'], $s);

/** AssetMapperTestAppKernel with its var directory in /tmp. */
final class RecordedTestKernel extends AssetMapperTestAppKernel
{
    public function getCacheDir(): string
    {
        return '/tmp/var/cache/'.$this->environment;
    }

    public function getBuildDir(): string
    {
        return $this->getCacheDir();
    }

    public function getLogDir(): string
    {
        return '/tmp/var/log';
    }

    /** The compiled container, without the dump boot() writes. */
    public function compiledBuilder(): Symfony\Component\DependencyInjection\ContainerBuilder
    {
        $this->initializeBundles();
        $container = $this->buildContainer();
        $container->compile();

        return $container;
    }
}

$xml = (new XmlDumper((new RecordedTestKernel('test', true))->compiledBuilder()))->dump();

$kernel = new RecordedTestKernel('test', true);
$kernel->boot();
$container = $kernel->getContainer();
$property = static fn (string $name): array => array_keys((new ReflectionProperty(Container::class, $name))->getValue($container));
$booted = ['services' => $property('services'), 'privates' => $property('privates')];
$url = $container->get('public.assets.packages')->getUrl('file1.css');

echo json_encode([
    'versions' => $versions,
    'classes' => declared_classes($root),
    'container' => $root($xml),
    'booted' => $booted,
    'asset_url' => $url,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
