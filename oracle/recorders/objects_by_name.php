<?php
// The event dispatcher, a message bus, a workflow, the cache pools, the
// translator, the password hashers, the mailer with its emails, the loaders of Config and Routing, Twig's extensions and the validator as an application's PHP code uses them, as typed JSON (scripts/record.sh
// objects-by-name).
// crates/{cache,event-dispatcher,filesystem,mailer,messenger,mime,password-hasher,routing,security-bundle,string,translation,twig-bridge,validator,workflow}/tests/objects_by_name.rs build
// the same cases by name and call the methods by name on PHP values.
//
//   php objects_by_name.php cache|event-dispatcher|filesystem|mailer|messenger|mime|password-hasher|routing|security-bundle|string|translation|twig-bridge|validator|workflow

require '/demo/vendor/autoload.php';
require __DIR__.'/lib/extra_packages.php';
require __DIR__.'/lib/typed.php';
require '/work/upstream/symfony/workflow/Tests/Subject.php';

use Symfony\Bundle\SecurityBundle\Security;
use Symfony\Bundle\SecurityBundle\Security\FirewallConfig;
use Symfony\Bundle\SecurityBundle\Security\FirewallContext;
use Symfony\Bundle\SecurityBundle\Security\FirewallMap;
use Symfony\Component\Cache\Adapter\AdapterInterface;
use Symfony\Component\Cache\Adapter\ArrayAdapter;
use Symfony\Component\Cache\Adapter\ChainAdapter;
use Symfony\Component\Cache\Adapter\FilesystemAdapter;
use Symfony\Component\Cache\Adapter\FilesystemTagAwareAdapter;
use Symfony\Component\Cache\Adapter\NullAdapter;
use Symfony\Component\Cache\Adapter\PhpArrayAdapter;
use Symfony\Component\Cache\Adapter\ProxyAdapter;
use Symfony\Component\Cache\Adapter\TagAwareAdapter;
use Symfony\Component\Cache\Adapter\TraceableAdapter;
use Symfony\Component\Cache\CacheItem;
use Symfony\Component\Config\Resource\FileResource;
use Symfony\Component\DependencyInjection\Argument\RewindableGenerator;
use Symfony\Component\DependencyInjection\ServiceLocator;
use Symfony\Component\EventDispatcher\EventDispatcher;
use Symfony\Component\HttpFoundation\ChainRequestMatcher;
use Symfony\Component\HttpFoundation\Request;
use Symfony\Component\HttpFoundation\RequestMatcher\PathRequestMatcher;
use Symfony\Component\HttpFoundation\RequestMatcherInterface;
use Symfony\Component\Mailer\Mailer;
use Symfony\Component\Mailer\SentMessage;
use Symfony\Component\Mailer\Transport\AbstractTransport;
use Symfony\Component\Messenger\Envelope;
use Symfony\Component\Messenger\Handler\HandlersLocator;
use Symfony\Component\Messenger\MessageBus;
use Symfony\Component\Messenger\Exception\HandlerFailedException;
use Symfony\Component\Messenger\Middleware\HandleMessageMiddleware;
use Symfony\Component\Messenger\Middleware\MiddlewareInterface;
use Symfony\Component\Messenger\Middleware\StackInterface;
use Symfony\Component\Messenger\Stamp\BusNameStamp;
use Symfony\Component\Messenger\Stamp\DelayStamp;
use Symfony\Component\Messenger\Stamp\HandledStamp;
use Symfony\Component\Messenger\Stamp\StampInterface;
use Symfony\Component\Mime\Address;
use Symfony\Component\Mime\Email;
use Symfony\Component\PasswordHasher\Hasher\PasswordHasherAwareInterface;
use Symfony\Component\PasswordHasher\Hasher\PasswordHasherFactory;
use Symfony\Component\PasswordHasher\Hasher\UserPasswordHasher;
use Symfony\Component\Routing\RequestContext;
use Symfony\Component\Routing\Route;
use Symfony\Component\Routing\RouteCollection;
use Symfony\Component\Security\Core\Authentication\AuthenticationTrustResolver;
use Symfony\Component\Security\Core\Authentication\AuthenticationTrustResolverInterface;
use Symfony\Component\Security\Core\Authentication\Token\RememberMeToken;
use Symfony\Component\Security\Core\Authentication\Token\Storage\TokenStorage;
use Symfony\Component\Security\Core\Authentication\Token\TokenInterface;
use Symfony\Component\Security\Core\Authentication\Token\UsernamePasswordToken;
use Symfony\Component\Security\Core\Authorization\AccessDecision;
use Symfony\Component\Security\Core\Authorization\AccessDecisionManager;
use Symfony\Component\Security\Core\Authorization\AuthorizationChecker;
use Symfony\Component\Security\Core\Authorization\Voter\AuthenticatedVoter;
use Symfony\Component\Security\Core\Authorization\Voter\CacheableVoterInterface;
use Symfony\Component\Security\Core\Authorization\Voter\RoleVoter;
use Symfony\Component\Security\Core\Authorization\Voter\Vote;
use Symfony\Component\Security\Core\Authorization\Voter\VoterInterface;
use Symfony\Component\Security\Core\Exception\AccountStatusException;
use Symfony\Component\Security\Core\Exception\AuthenticationException;
use Symfony\Component\Security\Core\Exception\CustomUserMessageAccountStatusException;
use Symfony\Component\Security\Core\Exception\DisabledException;
use Symfony\Component\Security\Core\Exception\UserNotFoundException;
use Symfony\Component\Security\Core\Role\RoleHierarchy;
use Symfony\Component\Security\Core\User\ChainUserChecker;
use Symfony\Component\Security\Core\User\ChainUserProvider;
use Symfony\Component\Security\Core\User\InMemoryUser;
use Symfony\Component\Security\Core\User\InMemoryUserChecker;
use Symfony\Component\Security\Core\User\InMemoryUserProvider;
use Symfony\Component\Security\Core\User\LegacyPasswordAuthenticatedUserInterface;
use Symfony\Component\Security\Core\User\PasswordAuthenticatedUserInterface;
use Symfony\Component\Security\Core\User\PasswordUpgraderInterface;
use Symfony\Component\Security\Core\User\UserCheckerInterface;
use Symfony\Component\Security\Core\User\UserInterface;
use Symfony\Component\Security\Core\User\UserProviderInterface;
use Symfony\Component\Security\Http\AccessMap;
use Symfony\Component\Translation\Loader\ArrayLoader;
use Symfony\Component\Translation\Loader\LoaderInterface;
use Symfony\Component\Translation\MessageCatalogue;
use Symfony\Component\Translation\Translator;
use Symfony\Component\Validator\Constraint;
use Symfony\Component\Validator\Constraints as Assert;
use Symfony\Component\Validator\ConstraintValidator;
use Symfony\Component\Validator\ConstraintValidatorFactory;
use Symfony\Component\Validator\ConstraintViolationListInterface;
use Symfony\Component\Validator\Exception\UnexpectedTypeException;
use Symfony\Component\Validator\Exception\UnexpectedValueException;
use Symfony\Component\Validator\Validation;
use Symfony\Component\Workflow\Definition;
use Symfony\Component\Workflow\DefinitionBuilder;
use Symfony\Component\Workflow\Exception\NotEnabledTransitionException;
use Symfony\Component\Workflow\Exception\TransitionException;
use Symfony\Component\Workflow\MarkingStore\MethodMarkingStore;
use Symfony\Component\Workflow\Metadata\InMemoryMetadataStore;
use Symfony\Component\Workflow\Registry;
use Symfony\Component\Workflow\SupportStrategy\InstanceOfSupportStrategy;
use Symfony\Component\Workflow\Tests\Subject;
use Symfony\Component\Workflow\Transition;
use Symfony\Component\Workflow\TransitionBlocker;
use Symfony\Component\Workflow\Workflow;

final class OrderPlaced
{
    public array $log = [];
    public bool $stopped = false;

    public function isPropagationStopped(): bool
    {
        return $this->stopped;
    }
}

final class StoppableOrderPlaced implements Psr\EventDispatcher\StoppableEventInterface
{
    public array $log = [];
    public bool $stopped = false;

    public function isPropagationStopped(): bool
    {
        return $this->stopped;
    }
}

final class Listener
{
    public function first(object $event, string $name): void
    {
        $event->log[] = ['first', $name];
    }

    public function second(object $event, string $name): void
    {
        $event->log[] = ['second', $name];
    }

    public function stop(object $event): void
    {
        $event->stopped = true;
    }

    public function fail(): void
    {
        throw new DomainException('The order is refused.', 7);
    }
}

final class Message
{
    public function __construct(public string $text)
    {
    }
}

final class OwnStamp implements StampInterface
{
    public function getNote(): string
    {
        return 'own';
    }
}

/** A middleware of an application, which does what its mode says. */
final class OwnMiddleware implements MiddlewareInterface
{
    public static array $log = [];

    public function __construct(private string $mode)
    {
    }

    public function handle(Envelope $envelope, StackInterface $stack): Envelope
    {
        self::$log[] = [$this->mode, $envelope->getMessage()->text, count($envelope->all())];
        if ('stop' === $this->mode) {
            return $envelope;
        }
        if ('twice' === $this->mode) {
            $stack->next();
        }
        if ('fail' === $this->mode) {
            throw new DomainException('Not this one.', 3);
        }
        try {
            $envelope = $stack->next()->handle($envelope->with(new BusNameStamp($this->mode)), $stack);
        } catch (HandlerFailedException $e) {
            throw 'unpack' === $this->mode ? $e->getPrevious() : $e;
        }
        self::$log[] = [$this->mode, 'end', $envelope->last(HandledStamp::class)?->getResult()];

        return $envelope;
    }
}

/** Refuses a transition with its own exception. */
final class RefusingListener
{
    public function __construct(private Throwable $refusal)
    {
    }

    public function __invoke(object $event): void
    {
        $event->addTransitionBlocker(new TransitionBlocker('Refused.', 'own-code', ['exception' => $this->refusal]));
    }
}

final class WorkflowListener
{
    public array $log = [];

    public function guard(object $event): void
    {
        $this->log[] = [$event::class, $event->getTransition()->getName(), $event->getWorkflowName(),
            $event->getSubject()::class, $event->getMetadata('color', 'draft'), $event->isBlocked()];
        if ('refuse' === $event->getTransition()->getName()) {
            $event->setBlocked(true, 'Not today.');
        }
    }

    public function transition(object $event): void
    {
        $event->setContext(['by' => 'listener'] + $event->getContext());
    }

    public function completed(object $event): void
    {
        $this->log[] = [$event::class, $event->getContext(), array_keys($event->getMarking()->getPlaces())];
    }

    public function fail(): void
    {
        throw new DomainException('No transition.', 3);
    }
}

final class Subscriber implements Symfony\Component\EventDispatcher\EventSubscriberInterface
{
    private static array $events = [];

    public static function of(array $events): self
    {
        self::$events = $events;

        return new self();
    }

    public static function getSubscribedEvents(): array
    {
        return self::$events;
    }

    public function first(object $event, string $name): void
    {
        $event->log[] = ['first', $name];
    }

    public function second(object $event, string $name): void
    {
        $event->log[] = ['second', $name];
    }

    public function __invoke(object $event, string $name): void
    {
        $event->log[] = ['__invoke', $name];
    }
}

function events(): array
{
    $subscribed = static function (array $events): array {
        $dispatcher = new EventDispatcher();
        $dispatcher->addListener('order.placed', [new Listener(), 'first'], 1);
        $dispatcher->addSubscriber(Subscriber::of($events));
        $event = new OrderPlaced();
        $dispatcher->dispatch($event, 'order.placed');
        $dispatcher->dispatch($event, 'order.sent');

        return $event->log;
    };
    $dispatcher = static function (array $listeners): EventDispatcher {
        $dispatcher = new EventDispatcher();
        $listener = new Listener();
        foreach ($listeners as [$method, $priority]) {
            $dispatcher->addListener('order.placed', [$listener, $method], $priority);
        }

        return $dispatcher;
    };

    return [
        'listeners_by_priority' => static function () use ($dispatcher) {
            $event = new OrderPlaced();
            $returned = $dispatcher([['second', 0], ['first', 5]])->dispatch($event, 'order.placed');

            return [$event->log, $returned === $event];
        },
        'the_class_is_the_name' => static function () {
            $event = new OrderPlaced();
            $dispatcher = new EventDispatcher();
            $dispatcher->addListener(OrderPlaced::class, [new Listener(), 'first']);
            $dispatcher->dispatch($event);

            return $event->log;
        },
        'a_stopped_event' => static function () use ($dispatcher) {
            $event = new StoppableOrderPlaced();
            $dispatcher([['first', 9], ['stop', 5], ['second', 0]])->dispatch($event, 'order.placed');

            return $event->log;
        },
        'an_event_that_cannot_stop' => static function () use ($dispatcher) {
            $event = new OrderPlaced();
            $dispatcher([['stop', 5], ['second', 0]])->dispatch($event, 'order.placed');

            return $event->log;
        },
        'has_listeners' => static fn () => [
            $dispatcher([['first', 0]])->hasListeners(),
            $dispatcher([['first', 0]])->hasListeners('order.placed'),
            $dispatcher([['first', 0]])->hasListeners('other'),
            (new EventDispatcher())->hasListeners(),
        ],
        'a_listener_that_throws' => static fn () => $dispatcher([['fail', 0]])->dispatch(new OrderPlaced(), 'order.placed'),
        'an_object_as_a_listener' => static function () {
            $dispatcher = new EventDispatcher();
            $dispatcher->addListener('order.placed', Subscriber::of([]));
            $event = new OrderPlaced();
            $dispatcher->dispatch($event, 'order.placed');

            return $event->log;
        },
        'a_subscriber_with_names' => static fn () => $subscribed(['order.placed' => 'second', 'order.sent' => 'first']),
        'a_subscriber_with_priorities' => static fn () => $subscribed(['order.placed' => ['second', 5], 'order.sent' => ['first']]),
        'a_subscriber_with_lists' => static fn () => $subscribed(['order.placed' => [['first', -5], ['second', 5], ['second']]]),
        'a_subscriber_with_keys' => static fn () => $subscribed(['order.placed' => ['method' => 'second', 'priority' => 5], 'order.sent' => [['method' => 'second', 'before' => []], ['method' => 'first', 'priority' => 1]]]),
        'a_subscriber_with_an_order' => static fn () => $subscribed(['order.placed' => ['method' => 'second', 'before' => 'other']]),
        'a_subscriber_that_is_none' => static fn () => (new EventDispatcher())->addSubscriber(new Listener()),
        'an_event_that_is_no_object' => static fn () => $dispatcher([])->dispatch('text'),
    ];
}

function messages(): array
{
    $bus = new MessageBus([new HandleMessageMiddleware(new HandlersLocator([
        Message::class => [static fn (Message $message) => 'fail' === $message->text
            ? throw new DomainException('The message is refused.', 7)
            : strtoupper($message->text)],
    ]))]);

    $own = static function (string $text, string ...$modes): array {
        $handler = static fn (Message $message) => 'fail' === $message->text
            ? throw new DomainException('The message is refused.', 7)
            : strtoupper($message->text);
        $middleware = array_map(static fn (string $mode) => new OwnMiddleware($mode), $modes);
        $middleware[] = new HandleMessageMiddleware(new HandlersLocator([Message::class => [$handler]]));
        OwnMiddleware::$log = [];
        try {
            $envelope = (new MessageBus($middleware))->dispatch(new Message($text));
            $end = [count($envelope->all(BusNameStamp::class)), $envelope->last(HandledStamp::class)?->getResult()];
        } catch (Throwable $e) {
            $end = [$e::class, $e->getMessage(), $e->getCode(), $e->getPrevious() ? $e->getPrevious()::class : null];
        }

        return [OwnMiddleware::$log, $end];
    };

    return [
        'own_middleware' => static fn () => $own('ship', 'first', 'second'),
        'own_middleware_that_stops' => static fn () => $own('ship', 'first', 'stop'),
        'own_middleware_that_skips_the_next' => static fn () => $own('ship', 'twice', 'second'),
        'own_middleware_that_throws' => static fn () => $own('ship', 'first', 'fail'),
        'own_middleware_lets_an_exception_through' => static fn () => $own('fail', 'first'),
        'own_middleware_throws_the_cause' => static fn () => $own('fail', 'unpack', 'second'),
        'the_result_of_a_handler' => static function () use ($bus) {
            $message = new Message('ship');
            $envelope = $bus->dispatch($message);

            return [$envelope::class, $envelope->last(HandledStamp::class)->getResult(),
                count($envelope->all(HandledStamp::class)), $envelope->getMessage() === $message];
        },
        'stamps_of_a_message' => static function () use ($bus) {
            $envelope = $bus->dispatch(new Message('ship'), [new DelayStamp(5), new BusNameStamp('shop'), new DelayStamp(7)]);

            return [array_keys($envelope->all()), $envelope->last(DelayStamp::class)->getDelay(),
                array_map(static fn ($stamp) => $stamp->getDelay(), $envelope->all(DelayStamp::class)),
                $envelope->last(BusNameStamp::class)->getBusName(), $envelope->last('None'), $envelope->all('None')];
        },
        'an_envelope_as_message' => static function () use ($bus) {
            $envelope = $bus->dispatch(new Envelope(new Message('ship'), [new DelayStamp(1)]), [new DelayStamp(2)]);

            return [$envelope->getMessage()->text, count($envelope->all(DelayStamp::class))];
        },
        'an_own_stamp' => static function () use ($bus) {
            $stamp = new OwnStamp();
            $envelope = $bus->dispatch(new Message('ship'), [$stamp]);

            return [$envelope->last(OwnStamp::class) === $stamp, $envelope->last(OwnStamp::class)->getNote()];
        },
        'an_envelope_does_not_change' => static function () {
            $envelope = new Envelope(new Message('ship'), [new DelayStamp(1)]);

            return [count($envelope->with(new DelayStamp(2), new BusNameStamp('a'))->all()),
                count($envelope->withoutAll(DelayStamp::class)->all()),
                count($envelope->withoutStampsOfType(StampInterface::class)->all()),
                count($envelope->all())];
        },
        'a_handler_that_throws' => static fn () => $bus->dispatch(new Message('fail')),
        'the_cause_of_a_failure' => static function () use ($bus) {
            try {
                $bus->dispatch(new Message('fail'));
            } catch (Throwable $e) {
                return [$e->getPrevious()::class, $e->getPrevious()->getMessage(), $e->getPrevious()->getCode()];
            }
        },
        'no_handler' => static fn () => $bus->dispatch(new stdClass()),
        'a_message_that_is_no_object' => static fn () => $bus->dispatch('text'),
        'a_stamp_that_is_no_stamp' => static fn () => $bus->dispatch(new Message('ship'), [new stdClass()]),
    ];
}

function workflows(): array
{
    $make = static function (array $listeners = [], ?WorkflowListener &$listener = null): Workflow {
        $listener = new WorkflowListener();
        $dispatcher = new EventDispatcher();
        foreach ($listeners as $event => $method) {
            $dispatcher->addListener($event, [$listener, $method]);
        }
        $places = ['draft', 'review', 'published'];
        $transitions = [new Transition('send', 'draft', 'review'), new Transition('refuse', 'draft', 'published')];
        $metadata = new InMemoryMetadataStore(['title' => 'Articles'], ['draft' => ['color' => 'red']]);

        return new Workflow(new Definition($places, $transitions, [], $metadata), new MethodMarkingStore(true), $dispatcher, 'article');
    };

    $own = static function (?Throwable $refusal = null): Workflow {
        $builder = (new DefinitionBuilder())->addPlaces(['draft', 'published', 'review'])->setInitialPlaces(['review']);
        $definition = $builder->addTransition(new Transition('publish', 'review', 'published'))
            ->addTransitions([new Transition('publish', 'draft', 'published')])
            ->addPlace('archive')
            ->build();
        $dispatcher = new EventDispatcher();
        if ($refusal) {
            $dispatcher->addListener('workflow.guard', new RefusingListener($refusal));
        }

        return new Workflow($definition, new MethodMarkingStore(true, 'marking'), $dispatcher, 'own');
    };
    $caught = static function (Workflow $workflow, string $transition): array {
        try {
            $workflow->apply(new Subject(), $transition, ['by' => 'editor']);
        } catch (TransitionException $e) {
            return [$e::class, $e instanceof LogicException, $e->getMessage(), $e->getCode(), $e->getPrevious(),
                $e->getSubject()::class, $e->getTransitionName(), $e->getWorkflow()->getName(), $e->getContext(),
                $e instanceof NotEnabledTransitionException
                    ? array_map(static fn ($blocker) => [$blocker->getMessage(), $blocker->getCode(),
                        array_keys($blocker->getParameters())], iterator_to_array($e->getTransitionBlockerList()))
                    : null];
        }
    };

    return [
        'an_own_definition' => static function () use ($own) {
            $workflow = $own();
            $subject = new Subject();

            return [$workflow->getDefinition()->getPlaces(), $workflow->getDefinition()->getInitialPlaces(),
                count($workflow->getDefinition()->getTransitions()), $workflow->apply($subject, 'publish')->getPlaces(),
                $workflow->getName()];
        },
        'a_cleared_builder' => static fn () => (new DefinitionBuilder(['draft'], []))->clear()->addPlace('a')->build()->getPlaces(),
        'the_exception_of_a_blocker' => static fn () => $caught($own(new DomainException('Not now.')), 'publish'),
        'the_exception_of_another_place' => static function () use ($make, $caught) {
            return $caught($make(['workflow.guard' => 'guard']), 'refuse');
        },
        'the_exception_of_an_unknown_transition' => static fn () => $caught($own(), 'none'),
        'the_questions_of_a_page' => static function () use ($make) {
            $workflow = $make();
            $subject = new Subject();

            return [$workflow->getName(), $workflow->can($subject, 'send'), $workflow->can($subject, 'none'),
                array_map(static fn ($t) => $t->getName(), $workflow->getEnabledTransitions($subject)),
                $workflow->getEnabledTransition($subject, 'send')->getTos(),
                $workflow->getEnabledTransition($subject, 'none'),
                $workflow->getMarking($subject)->getPlaces()];
        },
        'an_applied_transition' => static function () use ($make) {
            $workflow = $make();
            $subject = new Subject();
            $marking = $workflow->apply($subject, 'send', ['by' => 'editor']);

            return [$marking->getPlaces(), $marking->getContext(), $subject->getMarking(), $workflow->can($subject, 'send')];
        },
        'a_guard_that_refuses' => static function () use ($make) {
            $workflow = $make(['workflow.guard' => 'guard'], $listener);
            $subject = new Subject();
            $list = $workflow->buildTransitionBlockerList($subject, 'refuse');
            $messages = [];
            foreach ($list as $blocker) {
                $messages[] = $blocker->getMessage();
            }

            return [$messages, $workflow->can($subject, 'refuse'), $workflow->can($subject, 'send'), $listener->log];
        },
        'a_refused_transition' => static fn () => $make(['workflow.guard' => 'guard'])->apply(new Subject(), 'refuse'),
        'the_context_of_a_listener' => static function () use ($make) {
            $workflow = $make(['workflow.transition' => 'transition', 'workflow.completed' => 'completed'], $listener);
            $marking = $workflow->apply(new Subject(), 'send', ['by' => 'editor', 'note' => 'x']);

            return [$marking->getContext(), $listener->log];
        },
        'a_listener_that_throws' => static fn () => $make(['workflow.enter' => 'fail'])->apply(new Subject(), 'send'),
        'an_unknown_transition' => static fn () => $make()->apply(new Subject(), 'none'),
        'a_transition_of_another_place' => static function () use ($make) {
            $workflow = $make();
            $subject = new Subject();
            $workflow->apply($subject, 'send');
            $workflow->apply($subject, 'send');
        },
        'the_definition' => static function () use ($make) {
            $workflow = $make();
            $definition = $workflow->getDefinition();
            $store = $workflow->getMetadataStore();
            $send = $definition->getTransitions()[0];

            return [$definition->getInitialPlaces(), $definition->getPlaces(), $send->getName(),
                $store->getWorkflowMetadata(), $store->getPlaceMetadata('draft'), $store->getTransitionMetadata($send),
                $store->getMetadata('title'), $store->getMetadata('color', 'draft'), $store->getMetadata('color', $send),
                $definition->getMetadataStore()->getMetadata('title')];
        },
        'the_registry' => static function () use ($make) {
            $registry = new Registry();
            $registry->addWorkflow($make(), new InstanceOfSupportStrategy(Subject::class));
            $subject = new Subject();

            return [$registry->has($subject), $registry->has($subject, 'article'), $registry->has($subject, 'other'),
                $registry->has(new Message('x')), $registry->get($subject)->getName(),
                $registry->get($subject, 'article')->getName(), count($registry->all($subject))];
        },
        'no_workflow_for_the_object' => static function () {
            (new Registry())->get(new Subject());
        },
    ];
}

/** The same calls on each pool: "pool.calls". */
function caches(): array
{
    if ('1' !== ini_get('zend.assertions')) {
        // the array pools check their keys with assert(), as the Rust port does
        throw new LogicException('Run PHP with zend.assertions=1.');
    }
    $folder = sys_get_temp_dir().'/objects-by-name-'.getmypid();
    $pools = [
        'array' => static fn () => new ArrayAdapter(),
        'filesystem' => static fn () => new FilesystemAdapter('a'.bin2hex(random_bytes(4)), 0, $folder),
        'filesystem_tags' => static fn () => new FilesystemTagAwareAdapter('a'.bin2hex(random_bytes(4)), 0, $folder),
        'tags' => static fn () => new TagAwareAdapter(new ArrayAdapter()),
        'null' => static fn () => new NullAdapter(),
        'proxy' => static fn () => new ProxyAdapter(new ArrayAdapter()),
        'chain' => static fn () => new ChainAdapter([new ArrayAdapter(), new ArrayAdapter()]),
        'php_array' => static fn () => new PhpArrayAdapter($folder.'/none.php', new ArrayAdapter()),
        'traceable' => static fn () => new TraceableAdapter(new ArrayAdapter()),
    ];
    $calls = [
        'get_and_delete' => static function (AdapterInterface $pool): array {
            $count = 0;
            $callback = static function (CacheItem $item, bool $save) use (&$count) {
                return [++$count, $item->getKey(), $item->isHit(), $save];
            };

            return [$pool->get('a', $callback), $pool->get('a', $callback), $pool->hasItem('a'), $pool->delete('a'),
                $pool->get('a', $callback), $pool->delete('none'), $pool->get('a', $callback, \INF), $pool->get('a', $callback, 0.0)];
        },
        'items' => static function (AdapterInterface $pool): array {
            $item = $pool->getItem('a');
            $seen = [$item->getKey(), $item->isHit(), $item->get(), $item->getMetadata()];
            $seen[] = $item->set(['x' => 1]) === $item;
            $seen[] = $item->expiresAfter(60) === $item;
            $seen[] = $item->get();
            $seen[] = $pool->save($item);
            $seen[] = $pool->saveDeferred($pool->getItem('b')->set('later'));
            $seen[] = $pool->commit();
            foreach ($pool->getItems(['a', 'b', 'c']) as $key => $found) {
                $seen[] = [$key, $found->getKey(), $found->isHit(), $found->get()];
            }
            $seen[] = $pool->deleteItem('a');
            $seen[] = $pool->getItem('a')->isHit();

            return $seen;
        },
        'an_item_that_expires' => static function (AdapterInterface $pool): array {
            $count = 0;
            $ended = static function (CacheItem $item) use (&$count) {
                $item->expiresAfter(-10);

                return ++$count;
            };
            $later = static function (CacheItem $item) use (&$count) {
                $item->expiresAt(new DateTimeImmutable('2100-01-01 00:00:00 UTC'));

                return ++$count;
            };

            return [$pool->get('a', $ended), $pool->get('a', $ended), $pool->get('b', $later), $pool->get('b', $later)];
        },
        'a_callback_that_throws' => static fn (AdapterInterface $pool) => $pool->get('a', static fn () => throw new DomainException('The value is refused.', 7)),
        'a_negative_beta' => static fn (AdapterInterface $pool) => $pool->get('a', static fn () => 1, -1.0),
        'an_invalid_key' => static fn (AdapterInterface $pool) => $pool->get('a{b}', static fn () => 1),
        'an_invalid_key_to_delete' => static fn (AdapterInterface $pool) => $pool->delete('a{b}'),
        'a_wrong_lifetime' => static fn (AdapterInterface $pool) => $pool->getItem('a')->expiresAfter('soon'),
        'a_tag' => static fn (AdapterInterface $pool) => $pool->get('a', static function (CacheItem $item) {
            $item->tag(['x', 'y']);

            return 'tagged';
        }),
        'a_sub_namespace' => static function (AdapterInterface $pool): array {
            $sub = $pool->withSubNamespace('sub');

            return [$sub->get('a', static fn () => 1), $sub->hasItem('a'), $pool->hasItem('a')];
        },
    ];
    $invalidate = static function (AdapterInterface $pool): array {
        $count = 0;
        $callback = static function (CacheItem $item) use (&$count) {
            $item->tag('x');

            return ++$count;
        };

        return [$pool->get('a', $callback), $pool->get('a', $callback), $pool->invalidateTags(['y']), $pool->get('a', $callback),
            $pool->invalidateTags(['x']), $pool->get('a', $callback)];
    };
    $cases = [];
    foreach ($pools as $name => $make) {
        foreach ($calls as $call => $run) {
            if ('a_sub_namespace' !== $call || method_exists($make(), 'withSubNamespace')) {
                $cases[$name.'.'.$call] = static fn () => $run($make());
            }
        }
    }
    foreach (['filesystem_tags', 'tags'] as $name) {
        $cases[$name.'.invalidate_tags'] = static fn () => $invalidate($pools[$name]());
    }

    return $cases;
}

/** A loader of an application. */
final class GreetingLoader implements LoaderInterface
{
    public function load(mixed $resource, string $locale, string $domain = 'messages'): MessageCatalogue
    {
        if ('refused' === $resource) {
            throw new DomainException('The resource is refused.', 7);
        }

        return new MessageCatalogue($locale, [$domain => ['greeting' => $resource.' ('.$locale.')']]);
    }
}

/** A translator of an application with its own rule for fallback locales. */
final class ShopTranslator extends Translator
{
    protected function computeFallbackLocales(string $locale): array
    {
        $computed = parent::computeFallbackLocales($locale);

        return 'fr' === $locale ? ['shop_fr', ...$computed] : $computed;
    }
}

function translations(): array
{
    $make = static function (string $class = Translator::class): Translator {
        $translator = new $class('en');
        $translator->setFallbackLocales(['en']);
        $translator->addLoader('array', new ArrayLoader());
        $translator->addLoader('greeting', new GreetingLoader());
        $translator->addResource('array', ['a' => 'a (en)', 'b' => 'b (en)'], 'en');
        $translator->addResource('array', ['a' => 'a (fr)'], 'fr');
        $translator->addResource('array', ['price' => 'prix'], 'fr', 'shop');

        return $translator;
    };

    return [
        'a_loader_of_the_application' => static function () use ($make) {
            $translator = $make();
            $translator->addResource('greeting', 'hello', 'de');

            return [$translator->trans('greeting', [], null, 'de'), $translator->trans('a', [], null, 'de')];
        },
        'a_loader_that_throws' => static function () use ($make) {
            $translator = $make();
            $translator->addResource('greeting', 'refused', 'de');
            $translator->trans('greeting', [], null, 'de');
        },
        'a_loader_that_is_none' => static fn () => $make()->addLoader('x', new Message('x')),
        'a_loader_by_name' => static function () {
            $catalogue = (new ArrayLoader())->load(['a' => ['b' => 'text']], 'en');

            return [$catalogue->getLocale(), $catalogue->all()];
        },
        'the_catalogues' => static function () use ($make) {
            $translator = $make();
            $french = $translator->getCatalogue('fr');
            $seen = [$french->getLocale(), $french->getDomains(), $french->all('messages'), $french->all(),
                $french->getFallbackCatalogue()->getLocale(), $french->getFallbackCatalogue()->getFallbackCatalogue(),
                $translator->getCatalogue()->getLocale()];
            $french->set('c', 'c (new)');
            $seen[] = $translator->trans('c', [], null, 'fr');
            foreach ($translator->getCatalogues() as $catalogue) {
                $seen[] = $catalogue->getLocale();
            }

            return $seen;
        },
        'a_catalogue' => static function () use ($make) {
            $translator = $make();
            $catalogue = $translator->getCatalogue('fr');
            $catalogue->add(['x' => 'x1', 'y' => 'y1'], 'other');
            $catalogue->replace(['z' => 'z1'], 'shop');
            $catalogue->addCatalogue((new ArrayLoader())->load(['n' => 'n1'], 'fr', 'new'));
            $catalogue->setMetadata('k', 'v', 'other');
            $catalogue->setCatalogueMetadata('file', ['x'], 'other');
            $seen = [$catalogue->has('b'), $catalogue->defines('b'), $catalogue->get('b'), $catalogue->get('none'),
                $catalogue->get('price', 'shop'), $catalogue->get('x', 'other'), $catalogue->all('shop'), $catalogue->getDomains(),
                $catalogue->getMetadata('k', 'other'), $catalogue->getMetadata('', 'other'), $catalogue->getMetadata('k'),
                $catalogue->getCatalogueMetadata('file', 'other')];
            $catalogue->deleteMetadata('k', 'other');
            $catalogue->deleteCatalogueMetadata('file', 'other');
            $seen[] = $catalogue->getMetadata('k', 'other');
            $seen[] = $catalogue->getCatalogueMetadata('file', 'other');

            return $seen;
        },
        'a_catalogue_of_another_locale' => static function () use ($make) {
            $translator = $make();
            $translator->getCatalogue('fr')->addCatalogue($translator->getCatalogue('en'));
        },
        'a_fallback_catalogue_of_the_same_locale' => static function () use ($make) {
            $catalogue = $make()->getCatalogue('fr');
            $catalogue->addFallbackCatalogue($catalogue);
        },
        'an_own_rule_for_fallback_locales' => static function () use ($make) {
            $translator = $make(ShopTranslator::class);
            $translator->addResource('array', ['b' => 'b (shop)'], 'shop_fr');
            $fallback = $translator->getCatalogue('fr')->getFallbackCatalogue();

            return [$translator->trans('b', [], null, 'fr'), $translator->trans('a', [], null, 'fr'),
                $fallback->getLocale(), $fallback->getFallbackCatalogue()->getLocale()];
        },
    ];
}

final class InStock extends Constraint
{
    public function __construct(
        public string $mode = 'plain',
        public string $message = '{{ value }} is not in stock.',
        ?array $groups = null,
        mixed $payload = null,
    ) {
        parent::__construct(groups: $groups, payload: $payload);
    }

    public function validatedBy(): string
    {
        return 'not_a_service' === $this->mode ? InStockValidator::class : 'shop.in_stock';
    }

    public function getTargets(): array
    {
        return [self::CLASS_CONSTRAINT, self::PROPERTY_CONSTRAINT];
    }
}

final class InStockValidator extends ConstraintValidator
{
    public function validate(mixed $value, Constraint $constraint): void
    {
        $context = $this->context;
        $message = $constraint->message;
        switch ($constraint->mode) {
            case 'plain':
            case 'not_a_service':
                $context->addViolation($message, ['{{ value }}' => $value]);
                break;
            case 'without_parameters':
                $context->addViolation($message);
                break;
            case 'built':
                $context->buildViolation($message, ['{{ value }}' => 'x'])
                    ->atPath('first')
                    ->atPath('[second]')
                    ->setParameter('{{ value }}', $value)
                    ->setInvalidValue('another')
                    ->setPlural(2)
                    ->setCode('a-code')
                    ->setCause('a cause')
                    ->addViolation();
                break;
            case 'added_twice':
                $builder = $context->buildViolation($message);
                $builder->setParameters(['{{ value }}' => 1])->disableTranslation()->addViolation();
                $builder->setParameters(['{{ value }}' => 2])->setTranslationDomain('shop')->atPath('later');
                $builder->addViolation();
                break;
            case 'in_context':
                $validator = $context->getValidator()->inContext($context);
                $validator->atPath('nested')->validate('', [new Assert\NotBlank(), new InStock()], 'Default');
                $validator->atPath('[other]')->validate(null, new Assert\NotNull());
                $context->addViolation('{{ count }} so far', ['{{ count }}' => \count($validator->getViolations())]);
                break;
            case 'another_validation':
                $violations = $context->getValidator()->validate('', new Assert\NotBlank());
                $context->addViolation(\count($violations).' '.$violations->get(0)->getMessage().' '.$violations[0]->getCode());
                break;
            case 'started_context':
                $violations = $context->getValidator()->startContext('a root')
                    ->atPath('a')->validate('', new Assert\NotBlank())
                    ->atPath('b')->validate(null, new InStock('without_parameters', 'none'))
                    ->getViolations();
                foreach ($violations as $violation) {
                    $context->addViolation($violation->getPropertyPath().': '.$violation->getMessage());
                }
                break;
            case 'describes':
                $context->addViolation(json_encode([
                    $context->getRoot(), $context->getValue(), null === $context->getObject(), $context->getGroup(), $context->getClassName(),
                    $context->getPropertyName(), $context->getPropertyPath(), $context->getPropertyPath('sub'),
                    \count($context->getViolations()), $constraint->groups, $constraint->payload,
                ]));
                break;
            case 'unexpected_value':
                throw new UnexpectedValueException($value, 'integer');
            case 'unexpected_type':
                throw new UnexpectedTypeException($value, 'integer');
            default:
                throw new DomainException('The value is refused.', 7);
        }
    }
}

final class Stock
{
    public function __construct(public mixed $quantity)
    {
    }
}

/** What a violation tells. */
function told(ConstraintViolationListInterface $violations): array
{
    $told = [];
    foreach ($violations as $violation) {
        $constraint = $violation->getConstraint();
        $root = $violation->getRoot();
        $value = $violation->getInvalidValue();
        $told[] = [$violation->getMessage(), $violation->getMessageTemplate(), $violation->getParameters(), $violation->getPropertyPath(),
            \is_object($value) ? $value::class : $value, $violation->getPlural(), $violation->getCode(), $violation->getCause(), $constraint::class,
            $constraint->groups, \is_object($root) ? $root::class : $root];
    }

    return $told;
}

function constraints(): array
{
    $make = static function (?string $mapping = null) {
        $builder = Validation::createValidatorBuilder()
            ->setConstraintValidatorFactory(new ConstraintValidatorFactory(['shop.in_stock' => new InStockValidator()]));
        if (null !== $mapping) {
            $file = tempnam(sys_get_temp_dir(), 'mapping');
            file_put_contents($file, $mapping);
            $builder->addYamlMapping($file);
        }

        return $builder->getValidator();
    };
    $one = static fn (string $mode, mixed $value = 'a ball') => static fn () => told($make()->validate($value, new InStock($mode)));
    $mapped = static fn (string $options, ?string $group = null) => static fn () => told($make("Stock:\n  constraints:\n    - \\InStock: { mode: describes, payload: [1] }\n  properties:\n    quantity:\n      - \\InStock: $options\n")->validate(new Stock(3), null, $group));
    $cases = [];
    foreach (['plain', 'without_parameters', 'built', 'added_twice', 'in_context', 'another_validation', 'started_context', 'describes', 'unexpected_value', 'unexpected_type', 'throws', 'not_a_service'] as $mode) {
        $cases[$mode] = $one($mode);
    }

    return $cases + [
        'groups' => static fn () => told($make()->validate('a', [new InStock('describes', groups: ['a', 'b'], payload: 'p'), new InStock(groups: ['c'])], ['b', 'a'])),
        'in_all' => static fn () => told($make()->validate(['x' => 1, 'y' => 2], new Assert\All([new InStock(), new InStock('built')]))),
        'in_collection' => static fn () => told($make()->validate(['x' => 1], new Assert\Collection(['x' => new InStock('in_context')]))),
        'sequentially' => static fn () => told($make()->validate(1, new Assert\Sequentially([new InStock(), new InStock('built')]))),
        'mapped' => $mapped('{ mode: built }'),
        'mapped_without_options' => $mapped('~'),
        'mapped_with_groups' => $mapped('{ mode: describes, groups: [checkout] }', 'checkout'),
        'mapped_with_an_unknown_option' => $mapped('{ unknown: 1 }'),
    ];
}

interface Buyer
{
}

class Customer implements Buyer, PasswordAuthenticatedUserInterface
{
    public function __construct(private ?string $password = null)
    {
    }

    public function getPassword(): ?string
    {
        return $this->password;
    }
}

final class SaltedCustomer extends Customer implements LegacyPasswordAuthenticatedUserInterface
{
    public function getSalt(): ?string
    {
        return 'salt';
    }
}

final class CustomerWithHasher extends Customer implements PasswordHasherAwareInterface
{
    public function getPasswordHasherName(): ?string
    {
        return 'old';
    }
}

function passwords(): array
{
    $factory = new PasswordHasherFactory([
        'old' => ['algorithm' => 'md5', 'encode_as_base64' => false, 'iterations' => 1],
        'Customer' => ['algorithm' => 'sha256', 'encode_as_base64' => true, 'iterations' => 3],
    ]);
    $hasher = new UserPasswordHasher($factory);
    $long = str_repeat('a', 4097);

    return [
        'hash' => static fn () => $hasher->hashPassword(new Customer(), 'secret'),
        'hash_with_the_salt_of_the_user' => static fn () => $hasher->hashPassword(new SaltedCustomer(), 'secret'),
        'hash_with_the_hasher_that_the_user_names' => static fn () => $hasher->hashPassword(new CustomerWithHasher(), 'secret'),
        'hash_for_an_interface' => static fn () => (new UserPasswordHasher(new PasswordHasherFactory(['Buyer' => ['algorithm' => 'md5', 'encode_as_base64' => false, 'iterations' => 1]])))->hashPassword(new Customer(), 'secret'),
        'hash_a_password_that_is_too_long' => static fn () => $hasher->hashPassword(new Customer(), $long),
        'a_valid_password' => static fn () => $hasher->isPasswordValid(new Customer($hasher->hashPassword(new Customer(), 'secret')), 'secret'),
        'a_valid_password_with_salt' => static fn () => $hasher->isPasswordValid(new SaltedCustomer($hasher->hashPassword(new SaltedCustomer(), 'secret')), 'secret'),
        'a_wrong_password' => static fn () => $hasher->isPasswordValid(new Customer($hasher->hashPassword(new Customer(), 'secret')), 'Secret'),
        'a_user_without_a_password' => static fn () => $hasher->isPasswordValid(new Customer(), 'secret'),
        'needs_rehash' => static fn () => $hasher->needsRehash(new Customer('hash')),
        'hasher_of_a_user' => static fn () => $factory->getPasswordHasher(new Customer())->hash('secret'),
        'hasher_of_a_name' => static fn () => $factory->getPasswordHasher('old')->hash('secret', 'salt'),
        'hasher_verifies' => static fn () => $factory->getPasswordHasher('old')->verify(md5('secret'), 'secret'),
        'hasher_class' => static fn () => $factory->getPasswordHasher('old')::class,
        'hasher_of_an_unknown_name' => static fn () => $factory->getPasswordHasher('unknown'),
    ];
}

/** The message with the same boundary and ids at each run. */
function same_text(string $message): string
{
    $message = preg_replace('/^(Date|Message-ID): .*\r\n/m', "$1: x\r\n", $message);
    foreach (['/boundary=(\S+)/', '/Content-ID: <([^>]+)>/'] as $pattern) {
        preg_match_all($pattern, $message, $found);
        foreach ($found[1] as $i => $random) {
            $message = str_replace($random, 'random'.$i, $message);
        }
    }

    return $message;
}

function emails(): array
{
    $text = static fn (array $addresses) => array_map(static fn (Address $address) => $address->toString(), $addresses);
    $order = static fn () => (new Email())->from(new Address('shop@example.com', 'The Shop'))->to('ada@example.com')->subject('Order é 12');

    return [
        'address_name' => static fn () => (new Address('ada@example.com', 'Ada'))->getName(),
        'address_without_a_name' => static fn () => (new Address(' ada@example.com '))->toString(),
        'address_with_an_encoded_name' => static fn () => (new Address('ada@exämple.com', 'Ada, É'))->toString(),
        'address_from_a_text' => static fn () => Address::create('Ada L <ada@example.com>')->getName(),
        'address_that_is_wrong' => static fn () => new Address('ada'),
        'subject' => static fn () => $order()->getSubject(),
        'no_subject' => static fn () => (new Email())->getSubject(),
        'from' => static fn () => $text($order()->getFrom()),
        'from_nobody' => static fn () => (new Email())->from(),
        'recipients' => static fn () => $text($order()->addTo('bob@example.com', new Address('eve@example.com', 'Eve'))->getTo()),
        'replaced_recipients' => static fn () => $text($order()->to('bob@example.com')->getTo()),
        'copies' => static fn () => $text($order()->addCc('bob@example.com')->addCc('eve@example.com')->getCc()),
        'hidden_copies' => static fn () => $text($order()->bcc('bob@example.com')->addBcc('eve@example.com')->getBcc()),
        'reply_to' => static fn () => $text($order()->replyTo('help@example.com')->getReplyTo()),
        'sender' => static fn () => $order()->sender('Shop <s@example.com>')->getSender()->getName(),
        'no_sender' => static fn () => $order()->getSender(),
        'date' => static fn () => $order()->date(new \DateTimeImmutable('2024-02-29 12:00:00 UTC'))->getDate()->format('c'),
        'priority' => static fn () => $order()->priority(Email::PRIORITY_HIGH)->getPriority(),
        'bodies' => static fn () => [($email = $order()->html('<p>é</p>')->text('e', 'iso-8859-1'))->getHtmlBody(), $email->getHtmlCharset(), $email->getTextBody(), $email->getTextCharset()],
        'no_body' => static fn () => [$order()->getHtmlBody(), $order()->getHtmlCharset()],
        'wrong_recipient' => static fn () => $order()->addTo('nobody'),
        'without_a_body' => static fn () => $order()->toString(),
        'message' => static fn () => same_text($order()->html('<p>é</p>')->toString()),
        'message_with_files' => static fn () => same_text($order()->text('Hello')->html('<p>Hello <img src="cid:logo"></p>')->attach('a,b', 'list.csv', 'text/csv')->embed('GIF', 'logo', 'image/gif')->toString()),
        'attached_path' => static fn () => same_text($order()->text('Hello')->attachFromPath('/demo/no-file.txt')->toString()),
        'own_header' => static function () use ($order) {
            $email = $order()->text('Hello');
            $email->getHeaders()->addTextHeader('X-Shop', 'one')->addTextHeader('X-Order', '12');

            return same_text($email->toString());
        },
        'header_names' => static fn () => $order()->getHeaders()->getNames(),
        'removed_header' => static function () use ($order) {
            $email = $order();
            $email->getHeaders()->remove('Subject');

            return [$email->getHeaders()->has('Subject'), $email->getHeaders()->has('From'), $email->getSubject()];
        },
        'types' => static fn () => [($email = new Email()) instanceof \Symfony\Component\Mime\RawMessage, $email instanceof \Symfony\Component\Mime\Message, $email instanceof Address, $email::class],
    ];
}

/** Keeps the messages in the place of sending them. */
final class KeptMails extends AbstractTransport
{
    public array $mails = [];

    protected function doSend(SentMessage $message): void
    {
        $this->mails[] = [
            $message->getEnvelope()->getSender()->toString(),
            array_map(static fn (Address $address) => $address->toString(), $message->getEnvelope()->getRecipients()),
            same_text($message->toString()),
        ];
    }

    public function __toString(): string
    {
        return 'kept://';
    }
}

function mails(): array
{
    $sent = static function (Email $email) {
        $transport = new KeptMails();
        (new Mailer($transport))->send($email);

        return $transport->mails;
    };
    $email = static fn () => (new Email())->from('shop@example.com')->to('ada@example.com')->subject('Order')->text('Hello');

    return [
        'send' => static fn () => $sent($email()->addBcc('bob@example.com')),
        'send_gives_nothing' => static fn () => (new Mailer(new KeptMails()))->send($email()),
        'send_without_a_sender' => static fn () => $sent((new Email())->to('ada@example.com')->text('Hello')),
        'send_without_a_recipient' => static fn () => $sent((new Email())->from('shop@example.com')->text('Hello')),
        'send_without_a_body' => static fn () => $sent((new Email())->from('shop@example.com')->to('ada@example.com')),
    ];
}

/** An extension as an application writes it. */
final class PriceExtension extends \Twig\Extension\AbstractExtension implements \Twig\Extension\GlobalsInterface
{
    public function getFunctions(): array
    {
        return [
            new \Twig\TwigFunction('price', [$this, 'price'], ['is_safe' => ['html'], 'needs_context' => true]),
            new \Twig\TwigFunction('total', $this->price(...), ['needs_environment' => true, 'is_variadic' => true]),
        ];
    }

    public function getFilters(): array
    {
        return [new \Twig\TwigFilter('money', [$this, 'price'], ['pre_escape' => 'html', 'preserves_safety' => ['js']])];
    }

    public function getTests(): array
    {
        return [new \Twig\TwigTest('cheap', 'is_int', ['needs_context' => true])];
    }

    public function getGlobals(): array
    {
        return ['currency' => 'EUR'];
    }

    public function price(): string
    {
        return '1';
    }
}

function twig_extensions(): array
{
    $twig = static function () {
        $twig = new \Twig\Environment(new \Twig\Loader\ArrayLoader());
        $twig->addExtension(new PriceExtension());

        return $twig;
    };
    $safe = static fn (string $name) => $twig()->getFunction($name)->getSafe(new \Twig\Node\Node());
    $own = static fn (\Twig\AbstractTwigCallable $c) => [$c->getName(), $c->getType(), $c->getCallable(), $c->needsCharset(), $c->needsEnvironment(), $c->needsContext(), $c->needsIsSandboxed(), $c->isAlwaysAllowedInSandbox(), $c->isVariadic(), (string) $c];

    return [
        'function' => static fn () => [($f = $twig()->getFunction('price'))->getName(), $f->needsContext(), $f->needsEnvironment(), $f->isVariadic(), $safe('price')],
        'function_with_a_closure' => static fn () => [($f = $twig()->getFunction('total'))->getName(), $f->needsContext(), $f->needsEnvironment(), $f->isVariadic(), $safe('total')],
        'filter' => static fn () => [($f = $twig()->getFilter('money'))->getName(), $f->getPreEscape(), $f->getPreservesSafety()],
        'test' => static fn () => [($t = $twig()->getTest('cheap'))->getName(), $t->needsContext()],
        'has_extension' => static fn () => $twig()->hasExtension(PriceExtension::class),
        'extension' => static fn () => $twig()->getExtension(PriceExtension::class)::class,
        'global' => static fn () => $twig()->getGlobals()['currency'],
        'own_function' => static fn () => $own(new \Twig\TwigFunction('a', 'strlen', ['needs_charset' => true, 'is_variadic' => true])),
        'own_filter' => static fn () => $own(new \Twig\TwigFilter('b', null, ['needs_is_sandboxed' => true, 'needs_environment' => true])),
        'own_test' => static fn () => $own(new \Twig\TwigTest('c', null, ['needs_charset' => true, 'always_allowed_in_sandbox' => true])),
        'wrong_deprecation_info' => static fn () => new \Twig\TwigFilter('a', null, ['deprecation_info' => 'old']),
    ];
}

/** A voter as an application writes it. */
final class OrderVoter implements CacheableVoterInterface
{
    public array $log = [];

    public function supportsAttribute(string $attribute): bool
    {
        $this->log[] = ['supportsAttribute', $attribute];

        return str_starts_with($attribute, 'ORDER_');
    }

    public function supportsType(string $subjectType): bool
    {
        $this->log[] = ['supportsType', $subjectType];

        return 'int' !== $subjectType;
    }

    public function vote(TokenInterface $token, mixed $subject, array $attributes, ?Vote $vote = null): int
    {
        $this->log[] = ['vote', $token->getUser()?->getUserIdentifier(), $subject, $attributes, $vote ? $vote::class : null];
        if ('broken' === $subject) {
            throw new \LogicException('No order.');
        }
        if ('mine' === $subject) {
            return self::ACCESS_GRANTED;
        }
        $vote?->addReason('The order is of another customer.');
        $vote?->addReason('It is locked.');

        return self::ACCESS_DENIED;
    }
}

/** A voter that the decision manager asks about each attribute. */
final class AnyVoter implements VoterInterface
{
    public function vote(TokenInterface $token, mixed $subject, array $attributes, ?Vote $vote = null): int
    {
        return 'any' === $subject ? self::ACCESS_GRANTED : self::ACCESS_ABSTAIN;
    }
}

/** A user as an application writes it. */
final class AppUser implements UserInterface
{
    public function getRoles(): array
    {
        return ['ROLE_APP'];
    }

    public function getUserIdentifier(): string
    {
        return 'app';
    }
}

/** A user provider of an application. It writes what it is asked. */
final class AppUsers implements UserProviderInterface, PasswordUpgraderInterface
{
    public array $log = [];

    public function refreshUser(UserInterface $user): UserInterface
    {
        $this->log[] = ['refreshUser', $user->getUserIdentifier()];

        return $user;
    }

    public function supportsClass(string $class): bool
    {
        $this->log[] = ['supportsClass', $class];

        return AppUser::class === $class;
    }

    public function loadUserByIdentifier(string $identifier): UserInterface
    {
        $this->log[] = ['loadUserByIdentifier', $identifier];
        if ('app' !== $identifier) {
            $e = new UserNotFoundException('No user.');
            $e->setUserIdentifier($identifier);
            throw $e;
        }

        return new AppUser();
    }

    public function upgradePassword(PasswordAuthenticatedUserInterface $user, string $newHashedPassword): void
    {
        $this->log[] = ['upgradePassword', $newHashedPassword];
    }
}

/** A user checker of an application, with an error of its own. */
final class AppChecker implements UserCheckerInterface
{
    public array $log = [];

    public function checkPreAuth(UserInterface $user): void
    {
        $this->log[] = ['checkPreAuth', $user->getUserIdentifier()];
        if ('anna' === $user->getUserIdentifier()) {
            throw new SuspendedException('Suspended for {{ days }} days.', ['{{ days }}' => 3]);
        }
    }

    public function checkPostAuth(UserInterface $user, ?TokenInterface $token = null): void
    {
        $this->log[] = ['checkPostAuth', $user->getUserIdentifier(), $token?->getUserIdentifier()];
    }
}

class SuspendedException extends CustomUserMessageAccountStatusException
{
}

/** A request matcher of an application, which also changes the request. */
final class AppMatcher implements RequestMatcherInterface
{
    public function matches(Request $request): bool
    {
        $request->attributes->set('seen', $request->getPathInfo());

        return str_starts_with($request->getPathInfo(), '/app');
    }
}

/** A trust resolver of an application: a second factor is necessary. */
final class AppTrustResolver implements AuthenticationTrustResolverInterface
{
    public array $log = [];

    public function __construct(private readonly AuthenticationTrustResolverInterface $resolver, private readonly bool $complete)
    {
    }

    public function isAuthenticated(?TokenInterface $token = null): bool
    {
        $this->log[] = ['isAuthenticated', $token?->getUserIdentifier()];

        return $this->resolver->isAuthenticated($token);
    }

    public function isRememberMe(?TokenInterface $token = null): bool
    {
        $this->log[] = ['isRememberMe', $token?->getUserIdentifier()];

        return $this->resolver->isRememberMe($token);
    }

    public function isFullFledged(?TokenInterface $token = null): bool
    {
        $this->log[] = ['isFullFledged', $token?->getUserIdentifier()];

        return $this->complete && $this->resolver->isFullFledged($token);
    }
}

function security(): array
{
    $user = new InMemoryUser('anna', 'pass', ['ROLE_USER']);
    $storage = static function (bool $signedIn = true) use ($user): TokenStorage {
        $storage = new TokenStorage();
        if ($signedIn) {
            $storage->setToken(new UsernamePasswordToken($user, 'main', ['ROLE_USER']));
        }

        return $storage;
    };
    $checker = static fn (object $voter, bool $signedIn = true) => new AuthorizationChecker($storage($signedIn), new AccessDecisionManager([$voter]));
    $ask = static function (mixed ...$arguments) use ($checker): array {
        $voter = new OrderVoter();
        $granted = $checker($voter)->isGranted(...$arguments);

        return [$granted, $voter->log];
    };
    $config = static fn () => new FirewallConfig('main', 'app.checker', 'app.matcher', true, true, 'app.users', 'main', 'app.entry', 'app.denied', '/denied', ['form_login', 'remember_me'], ['parameter' => '_switch_user'], ['path' => '/logout']);
    $map = static fn (bool $known = true) => new FirewallMap(new ServiceLocator(['main' => static fn () => new FirewallContext([], null, null, $config())]), new RewindableGenerator(static function () use ($known) { if ($known) { yield 'main' => null; } }, $known ? 1 : 0));
    $helper = static fn (bool $signedIn = true, bool $known = true) => new Security(new ServiceLocator([
        'security.token_storage' => static fn () => $storage($signedIn),
        'security.authorization_checker' => static fn () => $checker(new OrderVoter(), $signedIn),
        'security.firewall.map' => static fn () => $map($known),
    ]));
    $read = static fn (FirewallConfig $c) => [$c->getName(), $c->getUserChecker(), $c->getRequestMatcher(), $c->isSecurityEnabled(), $c->isStateless(), $c->getProvider(), $c->getContext(), $c->getEntryPoint(), $c->getAccessDeniedHandler(), $c->getAccessDeniedUrl(), $c->getAuthenticators(), $c->getSwitchUser(), $c->getLogout()];

    return [
        'an_own_voter_grants' => static fn () => $ask('ORDER_VIEW', 'mine'),
        'an_own_voter_denies' => static fn () => $ask('ORDER_VIEW', 'other'),
        'an_attribute_it_does_not_support' => static fn () => $ask('ROLE_USER', 'mine'),
        'a_type_it_does_not_support' => static fn () => $ask('ORDER_VIEW', 5),
        'an_own_voter_that_throws' => static fn () => $ask('ORDER_VIEW', 'broken'),
        'a_voter_without_a_cache' => static fn () => [$checker(new AnyVoter())->isGranted('A', 'any'), $checker(new AnyVoter())->isGranted('A', 'none')],
        'the_reasons' => static function () use ($checker) {
            $decision = new AccessDecision();
            $checker(new OrderVoter())->isGranted('ORDER_VIEW', 'other', $decision);

            return $decision->getMessage();
        },
        'the_checker_for_a_user' => static fn () => [$checker(new OrderVoter())->isGrantedForUser($user, 'ORDER_VIEW', 'mine'), $checker(new OrderVoter())->isGrantedForUser($user, 'ORDER_VIEW', 'other')],
        'an_own_user' => static function () use ($checker) {
            $voter = new OrderVoter();
            $granted = $checker($voter)->isGrantedForUser(new AppUser(), 'ORDER_VIEW', 'mine');

            return [$granted, $voter->log];
        },
        'the_helper' => static fn () => [$helper()->isGranted('ORDER_VIEW', 'mine'), $helper()->isGranted('ORDER_VIEW', 'other'), $helper()->getUser()->getUserIdentifier(), $helper()->getToken()::class],
        'the_helper_without_a_token' => static fn () => [$helper(false)->getUser(), $helper(false)->getToken()],
        'the_helper_with_a_voter_that_throws' => static fn () => $helper()->isGranted('ORDER_VIEW', 'broken'),
        'the_firewall_of_the_helper' => static fn () => $read($helper()->getFirewallConfig(new Request())),
        'the_firewall_of_the_map' => static fn () => $read($map()->getFirewallConfig(new Request())),
        'an_own_user_provider' => static function () {
            $users = new AppUsers();
            $chain = new ChainUserProvider([$users]);
            $user = $chain->loadUserByIdentifier('app');

            return [$user::class, $chain->refreshUser($user)::class, $chain->supportsClass(AppUser::class), $chain->supportsClass('Other'), $users->log];
        },
        'a_user_that_the_own_provider_does_not_know' => static function () {
            try {
                (new AppUsers())->loadUserByIdentifier('eve');
            } catch (\Exception $e) {
                return [$e::class, $e->getMessage(), $e->getUserIdentifier(), $e->getMessageKey(), $e->getMessageData(), $e instanceof AuthenticationException, $e instanceof AccountStatusException];
            }
        },
        'the_trust_resolver' => static function () use ($user) {
            $resolver = new AuthenticationTrustResolver();
            $tokens = [null, new UsernamePasswordToken($user, 'main'), new RememberMeToken($user, 'main')];
            $recent = new UsernamePasswordToken($user, 'main');
            $recent->setAuthenticationProofs(['pwd' => time()]);

            return array_map(static fn ($token) => [$resolver->isAuthenticated($token), $resolver->isRememberMe($token), $resolver->isFullFledged($token), $resolver->isAuthenticatedRecently($token), $resolver->isAuthenticatedVeryRecently($token)], [...$tokens, $recent]);
        },
        'the_trust_resolver_with_another_object' => static fn () => (static function () {
            try {
                return (new AuthenticationTrustResolver())->isFullFledged(new \stdClass());
            } catch (\TypeError $e) {
                return strstr($e->getMessage(), ', called in', true);
            }
        })(),
        'an_own_trust_resolver' => static function () use ($checker) {
            $answers = [];
            foreach ([true, false] as $complete) {
                $resolver = new AppTrustResolver(new AuthenticationTrustResolver(), $complete);
                $voters = $checker(new AuthenticatedVoter($resolver));
                foreach (['IS_AUTHENTICATED', 'IS_AUTHENTICATED_FULLY', 'IS_AUTHENTICATED_REMEMBERED', 'IS_REMEMBERED'] as $attribute) {
                    $answers[] = $voters->isGranted($attribute);
                }
                $answers[] = $resolver->log;
            }

            return $answers;
        },
        'a_decorated_voter' => static function () use ($user) {
            $token = new UsernamePasswordToken($user, 'main', ['ROLE_USER']);
            $answers = [];
            foreach ([new AuthenticatedVoter(new AuthenticationTrustResolver()), new RoleVoter()] as $voter) {
                $answers[] = [$voter->supportsAttribute('ROLE_USER'), $voter->supportsAttribute('IS_AUTHENTICATED'), $voter->supportsType('int')];
                foreach (['IS_AUTHENTICATED', 'ROLE_USER', 'ROLE_ADMIN'] as $attribute) {
                    $vote = new Vote();
                    $answers[] = [$voter->vote($token, null, [$attribute], $vote), $voter->vote($token, null, [$attribute]), $vote->reasons];
                }
            }

            return $answers;
        },
        'an_own_user_checker' => static function () use ($user) {
            $checker = new AppChecker();
            $chain = new ChainUserChecker([$checker]);
            $chain->checkPreAuth(new AppUser());
            $chain->checkPostAuth(new AppUser(), new UsernamePasswordToken($user, 'main'));
            $chain->checkPostAuth(new AppUser());

            return $checker->log;
        },
        'an_own_user_checker_that_refuses' => static function () use ($user) {
            try {
                (new ChainUserChecker([new AppChecker()]))->checkPreAuth($user);
            } catch (\Exception $e) {
                return [$e::class, $e->getMessage(), $e->getMessageKey(), $e->getMessageData(), $e instanceof AuthenticationException, $e instanceof AccountStatusException, $e instanceof CustomUserMessageAccountStatusException, $e instanceof DisabledException];
            }
        },
        'a_request_matcher' => static fn () => [(new PathRequestMatcher('^/a'))->matches(Request::create('/a/b')), (new PathRequestMatcher('^/a'))->matches(Request::create('/b'))],
        'an_own_request_matcher' => static function () {
            $chain = new ChainRequestMatcher([new PathRequestMatcher('^/a'), new AppMatcher()]);
            $seen = [];
            foreach (['/app/x', '/a', '/b'] as $path) {
                $request = Request::create($path);
                $seen[] = [$chain->matches($request), $request->attributes->get('seen')];
            }

            return $seen;
        },
        'the_access_decision_manager' => static function () use ($storage) {
            $manager = new AccessDecisionManager([new RoleVoter()]);
            $token = $storage()->getToken();

            return [$manager->decide($token, ['ROLE_USER']), $manager->decide($token, ['ROLE_ADMIN']), $manager->decide($token, ['ROLE_ADMIN', 'ROLE_USER'], null, null, true)];
        },
        'the_role_hierarchy' => static fn () => (new RoleHierarchy(['ROLE_ADMIN' => ['ROLE_USER']]))->getReachableRoleNames(['ROLE_ADMIN', 'ROLE_X']),
        'the_user_provider' => static function () {
            $provider = new InMemoryUserProvider(['anna' => ['password' => 'pass', 'roles' => ['ROLE_USER']]]);
            $user = $provider->loadUserByIdentifier('anna');

            return [$user->getUserIdentifier(), $provider->refreshUser($user)->getRoles(), $provider->supportsClass($user::class), $provider->supportsClass('stdClass')];
        },
        'a_user_that_is_not_there' => static fn () => (new InMemoryUserProvider())->loadUserByIdentifier('bert'),
        'the_user_checker' => static function () use ($user, $storage) {
            $checker = new InMemoryUserChecker();

            return [$checker->checkPreAuth($user), $checker->checkPostAuth($user, $storage()->getToken())];
        },
        'a_disabled_user' => static fn () => (new InMemoryUserChecker())->checkPreAuth(new InMemoryUser('bert', 'pass', [], false)),
        'the_access_map' => static function () {
            $map = new AccessMap();
            $map->add(new PathRequestMatcher('^/a'), ['ROLE_A'], 'https');

            return [$map->getPatterns(Request::create('/a')), $map->getPatterns(Request::create('/b'))];
        },
        'no_firewall' => static fn () => [$helper(true, false)->getFirewallConfig(new Request()), $map(false)->getFirewallConfig(new Request())],
    ];
}

/**
 * Calls of the methods of a Filesystem in an empty directory, with "%d" as
 * the name of the directory. tests/objects_by_name.rs reads the calls from
 * the recorded file.
 */
function files(): array
{
    $calls = [
        'remove' => [['dumpFile', '%d/a/b.txt', 'text'], ['exists', '%d/a/b.txt'], ['remove', '%d/a/b.txt'], ['exists', '%d/a/b.txt'], ['exists', '%d/a'], ['remove', ['%d/a', '%d/none']], ['exists', '%d/a']],
        'remove_an_iterator' => [['mkdir', ['%d/a', '%d/b']], ['remove', new \ArrayObject(['%d/a', '%d/b'])], ['exists', '%d/a'], ['exists', '%d/b']],
        'content' => [['dumpFile', '%d/f', 'one'], ['appendToFile', '%d/f', ' two'], ['appendToFile', '%d/f', 3, true], ['readFile', '%d/f'], ['dumpFile', '%d/f', null], ['readFile', '%d/f']],
        'copy_and_rename' => [['dumpFile', '%d/f', 'one'], ['copy', '%d/f', '%d/g'], ['rename', '%d/f', '%d/h'], ['exists', ['%d/g', '%d/h']], ['exists', ['%d/g', '%d/f']], ['rename', '%d/g', '%d/h'], ['rename', '%d/g', '%d/h', true], ['exists', '%d/g']],
        'links' => [['dumpFile', '%d/f', 'one'], ['symlink', '%d/f', '%d/link'], ['readlink', '%d/link'], ['readlink', '%d/f'], ['readlink', '%d/link', true], ['hardlink', '%d/f', ['%d/h1', '%d/h2']], ['readFile', '%d/h2']],
        'mirror' => [['dumpFile', '%d/a/x/f', 'one'], ['dumpFile', '%d/b/old', 'old'], ['mirror', '%d/a', '%d/b'], ['exists', ['%d/b/x/f', '%d/b/old']], ['mirror', '%d/a', '%d/b', null, ['delete' => true]], ['exists', '%d/b/old'], ['readFile', '%d/b/x/f']],
        'modes_and_times' => [['touch', '%d/f', 1000, 2000], ['chmod', '%d/f', 0o640], ['chmod', ['%d/f'], 0o666, 0o022, true], ['touch', ['%d/g', '%d/h']], ['exists', ['%d/g', '%d/h']]],
        'paths' => [['isAbsolutePath', '/a'], ['isAbsolutePath', 'a'], ['makePathRelative', '/a/b', '/a/c/d'], ['MAKEPATHRELATIVE', '/a', '/a'], ['makePathRelative', '/a', 'b']],
        'refused' => [['readFile', '%d/none'], ['copy', '%d/none', '%d/f'], ['dumpFile', '%d/f', ['a']], ['remove', null], ['exists', 1.5], ['rename', '%d/none', '%d/f'], ['chown', '%d/none', 0]],
    ];
    $run = static function (array $calls): array {
        $dir = sys_get_temp_dir().'/files-by-name';
        $filesystem = new \Symfony\Component\Filesystem\Filesystem();
        $filesystem->remove($dir);
        $filesystem->mkdir($dir);
        $place = static function (mixed $value) use (&$place, $dir): mixed {
            return match (true) {
                \is_string($value) => str_replace('%d', $dir, $value),
                \is_array($value) => array_map($place, $value),
                $value instanceof \ArrayObject => new \ArrayObject($place($value->getArrayCopy())),
                default => $value,
            };
        };
        $recorded = [];
        foreach ($calls as $call) {
            $arguments = \array_slice($call, 1);
            try {
                $result = $filesystem->{$call[0]}(...$place($arguments));
            } catch (\Throwable $e) {
                $path = $e instanceof \Symfony\Component\Filesystem\Exception\IOException ? $e->getPath() : null;
                $result = [$e::class, preg_replace('/, called in .*$/', '', $e->getMessage()), $path];
            }
            $recorded[] = [$call[0], $arguments, json_decode(str_replace($dir, '%d', json_encode($result, \JSON_UNESCAPED_SLASHES)), true)];
        }
        $filesystem->remove($dir);

        return $recorded;
    };

    return array_map(static fn (array $calls) => static fn () => $run($calls), $calls);
}

/**
 * Calls of the methods of a UnicodeString, each on the string that the call
 * before it gave; "%upper" stands for a callback. tests/objects_by_name.rs
 * reads the calls from the recorded file.
 */
function strings(): array
{
    $calls = [
        'case' => ['Été à la PLAGE', ['lower'], ['title', true], ['snake'], ['camel'], ['length'], ['upper'], ['__toString']],
        'parts' => ['one, two, three', ['split', ', '], ['after', 'one, '], ['before', ', ', true], ['indexOf', 'o'], ['slice', 1, 2], ['bytesAt', 0], ['toString']],
        'spaces' => ['  a  word  ', ['collapseWhitespace'], ['padBoth', 10, '*'], ['trim', '*'], ['truncate', 4, '…', true], ['ensureEnd', '!'], ['repeat', 2], ['reverse'], ['wordwrap', 3, '/', true]],
        'questions' => ['Hello', ['isEmpty'], ['startsWith', ['x', 'He']], ['containsAny', 'll'], ['equalsTo', 'hello'], ['match', '/l(?<rest>.*)/'], ['ignoreCase'], ['equalsTo', 'hello'], ['width'], ['jsonSerialize']],
        'other_classes' => ['é', ['codePointsAt', 0], ['toCodePointString'], ['normalize', 4], ['toByteString'], ['isUtf8'], ['length'], ['toUnicodeString']],
        'callback' => ['a-b', ['replaceMatches', '/b/', '%upper'], ['replaceMatches', '/-/', '+'], ['REPLACE', 'a', 'c']],
        'refused' => ['a', ['repeat', -1], ['slice', 'x'], ['replace', 'a'], ['append', []], ['normalize', 99], ['none']],
    ];
    $shown = static function (mixed $value) use (&$shown): mixed {
        return match (true) {
            $value instanceof \Symfony\Component\String\AbstractString => [$value::class, (string) $value],
            \is_array($value) => array_map($shown, $value),
            default => $value,
        };
    };
    $run = static function (string $text, array ...$calls) use ($shown): array {
        $string = new \Symfony\Component\String\UnicodeString($text);
        $recorded = [$text];
        foreach ($calls as $call) {
            $arguments = array_map(static fn ($argument) => '%upper' === $argument ? static fn (array $m) => strtoupper($m[0]) : $argument, \array_slice($call, 1));
            try {
                $result = $string->{$call[0]}(...$arguments);
                if ($result instanceof \Symfony\Component\String\AbstractString) {
                    $string = $result;
                }
                $result = $shown($result);
            } catch (\Throwable $e) {
                $result = [$e::class, preg_replace('/(, called in | in \S+ on line ).*?( and|$)/', '$2', $e->getMessage())];
            }
            $recorded[] = [$call[0], \array_slice($call, 1), $result];
        }

        return $recorded;
    };

    return array_map(static fn (array $calls) => static fn () => $run(...$calls), $calls);
}

/** A loader of an application for the resources `NAME.shop`. */
final class ShopLoader extends \Symfony\Component\Config\Loader\Loader
{
    public function load(mixed $resource, ?string $type = null): mixed
    {
        return match ($resource) {
            'refused.shop' => throw new \DomainException('No such shop.', 7, new \LogicException('The cause.')),
            'routes.shop' => $this->routes(),
            'own.shop' => $this->ownRoutes(),
            'post.shop' => $this->postRoutes(),
            'imports.shop' => ['imported', $this->getResolver()->resolve('other.shop', 'shop')->load('other.shop')],
            default => [$resource, $type],
        };
    }

    public function supports(mixed $resource, ?string $type = null): bool
    {
        if ('broken' === $resource) {
            throw new \DomainException('The file is broken.', 8);
        }

        return \is_string($resource) && str_ends_with($resource, '.shop');
    }

    private function ownRoutes(): ShopRoutes
    {
        $routes = new ShopRoutes();
        $routes->add('first', new Route('/first'));
        $routes->add('own', new Route('/own', ['x' => 1]), 3);
        $routes->addAlias('other', 'own')->setDeprecated('shop', '1.0', 'Not %alias_id%.');

        return $routes;
    }

    private function postRoutes(): \Symfony\Component\Routing\RouteCollection
    {
        $routes = $this->routes();
        $routes->get('shop')->setMethods(['POST']);

        return $routes;
    }

    private function routes(): \Symfony\Component\Routing\RouteCollection
    {
        $routes = new \Symfony\Component\Routing\RouteCollection();
        $routes->add('shop', new \Symfony\Component\Routing\Route('/shop'));

        return $routes;
    }
}

/** A collection of an application, with a route of its own class. */
final class ShopRoutes extends \Symfony\Component\Routing\RouteCollection
{
}

/** What the getters of a route give. */
function route_values(\Symfony\Component\Routing\Route $route): array
{
    return [$route->getPath(), $route->getHost(), $route->getSchemes(), $route->getMethods(), $route->getDefaults(),
        $route->getRequirements(), $route->getOptions(), $route->getCondition()];
}

/** The loaders of Config and Routing with a loader that an application wrote. */
function loaders(): array
{
    $make = static function (string $class, mixed ...$arguments): object {
        $loader = new ShopLoader();

        return new $class(new \Symfony\Component\Config\Loader\LoaderResolver([$loader]), ...$arguments);
    };
    $config = \Symfony\Component\Config\Loader\DelegatingLoader::class;
    $routing = \Symfony\Component\Routing\Loader\DelegatingLoader::class;
    $router = static function () use ($make, $routing) {
        $container = new \Symfony\Component\DependencyInjection\Container();
        $container->set('routing.loader', $make($routing));

        return new \Symfony\Component\Routing\DependencyInjection\Router($container, 'post.shop');
    };
    $load = static fn (string $class, mixed $resource, ?string $type = null) => static fn () => $make($class)->load($resource, $type);
    $thrown = static fn (string $class, mixed $resource) => static function () use ($make, $class, $resource) {
        try {
            $make($class)->load($resource);
        } catch (\Exception $e) {
            return [$e::class, $e->getMessage(), $e->getCode(), $e->getPrevious() ? [$e->getPrevious()::class, $e->getPrevious()->getMessage()] : null];
        }
    };

    return [
        'load' => $load($config, 'a.shop', 'some'),
        'load_without_a_type' => $load($config, 'a.shop'),
        'load_an_unknown_resource' => $load($config, 'a.other', 'some'),
        'import_with_the_resolver' => $load($config, 'imports.shop'),
        'load_throws' => $thrown($config, 'refused.shop'),
        'supports_throws' => $thrown($config, 'broken'),
        'routing_load_throws' => $thrown($routing, 'refused.shop'),
        'routing_supports_throws' => $thrown($routing, 'broken'),
        'routes' => static function () use ($make, $routing) {
            $routes = $make($routing, ['a' => 1], ['b' => '2'])->load('routes.shop');
            $route = $routes->get('shop');

            return [$route->getPath(), $route->getOption('a'), $route->getRequirements()];
        },
        'match_a_request' => static fn () => $router()->matchRequest(Request::create('/shop', 'POST')),
        'match_a_request_with_another_method' => static function () use ($router) {
            try {
                $router()->matchRequest(Request::create('/shop'));
            } catch (\Symfony\Component\Routing\Exception\MethodNotAllowedException $e) {
                return $e->getAllowedMethods();
            }
        },
        'supports' => static fn () => [$make($config)->supports('a.shop'), $make($config)->supports('a.other'), $make($config)->supports(null)],
        'the_same_object' => static function () {
            $loader = new ShopLoader();
            $resolver = new \Symfony\Component\Config\Loader\LoaderResolver();
            $resolver->addLoader($loader);

            return [$loader === $resolver->resolve('a.shop'), $loader === $resolver->getLoaders()[0], $resolver->resolve('a.other')];
        },
        'a_route' => static function () {
            $route = new Route('/shop/{id<\d+>?5}', ['a' => 1], ['b' => '^x$'], ['c' => true], '{sub}.example.org', 'HTTPS', ['get', 'post'], 'c == 1');
            $seen = [route_values($route), $route->hasScheme('https'), $route->hasOption('c'), $route->getOption('none'),
                $route->getDefault('id'), $route->hasDefault('none'), $route->getRequirement('id'), $route->hasRequirement('none')];
            $same = $route->setPath('new/{x}')->setHost(null)->setSchemes([])->setMethods('put')->setOption('d', 2)
                ->addOptions(['e' => 3])->setDefault('f', null)->addDefaults(['g' => 4])->setRequirement('x', '[a-z]')
                ->addRequirements(['y' => 'z'])->addCondition('d == 2');
            $seen[] = [$same === $route, route_values($route)];
            $route->setOptions(['only' => 1])->setDefaults(['one' => 1])->setRequirements(['r' => 's'])->setCondition('');
            $seen[] = route_values($route);

            return $seen;
        },
        'a_compiled_route' => static function () {
            $compiled = (new Route('/shop/{id}/{name}', ['name' => 'x'], ['id' => '\d+'], [], '{sub}.example.org'))->compile();

            return [$compiled::class, $compiled->getStaticPrefix(), $compiled->getRegex(), $compiled->getHostRegex(), $compiled->getTokens(),
                $compiled->getHostTokens(), $compiled->getVariables(), $compiled->getPathVariables(), $compiled->getHostVariables()];
        },
        'an_empty_requirement' => static fn () => (new Route('/'))->setRequirement('a', '^$'),
        'a_route_without_an_array' => static fn () => new Route('/', 'text'),
        'a_collection' => static function () {
            $routes = new RouteCollection();
            $routes->add('first', new Route('/first'));
            $routes->add('second', $second = new Route('/second'), 5);
            $routes->add('third', new Route('/third'));
            $seen = [count($routes), $routes->count(), array_keys($routes->all()), $routes->get('second') === $second,
                $routes->get('first') === $routes->all()['first'], $routes->get('none'), $routes->getPriority('second'), $routes->getPriority('first')];
            foreach ($routes as $name => $route) {
                $seen[] = [$name, $route->getPath()];
            }
            foreach ($routes->getIterator() as $name => $route) {
                $seen[] = [$name, $route->getPath()];
            }
            $routes->remove(['first', 'none']);
            $routes->remove('third');
            $seen[] = array_keys($routes->all());

            return $seen;
        },
        'a_shared_route' => static function () {
            $routes = new RouteCollection();
            $routes->add('a', $a = new Route('/a'));
            $a->setPath('/changed');
            $seen = [$routes->get('a')->getPath()];
            $routes->get('a')->setHost('example.org');
            $seen[] = $a->getHost();
            $routes->addPrefix('/below', ['d' => 1], ['r' => 'x']);
            $seen[] = route_values($a);
            $others = new RouteCollection();
            $others->addCollection($routes);
            $a->setMethods('GET');
            $seen[] = [$others->get('a')->getMethods(), $others->get('a') === $a];
            $others->addNamePrefix('p_');
            $seen[] = [array_keys($others->all()), $others->get('p_a') === $a, array_keys($routes->all())];
            $copy = clone $routes;
            $copy->get('a')->setPath('/copy');
            $seen[] = [$a->getPath(), $copy->get('a')->getPath()];
            $routes->add('a', new Route('/other'));
            $a->setPath('/gone');
            $seen[] = $routes->get('a')->getPath();

            return $seen;
        },
        'changes_of_all_routes' => static function () {
            $routes = new RouteCollection();
            $routes->add('a', new Route('/a'));
            $routes->add('b', new Route('/b', condition: 'x'));
            $routes->setHost('{h}.org', ['h' => 'shop'], ['h' => 'shop|home']);
            $routes->addDefaults(['d' => 1]);
            $routes->addRequirements(['r' => 'x']);
            $routes->addOptions(['o' => 2]);
            $routes->setSchemes('https');
            $routes->setMethods(['POST', 'put']);
            $routes->addCondition('y');
            $seen = array_map(route_values(...), $routes->all());
            $routes->setCondition(null);
            $seen[] = $routes->get('b')->getCondition();

            return $seen;
        },
        'an_alias' => static function () {
            $routes = new RouteCollection();
            $routes->add('a', new Route('/a'));
            $alias = $routes->addAlias('b', 'a');
            $seen = [$alias->getId(), $alias->isDeprecated(), $routes->get('b') === $routes->get('a'), $routes->getAlias('none')];
            $alias->setDeprecated('shop', '1.0', 'Not %alias_id%.');
            $seen[] = [$routes->getAlias('b')->isDeprecated(), $routes->getAliases()['b']->getDeprecation('b'), array_keys($routes->getAliases())];

            return $seen;
        },
        'an_alias_of_itself' => static fn () => (new RouteCollection())->addAlias('a', 'a'),
        'a_circular_alias' => static function () {
            $routes = new RouteCollection();
            $routes->addAlias('a', 'b');
            $routes->addAlias('b', 'a');
            $routes->get('a');
        },
        'no_route' => static fn () => (new RouteCollection())->add('a', new \stdClass()),
        'the_request_of_a_context' => static function () {
            $context = new RequestContext();
            $same = $context->fromRequest(Request::create('https://example.org:8443/a/b?c=d', 'PUT'));

            return [$same === $context, $context->getScheme(), $context->getHost(), $context->getHttpPort(), $context->getHttpsPort(),
                $context->getPathInfo(), $context->getQueryString(), $context->getMethod(), $context->getBaseUrl()];
        },
        'own_collection_of_a_loader' => static function () use ($make, $routing) {
            $routes = $make($routing, ['a' => 1])->load('own.shop');

            return [array_map(route_values(...), $routes->all()), $routes->getPriority('own'), $routes->getAlias('other')->getId(),
                $routes->getAlias('other')->getDeprecation('other')];
        },
        'not_a_loader' => static fn () => (new \Symfony\Component\Config\Loader\LoaderResolver())->addLoader(new \stdClass()),
        'not_a_resolver' => static fn () => new $config(new \stdClass()),
    ];
}

/** A cache file and its resources, made with `new`. */
function config_caches(): array
{
    $file = static function (string $name, string $content = ''): string {
        $file = sys_get_temp_dir().'/objects_by_name_'.$name;
        array_map(static fn (string $suffix) => @unlink($file.$suffix), ['', '.meta', '.meta.json']);
        if ('' !== $content) {
            file_put_contents($file, $content);
        }

        return $file;
    };

    return [
        'a_cache_with_a_resource' => static function () use ($file) {
            $resource = $file('with_a_resource.txt', 'text');
            touch($resource, time() - 100);
            $path = $file('with_a_resource.cache');
            $cache = new \Symfony\Component\Config\ConfigCache($path, true);
            $steps = [$path === $cache->getPath(), $cache->isFresh(), $cache->write('<content>', [new FileResource($resource)]), $cache->isFresh(), file_get_contents($path)];
            touch($resource, time() + 100);

            return [...$steps, $cache->isFresh(), $cache instanceof \Symfony\Component\Config\ConfigCacheInterface];
        },
        'a_cache_without_debug' => static function () use ($file) {
            $path = $file('without_debug.cache');
            $cache = new \Symfony\Component\Config\ConfigCache($path, false);

            return [$cache->isFresh(), $cache->write('<content>'), $cache->isFresh(), file_exists($path.'.meta')];
        },
        'a_file_resource' => static function () use ($file) {
            $path = $file('resource.txt', 'text');
            touch($path, time() - 100);
            $resource = new FileResource($path);
            $restored = unserialize(serialize($resource));

            return [
                $resource::class,
                realpath($path) === (string) $resource,
                $resource->getResource() === $restored->getResource(),
                $restored::class,
                $resource->isFresh(time()),
                $resource->isFresh(0),
                $resource instanceof \Symfony\Component\Config\Resource\SelfCheckingResourceInterface,
            ];
        },
        'a_file_that_is_not_there' => static fn () => new FileResource('/objects_by_name/not_there'),
    ];
}

$cases = ['config' => config_caches(...), 'filesystem' => files(...), 'password-hasher' => passwords(...), 'routing' => loaders(...), 'cache' => caches(...), 'translation' => translations(...), 'event-dispatcher' => events(...), 'mailer' => mails(...), 'mime' => emails(...), 'twig-bridge' => twig_extensions(...), 'messenger' => messages(...), 'security-bundle' => security(...), 'string' => strings(...), 'validator' => constraints(...), 'workflow' => workflows(...)][$argv[1]]();
$recorded = [];
foreach ($cases as $name => $case) {
    $recorded[] = ['name' => $name, 'outcome' => typed_call($case)];
}
echo json_encode($recorded, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
