//! Services that a booted kernel makes from their class registry
//! constructors: the `secrets:*`, `assets:install` and
//! `translation:extract` commands with what they take, the JSON manifest
//! version strategy of an asset package, and the mailer's default headers,
//! DKIM signer, S/MIME signer and S/MIME encrypter, and the HTML
//! sanitizers with the form option that uses them.
//!
//! The kernels build their containers on the class registries of recorded
//! functional installs (`functional_app.rs`), with the classes added that
//! the install of the recording did not have.
//!
//! Upstream: none

use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::dependency_injection::configuration::Platform;
use php2rs_rustfony_framework_bundle::html_sanitizer_services::HtmlSanitizerObject;
use symfony_asset::service_object::PackagesObject;
use symfony_config::loader::LoaderInterface;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{BundleClasses, BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::{SharedContainer, lock};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_form::dependency_injection::services::form_factory_of;
use symfony_form::extension::core::types::text_type;
use symfony_form::extension::html_sanitizer::TextTypeHtmlSanitizerExtension;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelInterface, KernelSubclass};
use symfony_mailer::SharedMessage;
use symfony_mailer::dependency_injection::transport_of;
use symfony_mime::Email;
use symfony_mime::part::Body;

use crate::functional_app::recorded_kernel_parts;

const REPOSITORY: &str = "App\\CertificateRepository";
const REPOSITORY_INTERFACE: &str =
    "Symfony\\Component\\Mailer\\EventListener\\SmimeCertificateRepositoryInterface";

/// A kernel with `FrameworkBundle` and the given configuration of it.
struct ServicesKernel {
    project_dir: String,
    framework: PhpArray,
    /// The private services the test gets: each has the public alias
    /// `app.<id>`.
    public: Vec<&'static str>,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    platform: Platform,
}

impl KernelSubclass for ServicesKernel {
    fn class(&self) -> &'static str {
        "App\\ServicesKernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        let mut bundles: Vec<Arc<dyn BundleInterface>> =
            vec![Arc::new(FrameworkBundle::new(self.platform.clone()))];
        let configures = |option: &str| self.framework.get(&Key::from(option)).is_some();
        if configures("assets") {
            bundles.push(Arc::new(symfony_asset::bundle::AssetBundle::bundle()));
        }
        if configures("html_sanitizer") {
            bundles.push(Arc::new(
                symfony_html_sanitizer::bundle::HtmlSanitizerBundle::bundle(),
            ));
        }
        Ok(bundles)
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let mut container = lock(container);
        container.register("logger", Some("Psr\\Log\\NullLogger"))?;
        container.register(REPOSITORY, Some(REPOSITORY))?;
        container.load_from_extension("framework", Some(self.framework.clone()))?;
        for id in &self.public {
            container
                .set_alias(&format!("app.{id}"), *id)?
                .set_public(true);
        }
        Ok(())
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `new Email()` listeners: their class, with what a container reflects of
/// it (`getSubscribedEvents()`).
fn listener(name: &str, listener: impl Into<Value>) -> ClassMetadata {
    ClassMetadata::class(&format!(
        "Symfony\\Component\\Mailer\\EventListener\\{name}"
    ))
    .with_interfaces(&["Symfony\\Component\\EventDispatcher\\EventSubscriberInterface"])
    .with_method(MethodMetadata::public("onMessage"))
    .with_method(
        MethodMetadata::public("getSubscribedEvents")
            .with_static(true)
            .with_return_type("array")
            .with_returns(Value::Array(php_array![
                "Symfony\\Component\\Mailer\\Event\\MessageEvent" => listener.into(),
            ])),
    )
}

/// The certificate of every recipient.
fn certificate_repository() -> ClassMetadata {
    ClassMetadata::class(REPOSITORY)
        .with_interfaces(&[REPOSITORY_INTERFACE])
        .with_method(MethodMetadata::public("findCertificatePathFor"))
        .with_constructor(|_| {
            Ok(ServiceObject::new(REPOSITORY)
                .implements(REPOSITORY_INTERFACE)
                .method("findCertificatePathFor", |_, _| {
                    Ok(Value::from(fixture("sign.crt")))
                })
                .into_value())
        })
}

/// A certificate or a key of symfony/mailer's tests.
fn fixture(name: &str) -> String {
    format!(
        "{}/../mailer/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// The booted kernel of the test `name`, on the classes of the recorded
/// test case `test_case`; `None`, with a note, without `upstream/`.
fn boot(
    name: &str,
    test_case: &str,
    framework: &PhpArray,
    public: &[&'static str],
) -> Option<Arc<AppKernel<ServicesKernel>>> {
    let Some((mut classes, bundle_classes, platform)) = recorded_kernel_parts(test_case) else {
        eprintln!("skipped: upstream/ is not fetched");
        return None;
    };
    let project_dir = std::env::temp_dir()
        .join(format!("symfony-rs-services-{name}-{}", std::process::id()))
        .to_string_lossy()
        .replace('\\', "/");
    let _ = std::fs::remove_dir_all(&project_dir);
    std::fs::create_dir_all(&project_dir).unwrap();

    classes.add_implementation(ClassMetadata::interface(REPOSITORY_INTERFACE));
    classes.add_implementation(certificate_repository());
    if test_case == "Mailer" {
        for class in [
            listener("MessageListener", "onMessage"),
            listener("DkimSignedMessageListener", php_array!["onMessage", -128]),
            listener("SmimeSignedMessageListener", php_array!["onMessage", -128]),
            listener(
                "SmimeEncryptedMessageListener",
                php_array!["onMessage", -128],
            ),
        ] {
            classes.add_implementation(class);
        }
        symfony_mailer::dependency_injection::register_classes(&mut classes);
        symfony_mime::dependency_injection::register_classes(&mut classes);
    } else {
        php2rs_rustfony_framework_bundle::asset_services::register_classes(&mut classes);
        php2rs_rustfony_framework_bundle::html_sanitizer_services::register_classes(&mut classes);
        let mut form = ClassRegistry::new();
        symfony_form::dependency_injection::register_classes(&mut form);
        for class in [
            TextTypeHtmlSanitizerExtension::CLASS,
            "Symfony\\Component\\Form\\ChoiceList\\Factory\\CachingFactoryDecorator",
            "Symfony\\Component\\Form\\ChoiceList\\Factory\\DefaultChoiceListFactory",
            "Symfony\\Component\\Form\\ChoiceList\\Factory\\PropertyAccessDecorator",
            "Symfony\\Component\\Form\\EnumFormTypeGuesser",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\ColorType",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType",
            "Symfony\\Component\\Form\\Extension\\Core\\Type\\TransformationFailureExtension",
            "Symfony\\Component\\Form\\Extension\\DependencyInjection\\DependencyInjectionExtension",
            "Symfony\\Component\\Form\\Extension\\HttpFoundation\\HttpFoundationRequestHandler",
            "Symfony\\Component\\Form\\Extension\\HttpFoundation\\Type\\FormTypeHttpFoundationExtension",
            "Symfony\\Component\\Form\\Extension\\Validator\\Type\\FormTypeValidatorExtension",
            "Symfony\\Component\\Form\\Extension\\Validator\\Type\\RepeatedTypeValidatorExtension",
            "Symfony\\Component\\Form\\Extension\\Validator\\Type\\SubmitTypeValidatorExtension",
            "Symfony\\Component\\Form\\Extension\\Validator\\Type\\UploadValidatorExtension",
            "Symfony\\Component\\Form\\Extension\\Validator\\ValidatorTypeGuesser",
            "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapper",
            "Symfony\\Component\\Form\\FormFactory",
            "Symfony\\Component\\Form\\FormRegistry",
            "Symfony\\Component\\Form\\ResolvedFormTypeFactory",
            "Symfony\\Component\\Form\\Util\\ServerParams",
        ] {
            let class = form.class(class).unwrap();
            classes.add_implementation((*class).clone());
        }
    }

    let mut configuration = php_array![
        "secret" => "S3CRET",
        "http_method_override" => false,
        "handle_all_throwables" => true,
        "php_errors" => php_array!["log" => true],
    ];
    for (key, value) in framework.iter() {
        configuration.insert(key.clone(), value.clone());
    }
    let kernel = Kernel::create(
        "test",
        // The recording of `TransDebug` has the classes of a kernel without
        // the debug mode only.
        test_case != "TransDebug",
        ServicesKernel {
            project_dir,
            framework: configuration,
            public: public.to_vec(),
            classes: Arc::new(classes),
            bundle_classes,
            platform,
        },
    )
    .unwrap();
    kernel.boot().unwrap();
    Some(kernel)
}

/// The service with the public alias `app.<id>`.
fn service(kernel: &Arc<AppKernel<ServicesKernel>>, id: &str) -> Value {
    kernel
        .get_container()
        .unwrap()
        .get(&format!("app.{id}"), InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// Runs the command `name`: its status and display.
fn run(kernel: &Arc<AppKernel<ServicesKernel>>, name: &str, input: PhpArray) -> (i64, String) {
    let mut application = Application::new(Arc::clone(kernel) as Arc<dyn KernelInterface>).unwrap();
    let mut tester = CommandTester::new(application.find(name).unwrap());
    let status = tester.execute(input, ExecuteOptions::default()).unwrap();
    (status, tester.get_display(false).unwrap())
}

/// The secrets go through the vault of the container, and the local vault
/// reads the kernel's `$_ENV`.
#[test]
fn the_secrets_commands_use_the_vaults_of_the_container() {
    let Some(kernel) = boot("secrets", "TransDebug", &PhpArray::new(), &[]) else {
        return;
    };
    let project_dir = kernel.get_project_dir();
    let file = format!("{project_dir}/value.txt");
    std::fs::write(&file, "the value").unwrap();

    assert_eq!(0, run(&kernel, "secrets:generate-keys", PhpArray::new()).0);
    let set = |options: PhpArray| run(&kernel, "secrets:set", options);
    assert_eq!(
        0,
        set(php_array!["name" => "FOO", "file" => file.as_str()]).0
    );
    assert!(Path::new(&format!("{project_dir}/config/secrets/test")).is_dir());

    let (status, display) = run(&kernel, "secrets:reveal", php_array!["name" => "FOO"]);
    assert_eq!(0, status, "{display}");
    assert!(display.contains("the value"), "{display}");

    assert_eq!(
        0,
        set(php_array!["name" => "FOO", "file" => file.as_str(), "--local" => true]).0
    );
    assert_eq!(
        "FOO='the value'\n",
        std::fs::read_to_string(format!("{project_dir}/.env.test.local")).unwrap()
    );

    kernel
        .globals()
        .env
        .insert(Key::from("FOO"), Value::from("the local value"));
    let (_, display) = run(&kernel, "secrets:list", php_array!["--reveal" => true]);
    assert!(display.contains("the value"), "{display}");
    assert!(display.contains("the local value"), "{display}");

    assert_eq!(
        0,
        run(&kernel, "secrets:remove", php_array!["name" => "FOO"]).0
    );
    let (_, display) = run(&kernel, "secrets:list", PhpArray::new());
    assert!(!display.contains("FOO"), "{display}");
}

#[test]
fn the_assets_install_command_gets_the_project_directory() {
    let Some(kernel) = boot("assets-install", "TransDebug", &PhpArray::new(), &[]) else {
        return;
    };
    let public = format!("{}/public", kernel.get_project_dir());
    std::fs::create_dir_all(&public).unwrap();
    let (status, display) = run(&kernel, "assets:install", PhpArray::new());
    assert_eq!(0, status, "{display}");
    assert!(
        display.contains("No assets were provided by any bundle."),
        "{display}"
    );
}

/// The writer has the dumpers of the container.
#[test]
fn the_translation_extract_command_writes_with_the_writer_of_the_container() {
    let framework = php_array![
        "default_locale" => "en",
        "translator" => php_array!["fallbacks" => php_array!["en"]],
    ];
    let Some(kernel) = boot("extract", "TransDebug", &framework, &[]) else {
        return;
    };
    let project_dir = kernel.get_project_dir();
    std::fs::create_dir_all(format!("{project_dir}/translations")).unwrap();
    std::fs::create_dir_all(format!("{project_dir}/src")).unwrap();
    std::fs::write(
        format!("{project_dir}/src/Greeter.php"),
        "<?php\n$translator->trans('hello.greeter');\n",
    )
    .unwrap();

    let (status, display) = run(
        &kernel,
        "translation:extract",
        php_array!["locale" => "en", "--force" => true, "--format" => "json"],
    );
    assert_eq!(0, status, "{display}");
    let written = std::fs::read_to_string(format!(
        "{project_dir}/translations/messages+intl-icu.en.json"
    ))
    .or_else(|_| std::fs::read_to_string(format!("{project_dir}/translations/messages.en.json")))
    .unwrap();
    assert!(written.contains("hello.greeter"), "{written}");
}

#[test]
fn an_asset_package_reads_the_json_manifest() {
    let manifest = std::env::temp_dir().join(format!(
        "symfony-rs-services-manifest-{}.json",
        std::process::id()
    ));
    std::fs::write(&manifest, r#"{"app.js": "app.123abc.js"}"#).unwrap();
    let framework = php_array![
        "assets" => php_array!["json_manifest_path" => &*manifest.to_string_lossy()],
    ];
    let Some(kernel) = boot("manifest", "TransDebug", &framework, &["assets.packages"]) else {
        return;
    };
    let packages = PackagesObject::of(&service(&kernel, "assets.packages")).unwrap();
    assert_eq!(
        "/app.123abc.js",
        String::from_utf8(packages.get_url(b"app.js", None).unwrap()).unwrap()
    );
}

/// The configured sanitizer and the default one, which removes the
/// attributes that are not safe (`class`), and a text field that uses them.
#[test]
fn the_sanitizers_of_the_container_clean_the_text_of_a_form() {
    let framework = php_array![
        "form" => php_array!["enabled" => true, "csrf_protection" => false],
        "html_sanitizer" => php_array![
            "sanitizers" => php_array![
                "titles" => php_array![
                    "allow_elements" => php_array!["b" => php_array!["class"]],
                    "block_elements" => php_array!["p"],
                    "force_attributes" => php_array!["b" => php_array!["title" => "Bold"]],
                    "max_input_length" => 60,
                ],
            ],
        ],
    ];
    let public = [
        "html_sanitizer",
        "html_sanitizer.sanitizer.titles",
        "form.factory",
    ];
    let Some(kernel) = boot(
        "html-sanitizer",
        "TestServiceContainer",
        &framework,
        &public,
    ) else {
        return;
    };
    let html = r#"<p><b class="x" onclick="y()">Hi</b><script>z()</script></p>"#;
    let sanitizer = |id: &str| HtmlSanitizerObject::of(&service(&kernel, id)).unwrap();
    assert_eq!(
        "<p><b>Hi</b></p>",
        sanitizer("html_sanitizer").sanitize(html)
    );
    assert_eq!(
        r#"<b class="x" title="Bold">Hi</b>"#,
        sanitizer("html_sanitizer.sanitizer.titles").sanitize(html)
    );

    let factory = form_factory_of(&service(&kernel, "form.factory")).unwrap();
    for (name, expected) in [
        (Value::Null, "<p><b>Hi</b></p>"),
        (Value::from("titles"), r#"<b class="x" title="Bold">Hi</b>"#),
    ] {
        let form = factory
            .create(
                text_type::CLASS,
                Value::Null,
                php_array!["sanitize_html" => true, "sanitizer" => name],
            )
            .unwrap();
        form.submit(Value::from(html), true).unwrap();
        assert_eq!(Value::from(expected), form.get_data().unwrap());
    }
}

/// The message as the `null://` transport of the kernel sent it.
fn sent(name: &str, mailer: &PhpArray, encrypt: bool) -> Option<String> {
    let mut configuration = php_array!["dsn" => "null://null", "message_bus" => false];
    for (key, value) in mailer.iter() {
        configuration.insert(key.clone(), value.clone());
    }
    let kernel = boot(
        name,
        "Mailer",
        &php_array!["mailer" => configuration],
        &["mailer.transports"],
    )?;
    let transport = transport_of(&service(&kernel, "mailer.transports")).unwrap();

    let mut message = Email::new(None, None);
    message.from(["sender@example.com"]).unwrap();
    message.to(["recipient@example.com"]).unwrap();
    message.subject("Subject").unwrap();
    message.text(Some(Body::from("hello")), "utf-8").unwrap();
    if encrypt {
        message
            .get_headers_mut()
            .add_text_header("X-SMime-Encrypt", "true")
            .unwrap();
    }
    let sent = transport
        .send(&SharedMessage::from(message), None)
        .unwrap()
        .unwrap();
    Some(String::from_utf8_lossy(&sent.to_string().unwrap()).into_owned())
}

#[test]
fn the_messages_have_the_default_headers() {
    let headers = php_array![
        "headers" => php_array![
            "X-App" => "demo",
            "Cc" => php_array!["one@example.com", "Two <two@example.com>"],
        ],
    ];
    let Some(sent) = sent("headers", &headers, false) else {
        return;
    };
    assert!(sent.contains("X-App: demo\r\n"), "{sent}");
    assert!(
        sent.contains("Cc: one@example.com, Two <two@example.com>\r\n"),
        "{sent}"
    );
}

#[test]
fn the_messages_have_a_dkim_signature() {
    let signer = php_array![
        "dkim_signer" => php_array![
            "key" => format!("file://{}", fixture("sign.key")),
            "domain" => "example.com",
            "select" => "s1",
            "options" => php_array!["header_canon" => "simple"],
        ],
    ];
    let Some(sent) = sent("dkim", &signer, false) else {
        return;
    };
    assert!(sent.contains("DKIM-Signature: "), "{sent}");
    assert!(sent.contains("c=simple/relaxed"), "{sent}");
    assert!(sent.contains("d=example.com"), "{sent}");
}

#[test]
fn the_messages_have_an_smime_signature() {
    let signer = php_array![
        "smime_signer" => php_array![
            "key" => fixture("sign.key"),
            "certificate" => fixture("sign.crt"),
        ],
    ];
    let Some(sent) = sent("smime-sign", &signer, false) else {
        return;
    };
    assert!(sent.contains("multipart/signed"), "{sent}");
}

#[test]
fn the_messages_are_encrypted_with_the_certificate_of_the_repository() {
    let encrypter = php_array!["smime_encrypter" => php_array!["repository" => REPOSITORY]];
    let Some(sent) = sent("smime-encrypt", &encrypter, true) else {
        return;
    };
    assert!(sent.contains("pkcs7-mime"), "{sent}");
    assert!(!sent.contains("hello"), "{sent}");
}
