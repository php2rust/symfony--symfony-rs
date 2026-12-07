<?php
// AbstractExtension vectors (scripts/record.sh di-abstract-extension):
// what symfony/dependency-injection's AbstractExtension does with the
// extensions of AbstractExtensionTest and a few more, in containers with
// and without a "kernel.environment".
//
// The extension classes are written to $root/Extension/<Class>.php and
// upstream's Tests/Fixtures/config is copied to $root/Fixtures/config, so
// the imports "../Fixtures/config/..." resolve as in the upstream test.
//
// For each scenario: the processed configuration (Configuration with the
// alias, Processor::process() of no configs), or what prepend() / load()
// left: the extension configs of "third", the parameters, the service
// ids with their classes, the resources (as strings); or the exception
// as "Class: message". $root is written "{root}".
//
// Output: crates/dependency-injection/tests/data/abstract_extension.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require __DIR__.'/lib/di_autoload.php';

use Symfony\Component\Config\Definition\Configuration;
use Symfony\Component\Config\Definition\Processor;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\ParameterBag\ParameterBag;

function copy_tree(string $from, string $to): void
{
    @mkdir($to, 0777, true);
    foreach (scandir($from) as $name) {
        if ('.' === $name || '..' === $name) {
            continue;
        }
        is_dir("$from/$name") ? copy_tree("$from/$name", "$to/$name") : copy("$from/$name", "$to/$name");
    }
}

@mkdir('/tmp/abstract_extension');
$root = realpath('/tmp/abstract_extension');
copy_tree('/work/upstream/symfony/dependency-injection/Tests/Fixtures/config', "$root/Fixtures/config");
@mkdir("$root/Extension");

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

// class => body (methods of a class extending AbstractExtension)
$classes = [
    // AbstractExtensionTest::testConfiguration
    'ConfigurationExtension' => <<<'PHP'
        public function configure(DefinitionConfigurator $definition): void
        {
            $definition->import('../Fixtures/config/definition/foo.php');
            $definition->import('../Fixtures/config/definition/multiple/*.php');
            $definition->rootNode()->children()->scalarNode('ping')->defaultValue('inline')->end()->end();
        }
        PHP,
    // AbstractExtensionTest::testPrependExtensionConfig
    'PrependExtension' => <<<'PHP'
        public function configure(DefinitionConfigurator $definition): void
        {
            $definition->rootNode()->children()->scalarNode('foo')->end()->end();
        }

        public function prependExtension(ContainerConfigurator $container, ContainerBuilder $builder): void
        {
            $container->extension('third', ['foo' => 'pong'], true);
            $container->import('../Fixtures/config/packages/ping.yaml');
        }

        public function loadExtension(array $config, ContainerConfigurator $container, ContainerBuilder $builder): void
        {
            $container->parameters()->set('foo_param', $config['foo']);
        }

        public function getAlias(): string
        {
            return 'third';
        }
        PHP,
    // AbstractExtensionTest::processPrependExtension()'s $thirdExtension
    'ThirdExtension' => <<<'PHP'
        public function configure(DefinitionConfigurator $definition): void
        {
            $definition->import('../Fixtures/config/definition/foo.php');
        }

        public function getAlias(): string
        {
            return 'third';
        }
        PHP,
    // AbstractExtensionTest::testLoadExtension
    'LoadExtension' => <<<'PHP'
        public function configure(DefinitionConfigurator $definition): void
        {
            $definition->import('../Fixtures/config/definition/foo.php');
        }

        public function loadExtension(array $config, ContainerConfigurator $container, ContainerBuilder $builder): void
        {
            $container->parameters()->set('foo_param', $config);
            $container->services()->set('foo_service', \stdClass::class);
            $container->import('../Fixtures/config/services.php');
        }

        public function getAlias(): string
        {
            return 'micro';
        }
        PHP,
    // No overrides: the alias by naming convention, an empty tree.
    'AcmeDemoExtension' => '',
    'NotNamed' => '',
    // prependExtension() importing a file that does not exist.
    'MissingImportExtension' => <<<'PHP'
        public function prependExtension(ContainerConfigurator $container, ContainerBuilder $builder): void
        {
            $container->import('../Fixtures/config/packages/nope.yaml');
        }
        PHP,
    // loadExtension() reading the builder it is given.
    'BuilderExtension' => <<<'PHP'
        public function configure(DefinitionConfigurator $definition): void
        {
            $definition->rootNode()->children()->scalarNode('foo')->defaultValue('one')->end()->end();
        }

        public function loadExtension(array $config, ContainerConfigurator $container, ContainerBuilder $builder): void
        {
            $container->parameters()->set('env_seen', $container->env());
            $container->parameters()->set('has_kernel_env', $builder->hasParameter('kernel.environment'));
            $builder->setParameter('from_builder', $config['foo']);
        }
        PHP,
];
foreach ($classes as $class => $body) {
    file_put_contents("$root/Extension/$class.php", "<?php\n\nuse Symfony\\Component\\Config\\Definition\\Configurator\\DefinitionConfigurator;\nuse Symfony\\Component\\DependencyInjection\\ContainerBuilder;\nuse Symfony\\Component\\DependencyInjection\\Extension\\AbstractExtension;\nuse Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ContainerConfigurator;\n\nclass $class extends AbstractExtension\n{\n$body\n}\n");
    require "$root/Extension/$class.php";
}

function container(?string $env): ContainerBuilder
{
    return new ContainerBuilder(new ParameterBag(null === $env ? [] : ['kernel.environment' => $env]));
}

function state(ContainerBuilder $container, callable $rel): array
{
    $parameters = $container->getParameterBag()->all();
    ksort($parameters);
    $services = [];
    foreach ($container->getDefinitions() as $id => $definition) {
        $services[] = [$id, $definition->getClass()];
    }
    sort($services);
    $resources = array_map(fn ($r) => $rel((string) $r), $container->getResources());

    return [
        'third' => $rel($container->getExtensionConfig('third')),
        'parameters' => $rel($parameters),
        'services' => $services,
        'resources' => $resources,
    ];
}

// name => [what, class, env, configs]
$scenarios = [
    'configuration' => ['configuration', 'ConfigurationExtension', null, []],
    'configuration_acme' => ['configuration', 'AcmeDemoExtension', null, []],
    'prepend_test' => ['prepend', 'PrependExtension', 'test', []],
    'prepend_prod' => ['prepend', 'PrependExtension', 'prod', []],
    'prepend_no_env' => ['prepend', 'PrependExtension', null, []],
    'load_prepended' => ['load', 'PrependExtension', 'test', [['foo' => 'a'], ['foo' => 'c1'], ['foo' => 'c2'], ['foo' => 'b'], ['foo' => 'ping'], ['foo' => 'zaa'], ['foo' => 'pong'], ['foo' => 'bar']]],
    'load_test' => ['load', 'LoadExtension', 'test', [['foo' => 'bar']]],
    'load_no_env' => ['load', 'LoadExtension', null, [['foo' => 'bar']]],
    'load_merged' => ['load', 'LoadExtension', 'test', [['foo' => 'bar'], ['foo' => 'baz']]],
    'load_defaults' => ['load', 'LoadExtension', 'test', []],
    'load_unknown_key' => ['load', 'LoadExtension', 'test', [['nope' => 1]]],
    'load_builder' => ['load', 'BuilderExtension', 'dev', [[]]],
    'load_builder_no_env' => ['load', 'BuilderExtension', null, [['foo' => 'two']]],
    'load_acme' => ['load', 'AcmeDemoExtension', 'test', [[]]],
    'load_not_named' => ['load', 'NotNamed', 'test', [[]]],
    'prepend_missing_import' => ['prepend', 'MissingImportExtension', 'test', []],
    'alias_acme' => ['alias', 'AcmeDemoExtension', null, []],
    'alias_not_named' => ['alias', 'NotNamed', null, []],
];

$out = [];
foreach ($scenarios as $name => [$what, $class, $env, $configs]) {
    $record = ['name' => $name, 'what' => $what, 'class' => $class, 'env' => $env, 'configs' => $rel($configs)];
    try {
        $extension = new $class();
        if ('configuration' === $what) {
            $configuration = new Configuration($extension, null, 'micro');
            $record['config'] = $rel((new Processor())->process($configuration->getConfigTreeBuilder()->buildTree(), []));
        } elseif ('alias' === $what) {
            $record['alias'] = $extension->getAlias();
            $record['configuration_class'] = get_class($extension->getConfiguration([], container(null)));
        } elseif ('prepend' === $what) {
            $container = container($env);
            $third = new ThirdExtension();
            $container->registerExtension($third);
            $container->loadFromExtension('third', ['foo' => 'bar']);
            $extension->prepend($container);
            $record += state($container, $rel);
        } else {
            $container = container($env);
            $extension->load($configs, $container);
            $record += state($container, $rel);
            $record['processed'] = $rel($extension->getProcessedConfigs());
        }
    } catch (\Throwable $e) {
        $record['error'] = $rel(sprintf('%s: %s', $e::class, $e->getMessage()));
    }
    $out[] = $record;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
