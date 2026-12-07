<?php
// Symfony\Component\Console\ConsoleBundle vectors
// (scripts/record.sh console-bundle).
//
// For kernel.debug true and false: a ContainerBuilder after
// `$bundle->build($container)` and `$bundle->getContainerExtension()
// ->load([], $container)`, recorded as
// - "passes": the compiler passes of each type, by class, in order (with
//   AddEventAliasesPass's constructor arguments);
// - "definitions": each definition's class, public / synthetic /
//   abstract flags, tags and arguments (references as ["ref", id,
//   invalid behavior], abstract arguments as ["abstract", text],
//   parameters as ["param", name]);
// - "aliases": each alias's target and public flag;
// - "instanceof": each autoconfigured interface's tags and method calls;
// - "attributes": the attribute classes with an autoconfigurator.
// Then "autoconfigured": the tags autoconfiguration gives a Command
// subclass, a value resolver, #[AsCommand] classes and methods and
// #[AsTargetedValueResolver] classes.
//
// Output: crates/console-dependency-injection/tests/data/console_bundle.json

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
    require __DIR__.'/lib/di_autoload.php';
}

namespace App {
    use Symfony\Component\Console\ArgumentResolver\ValueResolver\ValueResolverInterface;
    use Symfony\Component\Console\Attribute\AsCommand;
    use Symfony\Component\Console\Attribute\AsTargetedValueResolver;
    use Symfony\Component\Console\Command\Command;
    use Symfony\Component\Console\Input\InputInterface;

    class PlainCommand extends Command
    {
    }

    #[AsCommand(name: 'app:described', description: 'Describes', help: 'Helps')]
    class DescribedCommand extends Command
    {
    }

    #[AsCommand(name: 'app:invokable')]
    class InvokableCommand
    {
        public function __invoke(): int
        {
            return 0;
        }
    }

    class MethodCommands
    {
        #[AsCommand(name: 'app:one', description: 'One')]
        public function one(): int
        {
            return 0;
        }

        #[AsCommand(name: 'app:two')]
        public function two(): int
        {
            return 0;
        }
    }

    class Resolver implements ValueResolverInterface
    {
        public function resolve(string $argumentName, InputInterface $input, \Symfony\Component\Console\Attribute\Reflection\ReflectionMember $member): iterable
        {
            return [];
        }
    }

    #[AsTargetedValueResolver('named')]
    class NamedTargetedResolver
    {
    }

    #[AsTargetedValueResolver]
    class TargetedResolver
    {
    }
}

namespace {
    use Symfony\Component\Console\ConsoleBundle;
    use Symfony\Component\DependencyInjection\Argument\AbstractArgument;
    use Symfony\Component\DependencyInjection\Compiler\AttributeAutoconfigurationPass;
    use Symfony\Component\DependencyInjection\Compiler\ResolveInstanceofConditionalsPass;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\DependencyInjection\Loader\Configurator\ParamConfigurator;
    use Symfony\Component\DependencyInjection\ParameterBag\ParameterBag;
    use Symfony\Component\DependencyInjection\Reference;
    use Symfony\Component\EventDispatcher\DependencyInjection\AddEventAliasesPass;

    $value = static function (mixed $v) use (&$value): mixed {
        if ($v instanceof Reference) {
            return ['ref', (string) $v, $v->getInvalidBehavior()];
        }
        if ($v instanceof AbstractArgument) {
            return ['abstract', $v->getText()];
        }
        if (\is_array($v)) {
            $out = [];
            foreach ($v as $k => $x) {
                $out[] = [$k, $value($x)];
            }

            return ['array', $out];
        }

        return $v;
    };
    $parameters = static fn (bool $debug) => new ParameterBag([
        'kernel.debug' => $debug,
        'kernel.environment' => 'test',
        'kernel.project_dir' => '/app',
    ]);
    $eventAliases = static function (AddEventAliasesPass $pass): array {
        $r = new \ReflectionObject($pass);
        $out = [];
        foreach (['eventAliases', 'hotPathEvents', 'noPreloadEvents'] as $name) {
            $out[$name] = $r->getProperty($name)->getValue($pass);
        }

        return $out;
    };

    $out = [];
    foreach ([true, false] as $debug) {
        $c = new ContainerBuilder($parameters($debug));
        $bundle = new ConsoleBundle();
        $bundle->build($c);
        $bundle->getContainerExtension()->load([], $c);

        $config = $c->getCompilerPassConfig();
        $passes = [];
        foreach ([
            'beforeOptimization' => $config->getBeforeOptimizationPasses(),
            'optimization' => $config->getOptimizationPasses(),
            'beforeRemoving' => $config->getBeforeRemovingPasses(),
            'removing' => $config->getRemovingPasses(),
            'afterRemoving' => $config->getAfterRemovingPasses(),
        ] as $type => $list) {
            $passes[$type] = array_map(static fn ($p) => $p instanceof AddEventAliasesPass ? [$p::class, $eventAliases($p)] : $p::class, $list);
        }

        $definitions = [];
        foreach ($c->getDefinitions() as $id => $d) {
            $definitions[] = [
                'id' => $id,
                'class' => $d->getClass(),
                'public' => $d->isPublic(),
                'synthetic' => $d->isSynthetic(),
                'abstract' => $d->isAbstract(),
                'tags' => $value($d->getTags()),
                'arguments' => $value($d->getArguments()),
            ];
        }
        $aliases = [];
        foreach ($c->getAliases() as $id => $a) {
            $aliases[] = [$id, (string) $a, $a->isPublic()];
        }
        $instanceof = [];
        foreach ($c->getAutoconfiguredInstanceof() as $interface => $d) {
            $instanceof[] = [$interface, $value($d->getTags()), $value($d->getMethodCalls())];
        }

        $out['debug_'.var_export($debug, true)] = [
            'passes' => $passes,
            'definitions' => $definitions,
            'aliases' => $aliases,
            'instanceof' => $instanceof,
            'attributes' => array_keys($c->getAttributeAutoconfigurators()),
        ];
    }

    $autoconfigured = [];
    foreach ([
        App\PlainCommand::class,
        App\DescribedCommand::class,
        App\InvokableCommand::class,
        App\MethodCommands::class,
        App\Resolver::class,
        App\NamedTargetedResolver::class,
        App\TargetedResolver::class,
    ] as $class) {
        $c = new ContainerBuilder($parameters(true));
        (new ConsoleBundle())->getContainerExtension()->load([], $c);
        $c->register('foo', $class)->setAutoconfigured(true);
        try {
            (new AttributeAutoconfigurationPass())->process($c);
            (new ResolveInstanceofConditionalsPass())->process($c);
            $autoconfigured[] = ['class' => $class, 'tags' => $value($c->getDefinition('foo')->getTags())];
        } catch (\Throwable $e) {
            $autoconfigured[] = ['class' => $class, 'error' => $e::class.': '.$e->getMessage()];
        }
    }
    $out['autoconfigured'] = $autoconfigured;

    echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
}
