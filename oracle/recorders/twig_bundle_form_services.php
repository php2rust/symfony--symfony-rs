<?php
// What the form services of a container render (scripts/record.sh
// twig-bundle-form-services; mounts twig/twig from php2rust's twig
// checkout): a form factory with the core types, a form named "form"
// with a TextType child "name" (data "Ann") and a ChoiceType child
// "color" (choices Red => r, Blue => b; data "b"), and a Twig
// environment with FormExtension, TranslationExtension (without a
// translator, as TwigBundle adds it), the bridge's form_div_layout.html.twig
// theme and a FormRenderer runtime, as TwigBundle's form.php wires them.
//
// Records "form": {{ form(form) }} of the form's view.
//
// Output: crates/twig-bundle/tests/data/form_services.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/twig-bridge');

use Symfony\Bridge\Twig\Extension\FormExtension;
use Symfony\Bridge\Twig\Extension\TranslationExtension;
use Symfony\Bridge\Twig\Form\TwigRendererEngine;
use Symfony\Component\Form\Extension\Core\Type\ChoiceType;
use Symfony\Component\Form\Extension\Core\Type\FormType;
use Symfony\Component\Form\Extension\Core\Type\TextType;
use Symfony\Component\Form\FormRenderer;
use Symfony\Component\Form\Forms;
use Twig\Environment;
use Twig\Loader\FilesystemLoader;
use Twig\RuntimeLoader\FactoryRuntimeLoader;

$factory = Forms::createFormFactory();
$form = $factory->createNamedBuilder('form', FormType::class, ['name' => 'Ann', 'color' => 'b'])
    ->add('name', TextType::class)
    ->add('color', ChoiceType::class, ['choices' => ['Red' => 'r', 'Blue' => 'b']])
    ->getForm();

$views = dirname((new ReflectionClass(FormExtension::class))->getFileName(), 2).'/Resources/views/Form';
$twig = new Environment(new FilesystemLoader([$views]), ['strict_variables' => true]);
$twig->addExtension(new FormExtension());
$twig->addExtension(new TranslationExtension());
$twig->addRuntimeLoader(new FactoryRuntimeLoader([
    FormRenderer::class => static fn () => new FormRenderer(new TwigRendererEngine(['form_div_layout.html.twig'], $twig)),
]));

echo json_encode([
    'form' => $twig->createTemplate('{{ form(form) }}')->render(['form' => $form->createView()]),
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
