<?php
// http-kernel's Bundle, AbstractBundle, BundleAdapter, ConfigurableExtension
// and the deprecated Extension and MergeExtensionConfigurationPass
// (scripts/record.sh http-kernel-bundle).
//
// - "bundles": bundle classes declared in $root/src/<Dir>/<Class>.php, with
//   or without an extension class in <Dir>/DependencyInjection/: getName(),
//   getNamespace(), getPath(), and the class and alias of
//   getContainerExtension() (asked twice: "same"), or the exception;
// - "adapters": BundleAdapter over DependencyInjection\Kernel bundles;
// - "configurable": ConfigurableExtension::load() of configs, with and
//   without a Configuration class next to the extension: the merged
//   config loadInternal() is given, or the exception;
// - "deprecations": what loading Extension.php and
//   MergeExtensionConfigurationPass.php, and calling registerCommands(),
//   trigger;
// - "merge": http-kernel's MergeExtensionConfigurationPass, as
//   MergeExtensionConfigurationPassTest::testAutoloadMainExtension.
//
// Errors are "Class: message"; $root is written "{root}".
//
// Output: crates/http-kernel/tests/data/bundle.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/di_autoload.php';

use Symfony\Component\DependencyInjection\ContainerBuilder;

$deprecations = [];
set_error_handler(function (int $type, string $message) use (&$deprecations): bool {
    if (E_USER_DEPRECATED === $type) {
        $deprecations[] = $message;

        return true;
    }

    return false;
});

@mkdir('/tmp/http_kernel_bundle');
$root = realpath('/tmp/http_kernel_bundle');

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

function write_class(string $file, string $namespace, string $uses, string $declaration, string $body): void
{
    @mkdir(dirname($file), 0777, true);
    file_put_contents($file, "<?php\n\n".('' !== $namespace ? "namespace $namespace;\n\n" : '').$uses."\n$declaration\n{\n$body\n}\n");
    require $file;
}

$out = ['bundles' => [], 'adapters' => [], 'configurable' => [], 'deprecations' => [], 'merge' => []];

// [namespace, class, dir, base (Bundle|AbstractBundle), constructor, extension: null|[class, body, implements]]
$bundles = [
    // BundleTest::testGetContainerExtension
    ['Acme\\Present', 'ExtensionPresentBundle', 'Present', 'Bundle', '', ['ExtensionPresentExtension', '', true]],
    // BundleTest::testBundleNameIsGuessedFromClass
    ['Acme\\Guessed', 'GuessedNameBundle', 'Guessed', 'Bundle', '', null],
    // BundleTest::testBundleNameCanBeExplicitlyProvided
    ['Acme\\Named', 'NamedBundle', 'Named', 'Bundle', '$this->name = \'ExplicitlyNamedBundle\';', ['ExplicitlyNamedExtension', '', true]],
    ['Acme\\Plain', 'Plain', 'Plain', 'Bundle', '', ['PlainExtension', '', true]],
    ['Acme\\Twice', 'BundleBundle', 'Twice', 'Bundle', '', ['BundleExtension', '', true]],
    ['Acme\\Wrong', 'WrongAliasBundle', 'Wrong', 'Bundle', '', ['WrongAliasExtension', "    public function getAlias(): string\n    {\n        return 'other';\n    }\n", true]],
    ['Acme\\Mixed', 'HTMLPurifierBundle', 'Mixed', 'Bundle', '', ['HTMLPurifierExtension', '', true]],
    // ExtensionNotValidBundle: the extension class is no ExtensionInterface.
    ['Acme\\NotValid', 'ExtensionNotValidBundle', 'NotValid', 'Bundle', '', ['ExtensionNotValidExtension', "    public function getAlias()\n    {\n        return 'extension_not_valid';\n    }\n", false]],
    ['Acme\\Pathed', 'PathedBundle', 'Pathed', 'Bundle', '$this->path = \'/custom/path\';', null],
    ['', 'GlobalBundle', 'Global', 'Bundle', '', null],
    ['Acme\\Deep\\Er', 'DeepBundle', 'Deep/Er', 'Bundle', '', null],
    // MergeExtensionConfigurationPassTest::testFooBundle's AcmeFooBundle
    ['Acme\\AcmeFooBundle', 'AcmeFooBundle', 'AcmeFooBundle', 'AbstractBundle', '', null],
    ['Acme\\AbstractNamed', 'OtherBundle', 'AbstractNamed', 'AbstractBundle', '$this->name = \'CustomNameBundle\';', null],
    ['Acme\\AbstractAliased', 'AliasedBundle', 'AbstractAliased', 'AbstractBundle', '$this->extensionAlias = \'my_alias\';', null],
];
foreach ($bundles as [$namespace, $class, $dir, $base, $constructor, $extension]) {
    $file = "$root/src/$dir/$class.php";
    if (null !== $extension) {
        [$extensionClass, $body, $implements] = $extension;
        write_class(
            "$root/src/$dir/DependencyInjection/$extensionClass.php",
            ('' !== $namespace ? "$namespace\\" : '').'DependencyInjection',
            $implements ? "use Symfony\\Component\\DependencyInjection\\ContainerBuilder;\nuse Symfony\\Component\\DependencyInjection\\Extension\\Extension;\n" : '',
            "class $extensionClass".($implements ? ' extends Extension' : ''),
            ($implements ? "    public function load(array \$configs, ContainerBuilder \$container): void\n    {\n    }\n" : '').$body,
        );
    }
    write_class($file, $namespace, "use Symfony\\Component\\HttpKernel\\Bundle\\$base;\n", "class $class extends $base", "    public function __construct()\n    {\n        $constructor\n    }\n");
    $fqcn = ('' !== $namespace ? "$namespace\\" : '').$class;
    $bundle = new $fqcn();
    $record = ['class' => $fqcn, 'base' => $base, 'file' => $rel($file), 'name' => $bundle->getName(), 'namespace' => $bundle->getNamespace(), 'path' => $rel($bundle->getPath())];
    if (null !== $extension) {
        $record['extension_class'] = ('' !== $namespace ? "$namespace\\" : '').'DependencyInjection\\'.$extension[0];
    }
    try {
        $extension = $bundle->getContainerExtension();
        $record['extension'] = null === $extension ? null : [$extension::class, $extension->getAlias()];
        $record['same'] = $extension === $bundle->getContainerExtension();
    } catch (\Throwable $e) {
        $record['error'] = $rel(sprintf('%s: %s', $e::class, $e->getMessage()));
        // Not cached: asked again, it throws again.
        try {
            $bundle->getContainerExtension();
            $record['again'] = null;
        } catch (\Throwable $e) {
            $record['again'] = $rel(sprintf('%s: %s', $e::class, $e->getMessage()));
        }
    }
    $out['bundles'][] = $record;
}

// BundleAdapter over DependencyInjection\Kernel\AbstractBundle subclasses.
foreach ([['Acme\\Adapted', 'AdaptedBundle', 'Adapted'], ['', 'GlobalAdaptedBundle', 'GlobalAdapted']] as [$namespace, $class, $dir]) {
    $file = "$root/src/$dir/$class.php";
    write_class($file, $namespace, "use Symfony\\Component\\DependencyInjection\\Kernel\\AbstractBundle;\n", "class $class extends AbstractBundle", '');
    $fqcn = ('' !== $namespace ? "$namespace\\" : '').$class;
    $inner = new $fqcn();
    $adapter = new Symfony\Component\HttpKernel\Bundle\BundleAdapter($inner);
    $extension = $adapter->getContainerExtension();
    $out['adapters'][] = [
        'class' => $fqcn,
        'file' => $rel($file),
        'name' => $adapter->getName(),
        'namespace' => $adapter->getNamespace(),
        'path' => $rel($adapter->getPath()),
        'extension' => [$extension::class, $extension->getAlias()],
        'same' => $extension === $inner->getContainerExtension(),
        'inner' => $adapter->getInnerBundle() === $inner,
    ];
}

// ConfigurableExtension: with a Configuration class next to it, and without.
write_class("$root/src/Configured/Configuration.php", 'Acme\\Configured', "use Symfony\\Component\\Config\\Definition\\Builder\\TreeBuilder;\nuse Symfony\\Component\\Config\\Definition\\ConfigurationInterface;\n", 'class Configuration implements ConfigurationInterface', <<<'PHP'
        public function getConfigTreeBuilder(): TreeBuilder
        {
            $treeBuilder = new TreeBuilder('configured');
            $treeBuilder->getRootNode()->children()->scalarNode('foo')->defaultValue('bar')->end()->arrayNode('list')->scalarPrototype()->end()->end()->end();

            return $treeBuilder;
        }
    PHP);
$body = <<<'PHP'
        public array $merged = [];

        protected function loadInternal(array $mergedConfig, ContainerBuilder $container): void
        {
            $this->merged[] = $mergedConfig;
            $container->setParameter($this->getAlias().'.merged', $mergedConfig);
        }
    PHP;
$uses = "use Symfony\\Component\\DependencyInjection\\ContainerBuilder;\nuse Symfony\\Component\\HttpKernel\\DependencyInjection\\ConfigurableExtension;\n";
write_class("$root/src/Configured/ConfiguredExtension.php", 'Acme\\Configured', $uses, 'class ConfiguredExtension extends ConfigurableExtension', $body);
write_class("$root/src/Unconfigured/UnconfiguredExtension.php", 'Acme\\Unconfigured', $uses, 'class UnconfiguredExtension extends ConfigurableExtension', $body);

$scenarios = [
    'defaults' => ['Acme\\Configured\\ConfiguredExtension', []],
    'merged' => ['Acme\\Configured\\ConfiguredExtension', [['foo' => 'one', 'list' => ['a']], ['list' => ['b', 'c']]]],
    'unknown' => ['Acme\\Configured\\ConfiguredExtension', [['nope' => 1]]],
    'invalid' => ['Acme\\Configured\\ConfiguredExtension', [['list' => 'x']]],
    'no_configuration' => ['Acme\\Unconfigured\\UnconfiguredExtension', [['foo' => 'one']]],
];
foreach ($scenarios as $name => [$class, $configs]) {
    $record = ['name' => $name, 'class' => $class, 'configs' => $rel($configs)];
    $extension = new $class();
    $container = new ContainerBuilder();
    try {
        $extension->load($configs, $container);
        $record['merged'] = $rel($extension->merged);
        $record['processed'] = $rel($extension->getProcessedConfigs());
        $record['alias'] = $extension->getAlias();
    } catch (\Throwable $e) {
        $message = $e->getMessage();
        // PHP names the calling file and line: cut there.
        if (false !== $pos = strpos($message, ', called in ')) {
            $message = substr($message, 0, $pos);
        }
        $record['error'] = $rel(sprintf('%s: %s', $e::class, $message));
    }
    $out['configurable'][] = $record;
}

// The deprecated classes: their deprecation is triggered when the file is
// loaded, once.
foreach (['Symfony\\Component\\HttpKernel\\DependencyInjection\\Extension', 'Symfony\\Component\\HttpKernel\\DependencyInjection\\MergeExtensionConfigurationPass'] as $class) {
    $deprecations = [];
    class_exists($class);
    $first = $deprecations;
    $deprecations = [];
    class_exists($class);
    $out['deprecations'][] = ['class' => $class, 'first' => $first, 'again' => $deprecations];
}
$deprecations = [];
(new Acme\Guessed\GuessedNameBundle())->registerCommands(new Symfony\Component\Console\Application());
$out['deprecations'][] = ['class' => 'registerCommands', 'first' => $deprecations, 'again' => []];

// MergeExtensionConfigurationPassTest::testAutoloadMainExtension
write_class("$root/src/Merge/LoadedExtension.php", 'Acme\\Merge', "use Symfony\\Component\\DependencyInjection\\ContainerBuilder;\nuse Symfony\\Component\\DependencyInjection\\Extension\\Extension;\n", 'class LoadedExtension extends Extension', "    public function load(array \$configs, ContainerBuilder \$container): void\n    {\n        \$container->register('loaded.foo');\n    }\n");
write_class("$root/src/Merge/NotLoadedExtension.php", 'Acme\\Merge', "use Symfony\\Component\\DependencyInjection\\ContainerBuilder;\nuse Symfony\\Component\\DependencyInjection\\Extension\\Extension;\n", 'class NotLoadedExtension extends Extension', "    public function load(array \$configs, ContainerBuilder \$container): void\n    {\n        \$container->register('not_loaded.bar');\n    }\n");
foreach (['both' => ['loaded', 'not_loaded'], 'none' => [], 'unknown' => ['loaded', 'nope']] as $name => $aliases) {
    $container = new ContainerBuilder();
    $container->registerExtension(new Acme\Merge\LoadedExtension());
    $container->registerExtension(new Acme\Merge\NotLoadedExtension());
    $container->loadFromExtension('loaded', []);
    $record = ['name' => $name, 'extensions' => $aliases];
    try {
        (new Symfony\Component\HttpKernel\DependencyInjection\MergeExtensionConfigurationPass($aliases))->process($container);
        $ids = array_keys($container->getDefinitions());
        sort($ids);
        $record['definitions'] = $ids;
    } catch (\Throwable $e) {
        $record['error'] = sprintf('%s: %s', $e::class, $e->getMessage());
    }
    $out['merge'][] = $record;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
