//! Port of Symfony\Component\ErrorHandler\ErrorRenderer\HtmlErrorRenderer.php.
//!
//! The error page, as HTML: the short "Oops! An Error Occurred" page when
//! debug is off, the full exception page when it is on.
//!
//! Without PHP stack traces (PLAN.md decision 23) the full page shows the
//! frames a [`Throwable`] gives, often none. Not ported:
//! - file excerpts: `fileExcerpt()` highlights PHP source with
//!   `highlight_file()`; the code box of a frame is empty;
//! - the exception properties box: `render()` does not clone the
//!   throwable into a data representation (`FlattenException` has none);
//! - `getAndCleanOutputBuffer()` (PHP output buffers) and
//!   `setTemplate()` (a PHP template file).
//!
//! The full page's header links to the Symfony documentation of the
//! installed `symfony/http-kernel` version, which PHP reads from
//! Composer: here it is the version this port pins, 8.1 (see
//! [`HtmlErrorRenderer::set_docs_version`]).
//!
//! The logs tab reads the `$logger` argument when it is a
//! `DebugLoggerInterface`. That interface is http-kernel's, which depends
//! on this crate, so the renderer takes the part of it the page reads,
//! [`DebugLogger`]; http-kernel's debug loggers implement it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/error-handler ErrorRenderer/HtmlErrorRenderer.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request_stack::RequestStack;

use super::file_link_formatter::FileLinkFormatter;
use super::{ErrorRendererInterface, views};
use crate::exception::flatten_exception::FlattenException;
use crate::throwable::Throwable;
use crate::{Error, php};

const GHOST_GIFT: &str = "M124.00534057617188,5.3606138080358505 C124.40059661865234,4.644828304648399 125.1237564086914,3.712414965033531 123.88127899169922,3.487462028861046 C123.53517150878906,3.3097832053899765 123.18894958496094,2.9953975528478622 122.8432846069336,3.345616325736046 C122.07421112060547,3.649444565176964 121.40750122070312,4.074306473135948 122.2164306640625,4.869479164481163 C122.57514953613281,5.3830065578222275 122.90142822265625,6.503447040915489 123.3077621459961,6.626829609274864 C123.55027770996094,6.210384353995323 123.7774658203125,5.785196766257286 124.00534057617188,5.3606138080358505 zM122.30630493164062,7.336987480521202 C121.60028076171875,6.076864704489708 121.03211975097656,4.72498320043087 120.16796875,3.562500938773155 C119.11695098876953,2.44033907353878 117.04605865478516,2.940566048026085 116.57544708251953,4.387995228171349 C115.95028686523438,5.819030746817589 117.2991714477539,7.527640804648399 118.826171875,7.348545059561729 C119.98493194580078,7.367936596274376 121.15027618408203,7.420116886496544 122.30630493164062,7.336987480521202 zM128.1732177734375,7.379541382193565 C129.67486572265625,7.17823551595211 130.53842163085938,5.287807449698448 129.68344116210938,4.032590612769127 C128.92578125,2.693056806921959 126.74605560302734,2.6463639587163925 125.98509216308594,4.007616028189659 C125.32617950439453,5.108129009604454 124.75428009033203,6.258124336600304 124.14962768554688,7.388818249106407 C125.48638916015625,7.465229496359825 126.8357162475586,7.447416767477989 128.1732177734375,7.379541382193565 zM130.6601104736328,8.991325363516808 C131.17202758789062,8.540884003043175 133.1543731689453,8.009847149252892 131.65304565429688,7.582054600119591 C131.2811279296875,7.476506695151329 130.84751892089844,6.99234913289547 130.5132598876953,7.124847874045372 C129.78744506835938,8.02728746831417 128.67140197753906,8.55669592320919 127.50616455078125,8.501235947012901 C127.27806091308594,8.576229080557823 126.11459350585938,8.38720129430294 126.428955078125,8.601900085806847 C127.25099182128906,9.070617660880089 128.0523223876953,9.579657539725304 128.902587890625,9.995706543326378 C129.49813842773438,9.678531631827354 130.0761260986328,9.329126343131065 130.6601104736328,8.991325363516808 zM118.96446990966797,9.246344551444054 C119.4022445678711,8.991325363516808 119.84001922607422,8.736305221915245 120.27779388427734,8.481284126639366 C118.93965911865234,8.414779648184776 117.40827941894531,8.607666000723839 116.39698791503906,7.531384453177452 C116.11186981201172,7.212117180228233 115.83845520019531,6.846597656607628 115.44329071044922,7.248530372977257 C114.96995544433594,7.574637398123741 113.5140609741211,7.908811077475548 114.63501739501953,8.306883797049522 C115.61112976074219,8.883499130606651 116.58037567138672,9.474181160330772 117.58061218261719,10.008124336600304 C118.05723571777344,9.784612640738487 118.50651550292969,9.5052699893713 118.96446990966797,9.246344551444054 zM125.38018035888672,12.091858848929405 C125.9474868774414,11.636047348380089 127.32159423828125,11.201767906546593 127.36749267578125,10.712632164359093 C126.08487701416016,9.974547371268272 124.83960723876953,9.152772888541222 123.49772644042969,8.528907760977745 C123.03594207763672,8.353693947196007 122.66152954101562,8.623294815421104 122.28982543945312,8.857431396842003 C121.19065856933594,9.51122473180294 120.06505584716797,10.12446115911007 119.00167083740234,10.835315689444542 C120.39238739013672,11.69529627263546 121.79983520507812,12.529837593436241 123.22095489501953,13.338589653372765 C123.94580841064453,12.932025894522667 124.66128540039062,12.508862480521202 125.38018035888672,12.091858848929405 zM131.07164001464844,13.514615997672081 C131.66018676757812,13.143282875418663 132.2487335205078,12.771927818655968 132.8372802734375,12.400571808218956 C132.8324737548828,11.156818374991417 132.8523406982422,9.912529930472374 132.81829833984375,8.669195160269737 C131.63046264648438,9.332009300589561 130.45948791503906,10.027913078665733 129.30828857421875,10.752535805106163 C129.182373046875,12.035354599356651 129.24623107910156,13.33940313756466 129.27359008789062,14.628684982657433 C129.88104248046875,14.27079389989376 130.4737548828125,13.888019546866417 131.07164001464844,13.514640793204308 zM117.26847839355469,12.731024727225304 C117.32825469970703,11.67083452641964 117.45709991455078,10.46224020421505 116.17853546142578,10.148179039359093 C115.37110900878906,9.77159021794796 114.25194549560547,8.806716904044151 113.62991333007812,8.81639002263546 C113.61052703857422,10.0110072940588 113.62078857421875,11.20585821568966 113.61869049072266,12.400571808218956 C114.81139373779297,13.144886955618858 115.98292541503906,13.925040230154991 117.20137023925781,14.626662239432335 C117.31951141357422,14.010867103934288 117.24227905273438,13.35805033147335 117.26847839355469,12.731024727225304 zM125.80937957763672,16.836034759879112 C126.51483917236328,16.390663132071495 127.22030639648438,15.945291504263878 127.92576599121094,15.49991987645626 C127.92250061035156,14.215868934988976 127.97560119628906,12.929980263113976 127.91757202148438,11.647302612662315 C127.14225769042969,11.869626984000206 126.25550079345703,12.556857094168663 125.43866729736328,12.983742699027061 C124.82704162597656,13.342005714774132 124.21542358398438,13.700271591544151 123.60379028320312,14.05853746831417 C123.61585235595703,15.429577812552452 123.57081604003906,16.803131088614464 123.64839172363281,18.172149643301964 C124.37957000732422,17.744937881827354 125.09130859375,17.284801468253136 125.80937957763672,16.836034759879112 zM122.8521499633789,16.115344032645226 C122.8521499633789,15.429741844534874 122.8521499633789,14.744139656424522 122.8521499633789,14.05853746831417 C121.43595123291016,13.230924591422081 120.02428436279297,12.395455345511436 118.60256958007812,11.577354416251183 C118.52394104003906,12.888403877615929 118.56887817382812,14.204405769705772 118.55702209472656,15.517732605338097 C119.97289276123047,16.4041957706213 121.37410736083984,17.314891800284386 122.80789947509766,18.172149643301964 C122.86368560791016,17.488990768790245 122.84332275390625,16.800363525748253 122.8521499633789,16.115344032645226 zM131.10684204101562,18.871450409293175 C131.68399047851562,18.48711584508419 132.2611541748047,18.10278509557247 132.8383026123047,17.718475326895714 C132.81423950195312,16.499977096915245 132.89776611328125,15.264989838004112 132.77627563476562,14.05993078649044 C131.5760040283203,14.744719490408897 130.41763305664062,15.524359688162804 129.23875427246094,16.255397781729698 C129.26707458496094,17.516149505972862 129.18060302734375,18.791316971182823 129.3108367919922,20.041303619742393 C129.91973876953125,19.667551025748253 130.51010131835938,19.264152511954308 131.10684204101562,18.871450409293175 zM117.2557373046875,18.188333496451378 C117.25104522705078,17.549470886588097 117.24633026123047,16.91058538854122 117.24163055419922,16.271720871329308 C116.04924774169922,15.525708183646202 114.87187957763672,14.75476549565792 113.66158294677734,14.038097366690636 C113.5858383178711,15.262084946036339 113.62901306152344,16.49083898961544 113.61761474609375,17.717010483145714 C114.82051086425781,18.513254150748253 116.00987243652344,19.330610260367393 117.22888946533203,20.101993545889854 C117.27559661865234,19.466014847159386 117.25241088867188,18.825733169913292 117.2557373046875,18.188333496451378 zM125.8398666381836,22.38675306737423 C126.54049682617188,21.921453461050987 127.24110412597656,21.456151947379112 127.94172668457031,20.99083136022091 C127.94009399414062,19.693386062979698 127.96646118164062,18.395381912589073 127.93160247802734,17.098379120230675 C126.50540924072266,17.97775076329708 125.08877563476562,18.873308166861534 123.68258666992188,19.78428266942501 C123.52366638183594,21.03710363805294 123.626708984375,22.32878302037716 123.62647247314453,23.595300659537315 C124.06291198730469,23.86113165318966 125.1788101196289,22.68297766149044 125.8398666381836,22.38675306737423 zM122.8521499633789,21.83134649693966 C122.76741790771484,20.936696991324425 123.21651458740234,19.67745779454708 122.0794677734375,19.330633148550987 C120.93280029296875,18.604360565543175 119.7907485961914,17.870157226920128 118.62899780273438,17.16818617284298 C118.45966339111328,18.396427139639854 118.63676452636719,19.675991043448448 118.50668334960938,20.919256195425987 C119.89984130859375,21.92635916173458 121.32942199707031,22.88914106786251 122.78502655029297,23.803510650992393 C122.90177917480469,23.1627406924963 122.82917022705078,22.48402212560177 122.8521499633789,21.83134649693966 zM117.9798355102539,21.59483526647091 C116.28416442871094,20.46288488805294 114.58848571777344,19.330957397818565 112.892822265625,18.199007019400597 C112.89473724365234,14.705654129385948 112.84647369384766,11.211485847830772 112.90847778320312,7.718807205557823 C113.7575912475586,7.194885239005089 114.66117858886719,6.765397056937218 115.5350341796875,6.284702762961388 C114.97061157226562,4.668964847922325 115.78496551513672,2.7054970115423203 117.42159271240234,2.1007001250982285 C118.79354095458984,1.537783369421959 120.44731903076172,2.0457767099142075 121.32200622558594,3.23083733022213 C121.95732116699219,2.9050118774175644 122.59264373779297,2.5791852325201035 123.22796630859375,2.253336176276207 C123.86669921875,2.5821153968572617 124.50543975830078,2.9108948558568954 125.1441650390625,3.23967407643795 C126.05941009521484,2.154020771384239 127.62747192382812,1.5344576686620712 128.986328125,2.1429056972265244 C130.61741638183594,2.716217741370201 131.50650024414062,4.675290569663048 130.9215545654297,6.2884936183691025 C131.8018341064453,6.78548763692379 132.7589111328125,7.1738648265600204 133.5660400390625,7.780336365103722 C133.60182189941406,11.252970680594444 133.56637573242188,14.726140961050987 133.5631103515625,18.199007019400597 C130.18914794921875,20.431867584586143 126.86984252929688,22.74994657933712 123.44108581542969,24.897907242178917 C122.44406127929688,24.897628769278526 121.5834732055664,23.815067276358604 120.65831756591797,23.37616156041622 C119.76387023925781,22.784828171133995 118.87168884277344,22.19007681310177 117.9798355102539,21.59483526647091 z";
const GHOST_HEART: &str = "M125.91386369681868,8.305165958366445 C128.95033202169043,-0.40540639102854037 140.8469835342744,8.305165958366445 125.91386369681868,19.504526138305664 C110.98208663272044,8.305165958366445 122.87795231771452,-0.40540639102854037 125.91386369681868,8.305165958366445 z";
const GHOST_PLUS: &str = "M111.36824226379395,8.969108581542969 L118.69175148010254,8.969108581542969 L118.69175148010254,1.6455793380737305 L126.20429420471191,1.6455793380737305 L126.20429420471191,8.969108581542969 L133.52781105041504,8.969108581542969 L133.52781105041504,16.481630325317383 L126.20429420471191,16.481630325317383 L126.20429420471191,23.805158615112305 L118.69175148010254,23.805158615112305 L118.69175148010254,16.481630325317383 L111.36824226379395,16.481630325317383 z";

/// `GHOST_ADDONS`: a shape added to the ghost on some days (`m-d`).
const GHOST_ADDONS: [(&str, &str); 3] = [
    ("02-14", GHOST_HEART),
    ("02-29", GHOST_PLUS),
    ("10-18", GHOST_GIFT),
];

/// The Symfony documentation version the full page links to.
pub const DOCS_VERSION: &str = "8.1";

/// A closure that says whether to show the full page.
pub type DebugCallable = Arc<dyn Fn() -> Result<bool, Error> + Send + Sync>;

/// A closure that gives the output sent before the error.
pub type OutputCallable = Arc<dyn Fn() -> PhpString + Send + Sync>;

/// The `$debug` argument: a bool or a closure.
#[derive(Clone)]
pub enum Debug {
    Bool(bool),
    Callable(DebugCallable),
}

impl fmt::Debug for Debug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(debug) => f.debug_tuple("Bool").field(debug).finish(),
            Self::Callable(_) => f.write_str("Callable"),
        }
    }
}

/// The `$outputBuffer` argument: the output, or a closure that gives it.
#[derive(Clone)]
pub enum OutputBuffer {
    String(PhpString),
    Callable(OutputCallable),
}

impl fmt::Debug for OutputBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(output) => f.debug_tuple("String").field(output).finish(),
            Self::Callable(_) => f.write_str("Callable"),
        }
    }
}

impl Default for OutputBuffer {
    fn default() -> Self {
        Self::String(PhpString::default())
    }
}

/// What the logs tab reads of a `$logger` that is a
/// `Symfony\Component\HttpKernel\Log\DebugLoggerInterface`.
pub trait DebugLogger: Send + Sync {
    /// `getLogs()`: all records. A record has `timestamp`, `message`,
    /// `priority`, `priorityName`, `context`, and may have `channel`.
    fn get_logs(&self) -> Vec<PhpArray>;

    /// `countErrors()`.
    fn count_errors(&self) -> i64;
}

impl fmt::Debug for dyn DebugLogger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DebugLogger")
    }
}

/// `Symfony\Component\ErrorHandler\ErrorRenderer\HtmlErrorRenderer`.
#[derive(Debug)]
pub struct HtmlErrorRenderer {
    debug: Debug,
    charset: String,
    file_link_format: Mutex<FileLinkFormatter>,
    project_dir: Option<PhpString>,
    output_buffer: OutputBuffer,
    logger: Option<Arc<dyn DebugLogger>>,
    docs_version: Option<String>,
}

/// What the views read: the renderer's helpers and the page's values.
pub(crate) struct Context<'a> {
    pub renderer: &'a HtmlErrorRenderer,
    pub exception: &'a FlattenException,
    pub exception_message: Vec<u8>,
    pub status_text: Vec<u8>,
    pub status_code: Vec<u8>,
    pub current_content: PhpString,
    pub logger: Option<&'a dyn DebugLogger>,
}

impl HtmlErrorRenderer {
    /// `new HtmlErrorRenderer($debug)`.
    pub fn new(debug: Debug) -> Self {
        Self {
            debug,
            charset: "UTF-8".to_owned(),
            file_link_format: Mutex::new(FileLinkFormatter::new(None)),
            project_dir: None,
            output_buffer: OutputBuffer::default(),
            logger: None,
            docs_version: Some(DOCS_VERSION.to_owned()),
        }
    }

    /// The `$charset` argument (`null` or `''` is `default_charset`,
    /// `UTF-8`).
    #[must_use]
    pub fn with_charset(mut self, charset: Option<&str>) -> Self {
        charset
            .filter(|c| !c.is_empty())
            .unwrap_or("UTF-8")
            .clone_into(&mut self.charset);
        self
    }

    /// The `$fileLinkFormat` argument.
    #[must_use]
    pub fn with_file_link_format(mut self, file_link_format: FileLinkFormatter) -> Self {
        self.file_link_format = Mutex::new(file_link_format);
        self
    }

    /// The `$projectDir` argument.
    #[must_use]
    pub fn with_project_dir(mut self, project_dir: Option<PhpString>) -> Self {
        self.project_dir = project_dir;
        self
    }

    /// The `$outputBuffer` argument.
    #[must_use]
    pub fn with_output_buffer(mut self, output_buffer: OutputBuffer) -> Self {
        self.output_buffer = output_buffer;
        self
    }

    /// The `$logger` argument, when it is a `DebugLoggerInterface` (PHP
    /// shows the logs tab of no other logger).
    #[must_use]
    pub fn with_logger(mut self, logger: Option<Arc<dyn DebugLogger>>) -> Self {
        self.logger = logger;
        self
    }

    /// The documentation version of the full page's header; `None` drops
    /// the header, as PHP does when `symfony/http-kernel` is not
    /// installed.
    pub fn set_docs_version(&mut self, version: Option<String>) {
        self.docs_version = version;
    }

    fn is_debug(&self) -> Result<bool, Error> {
        match &self.debug {
            Debug::Bool(debug) => Ok(*debug),
            Debug::Callable(debug) => debug(),
        }
    }

    /// `getBody($exception)`: the full page's body.
    pub fn get_body(&self, exception: &FlattenException) -> Result<PhpString, Error> {
        self.render_exception(exception, false)
    }

    /// `getStylesheet()`: a closure `$debug` counts as on.
    pub fn get_stylesheet(&self) -> PhpString {
        let debug = !matches!(self.debug, Debug::Bool(false));
        let css = if debug {
            views::EXCEPTION_CSS
        } else {
            views::ERROR_CSS
        };
        PhpString::from(php::trim(css.as_bytes()))
    }

    /// `HtmlErrorRenderer::isDebug($requestStack, $debug)`: `$debug`, and
    /// the current request's `showException` attribute (true by default).
    pub fn is_debug_for(request_stack: RequestStack, debug: bool) -> Debug {
        Debug::Callable(Arc::new(move || {
            let Some(request) = request_stack.get_current_request() else {
                return Ok(debug);
            };
            let show =
                request.with(|request| request.attributes().get_boolean("showException", true))?;
            Ok(debug && show)
        }))
    }

    /// `renderException($exception, $debugTemplate)`: the full page, or
    /// its body (`views/exception.html.php`) when `full` is false.
    pub fn render_exception(
        &self,
        exception: &FlattenException,
        full: bool,
    ) -> Result<PhpString, Error> {
        let debug = self.is_debug()?;
        let status_text = self.escape(exception.get_status_text().as_bytes());
        let status_code = self.escape(exception.get_status_code().to_string().as_bytes());
        if !debug {
            return Ok(PhpString::from(
                views::error(self, &status_text, &status_code).as_slice(),
            ));
        }
        let context = Context {
            renderer: self,
            exception,
            exception_message: self.escape(exception.get_message().as_bytes()),
            status_text,
            status_code,
            current_content: match &self.output_buffer {
                OutputBuffer::String(output) => output.clone(),
                OutputBuffer::Callable(output) => output(),
            },
            logger: self.logger.as_deref(),
        };
        let page = if full {
            views::exception_full(&context)
        } else {
            views::exception(&context)
        };
        Ok(PhpString::from(page.as_slice()))
    }

    pub(crate) fn charset(&self) -> &str {
        &self.charset
    }

    pub(crate) fn docs_version(&self) -> Option<&str> {
        self.docs_version.as_deref()
    }

    /// `escape($string)`.
    pub(crate) fn escape(&self, text: &[u8]) -> Vec<u8> {
        php::escape(text, &self.charset)
    }

    /// `formatArgs($args)`.
    pub(crate) fn format_args(&self, args: &PhpArray) -> Vec<u8> {
        let mut result: Vec<Vec<u8>> = Vec::new();
        for (key, item) in args.iter() {
            let Value::Array(item) = item else {
                continue;
            };
            let kind = match item.get(&php_value::Key::Int(0)) {
                Some(Value::String(kind)) => kind.as_bytes().to_vec(),
                _ => Vec::new(),
            };
            let value = item
                .get(&php_value::Key::Int(1))
                .cloned()
                .unwrap_or(Value::Null);
            let formatted = match kind.as_slice() {
                b"object" => {
                    let mut out = b"<em>object</em>(".to_vec();
                    out.extend(abbr_class(&string_of(&value)));
                    out.push(b')');
                    out
                }
                b"array" => {
                    let mut out = b"<em>array</em>(".to_vec();
                    match &value {
                        Value::Array(array) => out.extend(self.format_args(array)),
                        other => out.extend(string_of(other)),
                    }
                    out.push(b')');
                    out
                }
                b"null" => b"<em>null</em>".to_vec(),
                b"boolean" => {
                    let mut out = b"<em>".to_vec();
                    out.extend(php::var_export_scalar(&value).to_ascii_lowercase());
                    out.extend_from_slice(b"</em>");
                    out
                }
                b"resource" => b"<em>resource</em>".to_vec(),
                _ if is_binary(&string_of(&value)) => b"<em>binary string</em>".to_vec(),
                _ => php::str_replace(&self.escape(&php::var_export_scalar(&value)), b"\n", b""),
            };
            match key {
                php_value::Key::Int(_) => result.push(formatted),
                php_value::Key::Str(key) => {
                    let mut out = b"'".to_vec();
                    out.extend(self.escape(key.as_bytes()));
                    out.extend_from_slice(b"' => ");
                    out.extend(formatted);
                    result.push(out);
                }
            }
        }
        result.join(&b", "[..])
    }

    /// `formatLogMessage($message, $context)`: the `{key}` placeholders
    /// of the scalar context values replaced, escaped.
    pub(crate) fn format_log_message(&self, message: &[u8], context: &PhpArray) -> Vec<u8> {
        if context.is_empty() || !message.contains(&b'{') {
            return self.escape(message);
        }
        let mut replacements: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for (key, value) in context.iter() {
            if !matches!(
                value,
                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
            ) {
                continue;
            }
            let mut placeholder = b"{".to_vec();
            match key {
                php_value::Key::Int(i) => placeholder.extend_from_slice(i.to_string().as_bytes()),
                php_value::Key::Str(key) => placeholder.extend_from_slice(key.as_bytes()),
            }
            placeholder.push(b'}');
            let value = php_value::ops::to_string(value)
                .map_or_else(|_| Vec::new(), |v| v.as_bytes().to_vec());
            replacements.push((placeholder, value));
        }
        let pairs: Vec<(&[u8], &[u8])> = replacements
            .iter()
            .map(|(from, to)| (from.as_slice(), to.as_slice()))
            .collect();
        self.escape(&php::strtr(message, &pairs))
    }

    /// `formatArgsAsText($args)`.
    pub(crate) fn format_args_as_text(&self, args: &PhpArray) -> Vec<u8> {
        php::strip_tags(&self.format_args(args))
    }

    fn get_file_relative(&self, file: &[u8]) -> Option<Vec<u8>> {
        let file = php::str_replace(file, b"\\", b"/");
        let project_dir = self.project_dir.as_ref()?;
        let rest = file.strip_prefix(project_dir.as_bytes())?;
        let start = rest.iter().position(|&b| b != b'/').unwrap_or(rest.len());
        Some(rest[start..].to_vec())
    }

    /// `formatFile($file, $line)`.
    pub(crate) fn format_file(&self, file: &[u8], line: i64) -> Vec<u8> {
        let file = php::trim(file);
        let mut text = file.to_vec();
        if let Some(rel) = self.get_file_relative(&text) {
            let (first, rest) = match rel.iter().position(|&b| b == b'/') {
                Some(slash) => (&rel[..slash], &rel[slash + 1..]),
                None => (&rel[..], &[][..]),
            };
            let project_dir = self
                .project_dir
                .as_ref()
                .map_or(&[][..], PhpString::as_bytes);
            text = b"<abbr title=\"".to_vec();
            text.extend_from_slice(project_dir);
            text.extend_from_slice(first);
            text.extend_from_slice(b"\">");
            text.extend_from_slice(first);
            text.extend_from_slice(b"</abbr>/");
            text.extend_from_slice(rest);
        }
        if line > 0 {
            text.extend_from_slice(b" at line ");
            text.extend_from_slice(line.to_string().as_bytes());
        }
        if !php_value::path::to_path(file).is_some_and(|path| path.exists()) {
            return text;
        }
        let href = self.escape(&self.file_link(file, line));
        let mut out = b"<a href=\"".to_vec();
        out.extend(href);
        out.extend_from_slice(b"\" title=\"Click to open this file\" class=\"file_link\">");
        out.extend(text);
        out.extend_from_slice(b"</a>");
        out
    }

    /// `$this->fileLinkFormat->format($file, $line)`, `false` as `''`.
    pub(crate) fn file_link(&self, file: &[u8], line: i64) -> Vec<u8> {
        self.file_link_format
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .format(file, line)
            .map_or_else(Vec::new, |link| link.as_bytes().to_vec())
    }

    /// `formatFileFromText($text)`.
    pub(crate) fn format_file_from_text(&self, text: &[u8]) -> Vec<u8> {
        let Ok(pattern) =
            php_pcre::Pcre::new(br#"/in ("|&quot;)?(.+?)\1(?: +(?:on|at))? +line (\d+)/s"#)
        else {
            return text.to_vec();
        };
        pattern
            .replace_callback(text, |groups| {
                let file = groups.get(2).copied().flatten().unwrap_or_default();
                let line = groups
                    .get(3)
                    .copied()
                    .flatten()
                    .and_then(|line| std::str::from_utf8(line).ok())
                    .and_then(|line| line.parse::<i64>().ok())
                    .unwrap_or(0);
                let mut out = b"in ".to_vec();
                out.extend(self.format_file(file, line));
                out
            })
            .unwrap_or_else(|_| text.to_vec())
    }

    /// `addElementToGhost()`.
    pub fn add_element_to_ghost() -> String {
        let today = php_date::DateTimeImmutable::now().format("m-d");
        GHOST_ADDONS
            .iter()
            .find(|(day, _)| *day == today)
            .map_or_else(String::new, |(_, path)| {
                format!("<path d=\"{path}\" fill=\"#fff\" fill-opacity=\"0.6\"></path>")
            })
    }
}

impl ErrorRendererInterface for HtmlErrorRenderer {
    fn render(&self, exception: &dyn Throwable) -> Result<FlattenException, Error> {
        let mut headers = PhpArray::new();
        let mut content_type = b"text/html; charset=".to_vec();
        content_type.extend_from_slice(self.charset.as_bytes());
        headers.insert(
            "Content-Type",
            Value::String(PhpString::from(content_type.as_slice())),
        );
        if self.is_debug()? {
            let message = exception.message();
            let message = message.as_bytes();
            let message = &message[..message.len().min(2000)];
            headers.insert(
                "X-Debug-Exception",
                Value::String(PhpString::from(
                    php_value::url::rawurlencode(message).as_slice(),
                )),
            );
            let mut file = php_value::url::rawurlencode(exception.file().as_bytes());
            file.push(b':');
            file.extend_from_slice(exception.line().to_string().as_bytes());
            headers.insert(
                "X-Debug-Exception-File",
                Value::String(PhpString::from(file.as_slice())),
            );
        }
        let mut flattened = FlattenException::create_from_throwable(exception, None, headers);
        let page = self.render_exception(&flattened, true)?;
        flattened.set_as_string(Some(page));
        Ok(flattened)
    }
}

/// `abbrClass($class)`.
pub(crate) fn abbr_class(class: &[u8]) -> Vec<u8> {
    let short = class.rsplit(|&b| b == b'\\').next().unwrap_or_default();
    let mut out = b"<abbr title=\"".to_vec();
    out.extend_from_slice(class);
    out.extend_from_slice(b"\">");
    out.extend_from_slice(short);
    out.extend_from_slice(b"</abbr>");
    out
}

/// `(string) $value` of a flattened argument's value.
fn string_of(value: &Value) -> Vec<u8> {
    match value {
        Value::Null | Value::Bool(false) | Value::Object(_) | Value::Resource(_) => Vec::new(),
        Value::Bool(true) => b"1".to_vec(),
        Value::Int(i) => i.to_string().into_bytes(),
        Value::Float(f) => php_value::numeric::float_to_string(*f).into_bytes(),
        Value::String(s) => s.as_bytes().to_vec(),
        Value::Array(_) => b"Array".to_vec(),
    }
}

/// `preg_match('/[^\x07-\x0D\x1B\x20-\xFF]/', $value)`.
fn is_binary(value: &[u8]) -> bool {
    value
        .iter()
        .any(|&b| !((0x07..=0x0d).contains(&b) || b == 0x1b || b >= 0x20))
}
