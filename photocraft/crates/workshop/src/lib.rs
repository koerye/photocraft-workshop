//! Independent AI Workshop crate (`photocraft-workshop`) extracted from `photocraft-ui-egui`.
//!
//! Owns Material Graph Studio (`craft-matgraph` + `craft-pbr-preview`), Game UI Studio
//! (`craft-ui-composer`), Case Library Manager, live PS <-> Material asset bridge, and the
//! `studio.*` MCP/automation RPC handlers. Because `photocraft-ui-egui` (268k LOC) has ZERO
//! dependency edge to this crate or to `craft-ui-composer`/`craft-matgraph`/`craft-pbr-preview`,
//! algorithm and studio-UI iterations compile in ~1 minute without recompiling the PS shell.

use std::any::Any;

use photocraft_doc::DocId;
use photocraft_ui_egui::{PhotocraftApp, StudioMode, WorkshopHost};
use serde_json::Value;

pub mod case_manager;
#[cfg(not(target_arch = "wasm32"))]
pub mod control_studio;
pub mod material_studio;
pub mod presets;
pub mod studio_bridge;
pub mod studio_project;
pub mod ui_studio;

/// Concrete [`WorkshopHost`] installed onto [`PhotocraftApp`] by `apps/photocraft`.
#[derive(Default)]
pub struct WorkshopPlugin {
    /// Persistent state for the independent Substance-style Material Node Graph workspace.
    pub material_studio: material_studio::MaterialStudioState,
    /// Persistent bidirectional live asset bridge between Photo (PS) and Material Graph (SD).
    pub studio_bridge: studio_bridge::StudioAssetBridge,
    /// Persistent state for the independent Game UI Control Studio workspace.
    pub ui_studio: ui_studio::UiStudioState,
    /// Shared visual Case Library & PBR Texture Library thumbnail gallery / delete manager.
    pub case_manager: case_manager::CaseManagerState,
}

/// Install the default [`WorkshopPlugin`] onto `app`.
pub fn install(app: &mut PhotocraftApp) {
    app.install_workshop(Box::new(WorkshopPlugin::default()));
}

/// Borrow the installed [`WorkshopPlugin`] immutably, if installed on `app`.
pub fn plugin_ref(app: &PhotocraftApp) -> Option<&WorkshopPlugin> {
    app.workshop_ref()?.as_any().downcast_ref::<WorkshopPlugin>()
}

/// Run a closure with disjoint mutable access to the installed [`WorkshopPlugin`] and `app`.
pub fn with_plugin<R>(
    app: &mut PhotocraftApp,
    f: impl FnOnce(&mut WorkshopPlugin, &mut PhotocraftApp) -> R,
) -> Option<R> {
    app.with_workshop(|ws, app| {
        let plugin = ws
            .as_any_mut()
            .downcast_mut::<WorkshopPlugin>()
            .expect("installed WorkshopHost must be WorkshopPlugin");
        f(plugin, app)
    })
}

impl WorkshopHost for WorkshopPlugin {
    fn show_material_studio(&mut self, app: &mut PhotocraftApp, ui: &mut egui::Ui) {
        material_studio::show(self, app, ui);
    }

    fn show_ui_studio(&mut self, app: &mut PhotocraftApp, ui: &mut egui::Ui) {
        ui_studio::show(self, app, ui);
    }

    fn show_case_manager_if_open(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context) {
        case_manager::show_if_open(self, app, ctx);
    }

    fn has_bridge_link_for_doc(&self, doc_id: DocId) -> bool {
        self.studio_bridge.has_link_for_doc(doc_id)
    }

    fn on_documents_closed(&mut self, app: &mut PhotocraftApp, closed: &[DocId]) {
        studio_bridge::on_documents_closed(self, app, closed);
    }

    fn undo_redo(&mut self, app: &mut PhotocraftApp, is_undo: bool) -> Option<(&'static str, bool)> {
        match app.studio_mode {
            StudioMode::Photo => None,
            StudioMode::MaterialGraph => {
                let changed = if is_undo {
                    self.material_studio.undo()
                } else {
                    self.material_studio.redo()
                };
                Some(("material", changed))
            }
            StudioMode::UiStudio => {
                let changed = if is_undo {
                    self.ui_studio.undo()
                } else {
                    self.ui_studio.redo()
                };
                Some(("ui", changed))
            }
        }
    }

    fn is_studio_json_path(&self, path: &str) -> bool {
        studio_project::is_studio_json_path(path)
    }

    fn open_studio_json_bytes(
        &mut self,
        app: &mut PhotocraftApp,
        ctx: Option<&egui::Context>,
        path: &str,
        bytes: &[u8],
    ) -> Result<(), String> {
        studio_project::open_studio_json_bytes(self, app, ctx, path, bytes).map(|_| ())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn open_studio_json_path(
        &mut self,
        app: &mut PhotocraftApp,
        ctx: Option<&egui::Context>,
        path: &std::path::Path,
    ) -> Result<(), String> {
        studio_project::open_studio_json_path(self, app, ctx, path, None).map(|_| ())
    }

    fn invoke_workshop_command(
        &mut self,
        app: &mut PhotocraftApp,
        id: &str,
        params: &Value,
    ) -> Option<Result<Value, String>> {
        presets::invoke_command(self, app, id, params)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn handle_studio_rpc(
        &mut self,
        app: &mut PhotocraftApp,
        ctx: &egui::Context,
        req: &photocraft_ui_egui::control::ControlRequest,
    ) -> Option<photocraft_ui_egui::control::Reply> {
        control_studio::studio_methods(self, app, ctx, req)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
