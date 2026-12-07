<?php
// symfony/console RegisterCommandArgumentLocatorsPass vectors
// (scripts/record.sh console-di-locators).
//
// Each case registers definitions on a fresh ContainerBuilder, runs the
// pass's process() and records either the exception or "definitions":
// each definition's id, class, factory, tags, arguments, errors and
// bindings (value and whether it was used).
// Values are encoded as ["ref", id, invalid behavior, typed class or null,
// name or null, attributes], ["closure", value], ["locator", values],
// ["definition", class, factory, arguments, method calls],
// ["object", class, properties], ["array", [[key, value], ...]] or
// scalars.
//
// Output: crates/console-dependency-injection/tests/data/argument_locators.json

namespace App {
    use Psr\Log\LoggerInterface;
    use Symfony\Component\Console\Input\InputInterface;
    use Symfony\Component\Console\Input\RawInputInterface;
    use Symfony\Component\Console\Output\OutputInterface;
    use Symfony\Component\DependencyInjection\Attribute\Autowire;
    use Symfony\Component\DependencyInjection\Attribute\AutowireCallable;
    use Symfony\Component\DependencyInjection\Attribute\Target;

    interface Mailer
    {
    }

    enum Suit
    {
        case Hearts;
    }

    class ServiceArguments
    {
        public function __invoke(LoggerInterface $logger): void
        {
        }
    }

    class AutowireServices
    {
        public function __invoke(
            #[Autowire(service: 'logger')]
            LoggerInterface $logger,
            #[Autowire(service: 'maybe')]
            ?Mailer $mailer = null,
            #[Autowire('@mailer')]
            $untyped = null,
        ) {
        }
    }

    class AutowireValues
    {
        public function __invoke(
            #[Autowire('%app.flag%')]
            bool $flag,
            #[Autowire(value: 'plain')]
            string $text,
            #[Autowire(['a' => 1, 'b' => '%app.name%'])]
            array $list,
            #[Autowire(param: 'app.name')]
            $name,
            #[Autowire('@@escaped')]
            string $escaped,
        ) {
        }
    }

    class AutowireCallables
    {
        public function __invoke(
            #[AutowireCallable(service: 'mailer', method: 'send')]
            \Closure $send,
        ) {
        }
    }

    class TargetCommand
    {
        public function __invoke(
            #[Target('request.logger')]
            LoggerInterface $logger,
            #[Target('simple')]
            LoggerInterface $other,
        ): void {
        }
    }

    class InputOutput
    {
        public function __invoke(InputInterface $input, OutputInterface $output, RawInputInterface $raw): void
        {
        }
    }

    class MultiMethod
    {
        public function cmd1(LoggerInterface $logger): void
        {
        }

        public function cmd2(Mailer $mailer): void
        {
        }

        public function cmd3(): void
        {
        }
    }

    class Kinds
    {
        public function __invoke(
            string $name,
            LoggerInterface|Mailer $union,
            Suit $suit,
            $untyped,
            ?LoggerInterface $nullable,
            Missing $missing,
            \Other\Missing $other,
            int $count = 1,
            ?LoggerInterface $optional = null,
            Mailer ...$mailers,
        ): void {
        }
    }

    class OnlyMissing
    {
        public function __invoke(Missing $missing): void
        {
        }
    }

    class Bound
    {
        public function __invoke(LoggerInterface $logger, Mailer $mailer, string $name, LoggerInterface $audit, ?Mailer $spare): void
        {
        }
    }

    class TargetBound
    {
        public function __invoke(
            #[Target('request.logger')]
            LoggerInterface $logger,
            #[Target('plain')]
            Mailer $mailer,
        ): void {
        }
    }
}

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
    require __DIR__.'/lib/di_autoload.php';

    use App\AutowireCallables;
    use App\AutowireServices;
    use App\AutowireValues;
    use App\Bound;
    use App\InputOutput;
    use App\Kinds;
    use App\MultiMethod;
    use App\OnlyMissing;
    use App\ServiceArguments;
    use App\TargetBound;
    use App\TargetCommand;
    use Symfony\Component\Console\DependencyInjection\RegisterCommandArgumentLocatorsPass;
    use Symfony\Component\DependencyInjection\Argument\ServiceClosureArgument;
    use Symfony\Component\DependencyInjection\Argument\ServiceLocatorArgument;
    use Symfony\Component\DependencyInjection\ChildDefinition;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\DependencyInjection\Definition;
    use Symfony\Component\DependencyInjection\Reference;
    use Symfony\Component\DependencyInjection\TypedReference;

    $value = static function (mixed $v) use (&$value): mixed {
        if ($v instanceof TypedReference) {
            return ['ref', (string) $v, $v->getInvalidBehavior(), $v->getType(), $v->getName(), $value($v->getAttributes())];
        }
        if ($v instanceof Reference) {
            return ['ref', (string) $v, $v->getInvalidBehavior(), null, null, ['array', []]];
        }
        if ($v instanceof ServiceClosureArgument) {
            return ['closure', $value($v->getValues()[0])];
        }
        if ($v instanceof ServiceLocatorArgument) {
            return ['locator', $value($v->getValues())];
        }
        if ($v instanceof Definition) {
            return ['definition', $v->getClass(), $value($v->getFactory()), $value($v->getArguments()), $value($v->getMethodCalls())];
        }
        if (\is_object($v)) {
            return ['object', $v::class, $value(get_object_vars($v))];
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

    $state = static function (ContainerBuilder $c) use ($value): array {
        $definitions = [];
        foreach ($c->getDefinitions() as $id => $d) {
            if ('service_container' === $id) {
                continue;
            }
            $bindings = [];
            foreach ($d->getBindings() as $key => $binding) {
                [$bound, , $used] = $binding->getValues();
                $bindings[] = [$key, $value($bound), $used];
            }
            $definitions[] = [
                'id' => $id,
                'class' => $d->getClass(),
                'factory' => $value($d->getFactory()),
                'tags' => $value($d->getTags()),
                'arguments' => $value($d->getArguments()),
                'errors' => $d->getErrors(),
                'bindings' => $bindings,
            ];
        }

        return ['definitions' => $definitions];
    };

    $cases = [];
    $add = static function (string $name, callable $setup) use (&$cases) {
        $cases[] = [$name, $setup];
    };
    // The resolver definition, then a command service of $class with the
    // given console.command and console.command.service_arguments tags.
    $command = static function (string $class, array $commandTags, array $argumentTags, bool $autowired = true, string $id = 'test.command') {
        return static function (ContainerBuilder $c) use ($class, $commandTags, $argumentTags, $autowired, $id) {
            $c->register('console.argument_resolver.service')->addArgument(null);
            $d = $c->register($id, $class)->setAutowired($autowired);
            foreach ($commandTags as $tag) {
                $d->addTag('console.command', $tag);
            }
            foreach ($argumentTags as $tag) {
                $d->addTag('console.command.service_arguments', $tag);
            }
        };
    };
    $cmd = [['command' => 'test:command']];

    $add('no_resolver', static function (ContainerBuilder $c) {
        $c->register('test.command', ServiceArguments::class)->addTag('console.command', ['command' => 'test:command'])->addTag('console.command.service_arguments');
    });
    $add('no_commands', static function (ContainerBuilder $c) {
        $c->register('console.argument_resolver.service')->addArgument(null);
    });
    $add('service_arguments', $command(ServiceArguments::class, $cmd, [[]]));
    $add('bare_tag_autowires', $command(ServiceArguments::class, $cmd, [[]], false));
    $add('not_autowired_manual_only', $command(Kinds::class, $cmd, [['argument' => 'nullable', 'id' => 'my.logger']], false));
    $add('manual_mapping', $command(ServiceArguments::class, $cmd, [['argument' => 'logger', 'id' => 'my.logger']], false));
    $add('manual_optional_nullable', $command(Kinds::class, $cmd, [['argument' => 'nullable', 'id' => '?my.logger'], ['argument' => 'name', 'id' => '?name.service'], ['argument' => 'optional', 'id' => '?opt']], false));
    $add('manual_empty_optional_id', $command(ServiceArguments::class, $cmd, [['argument' => 'logger', 'id' => '?']]));
    $add('missing_id', $command(ServiceArguments::class, $cmd, [['argument' => 'logger']]));
    $add('missing_argument', $command(ServiceArguments::class, $cmd, [['id' => 'my.logger']]));
    $add('empty_argument', $command(ServiceArguments::class, $cmd, [['argument' => '', 'id' => 'x', 'other' => 'é/']]));
    $add('autowire_services', $command(AutowireServices::class, $cmd, [[]], false));
    $add('autowire_values', static function (ContainerBuilder $c) use ($command, $cmd) {
        $c->setParameter('app.flag', true);
        $c->setParameter('app.name', 'Fabien');
        $command(AutowireValues::class, $cmd, [[]])($c);
    });
    $add('autowire_callable', $command(AutowireCallables::class, $cmd, [[]]));
    $add('target', $command(TargetCommand::class, $cmd, [[]]));
    $add('input_output', $command(InputOutput::class, $cmd, [[]]));
    $add('multiple_methods', $command(MultiMethod::class, [['command' => 'test:cmd1', 'method' => 'cmd1'], ['command' => 'test:cmd2', 'method' => 'cmd2'], ['command' => 'test:cmd3', 'method' => 'cmd3'], ['command' => 'test:nope', 'method' => 'nope'], ['method' => 'cmd1'], ['command' => '', 'method' => 'cmd2']], [[]]));
    $add('kinds', $command(Kinds::class, $cmd, [[]]));
    $add('only_missing', $command(OnlyMissing::class, $cmd, [[]]));
    $add('two_commands', static function (ContainerBuilder $c) use ($command, $cmd) {
        $command(ServiceArguments::class, $cmd, [[]])($c);
        $c->register('second', MultiMethod::class)->setAutowired(true)
            ->addTag('console.command', ['command' => 'a:cmd2', 'method' => 'cmd2'])
            ->addTag('console.command.service_arguments');
    });
    $add('bindings', static function (ContainerBuilder $c) use ($command, $cmd) {
        $command(Bound::class, $cmd, [[]])($c);
        $c->getDefinition('test.command')->setBindings([
            '$name' => 'bob',
            'App\\Mailer' => new Reference('mailer'),
            'Psr\\Log\\LoggerInterface $audit' => new Reference('audit.logger'),
            '$unused' => 'x',
            '?App\\Mailer $spare' => new Reference('spare'),
        ]);
    });
    $add('parent_bindings', static function (ContainerBuilder $c) {
        $c->register('console.argument_resolver.service')->addArgument(null);
        $c->register('parent.command', Bound::class)->setAbstract(true)->setBindings([
            '$logger' => new Reference('parent.logger'),
            '$name' => 'parent',
        ]);
        $c->setDefinition('test.command', (new ChildDefinition('parent.command'))
            ->setAutowired(true)
            ->setBindings(['$name' => 'child'])
            ->addTag('console.command', ['command' => 'test:command'])
            ->addTag('console.command.service_arguments'));
    });
    $add('target_bindings', static function (ContainerBuilder $c) use ($command, $cmd) {
        $command(TargetBound::class, $cmd, [[]])($c);
        $c->getDefinition('test.command')->setBindings([
            'Psr\\Log\\LoggerInterface $requestLogger' => new Reference('request.logger'),
            'App\\Mailer $mailer' => new Reference('mailer.by.name'),
        ]);
    });
    $add('class_parameter', static function (ContainerBuilder $c) use ($command, $cmd) {
        $c->setParameter('command.class', ServiceArguments::class);
        $command('%command.class%', $cmd, [[]])($c);
    });
    $add('child_class_from_parent', static function (ContainerBuilder $c) {
        $c->register('console.argument_resolver.service')->addArgument(null);
        $c->register('parent.command', ServiceArguments::class)->setAbstract(true);
        $c->setDefinition('test.command', (new ChildDefinition('parent.command'))
            ->setAutowired(true)
            ->addTag('console.command', ['command' => 'test:command'])
            ->addTag('console.command.service_arguments'));
    });
    $add('missing_class', $command('App\\Nope', $cmd, [[]]));
    $add('no_command_tag', $command(ServiceArguments::class, [], [[]]));

    $out = [];
    foreach ($cases as [$name, $setup]) {
        $c = new ContainerBuilder();
        $c->setResourceTracking(false);
        $setup($c);
        try {
            (new RegisterCommandArgumentLocatorsPass())->process($c);
            $out[] = ['name' => $name] + $state($c);
        } catch (\Throwable $e) {
            $out[] = ['name' => $name, 'error' => $e::class.': '.$e->getMessage()];
        }
    }

    echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
}
