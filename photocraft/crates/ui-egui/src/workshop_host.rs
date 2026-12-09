//! Plugin boundary between `photocraft-ui-egui` (268k-LOC Photoshop UI shell) and
//! `photocraft-workshop` (Material Graph Studio, Game UI Studio, Case Library, live bridge, and
//! `studio.*` MCP handlers).
//!
//! Keeping this trait strictly free of `craft-ui-composer` / `craft-matgraph` / `craft-pbr-preview`
//! types ensures edits to studio algorithms or studio panels NEVER trigger recompilation of
//! `photocraft-ui-egui`.

use std::any::Any;

use photocraft_doc::DocId;
use serde_json::Value;

use crate::PhotocraftApp;

/// Host contract implemented by `photocraft-workshop` and installed onto [`PhotocraftApp`] by
/// top-level app binaries (`apps/photocraft`) or workshop tests.
pub trait WorkshopHost {
    /// Render the full-window Material Node Graph Studio (`StudioMode::MaterialGraph`).
    fn show_material_studio(&mut self, app: &mut PhotocraftApp, ui: &mut egui::Ui);

    /// Render the full-window Game UI Studio (`StudioMode::UiStudio`).
    fn show_ui_studio(&mut self, app: &mut PhotocraftApp, ui: &mut egui::Ui);

    /// Render the floating Case Library / PBR Texture Library manager modal when open.
    fn show_case_manager_if_open(&mut self, app: &mut PhotocraftApp, ctx: &egui::Context);

    /// Whether PhotoCraft document `doc_id` currently has a live PS <-> Material Studio link.
    fn has_bridge_link_for_doc(&self, doc_id: DocId) -> bool;

    /// Notify the PS <-> Material Studio bridge when PhotoCraft documents are closed.
    fn on_documents_closed(&mut self, app: &mut PhotocraftApp, closed: &[DocId]);

    /// Handle `edit.undo` (`is_undo == true`) or `edit.redo` when in MaterialGraph or UiStudio.
    /// Returns `Some((studio_tag, changed))` when intercepted, or `None` in Photo mode.
    fn undo_redo(&mut self, app: &mut PhotocraftApp, is_undo: bool) -> Option<(&'static str, bool)>;

    /// Whether `path` should be routed into Material Studio / Game UI Studio rather than raster open.
    fn is_studio_json_path(&self, path: &str) -> bool;

    /// Open a studio JSON file from memory bytes (`MaterialGraph`, `StyleDNA`, `UISpec`, `.pcui.json`, etc.).
    fn open_studio_json_bytes(
        &mut self,
        app: &mut PhotocraftApp,
        ctx: Option<&egui::Context>,
        path: &str,
        bytes: &[u8],
    ) -> Result<(), String>;

    /// Open a studio JSON file from a filesystem path.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_studio_json_path(
        &mut self,
        app: &mut PhotocraftApp,
        ctx: Option<&egui::Context>,
        path: &std::path::Path,
    ) -> Result<(), String>;

    /// Execute AI Workshop menu/toolbar commands (`workspace.mode.*`, `workshop.bridge.*`,
    /// `workshop.material.*`, `workshop.ui.*`).
    fn invoke_workshop_command(
        &mut self,
        app: &mut PhotocraftApp,
        id: &str,
        params: &Value,
    ) -> Option<Result<Value, String>>;

    /// Handle live MCP / automation `studio.*` RPC requests.
    #[cfg(not(target_arch = "wasm32"))]
    fn handle_studio_rpc(
        &mut self,
        app: &mut PhotocraftApp,
        ctx: &egui::Context,
        req: &crate::control::ControlRequest,
    ) -> Option<crate::control::Reply>;

    /// Downcast escape hatch for typed inspection in `photocraft-workshop` unit tests.
    fn as_any(&self) -> &dyn Any;

    /// Mutable downcast escape hatch for typed inspection in `photocraft-workshop` unit tests.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl PhotocraftApp {
    /// Install a [`WorkshopHost`] implementation (e.g. `photocraft_workshop::WorkshopPlugin`).
    pub fn install_workshop(&mut self, host: Box<dyn WorkshopHost>) {
        self.workshop = Some(host);
    }

    /// Borrow the installed [`WorkshopHost`] immutably, if present.
    pub fn workshop_ref(&self) -> Option<&dyn WorkshopHost> {
        self.workshop.as_deref()
    }

    /// Temporarily take the installed [`WorkshopHost`] so it can operate with disjoint mutable
    /// access to `&mut PhotocraftApp`, then restore it immediately afterward.
    pub fn with_workshop<R>(&mut self, f: impl FnOnce(&mut dyn WorkshopHost, &mut Self) -> R) -> Option<R> {
        let mut ws = self.workshop.take()?;
        let res = f(ws.as_mut(), self);
        self.workshop = Some(ws);
        Some(res)
    }

    /// Whether PhotoCraft document `doc_id` has an active live link in the installed workshop.
    pub fn has_workshop_bridge_link(&self, doc_id: DocId) -> bool {
        self.workshop.as_deref().is_some_and(|ws| ws.has_bridge_link_for_doc(doc_id))
    }

    /// Whether `path` is recognized as a studio JSON project by the installed workshop.
    pub fn is_studio_json_path(&self, path: &str) -> bool {
        self.workshop.as_deref().is_some_and(|ws| ws.is_studio_json_path(path))
    }
}
