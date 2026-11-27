//! Persistent non-blocking latest-wins background worker for Material Node Graph Studio.
//!
//! Moves both `craft_matgraph::evaluate_graph_with_assets` (keeping a warm persistent `EvalCache`
//! on the worker thread for fast incremental node updates) AND CPU 3D Cook-Torrance GGX rendering
//! (`render_pbr_sphere`, `render_pbr_tiled_plane`, `render_pbr_sheet`) off the egui UI thread so
//! node dragging, parameter scrubbing, and 3D sphere orbiting stay smooth at 60–144 FPS.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::thread::{self, JoinHandle};

use craft_matgraph::{
    EvalCache, ExternalAssetMap, MaterialEvalReport, MaterialGraph, NodeOutput, PbrMaterialSet,
    evaluate_graph_with_assets,
};
use egui::ColorImage;

use super::preview::{Preview3DJobParams, render_3d_preview_image};

/// Self-contained material DAG evaluation request submitted from the UI thread.
pub struct EvalRequest {
    /// Monotonically increasing worker sequence number.
    pub seq: u64,
    pub graph: MaterialGraph,
    pub external_assets: ExternalAssetMap,
    /// When `true`, reset the worker's persistent `EvalCache` prior to evaluating.
    pub clear_cache: bool,
    /// Optional 3D preview parameters rendered right after evaluation if provided.
    pub preview_3d: Option<Preview3DJobParams>,
    /// Optional egui context woken immediately when the job finishes (`None` in headless tests).
    pub ctx: Option<egui::Context>,
}

/// Standalone 3D GGX viewport render request (e.g. orbit drag or mode switch without DAG changes).
pub struct Preview3DRequest {
    pub seq: u64,
    pub eval_generation: u64,
    pub key: u64,
    pub material: PbrMaterialSet,
    pub params: Preview3DJobParams,
    pub ctx: Option<egui::Context>,
}

/// Completed payload produced by [`MaterialWorker`].
pub enum WorkerPayload {
    Evaluated {
        material: Box<PbrMaterialSet>,
        report: Box<MaterialEvalReport>,
        node_outputs: HashMap<String, NodeOutput>,
        preview_3d: Option<(u64, ColorImage)>,
    },
    Preview3D {
        eval_generation: u64,
        key: u64,
        image: ColorImage,
    },
    Error(String),
}

/// Finished background job delivered back to the UI thread.
pub struct WorkerResult {
    pub seq: u64,
    pub payload: WorkerPayload,
}

struct PendingSlot {
    latest_eval: Option<EvalRequest>,
    latest_preview_3d: Option<Preview3DRequest>,
    shutdown: bool,
    #[cfg(test)]
    paused: bool,
}

enum NextJob {
    Eval(Box<EvalRequest>),
    Preview3D(Preview3DRequest),
}

/// Persistent single-thread background worker (`mat-studio-worker`) with latest-wins coalescing,
/// panic recovery via `catch_unwind`, and graceful `Drop::join` shutdown.
pub struct MaterialWorker {
    shared: Arc<(Mutex<PendingSlot>, Condvar)>,
    busy: Arc<AtomicBool>,
    rx: mpsc::Receiver<WorkerResult>,
    handle: Option<JoinHandle<()>>,
}

impl MaterialWorker {
    /// Spawn the persistent background Material Studio worker thread.
    pub fn spawn() -> Option<Self> {
        let shared = Arc::new((
            Mutex::new(PendingSlot {
                latest_eval: None,
                latest_preview_3d: None,
                shutdown: false,
                #[cfg(test)]
                paused: false,
            }),
            Condvar::new(),
        ));
        let busy = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();

        let thread_shared = Arc::clone(&shared);
        let thread_busy = Arc::clone(&busy);
        let handle = thread::Builder::new()
            .name("mat-studio-worker".to_owned())
            .spawn(move || worker_loop(&thread_shared, &thread_busy, &tx))
            .ok()?;

        Some(Self {
            shared,
            busy,
            rx,
            handle: Some(handle),
        })
    }

    /// Submit a DAG evaluation request into the latest-wins slot, coalescing intermediate edits
    /// while preserving any pending `clear_cache` flag from superseded requests.
    pub fn submit_eval(&self, mut req: EvalRequest) {
        let (lock, cvar) = &*self.shared;
        let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.shutdown {
            return;
        }
        if let Some(prev) = slot.latest_eval.take() {
            req.clear_cache |= prev.clear_cache;
        }
        slot.latest_eval = Some(req);
        // Any queued 3D render for an older graph is superseded by the incoming evaluation.
        slot.latest_preview_3d = None;
        self.busy.store(true, Ordering::Release);
        drop(slot);
        cvar.notify_one();
    }

    /// Submit a standalone 3D GGX render request into the latest-wins 3D slot.
    pub fn submit_preview_3d(&self, req: Preview3DRequest) {
        let (lock, cvar) = &*self.shared;
        let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.shutdown {
            return;
        }
        slot.latest_preview_3d = Some(req);
        self.busy.store(true, Ordering::Release);
        drop(slot);
        cvar.notify_one();
    }

    /// Non-blocking poll for one completed [`WorkerResult`].
    pub fn try_recv(&self) -> Option<WorkerResult> {
        self.rx.try_recv().ok()
    }

    /// Returns `true` while a DAG evaluation or 3D GGX render is queued or in progress.
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub fn set_paused(&self, paused: bool) {
        let (lock, cvar) = &*self.shared;
        let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
        slot.paused = paused;
        drop(slot);
        if !paused {
            cvar.notify_one();
        }
    }

    #[cfg(test)]
    pub fn recv_timeout(&self, timeout: std::time::Duration) -> Option<WorkerResult> {
        self.rx.recv_timeout(timeout).ok()
    }
}

impl Drop for MaterialWorker {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        {
            let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
            slot.shutdown = true;
            slot.latest_eval = None;
            slot.latest_preview_3d = None;
            #[cfg(test)]
            {
                slot.paused = false;
            }
        }
        cvar.notify_all();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn worker_loop(
    shared: &Arc<(Mutex<PendingSlot>, Condvar)>,
    busy: &Arc<AtomicBool>,
    tx: &mpsc::Sender<WorkerResult>,
) {
    let (lock, cvar) = &**shared;
    let mut eval_cache = EvalCache::new();

    loop {
        let job = {
            let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if slot.shutdown {
                    busy.store(false, Ordering::Release);
                    return;
                }
                #[cfg(test)]
                if slot.paused {
                    slot = cvar.wait(slot).unwrap_or_else(PoisonError::into_inner);
                    continue;
                }
                if let Some(eval_req) = slot.latest_eval.take() {
                    busy.store(true, Ordering::Release);
                    break NextJob::Eval(Box::new(eval_req));
                }
                if let Some(p3d_req) = slot.latest_preview_3d.take() {
                    busy.store(true, Ordering::Release);
                    break NextJob::Preview3D(p3d_req);
                }
                busy.store(false, Ordering::Release);
                slot = cvar.wait(slot).unwrap_or_else(PoisonError::into_inner);
            }
        };

        let (result, ctx) = match job {
            NextJob::Eval(req) => {
                let ctx = req.ctx.clone();
                let res = execute_eval_request(&req, &mut eval_cache);
                (res, ctx)
            }
            NextJob::Preview3D(req) => {
                let ctx = req.ctx.clone();
                let res = execute_preview_3d_request(&req);
                (res, ctx)
            }
        };

        if tx.send(result).is_err() {
            busy.store(false, Ordering::Release);
            return;
        }
        if let Some(egui_ctx) = ctx {
            egui_ctx.request_repaint();
        }
    }
}

fn execute_eval_request(req: &EvalRequest, eval_cache: &mut EvalCache) -> WorkerResult {
    if req.clear_cache {
        eval_cache.clear();
    }
    let assets_opt = (!req.external_assets.is_empty()).then_some(&req.external_assets);
    let eval_attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        evaluate_graph_with_assets(&req.graph, Some(eval_cache), true, assets_opt)
    }));

    let payload = match eval_attempt {
        Ok(Ok((mat, rep, outputs))) => {
            let preview_3d = req.preview_3d.as_ref().and_then(|params| {
                let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    render_3d_preview_image(&mat, params)
                }));
                match rendered {
                    Ok(Ok(img)) => Some((params.key_without_gen, img)),
                    _ => None,
                }
            });
            WorkerPayload::Evaluated {
                material: Box::new(mat),
                report: Box::new(rep),
                node_outputs: outputs,
                preview_3d,
            }
        }
        Ok(Err(err)) => WorkerPayload::Error(err.to_string()),
        Err(_) => {
            *eval_cache = EvalCache::new();
            WorkerPayload::Error("材质后台求值遇到内部异常，已自动恢复".to_owned())
        }
    };

    WorkerResult {
        seq: req.seq,
        payload,
    }
}

fn execute_preview_3d_request(req: &Preview3DRequest) -> WorkerResult {
    let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        render_3d_preview_image(&req.material, &req.params)
    }));
    let payload = match rendered {
        Ok(Ok(image)) => WorkerPayload::Preview3D {
            eval_generation: req.eval_generation,
            key: req.key,
            image,
        },
        Ok(Err(err)) => WorkerPayload::Error(format!("3D PBR 预览渲染失败：{err}")),
        Err(_) => WorkerPayload::Error("3D PBR 后台渲染遇到内部异常，已自动恢复".to_owned()),
    };
    WorkerResult {
        seq: req.seq,
        payload,
    }
}
