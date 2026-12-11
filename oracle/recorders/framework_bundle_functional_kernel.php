<?php
// FrameworkBundle's functional test kernel (its
// Tests/Functional/app/AppKernel.php) booted as AbstractWebTestCase boots
// it for TestServiceContainerTest, on the install of an application that
// requires symfony/framework-bundle and what the test case's configuration
// needs: symfony/form, symfony/validator, symfony/security-csrf (forms,
// validation and CSRF protection are enabled) and symfony/yaml (the
// configuration files) (lib/upstream_install.php). FrameworkBundle's own
// require-dev adds components this port has no crate for (serializer,
// messenger, workflow, scheduler, json-streamer, translation's passes);
// they register services this test case does not use. Test case
// "TestServiceContainer", var directory "FBTestServiceContainerTest", no
// debug, with the root configs config.yml (environment
// "fbtestservicecontainertesttestservicecontainer"), test_disabled.yml
// (environment "test_disabled"), and config.yml with debug (environment
// "fbkerneltestcasefreshcachetesttestservicecontainer", key
// "config.yml debug").
// (scripts/record.sh framework-bundle-functional-kernel)
//
// The checkout is mounted read-only and the kernel writes
// config/reference.php in its project directory (PhpConfigReferenceDumpPass),
// so the recorder copies AppKernel.php, config/ and TestServiceContainer/ to
// /tmp/app and loads the kernel from there.
//
// Records:
// - "versions": the installed packages, their normalized versions and
//   whether only the root's require-dev reaches them;
// - "extensions": the loaded PHP extensions (FrameworkExtension asks
//   whether session is loaded);
// - "classes": every class PHP declared once both kernels booted, the
//   first one's test container gave the services PublicService and
//   ResettableService, and both kernels' services_resetter was created and
//   the kernels shut down (lib/declared_classes.php), without the
//   classes of the containers the kernels dumped (their namespace is a
//   hash that changes with each build);
// - "kernels": for each root config, getContainerClass() and the services
//   the booted container holds, public ($services) then private
//   ($privates), in creation order, and whether it has
//   test.service_container.
//
// Paths are written from ROOT: upstream/ is ROOT/vendor, the copied app
// directory ROOT/project, the kernels' var directory ROOT/var.
//
// Output: crates/framework-bundle/tests/data/functional_kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';

use Symfony\Bundle\FrameworkBundle\Tests\Functional\app\AppKernel;
use Symfony\Component\DependencyInjection\Container;
use Symfony\Component\Filesystem\Filesystem;

$versions = upstream_install('symfony/framework-bundle', ['symfony/form', 'symfony/validator', 'symfony/security-csrf', 'symfony/yaml']);

$source = '/work/upstream/symfony/framework-bundle/Tests/Functional/app';
$app = '/tmp/app';
$fs = new Filesystem();
$fs->copy($source.'/AppKernel.php', $app.'/AppKernel.php');
$fs->mirror($source.'/config', $app.'/config');
$fs->mirror($source.'/TestServiceContainer', $app.'/TestServiceContainer');
require $app.'/AppKernel.php';

$varDir = 'FBTestServiceContainerTest';
$tmp = sys_get_temp_dir().'/'.$varDir;
$root = static fn (string $s): string => str_replace([$tmp, $app, '/work/upstream'], ['ROOT/var', 'ROOT/project', 'ROOT/vendor'], $s);

$kernels = [];
foreach ([
    'config.yml' => ['config.yml', strtolower($varDir.'TestServiceContainer'), false],
    'test_disabled.yml' => ['test_disabled.yml', 'test_disabled', false],
    'config.yml debug' => ['config.yml', 'fbkerneltestcasefreshcachetesttestservicecontainer', true],
] as $key => [$rootConfig, $environment, $debug]) {
    $kernel = new AppKernel($varDir, 'TestServiceContainer', $rootConfig, $environment, $debug);
    $kernel->boot();
    $container = $kernel->getContainer();
    $property = static fn (string $name): array => array_keys((new ReflectionProperty(Container::class, $name))->getValue($container));
    $kernels[$key] = [
        'container_class' => (fn (): string => $this->getContainerClass())->call($kernel),
        'booted' => ['services' => $property('services'), 'privates' => $property('privates')],
        'has_test_service_container' => $container->has('test.service_container'),
    ];
    // What the tests use, so that PHP declares their classes: the test
    // container and the services they get, then ensureKernelShutdown().
    if ($container->has('test.service_container')) {
        $test = $container->get('test.service_container');
        foreach (['PublicService', 'ResettableService'] as $service) {
            $test->get('Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\Bundle\\TestBundle\\TestServiceContainer\\'.$service);
        }
    }
    $container->get('services_resetter');
    $kernel->shutdown();
}

echo json_encode([
    'versions' => $versions,
    'extensions' => get_loaded_extensions(),
    'classes' => array_values(array_filter(
        declared_classes($root),
        static fn (array $class): bool => !str_starts_with($class['file'] ?? '', 'ROOT/var/'),
    )),
    'kernels' => $kernels,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
