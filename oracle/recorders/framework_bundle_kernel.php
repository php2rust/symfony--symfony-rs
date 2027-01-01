<?php
// A micro kernel with FrameworkBundle, booted on a project that requires
// only symfony/framework-bundle and symfony/console
// (scripts/record.sh framework-bundle-kernel): the classes load from the
// demo's vendor/ as after `composer install --no-dev` of that project, so
// only those two packages and what they require, recursively, are found.
//
// The kernel (MicroKernelTrait) configures the framework as
// twig/extra-bundle's Tests/Fixture/CacheKernel.php does, in the test
// environment without debug.
//
// Records:
// - "versions": the installed packages and their normalized versions;
// - "classes": every class, interface, trait and enum PHP has declared
//   once the container is compiled, and that of a debug kernel without a
//   secret (MicroKernelTraitTest's DebugWarmupKernel) (Composer's own left out), with what
//   ReflectionClass says of it: kind, file, abstract, final, internal,
//   parent, interfaces, traits, the methods it declares (with those its
//   traits import), properties, attributes and constants; a declared
//   ancestor that PHP defines (Stringable, Countable...) is listed too,
//   as internal;
// - "container": the compiled container, as XmlDumper writes it.
//
// Paths are written from ROOT: the demo's vendor directory is ROOT/vendor,
// the kernel's project directory ROOT/project.
//
// Output: crates/framework-bundle/tests/data/kernel.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/typed.php';

use Symfony\Bundle\FrameworkBundle\FrameworkBundle;
use Symfony\Bundle\FrameworkBundle\Kernel\MicroKernelTrait;
use Symfony\Component\Config\Loader\LoaderInterface;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Dumper\XmlDumper;
use Symfony\Component\HttpKernel\Kernel;

// The packages a project requiring only these has, recursively.
$installed = json_decode(file_get_contents('/demo/vendor/composer/installed.json'), true, 512, JSON_THROW_ON_ERROR);
$packages = [];
foreach ($installed['packages'] as $package) {
    $packages[$package['name']] = $package;
}
$kept = [];
$pending = ['symfony/framework-bundle', 'symfony/console'];
while ($pending) {
    $name = array_shift($pending);
    if (isset($kept[$name]) || !isset($packages[$name])) {
        continue;
    }
    $kept[$name] = true;
    foreach (array_keys($packages[$name]['require'] ?? []) as $required) {
        $pending[] = $required;
    }
    // A package that provides or replaces another counts as it.
}
$vendorDir = '/demo/vendor';
$composerDir = $vendorDir.'/composer';
require_once $composerDir.'/ClassLoader.php';
require_once $composerDir.'/InstalledVersions.php';
$keptDirs = [];
foreach ($kept as $name => $_) {
    $keptDirs[] = realpath($composerDir.'/'.$packages[$name]['install-path']);
}
$isKept = static function (string $path) use ($keptDirs): bool {
    $real = realpath($path);
    if (false === $real) {
        return false;
    }
    foreach ($keptDirs as $dir) {
        if ($real === $dir || str_starts_with($real, $dir.DIRECTORY_SEPARATOR)) {
            return true;
        }
    }

    return false;
};
$keep = static fn (array $paths): array => array_values(array_filter($paths, $isKept));
$loader = new Composer\Autoload\ClassLoader($vendorDir);
foreach (require $composerDir.'/autoload_namespaces.php' as $prefix => $paths) {
    if ($paths = $keep($paths)) {
        $loader->set($prefix, $paths);
    }
}
foreach (require $composerDir.'/autoload_psr4.php' as $prefix => $paths) {
    if ($paths = $keep($paths)) {
        $loader->setPsr4($prefix, $paths);
    }
}
$loader->addClassMap(array_filter(require $composerDir.'/autoload_classmap.php', $isKept));
$loader->register(true);
$versions = require $composerDir.'/installed.php';
$versions['versions'] = array_intersect_key($versions['versions'], $kept);
Composer\InstalledVersions::reload($versions);
foreach (require $composerDir.'/autoload_files.php' as $identifier => $file) {
    if ($isKept($file) && empty($GLOBALS['__composer_autoload_files'][$identifier])) {
        $GLOBALS['__composer_autoload_files'][$identifier] = true;
        require $file;
    }
}

$projectDir = sys_get_temp_dir().'/framework-bundle-kernel/project';
@mkdir($projectDir, 0o777, true);

class RecordedKernel extends Kernel
{
    use MicroKernelTrait;

    public function getProjectDir(): string
    {
        return $GLOBALS['projectDir'];
    }

    public function registerBundles(): iterable
    {
        yield new FrameworkBundle();
    }

    protected function configureContainer(ContainerBuilder $c, LoaderInterface $loader): void
    {
        $c->loadFromExtension('framework', [
            'secret' => 'S3CRET',
            'router' => ['utf8' => true],
            'http_method_override' => false,
            'php_errors' => ['log' => true],
            'handle_all_throwables' => true,
            // The default seed holds the project directory, which differs.
            'cache' => ['prefix_seed' => 'recorded'],
        ]);
    }

    /** The container this kernel builds, compiled. */
    public function compiledBuilder(): ContainerBuilder
    {
        $this->initializeBundles();
        $container = $this->buildContainer();
        $container->compile();

        return $container;
    }
}

$kernel = new RecordedKernel('test', false);
$container = $kernel->compiledBuilder();
$xml = (new XmlDumper($container))->dump();

/** MicroKernelTraitTest's DebugWarmupKernel: a debug kernel without a secret. */
class RecordedDebugKernel extends Kernel
{
    use MicroKernelTrait;

    public function getProjectDir(): string
    {
        return $GLOBALS['projectDir'];
    }

    public function getCacheDir(): string
    {
        return $GLOBALS['projectDir'].'/var/debug';
    }

    public function registerBundles(): iterable
    {
        yield new FrameworkBundle();
    }

    protected function configureContainer(ContainerBuilder $c, LoaderInterface $loader): void
    {
        $c->loadFromExtension('framework', ['http_method_override' => false, 'handle_all_throwables' => true]);
        $c->register('logger', \Psr\Log\NullLogger::class);
    }

    public function compiledBuilder(): ContainerBuilder
    {
        $this->initializeBundles();
        $container = $this->buildContainer();
        $container->compile();

        return $container;
    }
}

// Its compile declares the classes a debug kernel's container uses; the
// logger the test kernels register is declared too.
(new RecordedDebugKernel('test', true))->compiledBuilder();
class_exists(\Psr\Log\NullLogger::class);

$root = static fn (string $s): string => str_replace([$vendorDir, $projectDir], ['ROOT/vendor', 'ROOT/project'], $s);

function attributes_of(array $attributes): array
{
    $list = [];
    foreach ($attributes as $attribute) {
        try {
            $arguments = typed_value($attribute->getArguments());
        } catch (\Throwable $e) {
            $arguments = ['unsupported', $e->getMessage()];
        }
        $list[] = [$attribute->getName(), $arguments];
    }

    return $list;
}

function type_of(?ReflectionType $type): ?string
{
    return null === $type ? null : (string) $type;
}

function visibility(ReflectionMethod|ReflectionProperty $member): string
{
    return $member->isPublic() ? 'public' : ($member->isProtected() ? 'protected' : 'private');
}

$names = array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits());
$seen = [];
$classes = [];
$queue = $names;
while ($queue) {
    $name = array_shift($queue);
    if (isset($seen[strtolower($name)])) {
        continue;
    }
    $seen[strtolower($name)] = true;
    if (str_starts_with($name, 'Composer\\')) {
        continue;
    }
    $r = new ReflectionClass($name);
    $kind = $r->isEnum() ? 'enum' : ($r->isInterface() ? 'interface' : ($r->isTrait() ? 'trait' : 'class'));
    $parent = $r->getParentClass() ?: null;
    $interfaces = $r->isInterface() ? $r->getInterfaceNames() : array_values(array_diff($r->getInterfaceNames(), $parent?->getInterfaceNames() ?? []));
    if (!$interfaces && $parent && count($r->getInterfaceNames()) > 1 && $r->getInterfaceNames() === $parent->getInterfaceNames()) {
        // The class declares an interface of its parent again: without a declaration the order is the reverse.
        $interfaces = [$r->getInterfaceNames()[0]];
    }
    foreach ([...$interfaces, ...$r->getTraitNames(), ...($parent ? [$parent->name] : [])] as $ancestor) {
        $queue[] = $ancestor;
    }
    if ($r->isInternal()) {
        $classes[] = ['name' => $r->name, 'kind' => $kind, 'internal' => true, 'parent' => $parent?->name, 'interfaces' => $interfaces];
        continue;
    }
    $methods = [];
    foreach ($r->getMethods() as $method) {
        if ($method->class !== $r->name) {
            continue;
        }
        $parameters = [];
        foreach ($method->getParameters() as $p) {
            $default = null;
            if ($p->isDefaultValueAvailable()) {
                try {
                    $default = typed_value($p->getDefaultValue());
                } catch (\Throwable $e) {
                    $default = ['unsupported', $e->getMessage()];
                }
            }
            $parameters[] = [
                'name' => $p->name,
                'type' => type_of($p->getType()),
                'default' => $default,
                'optional' => $p->isOptional(),
                'variadic' => $p->isVariadic(),
                'reference' => $p->isPassedByReference(),
                'attributes' => attributes_of($p->getAttributes()),
            ];
        }
        // The build-time port cannot run PHP, so the static hooks the
        // compiler passes call get their return value recorded here.
        $returns = null;
        if ($method->isStatic() && $method->isPublic() && !$method->isAbstract()
            && 0 === $method->getNumberOfRequiredParameters()
            && (in_array($method->name, ['getProvidedTypes', 'getSubscribedServices', 'getSubscribedEvents', 'getTemplate', 'getFormats'], true)
                || str_starts_with($method->name, 'getDefault'))) {
            try {
                $returns = typed_value($method->invoke(null));
            } catch (\Throwable $e) {
                $returns = null;
            }
        }
        $methods[] = [
            'name' => $method->name,
            'returns' => $returns,
            'visibility' => visibility($method),
            'static' => $method->isStatic(),
            'abstract' => $method->isAbstract(),
            'parameters' => $parameters,
            'return' => type_of($method->getReturnType()),
            'doc' => $method->getDocComment() ?: null,
            'attributes' => attributes_of($method->getAttributes()),
        ];
    }
    $properties = [];
    foreach ($r->getProperties() as $property) {
        if ($property->class !== $r->name) {
            continue;
        }
        $properties[] = [
            'name' => $property->name,
            'visibility' => visibility($property),
            'static' => $property->isStatic(),
            'readonly' => $property->isReadOnly(),
            'type' => type_of($property->getType()),
            'attributes' => attributes_of($property->getAttributes()),
            'default' => $property->hasDefaultValue() ? typed_value($property->getDefaultValue()) : null,
        ];
    }
    $constants = [];
    foreach ($r->getReflectionConstants() as $constant) {
        if ($constant->class !== $r->name) {
            continue;
        }
        try {
            $constants[] = [$constant->name, typed_value($constant->getValue())];
        } catch (\Throwable $e) {
            $constants[] = [$constant->name, ['unsupported', $e->getMessage()]];
        }
    }
    $classes[] = [
        'name' => $r->name,
        'kind' => $kind,
        'internal' => false,
        'file' => $root($r->getFileName()),
        'abstract' => $r->isAbstract() && !$r->isInterface() && !$r->isTrait(),
        'final' => $r->isFinal(),
        'parent' => $parent?->name,
        'interfaces' => $interfaces,
        'traits' => $r->getTraitNames(),
        'doc' => $r->getDocComment() ?: null,
        'attributes' => attributes_of($r->getAttributes()),
        'methods' => $methods,
        'properties' => $properties,
        'constants' => $constants,
    ];
}
usort($classes, static fn ($a, $b) => strcmp($a['name'], $b['name']));

echo json_encode([
    'versions' => array_map(static fn ($v) => $v['version'] ?? null, $versions['versions']),
    'classes' => $classes,
    'container' => $root($xml),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
