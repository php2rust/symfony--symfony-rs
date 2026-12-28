//! Port of Symfony\Component\AssetMapper\AssetMapperDevServerSubscriber.php:
//! answers requests under the public prefix with the mapped asset, as a
//! controller would. Behind the `http-kernel` feature.
//!
//! The optional `Profiler` argument is left out: symfony/http-kernel's
//! profiler is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper AssetMapperDevServerSubscriber.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Handle, PhpString, Value};
use psr_cache::CacheItemInterface as _;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, SubscribedMethod,
    Subscription, UndefinedMethod,
};
use symfony_http_foundation::binary_file_response::{self, FileArgument};
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::{RequestEvent, ResponseEvent};
use symfony_http_kernel::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::KernelEvents;
use symfony_http_kernel::profiler::Profiler;

use crate::{AssetMapperInterface, MappedAsset};

/// `Symfony\Component\AssetMapper\AssetMapperDevServerSubscriber`.
pub const CLASS: &str = "Symfony\\Component\\AssetMapper\\AssetMapperDevServerSubscriber";

/// `RouterListener::class`.
const ROUTER_LISTENER: &str = "Symfony\\Component\\HttpKernel\\EventListener\\RouterListener";

/// `EXTENSIONS_MAP`.
// source: https://developer.mozilla.org/en-US/docs/Web/HTTP/Basics_of_HTTP/MIME_types/Common_types
const EXTENSIONS_MAP: &[(&str, &str)] = &[
    ("aac", "audio/aac"),
    ("abw", "application/x-abiword"),
    ("arc", "application/x-freearc"),
    ("avif", "image/avif"),
    ("avi", "video/x-msvideo"),
    ("azw", "application/vnd.amazon.ebook"),
    ("bin", "application/octet-stream"),
    ("bmp", "image/bmp"),
    ("bz", "application/x-bzip"),
    ("bz2", "application/x-bzip2"),
    ("cda", "application/x-cdf"),
    ("csh", "application/x-csh"),
    ("css", "text/css"),
    ("csv", "text/csv"),
    ("doc", "application/msword"),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    ("eot", "application/vnd.ms-fontobject"),
    ("epub", "application/epub+zip"),
    ("gz", "application/gzip"),
    ("gif", "image/gif"),
    ("htm", "text/html"),
    ("html", "text/html"),
    ("ico", "image/vnd.microsoft.icon"),
    ("ics", "text/calendar"),
    ("jar", "application/java-archive"),
    ("jpeg", "image/jpeg"),
    ("jpg", "image/jpeg"),
    ("js", "text/javascript"),
    ("json", "application/json"),
    ("jsonld", "application/ld+json"),
    ("mid", "audio/midi"),
    ("midi", "audio/midi"),
    ("mjs", "text/javascript"),
    ("mp3", "audio/mpeg"),
    ("mp4", "video/mp4"),
    ("mpeg", "video/mpeg"),
    ("mpkg", "application/vnd.apple.installer+xml"),
    ("odp", "application/vnd.oasis.opendocument.presentation"),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("oga", "audio/ogg"),
    ("ogv", "video/ogg"),
    ("ogx", "application/ogg"),
    ("opus", "audio/opus"),
    ("otf", "font/otf"),
    ("png", "image/png"),
    ("pdf", "application/pdf"),
    ("php", "application/x-httpd-php"),
    ("ppt", "application/vnd.ms-powerpoint"),
    (
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
    ("rar", "application/vnd.rar"),
    ("rtf", "application/rtf"),
    ("sh", "application/x-sh"),
    ("svg", "image/svg+xml"),
    ("tar", "application/x-tar"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("ts", "video/mp2t"),
    ("ttf", "font/ttf"),
    ("txt", "text/plain"),
    ("vsd", "application/vnd.visio"),
    ("wav", "audio/wav"),
    ("weba", "audio/webm"),
    ("webm", "video/webm"),
    ("webp", "image/webp"),
    ("woff", "font/woff"),
    ("woff2", "font/woff2"),
];

/// A cache pool of `symfony/cache` (`cache.asset_mapper`).
pub type CacheMapCache = crate::CachePool;

/// `final class AssetMapperDevServerSubscriber`.
pub struct AssetMapperDevServerSubscriber {
    asset_mapper: Arc<dyn AssetMapperInterface>,
    public_prefix: Vec<u8>,
    extensions_map: Vec<(Vec<u8>, Vec<u8>)>,
    cache_map_cache: Option<CacheMapCache>,
    profiler: Option<Arc<Mutex<Profiler>>>,
}

impl std::fmt::Debug for AssetMapperDevServerSubscriber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AssetMapperDevServerSubscriber")
            .field(
                "public_prefix",
                &String::from_utf8_lossy(&self.public_prefix),
            )
            .finish_non_exhaustive()
    }
}

/// `trim($string, '/')`.
fn trim_slashes(string: &[u8]) -> &[u8] {
    let start = string
        .iter()
        .position(|&b| b != b'/')
        .unwrap_or(string.len());
    let end = string
        .iter()
        .rposition(|&b| b != b'/')
        .map_or(start, |i| i + 1);
    &string[start..end.max(start)]
}

fn throwable(error: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(error)
}

impl AssetMapperDevServerSubscriber {
    /// `new AssetMapperDevServerSubscriber($assetMapper, $publicPrefix,
    /// $extensionsMap, $cacheMapCache)`: `$publicPrefix` is `/assets/` by
    /// default; `$extensionsMap` overrides or adds media types.
    pub fn new(
        asset_mapper: Arc<dyn AssetMapperInterface>,
        public_prefix: Option<&[u8]>,
        extensions_map: &[(Vec<u8>, Vec<u8>)],
        cache_map_cache: Option<CacheMapCache>,
    ) -> Self {
        let mut prefix = b"/".to_vec();
        prefix.extend_from_slice(trim_slashes(public_prefix.unwrap_or(b"/assets/")));
        prefix.push(b'/');
        // array_merge(self::EXTENSIONS_MAP, $extensionsMap)
        let mut map: Vec<(Vec<u8>, Vec<u8>)> = EXTENSIONS_MAP
            .iter()
            .map(|(extension, media_type)| {
                (
                    extension.as_bytes().to_vec(),
                    media_type.as_bytes().to_vec(),
                )
            })
            .collect();
        for (extension, media_type) in extensions_map {
            match map.iter_mut().find(|(name, _)| name == extension) {
                Some(slot) => slot.1.clone_from(media_type),
                None => map.push((extension.clone(), media_type.clone())),
            }
        }
        Self {
            asset_mapper,
            public_prefix: prefix,
            extensions_map: map,
            cache_map_cache,
            profiler: None,
        }
    }

    /// The constructor's `$profiler`, disabled for the requests that the
    /// subscriber answers.
    #[must_use]
    pub fn with_profiler(mut self, profiler: Option<Arc<Mutex<Profiler>>>) -> Self {
        self.profiler = profiler;
        self
    }

    /// `onKernelRequest($event)`.
    pub fn on_kernel_request(&self, event: &mut RequestEvent) -> Result<(), Throwable> {
        if !event.is_main_request() {
            return Ok(());
        }

        let path_info = event
            .get_request()
            .with_mut(symfony_http_foundation::request::Request::get_path_info)
            .map_err(throwable)?;
        let path_info = php2rs_compatibility_tools::value::url::rawurldecode(path_info.as_bytes());
        if !path_info.starts_with(&self.public_prefix) {
            return Ok(());
        }

        let Some(asset) = self.find_asset_from_cache(&path_info)? else {
            return Err(HttpException::not_found(HttpArgs::message(format!(
                "Asset with public path \"{}\" not found.",
                String::from_utf8_lossy(&path_info)
            )))
            .throwable());
        };

        if let Some(profiler) = &self.profiler {
            profiler
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .disable();
        }

        let mut response = match &asset.content {
            Some(content) => ResponseHeaderBag::new::<&[u8], &str>([]).and_then(|headers| {
                Response::new(Some(PhpString::from(content.clone())), 200, headers)
            }),
            None => binary_file_response::new::<&[u8], &str>(
                FileArgument::Path(asset.source_path().map_err(throwable)?.to_vec()),
                200,
                [],
                false,
                None,
                false,
                false,
            ),
        }
        .map_err(throwable)?;
        response.set_public().map_err(throwable)?;
        response.set_max_age(604_800).map_err(throwable)?; // 1 week
        response.set_immutable(true).map_err(throwable)?;
        response
            .set_etag(Some(asset.digest().map_err(throwable)?), false)
            .map_err(throwable)?;
        if let Some(media_type) = self.get_media_type(asset.public_path().map_err(throwable)?) {
            response
                .headers_mut()
                .set(b"Content-Type", PhpString::from(media_type.to_vec()), true)
                .map_err(throwable)?;
        }
        response
            .headers_mut()
            .set(b"X-Assets-Dev", "1", true)
            .map_err(throwable)?;

        event.set_response(Handle::new(response));
        event.stop_propagation();
        Ok(())
    }

    /// `onKernelResponse($event)`.
    pub fn on_kernel_response(event: &mut ResponseEvent) {
        let marked = event
            .get_response()
            .with(|response| response.headers().get("X-Assets-Dev", None))
            .is_some_and(|value| Value::String(value).is_truthy());
        if marked {
            event.stop_propagation();
        }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                KernelEvents::REQUEST,
                Subscription::Keyed(SubscribedMethod {
                    method: "onKernelRequest",
                    priority: Some(35),
                    before: vec![ROUTER_LISTENER],
                    ..SubscribedMethod::default()
                }),
            ),
            // Highest priority possible to bypass all other listeners
            (
                KernelEvents::RESPONSE,
                Subscription::Methods(vec![("onKernelResponse", 2048)]),
            ),
        ]
    }

    /// `getMediaType($path)`.
    fn get_media_type(&self, path: &[u8]) -> Option<&[u8]> {
        let extension = php2rs_compatibility_tools::value::path::pathinfo_extension(path);
        self.extensions_map
            .iter()
            .find(|(name, _)| name.as_slice() == extension)
            .map(|(_, media_type)| media_type.as_slice())
    }

    /// `findAssetFromCache($pathInfo)`.
    fn find_asset_from_cache(
        &self,
        path_info: &[u8],
    ) -> Result<Option<Arc<MappedAsset>>, Throwable> {
        let cached_asset = match &self.cache_map_cache {
            Some(cache) => {
                let item = cache.get_item(&symfony_config::resource::xxh128(path_info))?;
                let asset = if item.is_hit() {
                    let logical_path = item
                        .get()
                        .to_php_string()
                        .map_or_default(|text| text.as_bytes().to_vec());
                    self.asset_mapper
                        .get_asset(&logical_path)
                        .map_err(throwable)?
                } else {
                    None
                };

                if let Some(asset) = asset
                    && asset.public_path().map_err(throwable)? == path_info
                {
                    return Ok(Some(asset));
                }
                Some(item)
            }
            None => None,
        };

        // we did not find a match
        let mut asset = None;
        for asset_candidate in self.asset_mapper.all_assets() {
            let asset_candidate = asset_candidate.map_err(throwable)?;
            if asset_candidate.public_path().map_err(throwable)? == path_info {
                asset = Some(asset_candidate);
                break;
            }
        }

        let Some(asset) = asset else {
            return Ok(None);
        };

        if let (Some(mut item), Some(cache)) = (cached_asset, &self.cache_map_cache) {
            item.set(Value::from(PhpString::from(asset.logical_path.clone())));
            cache.save(&item);
        }

        Ok(Some(asset))
    }
}

fn boxed(e: Throwable) -> symfony_event_dispatcher::Throwable {
    Box::new(e)
}

fn type_error(method: &str, class: &str) -> symfony_event_dispatcher::Throwable {
    boxed(
        PhpException::new(
            PhpClass::TypeError,
            format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}"),
        )
        .throwable(),
    )
}

impl Callable for AssetMapperDevServerSubscriber {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onKernelRequest" => {
                let Some(event) = event.downcast_mut::<RequestEvent>() else {
                    return Err(type_error(method, RequestEvent::CLASS));
                };
                self.on_kernel_request(event).map_err(boxed)
            }
            "onKernelResponse" => {
                let Some(event) = event.downcast_mut::<ResponseEvent>() else {
                    return Err(type_error(method, ResponseEvent::CLASS));
                };
                Self::on_kernel_response(event);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for AssetMapperDevServerSubscriber {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
