<?php
// The order in which the authenticator factories add their services, on the
// pinned checkouts (lib/upstream_install.php, symfony/security-bundle;
// scripts/record.sh security-bundle-factory-order).
//
// Records per firewall key [configuration, the ids of the definitions that
// createAuthenticator() added to an empty container, in order].
//
// Output: crates/security-bundle/tests/data/factory_order.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/security-bundle');

use Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\FormLoginFactory;
use Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\JsonLoginFactory;
use Symfony\Bundle\SecurityBundle\DependencyInjection\Security\Factory\LoginLinkFactory;
use Symfony\Component\Config\Definition\Builder\ArrayNodeDefinition;
use Symfony\Component\DependencyInjection\ContainerBuilder;

$handlers = ['success_handler' => 'app.success', 'failure_handler' => 'app.failure'];
$cases = [
    [new FormLoginFactory(), []],
    [new JsonLoginFactory(), $handlers],
    [new LoginLinkFactory(), ['check_route' => 'check', 'signature_properties' => ['id']]],
];
$recorded = [];
foreach ($cases as [$factory, $config]) {
    $definition = new ArrayNodeDefinition($factory->getKey());
    $factory->addConfiguration($definition);
    $node = $definition->getNode();
    $container = new ContainerBuilder();
    $factory->createAuthenticator($container, 'main', $node->finalize($node->normalize($config)), 'users');
    $ids = array_diff(array_keys($container->getDefinitions()), ['service_container']);
    $recorded[$factory->getKey()] = [$config, array_values($ids)];
}
echo json_encode($recorded, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
