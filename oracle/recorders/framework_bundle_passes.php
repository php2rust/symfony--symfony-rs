<?php
// Symfony\Bundle\FrameworkBundle\DependencyInjection compiler pass vectors
// (scripts/record.sh framework-bundle-passes).
//
// Each case builds a ContainerBuilder, runs one or more of FrameworkBundle's
// own compiler passes (or compiles the container), and records:
// - "definitions": each definition's class, public / shared flags,
//   arguments, tags, method calls, configurator and factory (references
//   as ["ref", id, invalid behavior], inline definitions as ["def", class,
//   factory], service closures as ["closure", value], arrays as ["array", [[key, value], ...]]);
// - "aliases": each alias's target;
// - "parameters": the parameters the case names;
// - "log": the compiler log;
// - "deprecations": the deprecations triggered;
// or "error": the exception's class and message.
//
// Output: crates/framework-bundle/tests/data/passes.json

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL);
    require __DIR__.'/lib/di_autoload.php';
}

namespace App {
    use Symfony\Bundle\FrameworkBundle\DataCollector\AbstractDataCollector;
    use Symfony\Bundle\FrameworkBundle\DataCollector\TemplateAwareDataCollectorInterface;
    use Symfony\Component\HttpFoundation\Request;
    use Symfony\Component\HttpFoundation\Response;

    class TemplateAwareCollector implements TemplateAwareDataCollectorInterface
    {
        public function collect(Request $request, Response $response, ?\Throwable $exception = null): void
        {
        }

        public function getName(): string
        {
            return static::class;
        }

        public function reset(): void
        {
        }

        public static function getTemplate(): string
        {
            return 'aware.html.twig';
        }
    }

    class AbstractCollector extends AbstractDataCollector
    {
        public function collect(Request $request, Response $response, ?\Throwable $exception = null): void
        {
        }

        public static function getTemplate(): string
        {
            return 'abstract.html.twig';
        }
    }

    class PlainCollector
    {
    }

    class WriterWithFormats
    {
        public function getFormats(): array
        {
            return [];
        }
    }

    class WriterWithoutFormats
    {
    }

    abstract class BagTranslator implements \Symfony\Contracts\Translation\TranslatorInterface, \Symfony\Component\Translation\TranslatorBagInterface
    {
    }

    abstract class PlainTranslator implements \Symfony\Contracts\Translation\TranslatorInterface
    {
    }
}

namespace {
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\AddDebugLogProcessorPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\AssetsContextPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\DeprecateJsonStreamerValueTransformerTagPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\ErrorLoggerCompilerPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\ProfilerPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\RemoveUnusedSessionMarshallingHandlerPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TestServiceContainerRealRefPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TestServiceContainerWeakRefPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TranslationLintCommandPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TranslationUpdateCommandPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\UnusedTagsPass;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\VirtualRequestStackPass;
    use Symfony\Bundle\FrameworkBundle\Test\TestContainer;
    use Symfony\Component\DependencyInjection\Argument\ServiceClosureArgument;
    use Symfony\Component\DependencyInjection\Compiler\PassConfig;
    use Symfony\Component\DependencyInjection\Compiler\ResolveInstanceofConditionalsPass;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\DependencyInjection\ContainerInterface;
    use Symfony\Component\DependencyInjection\Definition;
    use Symfony\Component\DependencyInjection\Reference;
    use Symfony\Component\DependencyInjection\ServiceLocator;
    use Symfony\Component\HttpKernel\DataCollector\DataCollectorInterface;

    $deprecations = [];
    set_error_handler(static function (int $type, string $message) use (&$deprecations): bool {
        if (\E_USER_DEPRECATED === $type) {
            $deprecations[] = $message;

            return true;
        }

        return false;
    });

    $value = static function (mixed $v) use (&$value): mixed {
        if ($v instanceof Reference) {
            return ['ref', (string) $v, $v->getInvalidBehavior()];
        }
        if ($v instanceof Definition) {
            return ['def', $v->getClass(), $value($v->getFactory())];
        }
        if ($v instanceof ServiceClosureArgument) {
            return ['closure', $value($v->getValues()[0])];
        }
        if (\is_array($v)) {
            $out = [];
            foreach ($v as $k => $x) {
                $out[] = [$k, $value($x)];
            }

            return ['array', $out];
        }
        if (\is_object($v)) {
            return ['object', $v::class];
        }

        return $v;
    };

    $dump = static function (ContainerBuilder $c, array $parameters) use ($value): array {
        $definitions = [];
        foreach ($c->getDefinitions() as $id => $d) {
            if ('service_container' === $id) {
                continue;
            }
            $definitions[] = [
                'id' => $id,
                'class' => $d->getClass(),
                'public' => $d->isPublic(),
                'shared' => $d->isShared(),
                'arguments' => $value($d->getArguments()),
                'tags' => $value($d->getTags()),
                'calls' => $value($d->getMethodCalls()),
                'configurator' => $value($d->getConfigurator()),
                'factory' => $value($d->getFactory()),
            ];
        }
        $aliases = [];
        foreach ($c->getAliases() as $id => $a) {
            $aliases[] = [$id, (string) $a];
        }
        $values = [];
        foreach ($parameters as $name) {
            $values[$name] = $c->hasParameter($name) ? $value($c->getParameter($name)) : ['missing'];
        }

        return [
            'definitions' => $definitions,
            'aliases' => $aliases,
            'parameters' => $values,
            'log' => $c->getCompiler()->getLog(),
        ];
    };

    $cases = [];
    $case = static function (string $name, callable $build, array $parameters = []) use (&$cases, &$deprecations, $dump): void {
        $deprecations = [];
        $c = new ContainerBuilder();
        try {
            $build($c);
            $out = $dump($c, $parameters);
        } catch (\Throwable $e) {
            $out = ['error' => $e::class.': '.$e->getMessage()];
        }
        $out['deprecations'] = $deprecations;
        $cases[] = ['name' => $name] + $out;
    };

    // UnusedTagsPass
    $case('unused_tags_typo', static function (ContainerBuilder $c) {
        $c->register('foo')->addTag('kenrel.event_subscriber');
        $c->register('bar')->addTag('kenrel.event_subscriber');
        (new UnusedTagsPass())->process($c);
    });
    $case('unused_tags_mixed', static function (ContainerBuilder $c) {
        $c->register('a')->addTag('kernel.event_listener')->addTag('my.custom_tag')->addTag('cache')->addTag('twig.extensions');
        $c->register('b')->addTag('my.custom_tags')->addTag('x');
        $c->register('c')->addTag('console.command')->addTag('workflows')->addTag('');
        $c->findTaggedServiceIds('my.custom_tag');
        (new UnusedTagsPass())->process($c);
    });

    // ProfilerPass
    $case('profiler_no_profiler', static function (ContainerBuilder $c) {
        $c->register('collector')->addTag('data_collector', ['template' => 'foo']);
        (new ProfilerPass())->process($c);
    }, ['data_collector.templates']);
    $case('profiler_template_without_id', static function (ContainerBuilder $c) {
        $c->register('profiler', 'ProfilerClass');
        $c->register('my_collector_service')->addTag('data_collector', ['template' => 'foo']);
        (new ProfilerPass())->process($c);
    });
    $case('profiler_priorities', static function (ContainerBuilder $c) {
        $c->register('profiler', 'ProfilerClass');
        $c->register('first', App\PlainCollector::class)->addTag('data_collector');
        $c->register('high', App\PlainCollector::class)->addTag('data_collector', ['priority' => 10, 'template' => 'high.twig', 'id' => 'h']);
        $c->register('second', App\PlainCollector::class)->addTag('data_collector', ['priority' => 0]);
        $c->register('low', App\PlainCollector::class)->addTag('data_collector', ['priority' => -5, 'template' => 'low.twig', 'id' => 'l']);
        $c->register('twice', App\PlainCollector::class)->addTag('data_collector', ['priority' => 3])->addTag('data_collector', ['priority' => 100]);
        $c->register('aware', App\TemplateAwareCollector::class)->addTag('data_collector');
        $c->register('abstract', App\AbstractCollector::class)->addTag('data_collector', ['id' => 'abs', 'priority' => 10]);
        $c->register('aware_with_template', App\TemplateAwareCollector::class)->addTag('data_collector', ['template' => 'own.twig']);
        (new ProfilerPass())->process($c);
    }, ['data_collector.templates']);
    $case('profiler_autoconfigured', static function (ContainerBuilder $c) {
        $c->register('profiler', 'ProfilerClass');
        $c->registerForAutoconfiguration(DataCollectorInterface::class)->addTag('data_collector');
        $c->register('mydatacollector', App\AbstractCollector::class)->setAutoconfigured(true);
        (new ResolveInstanceofConditionalsPass())->process($c);
        (new ProfilerPass())->process($c);
    }, ['data_collector.templates']);

    // TestServiceContainerWeakRefPass / TestServiceContainerRealRefPass
    $case('test_service_container_upstream', static function (ContainerBuilder $c) {
        $c->register('test.private_services_locator', ServiceLocator::class)->setPublic(true)->addArgument(0, []);
        $c->addCompilerPass(new TestServiceContainerWeakRefPass(), PassConfig::TYPE_BEFORE_REMOVING, -32);
        $c->addCompilerPass(new TestServiceContainerRealRefPass(), PassConfig::TYPE_AFTER_REMOVING);
        $c->register('test.public_service', 'stdClass')->setPublic(true)
            ->addArgument(new Reference('test.private_used_shared_service'))
            ->addArgument(new Reference('test.private_used_non_shared_service'))
            ->addArgument(new Reference('test.soon_private_service'));
        $c->register('test.soon_private_service', 'stdClass')->setPublic(true)->addTag('container.private', ['package' => 'foo/bar', 'version' => '1.42']);
        $c->register('test.soon_private_service_decorated', 'stdClass')->setPublic(true)->addTag('container.private', ['package' => 'foo/bar', 'version' => '1.42']);
        $c->register('test.soon_private_service_decorator', 'stdClass')->setDecoratedService('test.soon_private_service_decorated')->setArguments(['test.soon_private_service_decorator.inner']);
        $c->register('test.private_used_shared_service', 'stdClass');
        $c->register('test.private_unused_shared_service', 'stdClass');
        $c->register('test.private_used_non_shared_service', 'stdClass')->setShared(false);
        $c->register('test.private_unused_non_shared_service', 'stdClass')->setShared(false);
        $c->register('kernel', 'stdClass');
        $c->register('test.service_container', TestContainer::class)->setPublic(true)
            ->addArgument(new Reference('kernel'))->addArgument('id')->addArgument([]);
        $c->compile();
    });
    $case('test_service_container_aliases', static function (ContainerBuilder $c) {
        $c->register('test.private_services_locator', ServiceLocator::class)->setPublic(true)->addArgument(0, []);
        $c->addCompilerPass(new TestServiceContainerWeakRefPass(), PassConfig::TYPE_BEFORE_REMOVING, -32);
        $c->addCompilerPass(new TestServiceContainerRealRefPass(), PassConfig::TYPE_AFTER_REMOVING);
        $c->register('app.public', 'stdClass')->setPublic(true)
            ->addArgument(new Reference('app.private_alias'))
            ->addArgument(new Reference('app.chain'))
            ->addArgument(new Reference('.hidden'));
        $c->register('app.target', 'stdClass');
        $c->register('.hidden', 'stdClass');
        $c->register('app.abstract', 'stdClass')->setAbstract(true);
        $c->setAlias('app.private_alias', 'app.target');
        $c->setAlias('app.chain', 'app.private_alias');
        $c->setAlias('app.public_alias', 'app.target')->setPublic(true);
        $c->register('test.service_container', TestContainer::class)->setPublic(true)
            ->addArgument(new Reference('app.public'))->addArgument('id')->addArgument([]);
        $c->compile();
    });
    $case('test_service_container_no_locator', static function (ContainerBuilder $c) {
        $c->register('a', 'stdClass');
        (new TestServiceContainerWeakRefPass())->process($c);
        (new TestServiceContainerRealRefPass())->process($c);
    });
    $case('test_service_container_weak_only', static function (ContainerBuilder $c) {
        $c->register('test.private_services_locator', ServiceLocator::class)->setPublic(true)->addArgument(0, []);
        $c->register('private', 'stdClass');
        $c->register('public', 'stdClass')->setPublic(true);
        $c->register('.dot', 'stdClass');
        $c->register('errored', 'stdClass')->addError('broken');
        $c->register('marked', 'stdClass')->setPublic(true)->addTag('container.private');
        $c->register('decorating', 'stdClass')->addTag('container.decorator', ['id' => 'x', 'inner' => 'x.inner']);
        $c->setAlias('alias', 'private');
        $c->setAlias('alias_to_missing', 'nothing');
        (new TestServiceContainerWeakRefPass())->process($c);
    });

    // AssetsContextPass
    $case('assets_no_context', static function (ContainerBuilder $c) {
        (new AssetsContextPass())->process($c);
    }, ['asset.request_context.base_path', 'asset.request_context.secure']);
    $case('assets_no_router', static function (ContainerBuilder $c) {
        $c->register('assets.context')->setArguments([null, null, null]);
        $c->setParameter('asset.request_context.base_path', null);
        $c->setParameter('asset.request_context.secure', null);
        (new AssetsContextPass())->process($c);
    }, ['asset.request_context.base_path', 'asset.request_context.secure']);
    $case('assets_no_router_set', static function (ContainerBuilder $c) {
        $c->register('assets.context')->setArguments([null, null, null]);
        $c->setParameter('asset.request_context.base_path', '/base');
        $c->setParameter('asset.request_context.secure', true);
        (new AssetsContextPass())->process($c);
    }, ['asset.request_context.base_path', 'asset.request_context.secure']);
    $case('assets_router', static function (ContainerBuilder $c) {
        $c->register('assets.context')->setArguments([new Reference('request_stack'), '%asset.request_context.base_path%', '%asset.request_context.secure%']);
        $c->register('router.request_context');
        $c->setParameter('asset.request_context.base_path', null);
        $c->setParameter('asset.request_context.secure', null);
        (new AssetsContextPass())->process($c);
    }, ['asset.request_context.base_path', 'asset.request_context.secure']);
    $case('assets_router_set', static function (ContainerBuilder $c) {
        $c->register('assets.context')->setArguments([new Reference('request_stack'), '%asset.request_context.base_path%', '%asset.request_context.secure%']);
        $c->register('router.request_context');
        $c->setParameter('asset.request_context.base_path', '');
        $c->setParameter('asset.request_context.secure', false);
        (new AssetsContextPass())->process($c);
    }, ['asset.request_context.base_path', 'asset.request_context.secure']);
    $case('assets_no_router_missing_parameter', static function (ContainerBuilder $c) {
        $c->register('assets.context')->setArguments([null, null, null]);
        (new AssetsContextPass())->process($c);
    });

    // ErrorLoggerCompilerPass
    foreach ([
        'error_logger_monolog' => [true, true, new Reference('logger', ContainerInterface::NULL_ON_INVALID_REFERENCE)],
        'error_logger_disabled' => [true, true, null],
        'error_logger_no_php_channel' => [false, true, new Reference('logger')],
        'error_logger_no_monolog' => [false, false, new Reference('logger')],
    ] as $name => [$php, $deprecation, $logger]) {
        $case($name, static function (ContainerBuilder $c) use ($php, $deprecation, $logger) {
            if ($php) {
                $c->register('monolog.logger.php');
            }
            if ($deprecation) {
                $c->register('monolog.logger.deprecation');
            }
            $c->register('debug.error_handler_configurator', 'ErrorHandlerConfigurator')->setArguments([$logger, null, null, true, true, null]);
            (new ErrorLoggerCompilerPass())->process($c);
        });
    }
    $case('error_logger_no_configurator', static function (ContainerBuilder $c) {
        $c->register('monolog.logger.php');
        (new ErrorLoggerCompilerPass())->process($c);
    });

    // AddDebugLogProcessorPass
    foreach ([
        'debug_log_processor_all' => ['profiler', 'monolog.logger_prototype', 'debug.log_processor'],
        'debug_log_processor_no_profiler' => ['monolog.logger_prototype', 'debug.log_processor'],
        'debug_log_processor_no_prototype' => ['profiler', 'debug.log_processor'],
        'debug_log_processor_no_processor' => ['profiler', 'monolog.logger_prototype'],
    ] as $name => $ids) {
        $case($name, static function (ContainerBuilder $c) use ($ids) {
            foreach ($ids as $id) {
                $c->register($id);
            }
            (new AddDebugLogProcessorPass())->process($c);
        });
    }

    // VirtualRequestStackPass
    $case('virtual_request_stack', static function (ContainerBuilder $c) {
        $c->register('debug.event_dispatcher')->setArguments([null, null, null, null]);
        $c->register('debug.log_processor')->setArguments([null]);
        (new VirtualRequestStackPass())->process($c);
    });
    $case('virtual_request_stack_present', static function (ContainerBuilder $c) {
        $c->register('.virtual_request_stack');
        $c->register('debug.event_dispatcher')->setArguments([null, null, null, null]);
        $c->register('debug.log_processor')->setArguments([null]);
        (new VirtualRequestStackPass())->process($c);
    });
    $case('virtual_request_stack_alias', static function (ContainerBuilder $c) {
        $c->register('stack');
        $c->setAlias('.virtual_request_stack', 'stack');
        $c->register('debug.log_processor')->setArguments([null]);
        (new VirtualRequestStackPass())->process($c);
    });
    $case('virtual_request_stack_missing_argument', static function (ContainerBuilder $c) {
        $c->register('debug.event_dispatcher')->setArguments([null]);
        (new VirtualRequestStackPass())->process($c);
    });

    // RemoveUnusedSessionMarshallingHandlerPass
    $case('session_marshalling_unused', static function (ContainerBuilder $c) {
        $c->register('session.marshalling_handler');
        $c->register('session.marshaller');
        (new RemoveUnusedSessionMarshallingHandlerPass())->process($c);
    });
    $case('session_marshalling_decorated', static function (ContainerBuilder $c) {
        $c->register('session.marshalling_handler');
        $c->register('session.marshaller');
        $c->register('my.marshaller')->setDecoratedService('session.marshaller');
        (new RemoveUnusedSessionMarshallingHandlerPass())->process($c);
    });

    // TranslationUpdateCommandPass
    foreach ([
        'translation_update_with_formats' => App\WriterWithFormats::class,
        'translation_update_without_formats' => App\WriterWithoutFormats::class,
        'translation_update_parameter_class' => '%writer.class%',
    ] as $name => $class) {
        $case($name, static function (ContainerBuilder $c) use ($class) {
            $c->setParameter('writer.class', App\WriterWithFormats::class);
            $c->register('console.command.translation_extract');
            $c->register('translation.writer', $class);
            (new TranslationUpdateCommandPass())->process($c);
        });
    }
    $case('translation_update_no_command', static function (ContainerBuilder $c) {
        (new TranslationUpdateCommandPass())->process($c);
    });
    $case('translation_update_no_writer', static function (ContainerBuilder $c) {
        $c->register('console.command.translation_extract');
        (new TranslationUpdateCommandPass())->process($c);
    });

    // TranslationLintCommandPass
    foreach ([
        'translation_lint_bag' => App\BagTranslator::class,
        'translation_lint_plain' => App\PlainTranslator::class,
        'translation_lint_parameter_class' => '%translator.class%',
    ] as $name => $class) {
        $case($name, static function (ContainerBuilder $c) use ($class) {
            $c->setParameter('translator.class', App\PlainTranslator::class);
            $c->register('console.command.translation_lint');
            $c->register('translator.default', $class);
            $c->setAlias('translator', 'translator.default');
            (new TranslationLintCommandPass())->process($c);
        });
    }
    $case('translation_lint_no_translator', static function (ContainerBuilder $c) {
        $c->register('console.command.translation_lint');
        (new TranslationLintCommandPass())->process($c);
    });

    // DeprecateJsonStreamerValueTransformerTagPass
    $case('json_streamer_tags', static function (ContainerBuilder $c) {
        $c->register('json_streamer.stream_writer')->setArguments([null]);
        $c->register('deprecated_tag_service')->addTag('json_streamer.value_transformer');
        $c->register('deprecated_and_new_tag_service')->addTag('json_streamer.value_transformer')->addTag('json_streamer.property_value_transformer');
        $c->register('second_deprecated')->addTag('json_streamer.value_transformer', ['priority' => 3]);
        (new DeprecateJsonStreamerValueTransformerTagPass())->process($c);
    });
    $case('json_streamer_abstract', static function (ContainerBuilder $c) {
        $c->register('json_streamer.stream_writer')->setArguments([null]);
        $c->register('deprecated_tag_service')->addTag('json_streamer.value_transformer');
        $c->register('abstract_service')->setAbstract(true)->addTag('json_streamer.value_transformer');
        (new DeprecateJsonStreamerValueTransformerTagPass())->process($c);
    });
    $case('json_streamer_no_writer', static function (ContainerBuilder $c) {
        $c->register('deprecated_tag_service')->addTag('json_streamer.value_transformer');
        (new DeprecateJsonStreamerValueTransformerTagPass())->process($c);
    });

    echo json_encode($cases, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
}
