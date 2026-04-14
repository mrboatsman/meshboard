//! PMTiles bbox extraction. Streams tiles from a remote source archive and
//! writes a local subset covering the given bbox + zoom range. Runs as a
//! background task so the HTTP request returns immediately; progress is
//! broadcast over the WS channel.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use bytes::Bytes;
use futures::stream::{self, StreamExt};
use pmtiles::reqwest::Client;
use pmtiles::{AsyncPmTilesReader, HashMapCache, PmTilesWriter, TileCoord, TileId};
use tokio::sync::{broadcast, Mutex};

use crate::api::types::{TileDownloadProgress, WsEvent};

/// Maximum bbox area in square degrees. ~ (50° * 50°) → plenty for regional
/// extracts, but prevents accidentally fetching a continent.
const MAX_BBOX_AREA_SQ_DEG: f64 = 50.0 * 50.0;
const FETCH_CONCURRENCY: usize = 16;
/// Per-tile fetch timeout. Protomaps (and similar) occasionally hangs on a
/// handful of tiles toward the tail of a job; without a timeout the job
/// would hang forever.
const TILE_FETCH_TIMEOUT_SECS: u64 = 30;

/// Handle to the in-flight extraction (if any). When `Some`, a job is running
/// and a second request should be rejected.
#[derive(Default)]
pub struct TileJobs {
    inner: Mutex<Option<Arc<TileJob>>>,
}

pub struct TileJob {
    pub cancelled: AtomicBool,
}

impl TileJobs {
    pub async fn start(
        self: &Arc<Self>,
        dst: PathBuf,
        source_url: String,
        bbox: [f64; 4],
        max_zoom: u8,
        event_tx: broadcast::Sender<WsEvent>,
    ) -> Result<(), String> {
        let area = (bbox[2] - bbox[0]).abs() * (bbox[3] - bbox[1]).abs();
        if !area.is_finite() || area <= 0.0 || area > MAX_BBOX_AREA_SQ_DEG {
            return Err(format!(
                "bbox area {area:.2} sq° is out of range (0, {MAX_BBOX_AREA_SQ_DEG}]"
            ));
        }

        let mut slot = self.inner.lock().await;
        if slot.is_some() {
            return Err("a download is already in progress".into());
        }
        let job = Arc::new(TileJob {
            cancelled: AtomicBool::new(false),
        });
        *slot = Some(job.clone());
        drop(slot);

        let jobs = self.clone();
        let event_tx_err = event_tx.clone();
        tokio::spawn(async move {
            let result = run_extract(&job, dst, source_url, bbox, max_zoom, &event_tx).await;
            if let Err(e) = &result {
                let _ = event_tx_err.send(WsEvent::TileDownloadProgress(TileDownloadProgress {
                    phase: "error".into(),
                    done: 0,
                    total: 0,
                    message: Some(e.to_string()),
                }));
            }
            let mut slot = jobs.inner.lock().await;
            *slot = None;
        });
        Ok(())
    }

    pub async fn is_active(&self) -> bool {
        self.inner.lock().await.is_some()
    }

    pub async fn cancel(&self) {
        if let Some(job) = self.inner.lock().await.as_ref() {
            job.cancelled.store(true, Ordering::SeqCst);
        }
    }
}

async fn run_extract(
    job: &TileJob,
    dst: PathBuf,
    source_url: String,
    bbox: [f64; 4],
    max_zoom: u8,
    event_tx: &broadcast::Sender<WsEvent>,
) -> Result<(), String> {
    let _ = event_tx.send(WsEvent::TileDownloadProgress(TileDownloadProgress {
        phase: "opening".into(),
        done: 0,
        total: 0,
        message: Some(source_url.clone()),
    }));

    // Force `Accept-Encoding: identity` so upstream CDNs (Cloudflare, S3
    // gateways) don't transparently gzip the byte-range response. PMTiles
    // range reads must be raw — if reqwest silently decompresses them, the
    // offsets in the PMTiles directory no longer line up and every tile
    // comes back as None, producing an empty ~16 KB archive.
    let mut headers = pmtiles::reqwest::header::HeaderMap::new();
    headers.insert(
        pmtiles::reqwest::header::ACCEPT_ENCODING,
        pmtiles::reqwest::header::HeaderValue::from_static("identity"),
    );
    let client = Client::builder()
        .default_headers(headers)
        .build()
        .map_err(|e| format!("http client: {e}"))?;
    let reader =
        AsyncPmTilesReader::new_with_cached_url(HashMapCache::default(), client, &source_url)
            .await
            .map_err(|e| format!("open remote pmtiles: {e}"))?;
    let header = reader.get_header();
    let tile_type = header.tile_type;
    let tile_compression = header.tile_compression;
    let min_zoom = header.min_zoom;
    let effective_max_zoom = max_zoom.min(header.max_zoom);
    // Metadata isn't strictly needed to serve tiles; some archives ship it in a
    // compression the pmtiles crate rejects. Fall back to an empty object.
    let metadata = match reader.get_metadata().await {
        Ok(m) => m,
        Err(e) => {
            tracing::warn!("read metadata failed ({e}), continuing with empty metadata");
            "{}".to_string()
        }
    };

    // Plan: compute the tile set inside bbox for every zoom in range.
    let mut coords: Vec<TileCoord> = Vec::new();
    for z in min_zoom..=effective_max_zoom {
        let (x0, y0) = lonlat_to_tile(bbox[0], bbox[3], z); // NW
        let (x1, y1) = lonlat_to_tile(bbox[2], bbox[1], z); // SE
        let (xmin, xmax) = (x0.min(x1), x0.max(x1));
        let (ymin, ymax) = (y0.min(y1), y0.max(y1));
        for y in ymin..=ymax {
            for x in xmin..=xmax {
                if let Ok(c) = TileCoord::new(z, x, y) {
                    coords.push(c);
                }
            }
        }
    }
    // Sort by Hilbert tile id so the writer produces a clustered archive.
    coords.sort_by_key(|c| u64::from(TileId::from(*c)));
    let total = coords.len() as u32;

    let _ = event_tx.send(WsEvent::TileDownloadProgress(TileDownloadProgress {
        phase: "fetching".into(),
        done: 0,
        total,
        message: None,
    }));

    // Writer runs on a blocking thread; a channel streams tiles from the
    // concurrent fetch loop.
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {parent:?}: {e}"))?;
    }
    let dst_tmp = dst.with_extension("pmtiles.tmp");
    let dst_tmp_clone = dst_tmp.clone();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<(TileCoord, Bytes)>(256);
    let writer_task = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let file = std::fs::File::create(&dst_tmp_clone)
            .map_err(|e| format!("create tmp file: {e}"))?;
        let mut writer = PmTilesWriter::new(tile_type)
            .tile_compression(tile_compression)
            .min_zoom(min_zoom)
            .max_zoom(effective_max_zoom)
            .bounds(bbox[0], bbox[1], bbox[2], bbox[3])
            .metadata(&metadata)
            .create(file)
            .map_err(|e| format!("init writer: {e}"))?;
        while let Some((coord, bytes)) = rx.blocking_recv() {
            writer
                .add_raw_tile(coord, &bytes)
                .map_err(|e| format!("write tile: {e}"))?;
        }
        writer.finalize().map_err(|e| format!("finalize: {e}"))?;
        Ok(())
    });

    let reader = Arc::new(reader);
    let event_tx_stream = event_tx.clone();
    let cancelled = &job.cancelled;
    let done = Arc::new(std::sync::atomic::AtomicU32::new(0));

    stream::iter(coords.into_iter())
        .for_each_concurrent(FETCH_CONCURRENCY, |coord| {
            let reader = reader.clone();
            let tx = tx.clone();
            let done = done.clone();
            let event_tx_stream = event_tx_stream.clone();
            async move {
                if cancelled.load(Ordering::SeqCst) {
                    return;
                }
                let fetch = reader.get_tile(coord);
                match tokio::time::timeout(
                    std::time::Duration::from_secs(TILE_FETCH_TIMEOUT_SECS),
                    fetch,
                )
                .await
                {
                    Ok(Ok(Some(bytes))) => {
                        let _ = tx.send((coord, bytes)).await;
                    }
                    Ok(Ok(None)) => { /* tile absent in source */ }
                    Ok(Err(e)) => {
                        tracing::warn!("tile {coord:?} fetch error: {e}");
                    }
                    Err(_) => {
                        tracing::warn!("tile {coord:?} timed out after {TILE_FETCH_TIMEOUT_SECS}s");
                    }
                }
                let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                // Emit progress every ~1% (min every 50), and always for the
                // last 100 tiles so the UI doesn't visually stall at the tail.
                let step = (total / 100).max(50);
                if d % step == 0 || d + 100 >= total {
                    let _ = event_tx_stream.send(WsEvent::TileDownloadProgress(
                        TileDownloadProgress {
                            phase: "fetching".into(),
                            done: d,
                            total,
                            message: None,
                        },
                    ));
                }
            }
        })
        .await;

    // Fetches done — signal EOF to writer and wait for it to flush + finalize.
    drop(tx);
    let _ = event_tx.send(WsEvent::TileDownloadProgress(TileDownloadProgress {
        phase: "writing".into(),
        done: total,
        total,
        message: None,
    }));
    tracing::info!("tile fetch complete, finalizing pmtiles");
    writer_task
        .await
        .map_err(|e| format!("writer panicked: {e}"))??;

    if cancelled.load(Ordering::SeqCst) {
        let _ = std::fs::remove_file(&dst_tmp);
        let _ = event_tx.send(WsEvent::TileDownloadProgress(TileDownloadProgress {
            phase: "cancelled".into(),
            done: 0,
            total,
            message: None,
        }));
        return Ok(());
    }

    // Atomic swap
    std::fs::rename(&dst_tmp, &dst).map_err(|e| format!("rename: {e}"))?;

    let _ = event_tx.send(WsEvent::TileDownloadProgress(TileDownloadProgress {
        phase: "done".into(),
        done: total,
        total,
        message: None,
    }));
    Ok(())
}

/// Slippy-map XYZ conversion. Clamps lat to Web Mercator valid range.
fn lonlat_to_tile(lon: f64, lat: f64, z: u8) -> (u32, u32) {
    let n = (1u64 << z) as f64;
    let lat = lat.clamp(-85.051_128_779_8, 85.051_128_779_8);
    let x = ((lon + 180.0) / 360.0 * n).floor().clamp(0.0, n - 1.0) as u32;
    let lat_rad = lat.to_radians();
    let y = ((1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI) / 2.0 * n)
        .floor()
        .clamp(0.0, n - 1.0) as u32;
    (x, y)
}

/// Status snapshot for the settings UI.
#[derive(Debug, serde::Serialize)]
pub struct TileStatus {
    pub present: bool,
    pub path: String,
    pub size_bytes: Option<u64>,
    pub source_url: Option<String>,
    pub bbox: Option<[f64; 4]>,
    pub max_zoom: Option<u8>,
    pub downloaded_at: Option<String>,
    pub job_active: bool,
}

pub async fn status(
    pmtiles_path: &Path,
    db: &sqlx::SqlitePool,
    jobs: &TileJobs,
) -> Result<TileStatus, crate::error::AppError> {
    let meta = tokio::fs::metadata(pmtiles_path).await.ok();
    let present = meta.is_some();
    let size_bytes = meta.as_ref().map(|m| m.len());

    let source_url = crate::db::settings::get_setting(db, "basemap_source_url").await?;
    let bbox = crate::db::settings::get_setting(db, "basemap_bbox")
        .await?
        .and_then(|s| serde_json::from_str::<[f64; 4]>(&s).ok());
    let max_zoom = crate::db::settings::get_setting(db, "basemap_max_zoom")
        .await?
        .and_then(|s| s.parse::<u8>().ok());
    let downloaded_at = crate::db::settings::get_setting(db, "basemap_downloaded_at").await?;

    Ok(TileStatus {
        present,
        path: pmtiles_path.display().to_string(),
        size_bytes,
        source_url,
        bbox,
        max_zoom,
        downloaded_at,
        job_active: jobs.is_active().await,
    })
}
