<?php
// What Symfony\Bridge\Doctrine\DependencyInjection\Security\UserProvider\EntityFactory
// gives, on the pinned checkouts (lib/upstream_install.php;
// scripts/record.sh doctrine-bridge-entity-factory).
//
// Records:
// - "key": getKey() of new EntityFactory('entity', 'doctrine.orm.security.user.provider');
// - "configs": for each case, the provider configuration processed by the
//   node addConfiguration() builds ($node->finalize($node->normalize($config))),
//   or the exception class and message;
// - "definition": the parent and arguments of the child definition that
//   create() registers for a processed configuration.
//
// Output: crates/doctrine-bridge/tests/data/entity_factory.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/doctrine-bridge', ['symfony/security-bundle', 'symfony/config', 'symfony/dependency-injection']);

use Symfony\Bridge\Doctrine\DependencyInjection\Security\UserProvider\EntityFactory;
use Symfony\Component\Config\Definition\Builder\ArrayNodeDefinition;
use Symfony\Component\DependencyInjection\ContainerBuilder;

$factory = new EntityFactory('entity', 'doctrine.orm.security.user.provider');

$cases = [
    'class_only' => ['class' => 'App\Entity\User'],
    'all_keys' => ['class' => 'App\Entity\User', 'property' => 'email', 'manager_name' => 'customer'],
    'missing_class' => ['property' => 'email'],
    'empty_class' => ['class' => ''],
    'null_class' => ['class' => null],
    'unknown_key' => ['class' => 'App\Entity\User', 'table' => 'users'],
];

$configs = [];
foreach ($cases as $name => $config) {
    $node = new ArrayNodeDefinition('entity');
    $factory->addConfiguration($node);
    $tree = $node->getNode();
    try {
        $configs[$name] = ['config' => $tree->finalize($tree->normalize($config))];
    } catch (\Throwable $e) {
        $configs[$name] = ['error' => [get_class($e), $e->getMessage()]];
    }
}

$container = new ContainerBuilder();
$factory->create($container, 'security.user.provider.concrete.users', $configs['all_keys']['config']);
$definition = $container->getDefinition('security.user.provider.concrete.users');

echo json_encode([
    'key' => $factory->getKey(),
    'configs' => $configs,
    'definition' => [
        'class' => get_class($definition),
        'parent' => $definition->getParent(),
        'arguments' => $definition->getArguments(),
    ],
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES)."\n";
