<?php
// AbstractBundle, BundleExtension and Kernel\FileLocator vectors
// (scripts/record.sh di-kernel-bundle).
//
// - "bundles": for bundle classes of several names (namespaced or not,
//   with and without the "Bundle" suffix, a name or extension alias set in
//   the constructor), declared in $root/src/<Dir>/<Class>.php: getName(),
//   getPath(), and the alias and class of getContainerExtension();
// - "extensions": a bundle's extension prepended and loaded with configs,
//   in a container with or without "kernel.environment": the extension
//   configs it prepended, the parameters, services and resources, or the
//   exception;
// - "locate": Kernel\FileLocator::locate() of "@..." names (through a
//   kernel whose locateResource() returns "located:<name>") and of others,
//   with $first true and false.
//
// Errors are "Class: message"; $root is written "{root}".
//
// Output: crates/dependency-injection/tests/data/kernel_bundle.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require __DIR__.'/lib/di_autoload.php';

use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Kernel\FileLocator;
use Symfony\Component\DependencyInjection\Kernel\KernelInterface;
use Symfony\Component\DependencyInjection\ParameterBag\ParameterBag;

@mkdir('/tmp/kernel_bundle');
$root = realpath('/tmp/kernel_bundle');
@mkdir("$root/config", 0777, true);
file_put_contents("$root/config/definition.php", <<<'PHP'
    <?php
    use Symfony\Component\Config\Definition\Configurator\DefinitionConfigurator;

    return static function (DefinitionConfigurator $definition) {
        $definition->rootNode()->children()->scalarNode('color')->defaultValue('blue')->end()->end();
    };
    PHP);
file_put_contents("$root/config/prepend.yaml", "acme:\n    color: red\n\nwhen@test:\n    acme:\n        color: green\n");

$rel = function (mixed $v) use (&$rel, $root): mixed {
    if (is_string($v)) {
        return str_replace($root, '{root}', $v);
    }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $x) {
            $out[] = [$k, $rel($x)];
        }

        return ['array' => $out];
    }

    return $v;
};

// [namespace, class, dir under src, constructor body, methods]
$bundles = [
    ['Acme\\FooBarBundle', 'FooBarBundle', 'FooBarBundle', '', ''],
    ['', 'GlobalBundle', 'Global', '', ''],
    ['Acme\\Plain', 'Plain', 'Plain', '', ''],
    ['Acme\\Twice', 'BundleBundle', 'Twice', '', ''],
    ['Acme\\Only', 'Bundle', 'Only', '', ''],
    ['Acme\\Mixed', 'HTMLPurifierBundle', 'Mixed', '', ''],
    ['Acme\\Named', 'NamedBundle', 'Named', '$this->name = \'CustomName\';', ''],
    ['Acme\\NamedSuffix', 'OtherBundle', 'NamedSuffix', '$this->name = \'CustomNameBundle\';', ''],
    ['Acme\\Aliased', 'AliasedBundle', 'Aliased', '$this->extensionAlias = \'my_alias\';', ''],
    ['Acme\\Pathed', 'PathedBundle', 'Pathed', '$this->path = \'/custom/path\';', ''],
    ['Acme\\NoExtension', 'NoExtensionBundle', 'NoExtension', '$this->extension = false;', ''],
    // The bundle the "extensions" scenarios use.
    ['Acme\\AcmeBundle', 'AcmeBundle', 'AcmeBundle', '', <<<'PHP'
        public function configure(DefinitionConfigurator $definition): void
        {
            $definition->import('../../config/definition.php');
            $definition->rootNode()->children()->scalarNode('size')->defaultValue('m')->end()->end();
        }

        public function prependExtension(ContainerConfigurator $container, ContainerBuilder $builder): void
        {
            $container->import('../../config/prepend.yaml');
            $container->extension('other', ['from' => 'acme']);
        }

        public function loadExtension(array $config, ContainerConfigurator $container, ContainerBuilder $builder): void
        {
            $container->parameters()->set('acme.config', $config);
            $container->services()->set('acme.service', \stdClass::class)->public();
            $builder->setParameter('acme.env', $container->env());
        }

        public function build(ContainerBuilder $container): void
        {
            $container->setParameter('acme.built', true);
        }
        PHP],
];

// The extension the bundle prepends configuration to.
class OtherExtension extends Symfony\Component\DependencyInjection\Extension\AbstractExtension
{
    public function getAlias(): string
    {
        return 'other';
    }
}

$out = ['bundles' => [], 'extensions' => [], 'locate' => []];
foreach ($bundles as [$namespace, $class, $dir, $constructor, $methods]) {
    @mkdir("$root/src/$dir", 0777, true);
    $file = "$root/src/$dir/$class.php";
    file_put_contents($file, "<?php\n\n".('' !== $namespace ? "namespace $namespace;\n\n" : '')."use Symfony\\Component\\Config\\Definition\\Configurator\\DefinitionConfigurator;\nuse Symfony\\Component\\DependencyInjection\\ContainerBuilder;\nuse Symfony\\Component\\DependencyInjection\\Kernel\\AbstractBundle;\nuse Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ContainerConfigurator;\n\nclass $class extends AbstractBundle\n{\n    public function __construct()\n    {\n        $constructor\n    }\n\n$methods\n}\n");
    require $file;
    $fqcn = ('' !== $namespace ? "$namespace\\" : '').$class;
    $bundle = new $fqcn();
    $record = ['class' => $fqcn, 'file' => $rel($file), 'name' => $bundle->getName(), 'path' => $rel($bundle->getPath())];
    try {
        $extension = $bundle->getContainerExtension();
        $record['extension'] = null === $extension ? null : [$extension::class, $extension->getAlias()];
        $record['same'] = $extension === $bundle->getContainerExtension();
    } catch (\Throwable $e) {
        $record['error'] = sprintf('%s: %s', $e::class, $e->getMessage());
    }
    $out['bundles'][] = $record;
}

// name => [env, configs, prepend first]
$scenarios = [
    'load_defaults' => ['test', [], false],
    'load_configs' => ['prod', [['color' => 'red'], ['size' => 'xl']], false],
    'load_no_env' => [null, [['color' => 'black']], false],
    'load_unknown' => ['test', [['nope' => 1]], false],
    'prepend_test' => ['test', null, true],
    'prepend_prod' => ['prod', null, true],
    'prepend_then_load' => ['test', [], true],
    'prepend_unregistered' => ['test', null, true],
    'build' => ['test', null, false],
];
foreach ($scenarios as $name => [$env, $configs, $prepend]) {
    $record = ['name' => $name, 'env' => $env, 'configs' => null === $configs ? null : $rel($configs), 'prepend' => $prepend];
    $container = new ContainerBuilder(new ParameterBag(null === $env ? [] : ['kernel.environment' => $env]));
    $bundle = new Acme\AcmeBundle\AcmeBundle();
    $extension = $bundle->getContainerExtension();
    if ('prepend_unregistered' !== $name) {
        $container->registerExtension($extension);
        $container->registerExtension(new OtherExtension());
    }
    try {
        if ($prepend) {
            $extension->prepend($container);
        }
        if (null !== $configs) {
            $extension->load($configs, $container);
        }
        if ('build' === $name) {
            $bundle->build($container);
        }
        $parameters = $container->getParameterBag()->all();
        ksort($parameters);
        $services = [];
        foreach ($container->getDefinitions() as $id => $definition) {
            $services[] = [$id, $definition->getClass(), $definition->isPublic()];
        }
        sort($services);
        $record['acme'] = $rel($container->getExtensionConfig('acme'));
        $record['other'] = $rel($container->getExtensionConfig('other'));
        $record['parameters'] = $rel($parameters);
        $record['services'] = $services;
        $record['resources'] = array_map(fn ($r) => $rel((string) $r), $container->getResources());
    } catch (\Throwable $e) {
        $record['error'] = $rel(sprintf('%s: %s', $e::class, $e->getMessage()));
    }
    $out['extensions'][] = $record;
}

$kernel = new class implements KernelInterface {
    public function boot(): void {}
    public function shutdown(): void {}
    public function getBundles(): array { return []; }
    public function getBundle(string $name): \Symfony\Component\DependencyInjection\Kernel\BundleInterface { throw new \LogicException(); }
    public function locateResource(string $name): string { return 'located:'.$name; }
    public function getEnvironment(): string { return 'test'; }
    public function isDebug(): bool { return false; }
    public function getContainer(): \Symfony\Component\DependencyInjection\ContainerInterface { throw new \LogicException(); }
    public function getStartTime(): float { return 0.0; }
    public function getProjectDir(): string { return '/'; }
    public function getCacheDir(): string { return '/'; }
    public function getBuildDir(): string { return '/'; }
    public function getShareDir(): ?string { return null; }
    public function getLogDir(): ?string { return null; }
};
$locator = new FileLocator($kernel);
foreach (['@AcmeBundle/config/x.yaml', '@', '@@x', "$root/config/prepend.yaml", "$root/config/nope.yaml", 'prepend.yaml', ''] as $name) {
    foreach ([true, false] as $first) {
        try {
            $result = $rel($locator->locate($name, "$root/config", $first));
        } catch (\Throwable $e) {
            $result = ['error' => $rel(sprintf('%s: %s', $e::class, $e->getMessage()))];
        }
        $out['locate'][] = ['name' => $rel($name), 'first' => $first, 'result' => $result];
    }
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
