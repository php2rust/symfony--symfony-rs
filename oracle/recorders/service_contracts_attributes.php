<?php
// The objects of symfony/service-contracts' attribute classes
// (scripts/record.sh service-contracts-attributes): for each case, the
// constructor arguments (positional and named) and serialize() of the new
// object. The attribute objects given to SubscribedService are stdClass
// objects with a name, so that serialize() shows them.
//
// Output: crates/service-contracts/tests/data/attributes.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require __DIR__.'/lib/di_autoload.php';

use Symfony\Contracts\Service\Attribute\Required;
use Symfony\Contracts\Service\Attribute\SubscribedService;

$target = new \stdClass();
$target->name = 'githubApi';
$other = new \stdClass();
$other->name = 'other';

$cases = [
    'required_default' => [Required::class, []],
    'required_priority' => [Required::class, [5]],
    'required_named' => [Required::class, ['priority' => -3]],
    'subscribed_service_default' => [SubscribedService::class, []],
    'subscribed_service_key_type' => [SubscribedService::class, ['logger', 'Psr\Log\LoggerInterface']],
    'subscribed_service_nullable' => [SubscribedService::class, ['type' => 'Foo', 'nullable' => true]],
    'subscribed_service_one_attribute' => [SubscribedService::class, ['http_client', 'HttpClientInterface', false, $target]],
    'subscribed_service_attribute_list' => [SubscribedService::class, ['attributes' => [$target, $other]]],
];

$out = [];
foreach ($cases as $name => [$class, $arguments]) {
    $out[] = [
        'name' => $name,
        'class' => $class,
        'arguments' => serialize($arguments),
        'instance' => serialize(new $class(...$arguments)),
    ];
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
