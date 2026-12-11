use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{App, FutureExt, RenderImage, WindowId};
use image::{Frame, ImageDecoder};
use sha2::{Digest, Sha256};
use smallvec::smallvec;
use tokio::io::AsyncReadExt;

const MAX_PENDING_REQUESTS: usize = 32;
const MAX_AVATAR_ATTEMPTS: usize = 1024;
const AVATAR_RETRY_INTERVAL: Duration = Duration::from_secs(30);
const IMAGE_RETRY_INTERVAL: Duration = Duration::from_secs(30);
type FallbackResolver =
    Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = Option<String>> + Send>> + Send + Sync>;
// Original artwork is retained only long enough to decode a display-sized image.
// These per-image limits prevent a single large response/source from dominating
// memory even before the decoded LRU budget and decode concurrency limit apply.
const MAX_ENCODED_IMAGE_BYTES: usize = 32 * 1024 * 1024;
const MAX_DECODE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_SOURCE_DIMENSION: u32 = 16_384;

fn append_limited(bytes: &mut Vec<u8>, chunk: &[u8], max_bytes: usize) -> Option<()> {
    let length = bytes.len().checked_add(chunk.len())?;
    if length > max_bytes {
        return None;
    }
    if length > bytes.capacity() {
        // Grow geometrically for streaming throughput, without Vec's final
        // growth step reserving beyond the configured input budget.
        let capacity = length
            .max(bytes.capacity().saturating_mul(2))
            .max(8192)
            .min(max_bytes);
        bytes.try_reserve_exact(capacity - bytes.len()).ok()?;
    }
    bytes.extend_from_slice(chunk);
    Some(())
}

async fn read_response_limited(
    mut response: reqwest::Response,
    max_bytes: usize,
) -> Option<Vec<u8>> {
    if response
        .content_length()
        .is_some_and(|length| length > max_bytes as u64)
    {
        return None;
    }
    let mut bytes = Vec::new();
    // Length may be absent (chunked transfer) or refer to compressed data, so
    // inspect every chunk before retaining it instead of trusting the header.
    while let Some(chunk) = response.chunk().await.ok()? {
        append_limited(&mut bytes, &chunk, max_bytes)?;
    }
    Some(bytes)
}

async fn read_file_limited(path: &Path, max_bytes: usize) -> Option<Vec<u8>> {
    let file = tokio::fs::File::open(path).await.ok()?;
    if file.metadata().await.ok()?.len() > max_bytes as u64 {
        return None;
    }
    // Keep an independent read limit in case a file changes after metadata.
    let mut reader = file.take((max_bytes as u64).saturating_add(1));
    let mut bytes = Vec::new();
    let mut chunk = [0; 8192];
    loop {
        let read = reader.read(&mut chunk).await.ok()?;
        if read == 0 {
            return Some(bytes);
        }
        append_limited(&mut bytes, &chunk[..read], max_bytes)?;
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push(HEX[usize::from(byte >> 4)] as char);
        hex.push(HEX[usize::from(byte & 0x0f)] as char);
    }
    hex
}

/// A claimed image decode. Original bytes are shared on disk across sizes.
#[derive(Clone, Debug)]
pub struct ImageRequest {
    url: String,
    max_dimension: u32,
}

impl ImageRequest {
    fn key(&self) -> String {
        if self.max_dimension == 1280 {
            self.url.clone()
        } else {
            format!("image:{}:{}", self.max_dimension, self.url)
        }
    }
}

/// Asynchronous, memory + disk cached remote image loader returning GPU-ready BGRA `RenderImage`s.
pub struct ImageCache {
    cache_dir: PathBuf,
    http: reqwest::Client,
    inner: Mutex<CacheState>,
    entries: moka::sync::Cache<String, Option<Arc<RenderImage>>>,
    retired: Arc<Mutex<Vec<Arc<RenderImage>>>>,
    byte_weighted: bool,
    decodes: Arc<tokio::sync::Semaphore>,
    downloads: tokio::sync::Semaphore,
    failures: moka::sync::Cache<String, ()>,
    fallback: Mutex<Option<FallbackResolver>>,
    changes: tokio::sync::watch::Sender<()>,
    waiters: Arc<Mutex<HashSet<(WindowId, String)>>>,
}

struct CacheState {
    in_flight: HashSet<String>,
    avatar_attempts: HashMap<String, Instant>,
    completed_loads: usize,
}

/// A loader owns its claim even before its future is first polled. Cancelling
/// that future must release the claim, just like normal completion does.
struct InFlightClaim<'a> {
    state: &'a Mutex<CacheState>,
    changes: &'a tokio::sync::watch::Sender<()>,
    key: String,
}

impl Drop for InFlightClaim<'_> {
    fn drop(&mut self) {
        // Cleanup must not panic during unwinding if another caller poisoned the lock.
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .in_flight
            .remove(&self.key);
        // Publish after releasing the claim, including cancellation. A visible
        // image may be waiting on a prefetch, another window or a free slot.
        self.changes.send_replace(());
    }
}

/// One completion/cooldown waiter per window and image, shared across redraws.
struct ImageWaiter {
    waiters: Arc<Mutex<HashSet<(WindowId, String)>>>,
    key: (WindowId, String),
}

impl Drop for ImageWaiter {
    fn drop(&mut self) {
        self.waiters
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.key);
    }
}

impl ImageCache {
    pub fn new(cache_dir: PathBuf) -> Arc<Self> {
        Self::with_memory_budget(cache_dir, 256 * 1024 * 1024)
    }

    /// Entry-count capacity retained for existing callers and small caches.
    pub fn with_capacity(cache_dir: PathBuf, max_entries: usize) -> Arc<Self> {
        Self::build(cache_dir, max_entries.max(1) as u64, false)
    }

    /// Limit retained decoded pixel memory, rather than assuming equal-size images.
    pub fn with_memory_budget(cache_dir: PathBuf, max_bytes: u64) -> Arc<Self> {
        Self::build(cache_dir, max_bytes.max(1), true)
    }

    fn build(cache_dir: PathBuf, capacity: u64, byte_weighted: bool) -> Arc<Self> {
        let _ = std::fs::create_dir_all(&cache_dir);
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let retired = Arc::new(Mutex::new(Vec::new()));
        let listener = retired.clone();
        let entries = moka::sync::Cache::builder()
            .max_capacity(capacity)
            .eviction_policy(moka::policy::EvictionPolicy::lru())
            .weigher(move |key: &String, image: &Option<Arc<RenderImage>>| {
                if byte_weighted {
                    let pixels = image.as_ref().map_or(0, |image| {
                        (0..image.frame_count())
                            .map(|frame| image.as_bytes(frame).map_or(0, |bytes| bytes.len()))
                            .sum::<usize>()
                    });
                    (pixels + key.len() + 128).min(u32::MAX as usize) as u32
                } else {
                    1
                }
            })
            .eviction_listener(move |_, image: Option<Arc<RenderImage>>, _| {
                if let Some(image) = image {
                    listener.lock().unwrap().push(image);
                }
            })
            .build();
        Arc::new(Self {
            cache_dir,
            http,
            entries,
            retired,
            byte_weighted,
            decodes: Arc::new(tokio::sync::Semaphore::new(6)),
            downloads: tokio::sync::Semaphore::new(12),
            failures: moka::sync::Cache::builder()
                .max_capacity(1024)
                .time_to_live(IMAGE_RETRY_INTERVAL)
                .build(),
            fallback: Mutex::new(None),
            changes: tokio::sync::watch::channel(()).0,
            waiters: Arc::new(Mutex::new(HashSet::new())),
            inner: Mutex::new(CacheState {
                in_flight: HashSet::new(),
                avatar_attempts: HashMap::new(),
                completed_loads: 0,
            }),
        })
    }

    /// Resolve an alternative URL only after the original image cannot load.
    /// The consumer owns provider/authentication policy; successful fallback bytes
    /// are cached under the original identity, shared by every thumbnail size.
    pub fn set_fallback_resolver<F, Fut>(&self, resolver: F)
    where
        F: Fn(String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Option<String>> + Send + 'static,
    {
        *self.fallback.lock().unwrap() = Some(Arc::new(move |url| Box::pin(resolver(url))));
    }

    /// Look up a cached GPU image. Returns `Ok(Some(img))` if cached, `Ok(None)` if cached miss or
    /// already in-flight, or `Err(url)` if caller should spawn `fetch_and_store(url)`.
    pub fn get_or_claim(&self, url: &str) -> Result<Option<Arc<RenderImage>>, String> {
        self.get_or_claim_sized(url, 1280)
            .map_err(|request| request.url)
    }

    /// Use a display-sized decode for thumbnails rather than retaining full-size
    /// poster pixels. At most 32 claims can wait, so rapid scrolling cannot queue
    /// an entire library of obsolete requests.
    pub fn get_or_claim_sized(
        &self,
        url: &str,
        max_dimension: u32,
    ) -> Result<Option<Arc<RenderImage>>, ImageRequest> {
        if url.is_empty() {
            return Ok(None);
        }
        let request = ImageRequest {
            url: url.into(),
            max_dimension: max_dimension.clamp(1, 1280),
        };
        let key = request.key();
        if self.byte_weighted
            && self
                .entries
                .policy()
                .max_capacity()
                .is_some_and(|budget| budget < (key.len() + 128) as u64)
        {
            return Ok(None);
        }
        if let Some(cached) = self.entries.get(&key) {
            return Ok(cached);
        }
        if self.failures.contains_key(&key) {
            return Ok(None);
        }
        let mut state = self.inner.lock().unwrap();
        if let Some(cached) = self.entries.get(&key) {
            return Ok(cached);
        }
        if state.in_flight.contains(&key) || state.in_flight.len() >= MAX_PENDING_REQUESTS {
            return Ok(None);
        }
        state.in_flight.insert(key);
        Err(request)
    }

    pub fn fetch_and_store(&self, url: String) -> impl Future<Output = ()> + Send + '_ {
        self.fetch_and_store_sized(ImageRequest {
            url,
            max_dimension: 1280,
        })
    }

    pub fn fetch_and_store_sized(
        &self,
        request: ImageRequest,
    ) -> impl Future<Output = ()> + Send + '_ {
        let key = request.key();
        let claim = InFlightClaim {
            state: &self.inner,
            changes: &self.changes,
            key: key.clone(),
        };
        async move {
            let _claim = claim;
            let decoded = self
                .fetch_and_decode(&request.url, request.max_dimension)
                .await;
            // Remember oversized decodes as misses instead of repeatedly decoding an
            // image that cannot fit a caller's small configured budget.
            let decoded = decoded.filter(|image| {
                !self.byte_weighted
                    || self.entries.policy().max_capacity().is_none_or(|budget| {
                        let pixels: usize = (0..image.frame_count())
                            .map(|frame| image.as_bytes(frame).map_or(0, |bytes| bytes.len()))
                            .sum();
                        (pixels + key.len() + 128) as u64 <= budget
                    })
            });
            if decoded.is_some() {
                self.failures.invalidate(&key);
                self.entries.insert(key, decoded);
            } else {
                self.failures.insert(key, ());
            }
            // Run eviction on the loader, never GPU work or cache maintenance on the UI thread.
            self.entries.run_pending_tasks();
            self.inner.lock().unwrap().completed_loads += 1;
        }
    }

    /// Evict corresponding GPU textures in every app window, after current view
    /// updates finish. Dropping RenderImage alone does not free GPUI atlas tiles.
    /// Call from the app's tick or after image completions.
    pub fn release_evicted(&self, cx: &mut App) {
        let images = std::mem::take(&mut *self.retired.lock().unwrap());
        if images.is_empty() {
            return;
        }
        cx.defer(move |cx| {
            for handle in cx.windows() {
                let _ = handle.update(cx, |_, window, _| {
                    for image in &images {
                        let _ = window.drop_image(image.clone());
                    }
                });
            }
        });
    }

    /// Reusable lazy source for `gpui::img`, suitable for virtual lists/grids.
    /// It limits pending work, decodes at the requested display size, notifies the
    /// owning window, and releases evicted GPU textures without app callbacks.
    pub fn image_source(
        self: &Arc<Self>,
        url: impl Into<String>,
        max_dimension: u32,
        runtime: tokio::runtime::Handle,
    ) -> gpui::ImageSource {
        let cache = self.clone();
        let url = url.into();
        gpui::ImageSource::Custom(Arc::new(move |window, cx| {
            cache.release_evicted(cx);
            // Subscribe before checking/claiming so a fast completion cannot
            // fall between observing a miss and registering for its wakeup.
            let mut changes = cache.changes.subscribe();
            let request = match cache.get_or_claim_sized(&url, max_dimension) {
                Ok(Some(image)) => return Some(Ok(image)),
                Ok(None) => None,
                Err(request) => Some(request),
            };
            if let Some(request) = request {
                let loader = cache.clone();
                // Loading belongs to the shared cache, not the first window
                // that happens to request it. Every waiting window observes it.
                runtime.spawn(async move {
                    loader.fetch_and_store_sized(request).await;
                });
            }
            let key = (
                window.window_handle().window_id(),
                ImageRequest {
                    url: url.clone(),
                    max_dimension: max_dimension.clamp(1, 1280),
                }
                .key(),
            );
            if cache.waiters.lock().unwrap().insert(key.clone()) {
                let waiter = ImageWaiter {
                    waiters: cache.waiters.clone(),
                    key,
                };
                let cache = Arc::downgrade(&cache);
                let owner = window.current_view();
                window
                    .spawn(cx, async move |cx| {
                        // Completion also frees capacity for queued visible cards.
                        // The timeout rechecks failed images once their cooldown
                        // expires, even when no other work or user input arrives.
                        let _ = changes
                            .changed()
                            .with_timeout(IMAGE_RETRY_INTERVAL, cx.background_executor())
                            .await;
                        drop(waiter);
                        let _ = cx.update(|window, cx| {
                            if let Some(cache) = cache.upgrade() {
                                cache.release_evicted(cx);
                                cx.notify(owner);
                                window.refresh();
                            }
                        });
                    })
                    .detach();
            }
            None
        }))
    }

    /// Fill a sized parent with cover artwork. Requests start only after layout
    /// confirms the image intersects the current scroll viewport. `img` resolves
    /// ordinary sources during layout, which eagerly queues offscreen grid items.
    pub fn visible_image(
        self: &Arc<Self>,
        url: impl Into<String>,
        max_dimension: u32,
        runtime: tokio::runtime::Handle,
        corner_radius: f32,
    ) -> gpui::AnyElement {
        use gpui::{canvas, div, img, prelude::*, px};
        // Resolve once after visibility is known and retain the decoded image
        // through paint. A second cache lookup can miss if a loader evicts it
        // between prepaint and paint, briefly revealing the placeholder.
        let resolved = std::rc::Rc::new(std::cell::RefCell::new(None));
        let measured = resolved.clone();
        let url = url.into();
        let identity = gpui::SharedString::from(format!(
            "visible-image:{max_dimension}:{}",
            sha256_hex(url.as_bytes())
        ));
        let source = self.image_source(url, max_dimension, runtime);
        let gpui::ImageSource::Custom(load) = source else {
            unreachable!()
        };
        let source = gpui::ImageSource::Custom(Arc::new(move |_, _| {
            resolved.borrow().as_ref().cloned().map(Ok)
        }));
        div()
            .relative()
            .size_full()
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let visible = bounds.intersects(&window.content_mask().bounds);
                        *measured.borrow_mut() =
                            window.with_global_id(identity.into(), |id, window| {
                                window.with_element_state(
                                    id,
                                    |previous: Option<Option<Arc<RenderImage>>>, window| {
                                        // Retain visible artwork across redraws even if the LRU
                                        // entry is evicted. Offscreen images release their pin.
                                        let image = visible
                                            .then(|| {
                                                previous.flatten().or_else(|| {
                                                    load(window, cx).and_then(Result::ok)
                                                })
                                            })
                                            .flatten();
                                        (image.clone(), image)
                                    },
                                )
                            });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                img(source)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .rounded(px(corner_radius))
                    .object_fit(gpui::ObjectFit::Cover),
            )
            .into_any_element()
    }

    /// Counts only; never exposes authenticated image URLs in debug output.
    #[cfg(feature = "debug-bridge")]
    pub fn debug_stats(&self) -> serde_json::Value {
        let state = self.inner.lock().unwrap();
        serde_json::json!({
            "entries": self.entries.entry_count(),
            "in_flight": state.in_flight.len(),
            "completed_loads": state.completed_loads,
            "capacity": self.entries.policy().max_capacity(),
            "byte_weighted": self.byte_weighted,
            "weighted_bytes": self.entries.weighted_size(),
            "decoded_bytes": self.entries.iter().filter_map(|(_, image)| image).map(|image| image.as_bytes(0).map_or(0, |bytes| bytes.len())).sum::<usize>(),
            "pending_gpu_evictions": self.retired.lock().unwrap().len(),
        })
    }

    pub fn avatar(&self, identity: &str) -> Option<Arc<RenderImage>> {
        self.entries.get(&format!("avatar:{identity}")).flatten()
    }

    pub fn claim_avatar(&self, identity: &str, force: bool) -> bool {
        let mut state = self.inner.lock().unwrap();
        let key = format!("avatar:{identity}");
        if state.in_flight.contains(&key) || state.in_flight.len() >= MAX_PENDING_REQUESTS {
            return false;
        }
        state
            .avatar_attempts
            .retain(|_, last| last.elapsed() < AVATAR_RETRY_INTERVAL);
        if !force
            && state
                .avatar_attempts
                .get(identity)
                .is_some_and(|last| last.elapsed() < AVATAR_RETRY_INTERVAL)
        {
            return false;
        }
        if !state.avatar_attempts.contains_key(identity)
            && state.avatar_attempts.len() >= MAX_AVATAR_ATTEMPTS
        {
            return false;
        }
        state
            .avatar_attempts
            .insert(identity.into(), Instant::now());
        state.in_flight.insert(key)
    }

    /// Publish the previous image first; replacing it waits until a new image fully decodes.
    pub async fn load_cached_avatar(&self, identity: &str) {
        if self.avatar(identity).is_some() {
            return;
        }
        let key = format!("avatar:{identity}");
        if let Some(bytes) = read_file_limited(&self.disk_path(&key), MAX_ENCODED_IMAGE_BYTES).await
            && let Some(decoded) = self
                .run_decode(move || decode_to_bgra_render_image(&bytes))
                .await
                .flatten()
        {
            self.entries.insert(key, Some(decoded));
            self.entries.run_pending_tasks();
        }
    }

    pub fn refresh_avatar<'a>(
        &'a self,
        identity: &str,
        url: &'a str,
    ) -> impl Future<Output = ()> + Send + 'a {
        let key = format!("avatar:{identity}");
        let claim = InFlightClaim {
            state: &self.inner,
            changes: &self.changes,
            key: key.clone(),
        };
        async move {
            let _claim = claim;
            let fresh = async {
                let download = self.downloads.acquire().await.ok()?;
                let response = self
                    .http
                    .get(url)
                    .send()
                    .await
                    .ok()?
                    .error_for_status()
                    .ok()?;
                // Share the bounded input with the decode job instead of
                // cloning its encoded bytes into another allocation.
                let bytes =
                    Arc::new(read_response_limited(response, MAX_ENCODED_IMAGE_BYTES).await?);
                drop(download);
                let decode_bytes = bytes.clone();
                let decoded = self
                    .run_decode(move || decode_to_bgra_render_image(&decode_bytes))
                    .await
                    .flatten()?;
                let target = self.disk_path(&key);
                let temporary = target.with_extension("pending");
                if tokio::fs::write(&temporary, bytes.as_ref()).await.is_ok() {
                    let _ = tokio::fs::rename(temporary, target).await;
                }
                Some(decoded)
            }
            .await;
            if let Some(image) = fresh {
                self.entries.insert(key, Some(image));
                self.entries.run_pending_tasks();
            }
        }
    }

    async fn fetch_and_decode(&self, url: &str, max_dimension: u32) -> Option<Arc<RenderImage>> {
        let disk_path = self.disk_path(url);
        if let Some(bytes) = read_file_limited(&disk_path, MAX_ENCODED_IMAGE_BYTES).await {
            if let Some(image) = self
                .run_decode(move || decode_to_bgra_render_image_max_dim(&bytes, max_dimension))
                .await
                .flatten()
            {
                return Some(image);
            }
            // A partial/invalid cache entry must not poison this URL forever.
            let _ = tokio::fs::remove_file(&disk_path).await;
        }
        if let Some(image) = self.download_image(url, max_dimension, &disk_path).await {
            return Some(image);
        }
        let resolver = self.fallback.lock().unwrap().clone()?;
        let alternative = resolver(url.into()).await?;
        if alternative == url {
            return None;
        }
        self.download_image(&alternative, max_dimension, &disk_path)
            .await
    }

    async fn download_image(
        &self,
        url: &str,
        max_dimension: u32,
        disk_path: &Path,
    ) -> Option<Arc<RenderImage>> {
        let download = self.downloads.acquire().await.ok()?;
        let response = self
            .http
            .get(url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let bytes = Arc::new(read_response_limited(response, MAX_ENCODED_IMAGE_BYTES).await?);
        drop(download);
        let input = bytes.clone();
        let decoded = self
            .run_decode(move || decode_to_bgra_render_image_max_dim(&input, max_dimension))
            .await
            .flatten()?;
        // Cache only successfully decoded bytes, and never expose partial writes
        // to a simultaneous request for another thumbnail size.
        let temporary = disk_path.with_extension(format!("{}.pending", max_dimension));
        if tokio::fs::write(&temporary, bytes.as_ref()).await.is_ok() {
            let _ = tokio::fs::rename(temporary, disk_path).await;
        }
        Some(decoded)
    }

    async fn run_decode<T: Send + 'static>(
        &self,
        decode: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let permit = self.decodes.clone().acquire_owned().await.ok()?;
        tokio::task::spawn_blocking(move || {
            // A started blocking job cannot be cancelled. Keep its permit until
            // the actual decode finishes, even if its async caller is dropped.
            let _permit = permit;
            decode()
        })
        .await
        .ok()
    }

    fn disk_path(&self, url: &str) -> PathBuf {
        let hex = sha256_hex(url.as_bytes());
        self.cache_dir.join(format!("{hex}.img"))
    }
}

/// Decodes JPEG/PNG/WebP/GIF bytes into a GPU-ready BGRA `RenderImage` (downscaling images larger
/// than 1280px to keep GPU atlas usage crisp and fast).
pub fn decode_to_bgra_render_image(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    decode_to_bgra_render_image_max_dim(bytes, 1280)
}

/// Decodes JPEG/PNG/WebP/GIF bytes into a GPU-ready BGRA `RenderImage`, downscaling to `max_dim`.
pub fn decode_to_bgra_render_image_max_dim(bytes: &[u8], max_dim: u32) -> Option<Arc<RenderImage>> {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_DIMENSION);
    limits.max_image_height = Some(MAX_SOURCE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    decode_with_limits(bytes, max_dim, limits)
}

fn decode_with_limits(
    bytes: &[u8],
    max_dim: u32,
    mut limits: image::Limits,
) -> Option<Arc<RenderImage>> {
    if bytes.len() > MAX_ENCODED_IMAGE_BYTES {
        return None;
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    // Apply codec limits before constructing the decoder (PNG needs these at
    // construction time), then reserve the output before any pixel allocation.
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    let rgba_bytes = u64::from(width)
        .checked_mul(u64::from(height))?
        .checked_mul(4)?;
    if limits.max_alloc.is_some_and(|budget| rgba_bytes > budget) {
        return None;
    }
    limits.reserve(decoder.total_bytes()).ok()?;
    decoder.set_limits(limits).ok()?;
    let mut img = image::DynamicImage::from_decoder(decoder).ok()?;
    let (w, h) = (img.width(), img.height());
    if w > max_dim || h > max_dim {
        img = img.thumbnail(max_dim, max_dim);
    }
    let mut rgba = img.into_rgba8();
    // GPUI RenderImage expects BGRA byte order.
    for px in rgba.pixels_mut() {
        px.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(smallvec![Frame::new(rgba)])))
}

#[cfg(test)]
mod avatar_tests {
    use super::*;
    use std::{
        future::Future,
        io::Cursor,
        sync::atomic::{AtomicBool, Ordering},
        task::Poll,
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    #[test]
    fn streaming_buffer_growth_stays_within_the_input_budget() {
        let mut bytes = Vec::new();
        let chunk = [1; 18_000];
        assert!(append_limited(&mut bytes, &chunk, 32_768).is_some());
        assert!(append_limited(&mut bytes, &chunk[..5000], 32_768).is_some());
        assert!(bytes.capacity() <= 32_768);
        assert!(append_limited(&mut bytes, &chunk[..10_000], 32_768).is_none());
        assert_eq!(
            bytes.len(),
            23_000,
            "reject before copying an excessive chunk"
        );
        assert!(bytes.capacity() <= 32_768);
    }

    #[tokio::test]
    async fn response_limits_check_declared_and_streamed_body_sizes() {
        async fn response(wire: &'static [u8]) -> reqwest::Response {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                assert!(socket.read(&mut request).await.unwrap() > 0);
                // A client may close immediately after rejecting the header.
                let _ = socket.write_all(wire).await;
            });
            let response = reqwest::Client::new()
                .get(format!("http://{address}/image"))
                .send()
                .await
                .unwrap();
            server.await.unwrap();
            response
        }

        let declared =
            response(b"HTTP/1.1 200 OK\r\nContent-Length: 33\r\nConnection: close\r\n\r\nx").await;
        assert!(read_response_limited(declared, 32).await.is_none());

        let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n4\r\nabcd\r\n4\r\nefgh\r\n0\r\n\r\n";
        assert!(
            read_response_limited(response(chunked).await, 7)
                .await
                .is_none()
        );
        assert_eq!(
            read_response_limited(response(chunked).await, 8)
                .await
                .unwrap(),
            b"abcdefgh"
        );

        let without_length =
            response(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nabcdefgh").await;
        assert!(read_response_limited(without_length, 7).await.is_none());
    }

    #[tokio::test]
    async fn cached_file_reads_obey_the_same_input_limit() {
        let directory =
            std::env::temp_dir().join(format!("velorra-file-limit-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("image.img");
        tokio::fs::write(&path, b"abcdefgh").await.unwrap();
        assert!(read_file_limited(&path, 7).await.is_none());
        assert_eq!(read_file_limited(&path, 8).await.unwrap(), b"abcdefgh");
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn decode_limits_apply_before_thumbnailing_and_keep_normal_artwork_working() {
        let mut encoded = Cursor::new(Vec::new());
        image::DynamicImage::new_luma8(16, 16)
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        // The small source fits in 256 grayscale bytes, but needs 1024 RGBA
        // bytes. Do not rely solely on the codec's native output pixel size.
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(512);
        assert!(decode_with_limits(encoded.get_ref(), 4, limits).is_none());
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8);
        assert!(decode_with_limits(encoded.get_ref(), 4, limits).is_none());

        let image = decode_to_bgra_render_image_max_dim(encoded.get_ref(), 4).unwrap();
        assert_eq!(image.size(0).width.0, 4);
        assert_eq!(image.size(0).height.0, 4);
        assert_eq!(image.as_bytes(0).unwrap().len(), 4 * 4 * 4);
    }

    #[test]
    fn sha256_upgrade_preserves_existing_disk_cache_keys() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[tokio::test]
    async fn dropping_an_unpolled_image_load_releases_its_claim() {
        let directory =
            std::env::temp_dir().join(format!("velorra-unpolled-load-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        let request = cache.get_or_claim_sized("poster", 256).unwrap_err();
        drop(cache.fetch_and_store_sized(request));
        assert!(
            cache.get_or_claim_sized("poster", 256).is_err(),
            "a cancelled loader must not permanently consume a request slot"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn cancelling_a_pending_image_load_releases_its_claim() {
        let directory =
            std::env::temp_dir().join(format!("velorra-cancelled-load-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        let _busy_downloads = cache.downloads.acquire_many(12).await.unwrap();
        let request = cache.get_or_claim_sized("poster", 256).unwrap_err();
        let mut load = Box::pin(cache.fetch_and_store_sized(request));
        std::future::poll_fn(|cx| match load.as_mut().poll(cx) {
            Poll::Pending => Poll::Ready(()),
            Poll::Ready(()) => panic!("the exhausted download pool must block the load"),
        })
        .await;
        drop(load);
        assert!(
            cache.get_or_claim_sized("poster", 256).is_err(),
            "dropping a pending loader must allow the image to be retried"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn avatars_share_the_global_pending_request_limit() {
        let directory =
            std::env::temp_dir().join(format!("velorra-avatar-limit-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        let claimed = (0..1000)
            .filter(|index| cache.claim_avatar(&format!("avatar-{index}"), true))
            .count();
        assert_eq!(
            claimed, 32,
            "avatars must obey the same backpressure as posters"
        );
        assert!(matches!(cache.get_or_claim("poster"), Ok(None)));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn cancelling_an_avatar_refresh_releases_its_claim() {
        let directory =
            std::env::temp_dir().join(format!("velorra-avatar-cancel-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        assert!(cache.claim_avatar("user", false));
        drop(cache.refresh_avatar("user", "http://127.0.0.1/avatar"));
        assert!(cache.claim_avatar("user", true));
        let _busy_downloads = cache.downloads.acquire_many(12).await.unwrap();
        let mut refresh = Box::pin(cache.refresh_avatar("user", "http://127.0.0.1/avatar"));
        std::future::poll_fn(|cx| match refresh.as_mut().poll(cx) {
            Poll::Pending => Poll::Ready(()),
            Poll::Ready(()) => panic!("avatars must wait for a shared download slot"),
        })
        .await;
        drop(refresh);
        assert!(cache.claim_avatar("user", true));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn cancelled_decode_keeps_its_slot_until_the_blocking_job_finishes() {
        let directory =
            std::env::temp_dir().join(format!("velorra-decode-cancel-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        let loader = cache.clone();
        let (started, started_rx) = tokio::sync::oneshot::channel();
        let (release, release_rx) = std::sync::mpsc::channel();
        let task = tokio::spawn(async move {
            loader
                .run_decode(move || {
                    let _ = started.send(());
                    release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                })
                .await
        });
        tokio::time::timeout(Duration::from_secs(2), started_rx)
            .await
            .unwrap()
            .unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        let slots_while_blocking = cache.decodes.available_permits();
        release.send(()).unwrap();
        let _all_slots =
            tokio::time::timeout(Duration::from_secs(2), cache.decodes.acquire_many(6))
                .await
                .expect("the finished blocking job must return its slot")
                .unwrap();
        assert_eq!(
            slots_while_blocking, 5,
            "aborting an async waiter must not admit another CPU decode prematurely"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn avatar_retry_bookkeeping_is_bounded_and_expires() {
        let directory =
            std::env::temp_dir().join(format!("velorra-avatar-attempts-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        for index in 0..MAX_AVATAR_ATTEMPTS {
            let identity = format!("avatar-{index}");
            assert!(cache.claim_avatar(&identity, true));
            drop(cache.refresh_avatar(&identity, "http://127.0.0.1/avatar"));
        }
        assert!(!cache.claim_avatar("new-avatar", true));
        {
            let mut state = cache.inner.lock().unwrap();
            assert_eq!(state.avatar_attempts.len(), MAX_AVATAR_ATTEMPTS);
            let expired = Instant::now() - AVATAR_RETRY_INTERVAL;
            for attempt in state.avatar_attempts.values_mut() {
                *attempt = expired;
            }
        }
        assert!(cache.claim_avatar("new-avatar", false));
        assert_eq!(cache.inner.lock().unwrap().avatar_attempts.len(), 1);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn recently_used_posters_survive_eviction_and_claims_are_deduplicated() {
        let directory = std::env::temp_dir().join(format!("velorra-lru-{}", std::process::id()));
        let cache = ImageCache::with_capacity(directory.clone(), 2);
        let mut bytes = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            2,
            2,
            image::Rgba([1, 2, 3, 255]),
        ))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
        for url in ["poster-a", "poster-b", "poster-c"] {
            tokio::fs::write(cache.disk_path(url), bytes.get_ref())
                .await
                .unwrap();
        }
        assert!(cache.get_or_claim("poster-a").is_err());
        assert!(matches!(cache.get_or_claim("poster-a"), Ok(None)));
        cache.fetch_and_store("poster-a".into()).await;
        assert!(cache.get_or_claim("poster-b").is_err());
        cache.fetch_and_store("poster-b".into()).await;
        let visible = cache.get_or_claim("poster-a").unwrap().unwrap();
        assert!(cache.get_or_claim("poster-c").is_err());
        cache.fetch_and_store("poster-c".into()).await;
        assert!(Arc::ptr_eq(
            &visible,
            &cache.get_or_claim("poster-a").unwrap().unwrap()
        ));
        assert!(
            cache.get_or_claim("poster-b").is_err(),
            "least recently used entry is evicted"
        );
        assert!(matches!(cache.get_or_claim(""), Ok(None)));
        std::fs::remove_dir_all(directory).unwrap();
    }

    async fn image_recovery_server() -> (
        String,
        Arc<std::sync::atomic::AtomicUsize>,
        tokio::task::JoinHandle<()>,
    ) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let count = Arc::new(AtomicUsize::new(0));
        let hits = count.clone();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(16, 16)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let task = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                let length = socket.read(&mut request).await.unwrap();
                let request = String::from_utf8_lossy(&request[..length]);
                let attempt = hits.fetch_add(1, Ordering::SeqCst);
                let missing = request.starts_with("GET /missing ")
                    || (request.starts_with("GET /retry ") && attempt == 0);
                let status = if missing { "404 Not Found" } else { "200 OK" };
                let body = if missing {
                    &b"missing"[..]
                } else {
                    png.get_ref().as_slice()
                };
                socket
                    .write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    )
                    .await
                    .unwrap();
                socket.write_all(body).await.unwrap();
            }
        });
        (format!("http://{address}"), count, task)
    }

    #[tokio::test]
    async fn missing_artwork_uses_one_fallback_and_shares_recovered_bytes_across_sizes() {
        use std::sync::atomic::Ordering;
        let directory =
            std::env::temp_dir().join(format!("velorra-fallback-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        let (base, count, task) = image_recovery_server().await;
        let original = format!("{base}/missing");
        let alternate = format!("{base}/fallback");
        cache.set_fallback_resolver(move |_| {
            let url = alternate.clone();
            async move { Some(url) }
        });
        let request = cache.get_or_claim_sized(&original, 256).unwrap_err();
        cache.fetch_and_store_sized(request).await;
        assert!(cache.get_or_claim_sized(&original, 256).unwrap().is_some());
        let request = cache.get_or_claim_sized(&original, 128).unwrap_err();
        cache.fetch_and_store_sized(request).await;
        assert!(cache.get_or_claim_sized(&original, 128).unwrap().is_some());
        assert_eq!(
            count.load(Ordering::SeqCst),
            2,
            "one failed original and one fallback request; the next size uses disk bytes"
        );
        task.abort();
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn corrupt_disk_artwork_is_replaced_by_a_valid_download() {
        let directory =
            std::env::temp_dir().join(format!("velorra-corrupt-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        let (base, _, task) = image_recovery_server().await;
        let url = format!("{base}/valid");
        std::fs::write(cache.disk_path(&url), b"partial image data").unwrap();
        let request = cache.get_or_claim_sized(&url, 128).unwrap_err();
        cache.fetch_and_store_sized(request).await;
        assert!(cache.get_or_claim_sized(&url, 128).unwrap().is_some());
        assert!(image::load_from_memory(&std::fs::read(cache.disk_path(&url)).unwrap()).is_ok());
        task.abort();
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn missing_artwork_recovers_after_a_bounded_failure_cooldown() {
        use std::sync::atomic::Ordering;
        let directory =
            std::env::temp_dir().join(format!("velorra-image-retry-{}", std::process::id()));
        let mut cache = ImageCache::new(directory.clone());
        Arc::get_mut(&mut cache).unwrap().failures = moka::sync::Cache::builder()
            .max_capacity(1024)
            .time_to_live(Duration::from_millis(100))
            .build();
        let (base, count, task) = image_recovery_server().await;
        let url = format!("{base}/retry");
        let request = cache.get_or_claim_sized(&url, 128).unwrap_err();
        cache.fetch_and_store_sized(request).await;
        assert!(matches!(cache.get_or_claim_sized(&url, 128), Ok(None)));
        assert_eq!(
            count.load(Ordering::SeqCst),
            1,
            "redraws must not hammer a missing image"
        );
        tokio::time::sleep(Duration::from_millis(150)).await;
        let request = cache.get_or_claim_sized(&url, 128).unwrap_err();
        cache.fetch_and_store_sized(request).await;
        assert!(cache.get_or_claim_sized(&url, 128).unwrap().is_some());
        assert_eq!(count.load(Ordering::SeqCst), 2);
        task.abort();
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn cached_posters_decode_while_all_download_slots_are_busy() {
        let directory =
            std::env::temp_dir().join(format!("velorra-download-isolation-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        let mut bytes = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(16, 16)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        tokio::fs::write(cache.disk_path("cached"), bytes.get_ref())
            .await
            .unwrap();
        let _busy_downloads = cache.downloads.acquire_many(12).await.unwrap();
        let request = cache.get_or_claim_sized("cached", 256).unwrap_err();
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            cache.fetch_and_store_sized(request),
        )
        .await
        .expect("disk hits must bypass the download queue");
        assert!(cache.get_or_claim_sized("cached", 256).unwrap().is_some());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn thumbnail_variants_share_disk_bytes_and_retire_evicted_gpu_images() {
        let directory = std::env::temp_dir().join(format!("velorra-sized-{}", std::process::id()));
        let cache = ImageCache::with_capacity(directory.clone(), 1);
        let mut bytes = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            800,
            1200,
            image::Rgba([1, 2, 3, 255]),
        ))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
        tokio::fs::write(cache.disk_path("poster"), bytes.get_ref())
            .await
            .unwrap();
        let large = cache.get_or_claim_sized("poster", 512).unwrap_err();
        cache.fetch_and_store_sized(large).await;
        let large = cache.get_or_claim_sized("poster", 512).unwrap().unwrap();
        assert_eq!(large.size(0).height.0, 512);
        let small = cache.get_or_claim_sized("poster", 128).unwrap_err();
        cache.fetch_and_store_sized(small).await;
        let small = cache.get_or_claim_sized("poster", 128).unwrap().unwrap();
        assert_eq!(small.size(0).height.0, 128);
        assert!(
            cache
                .retired
                .lock()
                .unwrap()
                .iter()
                .any(|image| Arc::ptr_eq(image, &large))
        );
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn scrolling_cannot_queue_unbounded_image_requests() {
        let directory = std::env::temp_dir().join(format!("velorra-claims-{}", std::process::id()));
        let cache = ImageCache::new(directory.clone());
        let claimed = (0..1000)
            .filter(|index| {
                cache
                    .get_or_claim_sized(&format!("poster-{index}"), 512)
                    .is_err()
            })
            .count();
        assert_eq!(claimed, 32);
        assert_eq!(cache.inner.lock().unwrap().in_flight.len(), 32);
        assert_eq!(cache.decodes.available_permits(), 6);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn moka_enforces_the_decoded_byte_budget_and_reports_gpu_retirements() {
        let directory = std::env::temp_dir().join(format!("velorra-budget-{}", std::process::id()));
        let cache = ImageCache::with_memory_budget(directory.clone(), 40_000);
        for index in 0..10 {
            let key = format!("poster-{index}");
            let image = Arc::new(RenderImage::new(smallvec![Frame::new(
                image::RgbaImage::new(64, 64)
            )]));
            cache.entries.insert(key, Some(image));
            cache.entries.run_pending_tasks();
        }
        assert!(cache.entries.weighted_size() <= 40_000);
        assert!(cache.entries.entry_count() <= 2);
        assert!(!cache.retired.lock().unwrap().is_empty());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn avatar_survives_restart_failed_refresh_and_url_change() {
        let directory = std::env::temp_dir().join(format!(
            "velorra-avatar-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/avatar", listener.local_addr().unwrap());
        let fail = Arc::new(AtomicBool::new(false));
        let red = Arc::new(AtomicBool::new(false));
        let (fail_server, red_server) = (fail.clone(), red.clone());
        let task = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                let _ = socket.read(&mut request).await.unwrap();
                let failed = fail_server.load(Ordering::Relaxed);
                let pixel = if red_server.load(Ordering::Relaxed) {
                    image::Rgba([255, 0, 0, 255])
                } else {
                    image::Rgba([0, 0, 255, 255])
                };
                let mut bytes = Cursor::new(Vec::new());
                image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(2, 2, pixel))
                    .write_to(&mut bytes, image::ImageFormat::Png)
                    .unwrap();
                let body = bytes.into_inner();
                let status = if failed { "503 Unavailable" } else { "200 OK" };
                socket
                    .write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    )
                    .await
                    .unwrap();
                socket.write_all(&body).await.unwrap();
            }
        });
        let cache = ImageCache::new(directory.clone());
        assert!(cache.claim_avatar("user", false));
        assert!(!cache.claim_avatar("user", true));
        cache.refresh_avatar("user", &url).await;
        let previous = cache.avatar("user").unwrap().as_bytes(0).unwrap().to_vec();
        assert!(
            !cache.claim_avatar("user", false),
            "A failed/missing image must not trigger a request every render"
        );
        drop(cache);
        let cache = ImageCache::new(directory.clone());
        cache.load_cached_avatar("user").await;
        assert_eq!(cache.avatar("user").unwrap().as_bytes(0).unwrap(), previous);
        fail.store(true, Ordering::Relaxed);
        assert!(cache.claim_avatar("user", true));
        cache.refresh_avatar("user", &url).await;
        assert_eq!(cache.avatar("user").unwrap().as_bytes(0).unwrap(), previous);
        fail.store(false, Ordering::Relaxed);
        red.store(true, Ordering::Relaxed);
        assert!(cache.claim_avatar("user", true));
        // Metadata can supply a new URL without changing the persistent identity/cache key.
        assert_eq!(cache.avatar("user").unwrap().as_bytes(0).unwrap(), previous);
        cache
            .refresh_avatar("user", &format!("{url}?revision=2"))
            .await;
        assert_ne!(cache.avatar("user").unwrap().as_bytes(0).unwrap(), previous);
        drop(cache);
        let cache = ImageCache::new(directory.clone());
        cache.load_cached_avatar("user").await;
        assert_ne!(cache.avatar("user").unwrap().as_bytes(0).unwrap(), previous);
        task.abort();
        std::fs::remove_dir_all(directory).unwrap();
    }
}

#[cfg(test)]
mod visible_frame_tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext, Window, canvas, div, prelude::*, px};

    struct ImageFrameHost {
        images: Arc<ImageCache>,
        runtime: tokio::runtime::Handle,
        top: f32,
    }
    impl Render for ImageFrameHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let cache = self.images.clone();
            div()
                .size_full()
                .child(
                    div()
                        .mt(px(self.top))
                        .size(px(100.0))
                        .child(
                            self.images
                                .visible_image("poster", 128, self.runtime.clone(), 0.0),
                        ),
                )
                // A background loader can evict a previously resolved image at
                // any time. Simulate that exact boundary deterministically.
                .child(
                    canvas(
                        move |_, _, _| {
                            cache.entries.invalidate("image:128:poster");
                            cache.entries.run_pending_tasks();
                        },
                        |_, _, _, _| {},
                    )
                    .size(px(1.0)),
                )
        }
    }

    struct WaitingImageHost {
        images: Arc<ImageCache>,
        runtime: tokio::runtime::Handle,
    }

    impl Render for WaitingImageHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(div().size(px(100.0)).child(self.images.visible_image(
                    "prefetched-poster",
                    128,
                    self.runtime.clone(),
                    0.0,
                )))
        }
    }

    #[gpui::test]
    async fn externally_started_artwork_repaints_an_idle_window(cx: &mut TestAppContext) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let directory =
            std::env::temp_dir().join(format!("velorra-prefetch-frame-{}", std::process::id()));
        let images = ImageCache::new(directory.clone());
        let mut bytes = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            16,
            16,
            image::Rgba([1, 2, 3, 255]),
        ))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
        std::fs::write(images.disk_path("prefetched-poster"), bytes.into_inner()).unwrap();
        // Library prefetch starts before the visible card can own the request.
        let request = images
            .get_or_claim_sized("prefetched-poster", 128)
            .unwrap_err();
        let cache = images.clone();
        let handle = runtime.handle().clone();
        let first_images = images.clone();
        let first_handle = handle.clone();
        let (_, first) = cx.add_window_view(move |_, _| WaitingImageHost {
            images: first_images,
            runtime: first_handle,
        });
        let mut first = first.clone();
        let (_, cx) = cx.add_window_view(move |_, _| WaitingImageHost {
            images,
            runtime: handle,
        });
        cx.run_until_parked();
        assert_eq!(cache.waiters.lock().unwrap().len(), 2);
        for _ in 0..5 {
            first.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
        assert_eq!(
            cache.waiters.lock().unwrap().len(),
            2,
            "redraws must not duplicate pending subscriptions"
        );
        runtime.block_on(cache.fetch_and_store_sized(request));
        let image = cache
            .get_or_claim_sized("prefetched-poster", 128)
            .unwrap()
            .unwrap();
        // No focus, resize, pointer event, notification or manual redraw.
        cx.run_until_parked();
        assert!(
            cx.update(|window, _| window.has_image_frame_atlas_entry(image.id, 0)),
            "a completed prefetch must paint without waiting for user input"
        );
        assert!(
            first.update(|window, _| window.has_image_frame_atlas_entry(image.id, 0)),
            "every window waiting on the same image must paint"
        );
        assert!(cache.waiters.lock().unwrap().is_empty());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[gpui::test]
    async fn cancelled_prefetch_releases_capacity_and_wakes_queued_artwork(
        cx: &mut TestAppContext,
    ) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let directory =
            std::env::temp_dir().join(format!("velorra-queued-frame-{}", std::process::id()));
        let images = ImageCache::new(directory.clone());
        let requests: Vec<_> = (0..MAX_PENDING_REQUESTS)
            .map(|i| {
                images
                    .get_or_claim_sized(&format!("busy-{i}"), 128)
                    .unwrap_err()
            })
            .collect();
        let cache = images.clone();
        let handle = runtime.handle().clone();
        let (_, cx) = cx.add_window_view(move |_, _| WaitingImageHost {
            images,
            runtime: handle,
        });
        cx.run_until_parked();
        assert!(
            !cache
                .inner
                .lock()
                .unwrap()
                .in_flight
                .contains("image:128:prefetched-poster")
        );
        drop(cache.fetch_and_store_sized(requests.into_iter().next().unwrap()));
        cx.run_until_parked();
        assert!(
            cache
                .inner
                .lock()
                .unwrap()
                .in_flight
                .contains("image:128:prefetched-poster"),
            "freeing a slot must wake cards that could not start a request"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[gpui::test]
    async fn failed_prefetch_retries_after_cooldown_without_input(cx: &mut TestAppContext) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let directory =
            std::env::temp_dir().join(format!("velorra-retry-frame-{}", std::process::id()));
        let images = ImageCache::new(directory.clone());
        let request = images
            .get_or_claim_sized("prefetched-poster", 128)
            .unwrap_err();
        let cache = images.clone();
        let handle = runtime.handle().clone();
        let (_, cx) = cx.add_window_view(move |_, _| WaitingImageHost {
            images,
            runtime: handle,
        });
        runtime.block_on(cache.fetch_and_store_sized(request));
        cx.run_until_parked();
        let key = "image:128:prefetched-poster";
        assert!(cache.failures.contains_key(key));
        assert!(cache.inner.lock().unwrap().in_flight.is_empty());
        // Moka uses wall time, GPUI's executor uses a simulated clock. Expire
        // the failure explicitly before advancing the UI's cooldown timer.
        cache.failures.invalidate(key);
        cx.executor().advance_clock(IMAGE_RETRY_INTERVAL);
        cx.run_until_parked();
        assert!(
            cache.inner.lock().unwrap().in_flight.contains(key),
            "a failed external load must retry after cooldown on an idle page"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[gpui::test]
    async fn visible_artwork_survives_eviction_between_prepaint_and_paint(cx: &mut TestAppContext) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let directory = std::env::temp_dir().join(format!("gpui-frame-{}", std::process::id()));
        let images = ImageCache::new(directory.clone());
        let image = Arc::new(RenderImage::new(smallvec![Frame::new(
            image::RgbaImage::from_pixel(16, 16, image::Rgba([1, 2, 3, 255]),)
        )]));
        images
            .entries
            .insert("image:128:poster".into(), Some(image.clone()));
        images.entries.run_pending_tasks();
        let cache = images.clone();
        let (host, cx) = cx.add_window_view(move |_, _| ImageFrameHost {
            images,
            top: 0.0,
            runtime: runtime.handle().clone(),
        });
        cx.run_until_parked();
        assert!(
            cx.update(|window, _| window.has_image_frame_atlas_entry(image.id, 0)),
            "the resolved image must still paint even when its cache entry was evicted"
        );
        for width in [800.0, 1000.0, 650.0, 1360.0, 900.0] {
            cx.simulate_resize(gpui::size(px(width), px(600.0)));
            host.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            assert_eq!(
                cache.inner.lock().unwrap().in_flight.len(),
                0,
                "resizing must retain visible artwork instead of requesting the evicted image again"
            );
        }
        host.update(cx, |host, cx| {
            host.top = 800.0;
            cx.notify();
        });
        cx.run_until_parked();
        host.update(cx, |host, cx| {
            host.top = 0.0;
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(
            cache.inner.lock().unwrap().in_flight.len(),
            1,
            "leaving the viewport releases the retained image, so returning can reload it"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}
