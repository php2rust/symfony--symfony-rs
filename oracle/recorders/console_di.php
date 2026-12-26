<?php
// symfony/console DependencyInjection pass vectors
// (scripts/record.sh console-di).
//
// Each case registers definitions on a fresh ContainerBuilder, runs one
// pass's process() and records either the exception or:
// - "definitions": each definition's id, class, public flag, factory,
//   tags, arguments and method calls;
// - "aliases": each alias's id, target and public flag;
// - "parameters": the parameters the pass sets;
// - "log": the compiler log.
// Values are encoded as ["ref", id, invalid behavior, typed class or null,
// name or null], ["closure", value], ["iterator", values], ["locator",
// values], ["definition", class, factory, arguments, method calls],
// ["array", [[key, value], ...]] or scalars.
//
// Output: crates/console-dependency-injection/tests/data/di_passes.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require __DIR__.'/lib/di_autoload.php';

use Symfony\Component\Console\Attribute\AsCommand;
use Symfony\Component\Console\Command\Command;
use Symfony\Component\Console\Completion\Suggestion;
use Symfony\Component\Console\DependencyInjection\AddConsoleCommandPass;
use Symfony\Component\Console\DependencyInjection\ConsoleArgumentValueResolverPass;
use Symfony\Component\Console\DependencyInjection\RemoveEmptyCommandArgumentLocatorsPass;
use Symfony\Component\Console\Input\InputOption;
use Symfony\Component\DependencyInjection\Alias;
use Symfony\Component\DependencyInjection\Argument\IteratorArgument;
use Symfony\Component\DependencyInjection\Argument\ServiceClosureArgument;
use Symfony\Component\DependencyInjection\Argument\ServiceLocatorArgument;
use Symfony\Component\DependencyInjection\ChildDefinition;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Definition;
use Symfony\Component\DependencyInjection\Reference;
use Symfony\Component\DependencyInjection\TypedReference;

class MyCommand extends Command
{
}

#[AsCommand(name: 'default')]
class NamedCommand extends Command
{
}

#[AsCommand(name: '%cmd%|%cmdalias%', description: 'Creates a 80% discount', help: 'The %command.name% help content.')]
class EscapedDefaultsFromPhpCommand extends Command
{
}

#[AsCommand(name: '|cmdname|cmdalias', description: 'Just testing')]
class DescribedCommand extends Command
{
}

#[AsCommand(name: 'invokable', description: 'Just testing', help: 'The %command.name% help content.')]
class InvokableCommand
{
    public function __invoke(): void
    {
    }
}

#[AsCommand(name: 'with-usages', description: 'Just testing', usages: ['usage1'])]
class CommandWithUsages extends Command
{
}

#[AsCommand(name: 'invokable-usages', description: 'Just testing', help: 'The %command.name% help content.', usages: ['usage1', 'usage2'])]
class InvokableCommandWithUsages
{
    public function __invoke(): void
    {
    }
}

#[AsCommand(name: 'description-percentage-signs', description: 'Just testing %percentage-signs%')]
class DescriptionWithPercentageSignsCommand
{
    public function __invoke(): void
    {
    }
}

#[AsCommand(name: 'group', description: 'A group without code of its own', options: [
    new InputOption('context', 'c', InputOption::VALUE_REQUIRED, 'The context', 'default', ['a', new Suggestion('b', 'B')]),
    new InputOption('list', null, InputOption::VALUE_OPTIONAL | InputOption::VALUE_IS_ARRAY, '', ['x']),
    new InputOption('ansi', null, InputOption::VALUE_NEGATABLE | InputOption::HIDDEN, '', false),
    new InputOption('old', 'o|O', InputOption::VALUE_NONE | InputOption::DEPRECATED, 'Old'),
])]
class GroupedCommands
{
    #[AsCommand(name: 'one', aliases: ['1'], hidden: true)]
    public function one(): int
    {
        return 0;
    }

    #[AsCommand(name: 'sub:two', description: 'Sub two')]
    public function two(): int
    {
        return 0;
    }

    public function three(): int
    {
        return 0;
    }
}

#[AsCommand(name: 'hidden-group', hidden: true)]
class HiddenGroupCommands
{
    #[AsCommand(name: 'one')]
    public function one(): int
    {
        return 0;
    }

    #[AsCommand(name: 'two', hidden: true)]
    public function two(): int
    {
        return 0;
    }
}

#[AsCommand(name: 'both')]
class AttributeOnBothCommand
{
    #[AsCommand(name: 'both-invoke')]
    public function __invoke(): int
    {
        return 0;
    }
}

#[AsCommand(name: 'group')]
class RepeatedPrefixCommands
{
    #[AsCommand(name: 'group:one')]
    public function one(): int
    {
        return 0;
    }
}

#[AsCommand(name: 'app:cmd0')]
class MethodBasedTestCommand
{
    public function __invoke(): int
    {
        return 0;
    }

    #[AsCommand(name: 'cmd1')]
    public function cmd1(): int
    {
        return 0;
    }

    #[AsCommand(name: 'cmd2')]
    public function cmd2(): int
    {
        return 0;
    }
}

class MethodsWithoutAttributes
{
    public function run(): int
    {
        return 0;
    }

    private function hidden(): int
    {
        return 0;
    }

    public static function statik(): int
    {
        return 0;
    }
}

#[AsCommand(name: 'invoke-attr')]
class InvokeOnly
{
    public function __invoke(): int
    {
        return 0;
    }
}

class InvokeAttributeOnly
{
    #[AsCommand(name: 'on-invoke', description: 'From __invoke', usages: ['u1'])]
    public function __invoke(): int
    {
        return 0;
    }
}

$value = static function (mixed $v) use (&$value): mixed {
    if ($v instanceof TypedReference) {
        return ['ref', (string) $v, $v->getInvalidBehavior(), $v->getType(), $v->getName()];
    }
    if ($v instanceof Reference) {
        return ['ref', (string) $v, $v->getInvalidBehavior(), null, null];
    }
    if ($v instanceof ServiceClosureArgument) {
        return ['closure', $value($v->getValues()[0])];
    }
    if ($v instanceof ServiceLocatorArgument) {
        return ['locator', $value($v->getValues())];
    }
    if ($v instanceof IteratorArgument) {
        return ['iterator', $value($v->getValues())];
    }
    if ($v instanceof Definition) {
        return ['definition', $v->getClass(), $value($v->getFactory()), $value($v->getArguments()), $value($v->getMethodCalls())];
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

$state = static function (ContainerBuilder $c, array $parameters) use ($value): array {
    $definitions = [];
    foreach ($c->getDefinitions() as $id => $d) {
        if ('service_container' === $id) {
            continue;
        }
        $definitions[] = [
            'id' => $id,
            'class' => $d->getClass(),
            'public' => $d->isPublic(),
            'factory' => $value($d->getFactory()),
            'tags' => $value($d->getTags()),
            'arguments' => $value($d->getArguments()),
            'calls' => $value($d->getMethodCalls()),
        ];
    }
    $aliases = [];
    foreach ($c->getAliases() as $id => $a) {
        $aliases[] = [$id, (string) $a, $a->isPublic()];
    }
    $params = [];
    foreach ($parameters as $name) {
        $params[$name] = $c->hasParameter($name) ? $value($c->getParameter($name)) : 'unset';
    }

    return ['definitions' => $definitions, 'aliases' => $aliases, 'parameters' => $params, 'log' => $c->getCompiler()->getLog()];
};

// [name, setup(ContainerBuilder), pass, parameters to record]
$command = static fn (string $class, array ...$tags) => static function (ContainerBuilder $c) use ($class, $tags) {
    $d = $c->register($class, $class);
    foreach ($tags as $tag) {
        $d->addTag('console.command', $tag);
    }
};
$cases = [];
$add = static function (string $name, callable $setup, object $pass, array $parameters = []) use (&$cases) {
    $cases[] = [$name, $setup, $pass, $parameters];
};
$acp = static fn () => new AddConsoleCommandPass();
$ids = ['console.command.ids'];

$add('public_parameter_class', static function (ContainerBuilder $c) {
    $c->setParameter('my-command.class', MyCommand::class);
    $c->register('my-command', '%my-command.class%')->setPublic(true)->addTag('console.command');
}, $acp(), $ids);
$add('private_parameter_class', static function (ContainerBuilder $c) {
    $c->setParameter('my-command.class', MyCommand::class);
    $c->register('my-command', '%my-command.class%')->addTag('console.command');
}, $acp(), $ids);
$add('container_private_tag', static function (ContainerBuilder $c) {
    $c->register('my-command', MyCommand::class)->setPublic(true)->addTag('console.command')->addTag('container.private', ['package' => 'p', 'version' => '1']);
}, $acp(), $ids);
$add('lazy_commands', static function (ContainerBuilder $c) {
    $c->register('my-command', MyCommand::class)
        ->addTag('console.command', ['command' => 'my:command'])
        ->addTag('console.command', ['command' => 'my:alias']);
}, $acp(), $ids);
$add('default_name', $command(NamedCommand::class, []), $acp(), $ids);
$add('tag_name_over_default', $command(NamedCommand::class, ['command' => 'new-name']), $acp(), $ids);
$add('default_description', $command(DescribedCommand::class, []), $acp(), $ids);
$add('escapes_defaults', $command(EscapedDefaultsFromPhpCommand::class, []), $acp(), $ids);
$add('abstract_not_checked', static function (ContainerBuilder $c) {
    $c->register('my-command', MyCommand::class)->setAbstract(true)->addTag('console.command');
}, $acp(), $ids);
$add('missing_class', static function (ContainerBuilder $c) {
    $c->register('my-command', 'Missing\\Command')->addTag('console.command');
}, $acp(), $ids);
$add('not_a_command', static function (ContainerBuilder $c) {
    $c->register('my-command', 'SplObjectStorage')->addTag('console.command');
}, $acp(), $ids);
$add('private_same_command', static function (ContainerBuilder $c) {
    $c->register('my-command1', MyCommand::class)->addTag('console.command');
    $c->register('my-command2', MyCommand::class)->addTag('console.command');
}, $acp(), $ids);
$add('multi_command_same_class', $command(MethodBasedTestCommand::class, [], ['method' => 'cmd1'], ['method' => 'cmd2']), $acp(), $ids);
$add('prefixes_method_commands', $command(GroupedCommands::class, [], ['method' => 'one'], ['method' => 'two'], ['method' => 'three', 'command' => 'tagged|t']), $acp(), $ids);
$add('hidden_group', $command(HiddenGroupCommands::class, [], ['method' => 'one'], ['method' => 'two']), $acp(), $ids);
$add('attribute_on_both', $command(AttributeOnBothCommand::class, [], ['method' => '__invoke']), $acp(), $ids);
$add('repeated_prefix', $command(RepeatedPrefixCommands::class, [], ['method' => 'one']), $acp(), $ids);
$add('child_with_class', static function (ContainerBuilder $c) {
    $c->register('my-parent-command')->setAbstract(true);
    $c->setDefinition('my-child-command', (new ChildDefinition('my-parent-command'))->setClass(MyCommand::class)->setPublic(true)->addTag('console.command'));
}, $acp(), $ids);
$add('invokable', static function (ContainerBuilder $c) {
    $c->register('invokable_command', InvokableCommand::class)->addTag('console.command', [
        'command' => 'invokable',
        'description' => 'The command description',
        'usages' => ['usage1', 'usage2'],
        'help' => 'The %command.name% command help content.',
    ]);
}, $acp(), $ids);
$add('invokable_attribute_usages', static function (ContainerBuilder $c) {
    $c->register('invokable_command', InvokableCommandWithUsages::class)
        ->addTag('console.command', ['command' => 'invokable-usages', 'description' => 'Just testing']);
}, $acp(), $ids);
$add('subclass_usages_once', static function (ContainerBuilder $c) {
    $c->register('command_with_usages', CommandWithUsages::class)
        ->addTag('console.command', ['command' => 'with-usages', 'description' => 'Just testing']);
}, $acp(), $ids);
$add('description_percent', $command(DescriptionWithPercentageSignsCommand::class, []), $acp(), $ids);
$add('method_on_subclass', $command(MyCommand::class, ['method' => 'run', 'command' => 'x']), $acp(), $ids);
$add('missing_method', $command(MethodsWithoutAttributes::class, ['method' => 'nope', 'command' => 'x']), $acp(), $ids);
$add('missing_invoke', $command(MethodsWithoutAttributes::class, ['command' => 'x']), $acp(), $ids);
$add('private_method', $command(MethodsWithoutAttributes::class, ['method' => 'hidden', 'command' => 'x']), $acp(), $ids);
$add('static_method', $command(MethodsWithoutAttributes::class, ['method' => 'statik', 'command' => 'x']), $acp(), $ids);
$add('method_without_name', $command(MethodsWithoutAttributes::class, ['method' => 'run']), $acp(), $ids);
$add('method_with_tag_name', $command(MethodsWithoutAttributes::class, ['method' => 'run', 'command' => 'run|r', 'description' => '50%', 'help' => 'h%', 'usages' => ['a', 'b']]), $acp(), $ids);
$add('invoke_only', $command(InvokeOnly::class, []), $acp(), $ids);
$add('invoke_attribute_only', $command(InvokeAttributeOnly::class, []), $acp(), $ids);
$add('later_tags', $command(MyCommand::class, ['command' => 'a'], ['command' => 'b', 'description' => 'from b', 'help' => 'help b'], ['description' => 'from c', 'usages' => ['u']], ['command' => 'c']), $acp(), $ids);
$add('hidden_tag_name', $command(MyCommand::class, ['command' => '|hidden|h']), $acp(), $ids);
$add('empty_tag_name', $command(NamedCommand::class, ['command' => '']), $acp(), $ids);
$add('two_services', static function (ContainerBuilder $c) {
    $c->register('b', NamedCommand::class)->addTag('console.command');
    $c->register('a', DescribedCommand::class)->addTag('console.command');
    $c->register('m', MyCommand::class)->setPublic(true)->addTag('console.command');
}, $acp(), $ids);
$add('no_commands', static function (ContainerBuilder $c) {
}, $acp(), $ids);

$resolvers = static function (bool $debug, bool $stopwatch, array $services, array $targeted = []) {
    return static function (ContainerBuilder $c) use ($debug, $stopwatch, $services, $targeted) {
        $c->setParameter('kernel.debug', $debug);
        if ($stopwatch) {
            $c->register('debug.stopwatch', 'Symfony\\Component\\Stopwatch\\Stopwatch');
        }
        $c->register('console.argument_resolver', 'Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolver')->setArguments([[], null]);
        foreach ($services as $id => $tag) {
            $c->register($id)->addTag('console.argument_value_resolver', $tag);
        }
        foreach ($targeted as $id => $tag) {
            $c->getDefinition($id)->addTag('console.targeted_value_resolver', $tag);
        }
    };
};
$prioritized = ['n3' => [], 'n1' => ['priority' => 200], 'n2' => ['priority' => 100]];
$add('resolvers_no_definition', static function (ContainerBuilder $c) {
    $c->register('n1')->addTag('console.argument_value_resolver');
}, new ConsoleArgumentValueResolverPass());
$add('resolvers_by_priority', $resolvers(false, false, $prioritized), new ConsoleArgumentValueResolverPass());
$add('resolvers_debug_without_stopwatch', $resolvers(true, false, $prioritized), new ConsoleArgumentValueResolverPass());
$add('resolvers_debug_with_stopwatch', $resolvers(true, true, $prioritized), new ConsoleArgumentValueResolverPass());
$add('resolvers_named_and_targeted', $resolvers(true, true, ['a' => ['name' => 'alpha'], 'b' => [], 't' => ['name' => 'tee', 'priority' => 5]], ['t' => ['name' => 'tee']]), new ConsoleArgumentValueResolverPass());
$add('resolvers_targeted_only', static function (ContainerBuilder $c) {
    $c->setParameter('kernel.debug', false);
    $c->register('console.argument_resolver')->setArguments([[]]);
    $c->register('x')->addTag('console.targeted_value_resolver', ['name' => 'ex']);
    $c->register('y')->addTag('console.targeted_value_resolver');
}, new ConsoleArgumentValueResolverPass());

$locators = static function (bool $factory, array $commands) {
    return static function (ContainerBuilder $c) use ($factory, $commands) {
        $map = [];
        foreach ($commands as $name => $services) {
            $id = 'locator.'.$name;
            $c->register($id, 'Symfony\\Component\\DependencyInjection\\ServiceLocator')->setArguments([$services]);
            if ($factory) {
                $c->register($id.'.wrapper', 'Symfony\\Component\\DependencyInjection\\ServiceLocator')->setFactory([new Reference($id), 'getInstance']);
                $id .= '.wrapper';
            }
            $map[$name] = new ServiceClosureArgument(new Reference($id));
        }
        $c->register('command_locator', 'Symfony\\Component\\DependencyInjection\\ServiceLocator')->setArguments([$map]);
        $id = 'command_locator';
        if ($factory) {
            $c->register('command_locator.wrapper', 'Symfony\\Component\\DependencyInjection\\ServiceLocator')->setFactory([new Reference($id), 'getInstance']);
            $id = 'command_locator.wrapper';
        }
        $c->register('console.argument_resolver.service', 'stdClass')->setArguments([new Reference($id)]);
    };
};
$add('remove_no_resolver', static function (ContainerBuilder $c) {
}, new RemoveEmptyCommandArgumentLocatorsPass());
$add('remove_null_argument', static function (ContainerBuilder $c) {
    $c->register('console.argument_resolver.service')->addArgument(null);
}, new RemoveEmptyCommandArgumentLocatorsPass());
$add('remove_empty', $locators(false, ['empty:command' => [], 'non-empty:command' => ['service' => new Reference('some.service')]]), new RemoveEmptyCommandArgumentLocatorsPass());
$add('remove_with_factory', $locators(true, ['empty:command' => [], 'kept' => ['logger' => new Reference('logger')]]), new RemoveEmptyCommandArgumentLocatorsPass());

$out = [];
foreach ($cases as [$name, $setup, $pass, $parameters]) {
    $c = new ContainerBuilder();
    $c->setResourceTracking(false);
    $setup($c);
    try {
        $pass->process($c);
        $out[] = ['name' => $name] + $state($c, $parameters);
    } catch (\Throwable $e) {
        $out[] = ['name' => $name, 'error' => $e::class.': '.$e->getMessage()];
    }
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
