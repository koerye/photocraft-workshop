//! Persistent non-blocking latest-wins background bake worker for Game UI Studio.
//!
//! Keeps slider scrubbing, text editing, color picking, zooming, and panning at 60–144 FPS by
//! moving all pixel baking (`compile_ui_fast`, `compile_ui`, `render_component_stress_sheet`) off
//! the egui UI thread. Intermediate requests received while a job is running are coalesced via a
//! single latest-wins slot so stale work never queues up.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::thread::{self, JoinHandle};

use craft_ui_composer::{
    FastUiPreview, RenderOutcome, StressSheetOutcome, StyleDNA, UISpec, compile_ui,
    compile_ui_fast, render_component_stress_sheet,
};
use web_time::Instant;

/// Baking fidelity / target mode executed on the background worker thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BakeQuality {
    /// Interactive 0.5× composite-only preview for ultra-responsive slider scrubbing (~8–15 ms).
    FastHalf,
    /// Full 1.0× sharp composite-only render, skipping 7 unused separated `RgbaImage` conversions.
    FullComposite,
    /// Crisp 2.0× HiDPI/Retina supersampled composite render (e.g. `2560×1440` for `1280×720` specs).
    FullRetina2x,
    /// Full 1.0× 7-layer + composite render, run only for `SingleLayer` view or export.
    FullAllLayers,
    /// 4-state & 9-slice stress verification sheet, run only when `StressSheet` view is active.
    StressSheet,
}

/// Self-contained baking job submitted from the UI thread to [`UiBakeWorker`].
pub struct BakeRequest {
    /// Monotonically increasing worker submission sequence.
    pub seq: u64,
    /// Document revision (`doc_rev` for canvas/layers, `style_rev` for stress sheet).
    pub rev: u64,
    pub quality: BakeQuality,
    pub spec: UISpec,
    pub style: StyleDNA,
    /// Optional egui context woken immediately when the bake finishes (`None` in headless tests).
    pub ctx: Option<egui::Context>,
}

/// Completed payload produced by [`UiBakeWorker`].
pub enum BakePayload {
    Fast(Box<FastUiPreview>),
    FullLayers(Box<RenderOutcome>),
    Stress(Box<StressSheetOutcome>),
    Error(String),
}

/// Finished background bake returned over the result channel.
pub struct BakeResult {
    pub seq: u64,
    pub rev: u64,
    pub quality: BakeQuality,
    pub elapsed_ms: f32,
    pub payload: BakePayload,
}

struct PendingSlot {
    latest: Option<BakeRequest>,
    shutdown: bool,
    #[cfg(test)]
    paused: bool,
}

/// Owns a single lightweight background thread (`ui-studio-baker`) with latest-wins coalescing
/// and graceful `Drop` shutdown so no threads leak during workspace switching or unit tests.
pub struct UiBakeWorker {
    shared: Arc<(Mutex<PendingSlot>, Condvar)>,
    busy: Arc<AtomicBool>,
    rx: mpsc::Receiver<BakeResult>,
    handle: Option<JoinHandle<()>>,
}

impl UiBakeWorker {
    /// Spawn the persistent background UI bake worker thread.
    pub fn spawn() -> Option<Self> {
        let shared = Arc::new((
            Mutex::new(PendingSlot {
                latest: None,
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
            .name("ui-studio-baker".to_owned())
            .spawn(move || worker_loop(&thread_shared, &thread_busy, &tx))
            .ok()?;

        Some(Self {
            shared,
            busy,
            rx,
            handle: Some(handle),
        })
    }

    /// Submit a bake request into the latest-wins slot, dropping any unstarted older request.
    pub fn submit(&self, req: BakeRequest) {
        let (lock, cvar) = &*self.shared;
        let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.shutdown {
            return;
        }
        slot.latest = Some(req);
        self.busy.store(true, Ordering::Release);
        drop(slot);
        cvar.notify_one();
    }

    /// Non-blocking poll for one completed [`BakeResult`].
    pub fn try_recv(&self) -> Option<BakeResult> {
        self.rx.try_recv().ok()
    }

    /// Returns `true` while a job is queued or actively baking on the worker thread.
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
    pub fn recv_timeout(&self, timeout: std::time::Duration) -> Option<BakeResult> {
        self.rx.recv_timeout(timeout).ok()
    }
}

impl Drop for UiBakeWorker {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        {
            let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
            slot.shutdown = true;
            slot.latest = None;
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
    tx: &mpsc::Sender<BakeResult>,
) {
    let (lock, cvar) = &**shared;
    loop {
        let req = {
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
                if let Some(next) = slot.latest.take() {
                    busy.store(true, Ordering::Release);
                    break next;
                }
                busy.store(false, Ordering::Release);
                slot = cvar.wait(slot).unwrap_or_else(PoisonError::into_inner);
            }
        };

        let result = execute_bake_request(&req);
        let ctx = req.ctx;
        if tx.send(result).is_err() {
            busy.store(false, Ordering::Release);
            return;
        }
        if let Some(egui_ctx) = ctx {
            egui_ctx.request_repaint();
        }
    }
}

fn execute_bake_request(req: &BakeRequest) -> BakeResult {
    let start = Instant::now();
    let payload = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run_bake_payload(req)
    })) {
        Ok(p) => p,
        Err(_) => BakePayload::Error("UI 后台烘焙遇到内部异常，已自动恢复".to_owned()),
    };
    let elapsed_ms = start.elapsed().as_secs_f32() * 1000.0;
    BakeResult {
        seq: req.seq,
        rev: req.rev,
        quality: req.quality,
        elapsed_ms,
        payload,
    }
}

fn run_bake_payload(req: &BakeRequest) -> BakePayload {
    match req.quality {
        BakeQuality::FastHalf => match compile_ui_fast(&req.spec, &req.style, 0.5) {
            Ok(preview) => BakePayload::Fast(Box::new(preview)),
            Err(err) => BakePayload::Error(format!("UI 快速预览编译失败：{err}")),
        },
        BakeQuality::FullComposite => match compile_ui_fast(&req.spec, &req.style, 1.0) {
            Ok(preview) => BakePayload::Fast(Box::new(preview)),
            Err(err) => BakePayload::Error(format!("UI 高清编译失败：{err}")),
        },
        BakeQuality::FullRetina2x => match compile_ui_fast(&req.spec, &req.style, 2.0) {
            Ok(preview) => BakePayload::Fast(Box::new(preview)),
            Err(err) => BakePayload::Error(format!("UI 2× 超清编译失败：{err}")),
        },
        BakeQuality::FullAllLayers => match compile_ui(&req.spec, &req.style) {
            Ok(outcome) => BakePayload::FullLayers(Box::new(outcome)),
            Err(err) => BakePayload::Error(format!("UI 7层编译失败：{err}")),
        },
        BakeQuality::StressSheet => match render_component_stress_sheet(&req.style) {
            Ok(stress) => BakePayload::Stress(Box::new(stress)),
            Err(err) => BakePayload::Error(format!("压力表渲染失败：{err}")),
        },
    }
}
