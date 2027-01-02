<?php
// Form types, a type extension, data transformers, a data mapper, listeners
// and a subscriber of an application's own classes
// (crates/form/tests/data/objects.json). "forms": for each case, what the
// order form gives after its data and the submitted data. "helpers": the
// transformers that an application makes with new. "errors": wrong
// arguments of the builder. "classes": the classes and interfaces of a form.
// Output: crates/form/tests/data/objects.json
// (scripts/record.sh form-objects).

require getenv('ORACLE_AUTOLOAD') ?: '/demo/vendor/autoload.php';

use Symfony\Component\EventDispatcher\EventSubscriberInterface;
use Symfony\Component\Form\AbstractType;
use Symfony\Component\Form\AbstractTypeExtension;
use Symfony\Component\Form\CallbackTransformer;
use Symfony\Component\Form\DataMapperInterface;
use Symfony\Component\Form\DataTransformerInterface;
use Symfony\Component\Form\Exception\TransformationFailedException;
use Symfony\Component\Form\Extension\Core\DataMapper\DataMapper;
use Symfony\Component\Form\Extension\Core\DataTransformer\MoneyToLocalizedStringTransformer;
use Symfony\Component\Form\Extension\Core\DataTransformer\PercentToLocalizedStringTransformer;
use Symfony\Component\Form\Extension\Core\Type\ButtonType;
use Symfony\Component\Form\Extension\Core\Type\FormType;
use Symfony\Component\Form\Extension\Core\Type\SubmitType;
use Symfony\Component\Form\Extension\Core\Type\TextType;
use Symfony\Component\Form\FormBuilderInterface;
use Symfony\Component\Form\FormError;
use Symfony\Component\Form\FormEvent;
use Symfony\Component\Form\FormEvents;
use Symfony\Component\Form\FormInterface;
use Symfony\Component\Form\Forms;
use Symfony\Component\Form\FormView;
use Symfony\Component\Form\ReversedTransformer;
use Symfony\Component\OptionsResolver\OptionsResolver;

final class CentsTransformer implements DataTransformerInterface
{
    public function transform(mixed $value): mixed
    {
        return null === $value ? '' : $value.' cents';
    }

    public function reverseTransform(mixed $value): mixed
    {
        if ('free' === $value) {
            throw new TransformationFailedException('Not a price.', 3, null, 'The price {{ p }} is wrong.', ['{{ p }}' => $value]);
        }
        if ('broken' === $value) {
            throw new DomainException('No prices today.', 5);
        }

        return null === $value ? null : str_replace(' cents', '', $value);
    }
}

final class AmountType extends AbstractType
{
    public function buildForm(FormBuilderInterface $builder, array $options): void
    {
        $builder->addModelTransformer(new CentsTransformer());
    }

    public function getParent(): string
    {
        return TextType::class;
    }
}

final class OrderSubscriber implements EventSubscriberInterface
{
    public static function getSubscribedEvents(): array
    {
        return [
            FormEvents::PRE_SUBMIT => 'preSubmit',
            FormEvents::SUBMIT => [['first', 1], ['second', 5]],
            FormEvents::POST_SUBMIT => ['postSubmit', 2],
        ];
    }

    public function preSubmit(FormEvent $event): void
    {
        $data = $event->getData();
        $data['note'] = trim($data['note'] ?? 'none').'!';
        $event->setData($data);
    }

    public function first(FormEvent $event): void
    {
        $event->setData($event->getData() + ['events' => ($event->getData()['seen'] ?? '').'first']);
    }

    public function second(FormEvent $event): void
    {
        $event->setData($event->getData() + ['seen' => 'second,']);
    }

    public function postSubmit(FormEvent $event): void
    {
        $form = $event->getForm();
        if ('bad!' === $form->get('note')->getData()) {
            $form->get('note')->addError(new FormError('A bad note.', null, ['%n%' => 'bad']));
        }
    }
}

final class OrderType extends AbstractType implements DataMapperInterface
{
    public function configureOptions(OptionsResolver $resolver): void
    {
        $resolver->setDefaults(['currency' => 'EUR', 'locked' => false]);
        $resolver->setAllowedTypes('currency', 'string');
    }

    public function buildForm(FormBuilderInterface $builder, array $options): void
    {
        $builder
            ->add('amount', AmountType::class, ['label' => $options['currency'], 'required' => false])
            ->add('note', TextType::class, ['hint' => 'Say something'])
            ->add('old', TextType::class)
            ->remove('old')
            ->setAttribute('kind', 'order')
            ->setDataMapper($this)
            ->addEventSubscriber(new OrderSubscriber())
            ->addEventListener(FormEvents::PRE_SET_DATA, static function (FormEvent $event) use ($options): void {
                if (($event->getData()['gift'] ?? false) && !$options['locked']) {
                    $event->getForm()->add('card', TextType::class, ['mapped' => false, 'data' => 'Dear '.$event->getForm()->getName()]);
                }
            })
        ;
        $builder->get('note')->addViewTransformer(new CallbackTransformer(
            static fn ($value) => strtoupper((string) $value),
            static fn ($value) => strtolower((string) $value),
        ));
    }

    public function buildView(FormView $view, FormInterface $form, array $options): void
    {
        $view->vars['currency'] = $options['currency'];
        $view->vars['kind'] = $form->getConfig()->getAttribute('kind');
    }

    public function finishView(FormView $view, FormInterface $form, array $options): void
    {
        $view->children['amount']->vars['attr']['data-currency'] = $options['currency'];
    }

    public function mapDataToForms(mixed $viewData, Traversable $forms): void
    {
        $forms = iterator_to_array($forms);
        $forms['amount']->setData($viewData['amount'] ?? null);
        $forms['note']->setData('note:'.implode(',', array_keys($forms)));
    }

    public function mapFormsToData(Traversable $forms, mixed &$viewData): void
    {
        $forms = iterator_to_array($forms);
        $viewData['amount'] = $forms['amount']->getData();
        $viewData['note'] = $forms['note']->getData();
    }

    public function getBlockPrefix(): string
    {
        return 'shop_order';
    }
}

final class HintExtension extends AbstractTypeExtension
{
    public static function getExtendedTypes(): iterable
    {
        yield FormType::class;
    }

    public function configureOptions(OptionsResolver $resolver): void
    {
        $resolver->setDefault('hint', null);
        $resolver->setAllowedTypes('hint', ['null', 'string']);
    }

    public function buildView(FormView $view, FormInterface $form, array $options): void
    {
        $view->vars['hint'] = $options['hint'];
    }
}

$factory = Forms::createFormFactoryBuilder()
    ->addType(new OrderType())
    ->addType(new AmountType())
    ->addTypeExtension(new HintExtension())
    ->getFormFactory();

function attempt(callable $call): array
{
    try {
        return ['gives' => $call()];
    } catch (Throwable $e) {
        return ['class' => $e::class, 'message' => preg_replace('/, called in .*$/', '', $e->getMessage()), 'code' => $e->getCode()];
    }
}

function state(FormInterface $form): array
{
    $view = $form->createView();

    return [
        'data' => $form->getData(),
        'fields' => array_keys($form->all()),
        'view_data' => array_map(static fn ($child) => $child->getViewData(), $form->all()),
        'synchronized' => array_map(static fn ($child) => $child->isSynchronized(), $form->all()),
        'errors' => array_map(static fn ($error) => $error->getMessage(), iterator_to_array($form->getErrors(true))),
        'block_prefixes' => $view->vars['block_prefixes'],
        'kind' => $view->vars['kind'],
        'currency' => $view->vars['currency'],
        'hint' => $view->children['note']->vars['hint'],
        'label' => $view->children['amount']->vars['label'],
        'attr' => $view->children['amount']->vars['attr'],
        'amount_prefixes' => $view->children['amount']->vars['block_prefixes'],
    ];
}

$cases = [
    'defaults' => [null, [], null],
    'currency' => [['amount' => 5], ['currency' => 'JPY'], null],
    'gift' => [['amount' => 5, 'gift' => true], [], null],
    'locked_gift' => [['gift' => true], ['locked' => true], null],
    'submitted' => [['amount' => 5], [], ['amount' => '7 cents', 'note' => ' HELLO ']],
    'bad_note' => [[], [], ['amount' => '7', 'note' => 'BAD']],
    'not_a_price' => [[], [], ['amount' => 'free', 'note' => 'x']],
    'own_exception' => [[], [], ['amount' => 'broken', 'note' => 'x']],
    'wrong_option' => [[], ['currency' => 7], null],
    'unknown_option' => [[], ['color' => 7], null],
];
$results = ['forms' => [], 'helpers' => [], 'errors' => [], 'classes' => []];
foreach ($cases as $name => [$data, $options, $submitted]) {
    $results['forms'][$name] = attempt(static function () use ($factory, $data, $options, $submitted) {
        $form = $factory->createNamed('order', OrderType::class, $data, $options);
        if (null !== $submitted) {
            $form->submit($submitted);
        }

        return state($form);
    });
}

$callback = new CallbackTransformer(static fn ($v) => $v * 2, static fn ($v) => throw new TransformationFailedException('No way back.'));
$helpers = [
    'callback' => static fn () => $callback->transform(4),
    'callback_fails' => static fn () => $callback->reverseTransform(4),
    'reversed' => static fn () => (new ReversedTransformer(new CentsTransformer()))->reverseTransform('9'),
    'money' => static fn () => (new MoneyToLocalizedStringTransformer(2, false, \NumberFormatter::ROUND_HALFUP, 100))->transform(12345),
    'money_back' => static fn () => (new MoneyToLocalizedStringTransformer(2, false, \NumberFormatter::ROUND_HALFUP, 100, null, 'integer'))->reverseTransform('12.34'),
    'percent' => static fn () => (new PercentToLocalizedStringTransformer(1))->transform(0.125),
    'not_a_callable' => static fn () => new CallbackTransformer('no_such_function_', 'strtolower'),
    'not_a_transformer' => static fn () => new ReversedTransformer(new DataMapper()),
];
foreach ($helpers as $name => $call) {
    $results['helpers'][$name] = attempt($call);
}

$builder = $factory->createNamedBuilder('plain', FormType::class);
$errors = [
    'listener' => static fn () => $builder->addEventListener('form.submit', 5),
    'subscriber' => static fn () => $builder->addEventSubscriber(new DataMapper()),
    'transformer' => static fn () => $builder->addModelTransformer(new DataMapper()),
    'mapper' => static fn () => $builder->setDataMapper(new CentsTransformer()),
    'child' => static fn () => $builder->get('missing'),
];
foreach ($errors as $name => $call) {
    $results['errors'][$name] = attempt($call);
}

// The classes and interfaces that code asks a form for with instanceof.
$classes = ['ArrayAccess', 'Countable', 'IteratorAggregate', 'Symfony\\Component\\Form\\Button', 'Symfony\\Component\\Form\\ClearableErrorsInterface', 'Symfony\\Component\\Form\\ClickableInterface', 'Symfony\\Component\\Form\\Form', 'Symfony\\Component\\Form\\FormInterface', 'Symfony\\Component\\Form\\SubmitButton', 'Traversable'];
$types = ['form' => FormType::class, 'button' => ButtonType::class, 'submit' => SubmitType::class];
foreach ($types as $name => $type) {
    $form = $factory->createNamed('root')->add('child', $type)->get('child');
    $results['classes'][$name] = array_values(array_filter($classes, static fn ($class) => $form instanceof $class));
}
echo json_encode($results, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
