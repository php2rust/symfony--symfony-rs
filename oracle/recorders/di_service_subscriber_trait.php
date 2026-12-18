<?php
// ServiceSubscriberTrait::getSubscribedServices() (scripts/record.sh
// di-service-subscriber-trait), the trait upstream deprecates for
// ServiceMethodsSubscriberTrait: the services of a parent and a child
// class, a method with an attribute list, a property with
// #[SubscribedService] (which this trait does not read), and the
// LogicException messages of a static method and of a method without a
// return type. The deprecation is in "deprecations".
//
// Output: crates/dependency-injection/tests/data/service_subscriber_trait.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
$deprecations = [];
set_error_handler(static function (int $type, string $message) use (&$deprecations): bool {
    $deprecations[] = $message;

    return true;
}, E_USER_DEPRECATED);
require __DIR__.'/lib/di_autoload.php';

use Symfony\Component\DependencyInjection\Attribute\Target;
use Symfony\Contracts\Service\Attribute\SubscribedService;
use Symfony\Contracts\Service\ServiceSubscriberInterface;
use Symfony\Contracts\Service\ServiceSubscriberTrait;

class TraitParent implements ServiceSubscriberInterface
{
    use ServiceSubscriberTrait;

    #[SubscribedService]
    public function first(): \stdClass
    {
    }

    public function notSubscribed(): \stdClass
    {
    }
}

class TraitChild extends TraitParent
{
    use ServiceSubscriberTrait;

    #[SubscribedService(nullable: true)]
    public ?\stdClass $property = null;

    #[SubscribedService]
    public function optional(): ?\DateTimeInterface
    {
    }

    #[SubscribedService('custom_key', 'Some\Type')]
    public function named(): \stdClass
    {
    }

    #[SubscribedService(attributes: new Target('githubApi'))]
    public function withAttribute(): \stdClass
    {
    }

    #[SubscribedService]
    public function union(): \stdClass|\DateTimeInterface|null
    {
    }
}

class StaticMethodSubscriber implements ServiceSubscriberInterface
{
    use ServiceSubscriberTrait;

    #[SubscribedService]
    public static function method(): \stdClass
    {
    }
}

class NoReturnTypeSubscriber implements ServiceSubscriberInterface
{
    use ServiceSubscriberTrait;

    #[SubscribedService]
    public function method()
    {
    }
}

$out = [
    'parent' => serialize(TraitParent::getSubscribedServices()),
    'child' => serialize(TraitChild::getSubscribedServices()),
];
foreach (['static_method' => StaticMethodSubscriber::class, 'no_return_type' => NoReturnTypeSubscriber::class] as $name => $class) {
    try {
        $class::getSubscribedServices();
        $out[$name] = null;
    } catch (\LogicException $e) {
        $out[$name] = $e->getMessage();
    }
}
$out['deprecations'] = $deprecations;

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
