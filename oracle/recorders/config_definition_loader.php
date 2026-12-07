<?php
// What Symfony Config's DefinitionFileLoader, DefinitionConfigurator and
// Definition\Configuration do, for
// crates/config/tests/data/definition_loader.json
// (scripts/record.sh config-definition-loader).
//
// - "supports": DefinitionFileLoader::supports($resource, $type) over a
//   corpus of resources and types;
// - "loads": each scenario writes its definition files under $root, then
//   loads one with a DefinitionFileLoader (a TreeBuilder named "test", a
//   FileLocator of $root). It records the classes the callable's
//   parameters were given, then the tree built (each node's path and
//   class, depth first), or the exception;
// - "configurations": a ConfigurableInterface subject whose configure()
//   imports definition files next to its class file, given to
//   Configuration with an alias; the tree its TreeBuilder builds.
//
// Errors are "Class: message"; $root is replaced by "{root}".

require '/demo/vendor/autoload.php';

use Symfony\Component\Config\Definition\ArrayNode;
use Symfony\Component\Config\Definition\Builder\TreeBuilder;
use Symfony\Component\Config\Definition\Configuration;
use Symfony\Component\Config\Definition\Loader\DefinitionFileLoader;
use Symfony\Component\Config\FileLocator;

@mkdir('/tmp/definition_loader');
$root = realpath('/tmp/definition_loader');

$rel = fn (string $s): string => str_replace($root, '{root}', $s);

function write_files(string $dir, array $files): void
{
    foreach ($files as $name => $code) {
        @mkdir(dirname("$dir/$name"), 0777, true);
        file_put_contents("$dir/$name", "<?php\n\nuse Symfony\\Component\\Config\\Definition\\Builder\\TreeBuilder;\nuse Symfony\\Component\\Config\\Definition\\Configurator\\DefinitionConfigurator;\nuse Symfony\\Component\\Config\\Definition\\Loader\\DefinitionFileLoader;\nuse Symfony\\Component\\Config\\Loader\\FileLoader;\n\n".$code."\n");
    }
}

function tree(\Symfony\Component\Config\Definition\NodeInterface $node): array
{
    $out = [[$node->getPath(), (new \ReflectionClass($node))->getShortName()]];
    if ($node instanceof ArrayNode) {
        foreach ($node->getChildren() as $child) {
            array_push($out, ...tree($child));
        }
    }

    return $out;
}

// Records the classes a callable was given.
function seen(mixed ...$arguments): void
{
    foreach ($arguments as $argument) {
        $GLOBALS['seen'][] = get_debug_type($argument);
    }
}

$out = ['supports' => [], 'loads' => [], 'configurations' => []];

$loader = new DefinitionFileLoader(new TreeBuilder('test'), new FileLocator());
foreach ([
    ['foo.php', null], ['foo.foo', null], ['with_wrong_ext.yml', 'php'], ['foo.PHP', null],
    ['foo.php', 'yaml'], ['foo.php', 'PHP'], ['foo', null], ['foo.php.dist', null], ['.php', null],
    ['dir.php/', null], ['dir/foo.php', null], ['foo.', null], ['', null], ['', 'php'],
    [123, null], [123, 'php'], [null, 'php'], [['foo.php'], null], [true, 'php'],
] as [$resource, $type]) {
    $out['supports'][] = [$resource, $type, $loader->supports($resource, $type)];
}

$children = "->children()->scalarNode('%s')->end()->end()";
// name => [files, resource to load, type]
$loads = [
    'tree_builder' => [['node.php' => 'return static function (TreeBuilder $treeBuilder) { seen($treeBuilder); $treeBuilder->getRootNode()'.sprintf($children, 'foo').'; };'], 'node.php', null],
    'configurator' => [['node.php' => 'return function (DefinitionConfigurator $definition) { seen($definition); $definition->rootNode()'.sprintf($children, 'bar').'; };'], 'node.php', null],
    'all_parameters' => [['node.php' => 'return function (DefinitionFileLoader $loader, FileLoader $fileLoader, TreeBuilder $treeBuilder, DefinitionConfigurator $definition, ?TreeBuilder $nullable) { seen($loader, $fileLoader, $treeBuilder, $definition, $nullable); };'], 'node.php', null],
    'no_parameters' => [['node.php' => 'return function () { seen(); };'], 'node.php', null],
    'invokable_object' => [['node.php' => 'return new class { public function __invoke(TreeBuilder $treeBuilder) { seen($treeBuilder); $treeBuilder->getRootNode()'.sprintf($children, 'baz').'; } };'], 'node.php', null],
    'untyped_parameter' => [['node.php' => 'return function ($treeBuilder) {};'], 'node.php', null],
    'union_parameter' => [['node.php' => 'return function (TreeBuilder|DefinitionConfigurator $both) {};'], 'node.php', null],
    'builtin_parameter' => [['node.php' => 'return function (string $name) {};'], 'node.php', null],
    'other_class_parameter' => [['node.php' => 'return function (\stdClass $object) {};'], 'node.php', null],
    'namespaced_class_parameter' => [['node.php' => 'return function (\Symfony\Component\Config\FileLocator $locator) {};'], 'node.php', null],
    'quote_in_match_case' => [['node.php' => 'return function (TreeBuilder $treeBuilder, int $count) { seen($treeBuilder); };'], 'node.php', null],
    'second_parameter_untyped' => [['node.php' => 'return function (TreeBuilder $treeBuilder, $other) { seen($treeBuilder); };'], 'node.php', null],
    'returns_array' => [['node.php' => "return ['foo' => true];"], 'node.php', null],
    'returns_nothing' => [['node.php' => '$a = 1;'], 'node.php', null],
    'returns_string_callable' => [['node.php' => "return 'strlen';"], 'node.php', null],
    'forced_type' => [['node.yml' => 'return function (TreeBuilder $treeBuilder) { $treeBuilder->getRootNode()'.sprintf($children, 'yml').'; };'], 'node.yml', 'php'],
    'absolute_path' => [['node.php' => 'return function (TreeBuilder $treeBuilder) { $treeBuilder->getRootNode()'.sprintf($children, 'abs').'; };'], '{root}/absolute_path/node.php', null],
    'missing_file' => [[], 'nope.php', null],
    'imports' => [[
        'main.php' => 'return function (DefinitionConfigurator $definition) { $definition->import(\'sub/part.php\'); $definition->rootNode()'.sprintf($children, 'a').'; };',
        'sub/part.php' => 'return function (DefinitionConfigurator $definition) { $definition->import(\'more.php\'); $definition->rootNode()'.sprintf($children, 'b').'; };',
        'sub/more.php' => 'return function (TreeBuilder $treeBuilder) { $treeBuilder->getRootNode()'.sprintf($children, 'c').'; };',
    ], 'main.php', null],
    'import_glob' => [[
        'main.php' => 'return function (DefinitionConfigurator $definition) { $definition->import(\'parts/*.php\'); };',
        'parts/one.php' => 'return function (TreeBuilder $treeBuilder) { $treeBuilder->getRootNode()'.sprintf($children, 'one').'; };',
        'parts/two.php' => 'return function (TreeBuilder $treeBuilder) { $treeBuilder->getRootNode()'.sprintf($children, 'two').'; };',
    ], 'main.php', null],
    'import_forced_type' => [[
        'main.php' => 'return function (DefinitionConfigurator $definition) { $definition->import(\'part.yml\', \'php\'); };',
        'part.yml' => 'return function (TreeBuilder $treeBuilder) { $treeBuilder->getRootNode()'.sprintf($children, 'yml').'; };',
    ], 'main.php', null],
    'import_missing' => [['main.php' => 'return function (DefinitionConfigurator $definition) { $definition->import(\'nope.php\'); };'], 'main.php', null],
    'import_missing_ignored' => [['main.php' => 'return function (DefinitionConfigurator $definition) { $definition->import(\'nope.php\', null, true); $definition->rootNode()'.sprintf($children, 'kept').'; };'], 'main.php', null],
    'import_unsupported' => [['main.php' => 'return function (DefinitionConfigurator $definition) { $definition->import(\'part.yml\'); };', 'part.yml' => ''], 'main.php', null],
    'import_circular' => [[
        'a.php' => 'return function (DefinitionConfigurator $definition) { $definition->import(\'b.php\'); };',
        'b.php' => 'return function (DefinitionConfigurator $definition) { $definition->import(\'a.php\'); };',
    ], 'a.php', null],
    'import_through_loader' => [[
        'main.php' => 'return function (DefinitionFileLoader $loader) { $loader->import(\'part.php\'); };',
        'part.php' => 'return function (TreeBuilder $treeBuilder) { $treeBuilder->getRootNode()'.sprintf($children, 'part').'; };',
    ], 'main.php', null],
    'path_separator' => [['node.php' => 'return function (DefinitionConfigurator $definition) { $definition->setPathSeparator(\'/\'); $definition->rootNode()->children()->arrayNode(\'x\')->children()->scalarNode(\'y\')->end()->end()->end()->end(); };'], 'node.php', null],
    'error_in_callable' => [['node.php' => 'return function (TreeBuilder $treeBuilder) { throw new \RuntimeException(\'from the file\'); };'], 'node.php', null],
];
foreach ($loads as $name => [$files, $resource, $type]) {
    $dir = "$root/$name";
    @mkdir($dir);
    write_files($dir, $files);
    $resource = str_replace('{root}', $root, $resource);
    $GLOBALS['seen'] = [];
    $record = ['name' => $name, 'files' => array_keys($files), 'resource' => $rel($resource), 'type' => $type];
    $treeBuilder = new TreeBuilder('test');
    $loader = new DefinitionFileLoader($treeBuilder, new FileLocator($dir));
    try {
        $record['returned'] = $loader->load($resource, $type);
        $record['seen'] = $GLOBALS['seen'];
        $record['tree'] = tree($treeBuilder->buildTree());
    } catch (\Throwable $e) {
        $record['seen'] = $GLOBALS['seen'];
        $record['error'] = $rel(sprintf('%s: %s', $e::class, $e->getMessage()));
    }
    $out['loads'][] = $record;
}

// name => [alias, files next to the subject's class file, the imports configure() makes]
$configurations = [
    'no_import' => ['my_bundle', [], []],
    'imports' => ['acme', [
        'config/definition.php' => 'return function (DefinitionConfigurator $definition) { $definition->rootNode()'.sprintf($children, 'imported').'; };',
    ], ['config/definition.php']],
    'imports_glob' => ['acme_glob', [
        'config/one.php' => 'return function (TreeBuilder $treeBuilder) { $treeBuilder->getRootNode()'.sprintf($children, 'one').'; };',
        'config/two.php' => 'return function (TreeBuilder $treeBuilder) { $treeBuilder->getRootNode()'.sprintf($children, 'two').'; };',
    ], ['config/*.php']],
    'import_missing' => ['acme_missing', [], ['config/nope.php']],
];
foreach ($configurations as $name => [$alias, $files, $imports]) {
    $dir = "$root/configuration_$name";
    @mkdir($dir);
    write_files($dir, $files);
    $class = 'Subject_'.$name;
    file_put_contents("$dir/$class.php", "<?php\n\nclass $class implements Symfony\\Component\\Config\\Definition\\ConfigurableInterface\n{\n    public function configure(Symfony\\Component\\Config\\Definition\\Configurator\\DefinitionConfigurator \$definition): void\n    {\n        \$definition->rootNode()->children()->scalarNode('own')->end()->end();\n        foreach (".var_export($imports, true)." as \$import) {\n            \$definition->import(\$import);\n        }\n    }\n}\n");
    require "$dir/$class.php";
    $record = ['name' => $name, 'alias' => $alias, 'files' => array_keys($files), 'imports' => $imports];
    try {
        $configuration = new Configuration(new $class(), null, $alias);
        $record['tree'] = tree($configuration->getConfigTreeBuilder()->buildTree());
    } catch (\Throwable $e) {
        $record['error'] = $rel(sprintf('%s: %s', $e::class, $e->getMessage()));
    }
    $out['configurations'][] = $record;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
