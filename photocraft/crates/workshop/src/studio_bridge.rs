//! Bidirectional Live Asset Bridge between PhotoCraft (`StudioMode::Photo`, PS)
//! and the Substance-Designer-class Material Node Graph Studio (`StudioMode::MaterialGraph`, SD).
//!
//! All live round-trips operate purely in RAM (zero temporary files on disk during editing):
//! - **SD -> PS**: extracts an evaluated PBR output sink or intermediate node buffer as an
//!   in-memory RGBA8 PNG, opens it as a real editable PhotoCraft document with 4-way seamless
//!   preview enabled, and tracks a live [`LiveBridgeLink`].
//! - **PS -> SD**: flattens the live PhotoCraft document composite directly from RAM via
//!   `photocraft_compose::flatten`, pushes a versioned [`ExternalImageAsset`] into
//!   [`StudioAssetBridge::assets`], and inserts/updates a non-destructive violet
//!   `NodeOp::LiveImage` node so `EvalCache` recomputes only the edited subgraph.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use craft::theme::variant::Tone;
use craft_matgraph::{
    ColorBuf, ExternalAssetMap, ExternalImageAsset, InputRef, MaterialGraph, NodeDef, NodeOp,
    NormalFormat, PbrOutputMap,
};
use egui::{Pos2, pos2};
use photocraft_codecs::{ChannelLayout, EncodeOptions, Format, Image, SampleType as CodecSample};
use photocraft_doc::DocId;

use crate::material_studio::canvas::Selection;
use crate::material_studio::layout::{
    COL_STEP_X, NODE_WIDTH, ROW_GAP_Y, auto_layout_graph, delete_node,
};
use crate::material_studio::node_meta::PbrChannel;
use crate::material_studio::preview::pbr_channel_value;
use photocraft_ui_egui::{PhotocraftApp, StudioMode};
use crate::WorkshopPlugin;

/// How a live-linked PhotoCraft PS document connects into the Material Node Graph (SD).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeLinkRole {
    /// User sent a final PBR Output Sink (e.g. `BaseColor`, `Normal`, `Roughness`, `Height`)
    /// from SD to PS for hand-painting/refinement. Syncs back as a non-destructive `LiveImage`
    /// node wired into `graph.outputs.<channel>`, preserving the original procedural node intact.
    OutputChannel {
        channel: PbrChannel,
        live_node_id: Option<String>,
    },
    /// User sent an intermediate node (e.g. `Blend`, `TileGenerator`, `Height`) from SD to PS.
    /// Syncs back as a non-destructive `LiveImage` node automatically rewired to all downstream
    /// consumers of `source_node_id` (plus any PBR output sinks referencing it).
    NodeOverride {
        source_node_id: String,
        live_node_id: Option<String>,
    },
    /// User imported an existing PhotoCraft PS document directly into SD as a live `LiveImage`.
    PhotoSource { live_node_id: String },
}

/// Recorded downstream connection overwritten during a `NodeOverride` sync so unlinking can
/// cleanly restore the original procedural wiring.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RestoreBinding {
    NodeSlot {
        dst_node_id: String,
        slot: String,
        original: InputRef,
    },
    Sink {
        channel: PbrChannel,
        original: InputRef,
    },
    Emissive {
        original: InputRef,
    },
}

/// One active bidirectional link between a PhotoCraft PS document and an SD material asset.
#[derive(Clone, Debug)]
pub struct LiveBridgeLink {
    pub asset_id: String,
    pub doc_id: DocId,
    pub label: String,
    pub role: BridgeLinkRole,
    pub last_synced_rev: u64,
    pub auto_sync: bool,
    pub(crate) original_sink_input: Option<InputRef>,
    pub(crate) restore_bindings: Vec<RestoreBinding>,
}

/// Persistent bidirectional bridge registry owned directly on [`PhotocraftApp`].
#[derive(Default)]
pub struct StudioAssetBridge {
    pub assets: ExternalAssetMap,
    pub links: Vec<LiveBridgeLink>,
    next_seq: u64,
    asset_rev: u64,
}

impl StudioAssetBridge {
    /// Allocate a monotonically unique asset identifier with `prefix`.
    pub fn next_asset_id(&mut self, prefix: &str) -> String {
        self.next_seq = self.next_seq.wrapping_add(1);
        let clean: String = prefix
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
            .collect();
        format!("{clean}_{}", self.next_seq)
    }

    /// Store/update an in-memory [`ExternalImageAsset`] with a strictly increasing revision so
    /// `craft-matgraph`'s `EvalCache` invalidates only this asset and its downstream subgraph.
    pub fn upsert_asset(&mut self, asset_id: &str, image: Arc<ColorBuf>) -> u64 {
        self.asset_rev = self.asset_rev.wrapping_add(1).max(1);
        let rev = self.asset_rev;
        self.assets.insert(
            asset_id.to_string(),
            ExternalImageAsset {
                revision: rev,
                image,
            },
        );
        rev
    }

    /// Reclaim any cached [`ExternalImageAsset`] buffers that are no longer referenced by either
    /// an active [`LiveBridgeLink`] or any [`NodeOp::LiveImage`] node in `graph`.
    pub fn prune_unreferenced_assets(&mut self, graph: &MaterialGraph) {
        let mut keep: HashSet<String> = self.links.iter().map(|l| l.asset_id.clone()).collect();
        for node in &graph.nodes {
            if let NodeOp::LiveImage { asset_id, .. } = &node.op {
                keep.insert(asset_id.clone());
            }
        }
        self.assets.retain(|id, _| keep.contains(id));
    }

    /// Whether `doc_id` currently participates in any live SD material bridge link.
    pub fn has_link_for_doc(&self, doc_id: DocId) -> bool {
        self.links.iter().any(|l| l.doc_id == doc_id)
    }

    /// Look up the live link associated with `doc_id`, if any.
    pub fn link_for_doc(&self, doc_id: DocId) -> Option<&LiveBridgeLink> {
        self.links.iter().find(|l| l.doc_id == doc_id)
    }

    /// Look up the mutable live link associated with `doc_id`, if any.
    pub fn link_for_doc_mut(&mut self, doc_id: DocId) -> Option<&mut LiveBridgeLink> {
        self.links.iter_mut().find(|l| l.doc_id == doc_id)
    }

    /// Look up the live link targeting PBR output sink `channel`, if any.
    pub fn link_for_channel(&self, channel: PbrChannel) -> Option<&LiveBridgeLink> {
        self.links.iter().find(|l| {
            matches!(
                &l.role,
                BridgeLinkRole::OutputChannel { channel: c, .. } if *c == channel
            )
        })
    }

    /// Look up the live link associated with `node_id` (either as its `live_node_id` or as the
    /// overridden `source_node_id`).
    pub fn link_for_node(&self, node_id: &str) -> Option<&LiveBridgeLink> {
        self.links.iter().find(|l| match &l.role {
            BridgeLinkRole::OutputChannel { live_node_id, .. } => {
                live_node_id.as_deref() == Some(node_id)
            }
            BridgeLinkRole::NodeOverride {
                source_node_id,
                live_node_id,
            } => source_node_id == node_id || live_node_id.as_deref() == Some(node_id),
            BridgeLinkRole::PhotoSource { live_node_id } => live_node_id == node_id,
        })
    }

    /// Look up the live link backing `asset_id`, if any.
    pub fn link_for_asset(&self, asset_id: &str) -> Option<&LiveBridgeLink> {
        self.links.iter().find(|l| l.asset_id == asset_id)
    }
}

/// Lightweight read-only link status projected for one canvas card or inspector section.
#[derive(Clone, Debug)]
pub struct LinkStatus {
    pub doc_id: DocId,
    pub doc_name: String,
    pub asset_id: String,
    pub last_synced_rev: u64,
    pub auto_sync: bool,
    pub is_dirty: bool,
}

/// Read-only snapshot of live PS links built once per frame for `material_studio` UI panes so
/// canvas/inspector stay decoupled from `PhotocraftApp::session`.
#[derive(Clone, Debug, Default)]
pub struct BridgeViewSnapshot {
    pub has_active_photo: bool,
    pub sink_links: HashMap<PbrChannel, LinkStatus>,
    pub node_links: HashMap<String, LinkStatus>,
    pub asset_links: HashMap<String, LinkStatus>,
}

/// Deferred bridge actions emitted by Material Studio UI controls and executed safely outside
/// `.clicked()` closures (keeps `xtask panel-commands` clean).
#[derive(Clone, Debug)]
pub enum BridgeAction {
    SendSinkToPhoto(PbrChannel),
    SendNodeToPhoto(String),
    SyncDocNow(DocId),
    UnlinkSink(PbrChannel),
    UnlinkNode(String),
    ToggleAutoSync { doc_id: DocId, enabled: bool },
    ImportActivePhoto { build_pbr_graph: bool },
}

/// Build a read-only [`BridgeViewSnapshot`] from the current open PS documents and bridge links.
pub fn snapshot(ws: &WorkshopPlugin, app: &PhotocraftApp) -> BridgeViewSnapshot {
    let mut snap = BridgeViewSnapshot {
        has_active_photo: app.session.active().is_some(),
        ..Default::default()
    };
    let open_docs: HashMap<DocId, (String, u64)> = app
        .session
        .documents()
        .iter()
        .map(|d| (d.doc.id, (d.doc.name.clone(), d.revision)))
        .collect();

    for link in &ws.studio_bridge.links {
        let Some((doc_name, cur_rev)) = open_docs.get(&link.doc_id) else {
            continue;
        };
        let status = LinkStatus {
            doc_id: link.doc_id,
            doc_name: doc_name.clone(),
            asset_id: link.asset_id.clone(),
            last_synced_rev: link.last_synced_rev,
            auto_sync: link.auto_sync,
            is_dirty: *cur_rev != link.last_synced_rev,
        };
        snap.asset_links.insert(link.asset_id.clone(), status.clone());
        match &link.role {
            BridgeLinkRole::OutputChannel {
                channel,
                live_node_id,
            } => {
                snap.sink_links.insert(*channel, status.clone());
                if let Some(id) = live_node_id {
                    snap.node_links.insert(id.clone(), status);
                }
            }
            BridgeLinkRole::NodeOverride {
                source_node_id,
                live_node_id,
            } => {
                snap.node_links.insert(source_node_id.clone(), status.clone());
                if let Some(id) = live_node_id {
                    snap.node_links.insert(id.clone(), status);
                }
            }
            BridgeLinkRole::PhotoSource { live_node_id } => {
                snap.node_links.insert(live_node_id.clone(), status);
            }
        }
    }

    // Also resolve any PBR sink wired directly to a `LiveImage` node (e.g. from PS -> SD starter).
    for ch in PbrChannel::ALL {
        if snap.sink_links.contains_key(&ch) {
            continue;
        }
        if let Some(in_ref) = ch.get_ref(&ws.material_studio.graph.outputs)
            && let Some(status) = snap.node_links.get(&in_ref.node).cloned()
        {
            snap.sink_links.insert(ch, status);
        }
    }

    snap
}

/// Dispatch a deferred [`BridgeAction`] emitted by the Material Studio canvas, inspector, or toolbar.
pub fn execute_bridge_action(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, action: BridgeAction) {
    match action {
        BridgeAction::SendSinkToPhoto(ch) => {
            if let Err(err) = send_material_sink_to_photo(ws, app, ch) {
                post_toast(app, "发送到图像编辑失败", &err, Tone::Bad);
            }
        }
        BridgeAction::SendNodeToPhoto(node_id) => {
            if let Err(err) = send_material_node_to_photo(ws, app, &node_id) {
                post_toast(app, "发送节点到图像编辑失败", &err, Tone::Bad);
            }
        }
        BridgeAction::SyncDocNow(doc_id) => match sync_doc_to_material(ws, app, doc_id, false) {
            Ok(true) => post_toast(
                app,
                "已从图像编辑 (PS) 同步最新画面",
                "材质节点图与 2D/3D 预览已实时更新。",
                Tone::Neutral,
            ),
            Ok(false) => post_toast(app, "未找到联动记录", "该文档当前未绑定材质节点。", Tone::Bad),
            Err(err) => post_toast(app, "同步失败", &err, Tone::Bad),
        },
        BridgeAction::UnlinkSink(ch) => {
            if unlink_channel(ws, app, ch, true) {
                post_toast(
                    app,
                    &format!("已解除 {} 的 PS 联动", ch.card_header()),
                    "已恢复原始程序化节点连接。",
                    Tone::Neutral,
                );
            }
        }
        BridgeAction::UnlinkNode(node_id) => {
            if unlink_node(ws, app, &node_id, true) {
                post_toast(
                    app,
                    &format!("已解除节点 {node_id} 的 PS 联动"),
                    "已清理联动状态并恢复原有连线（如适用）。",
                    Tone::Neutral,
                );
            }
        }
        BridgeAction::ToggleAutoSync { doc_id, enabled } => {
            if let Some(link) = ws.studio_bridge.link_for_doc_mut(doc_id) {
                link.auto_sync = enabled;
            }
        }
        BridgeAction::ImportActivePhoto { build_pbr_graph } => {
            if let Err(err) = import_active_photo_to_material(ws, app, build_pbr_graph) {
                post_toast(app, "导入 PS 图像失败", &err, Tone::Bad);
            }
        }
    }
}

/// Send a final PBR Output Sink channel (`BaseColor`, `Normal`, `Roughness`, `Metallic`, `AO`,
/// `Height`) from SD to PS in pure RAM (no temp files on disk).
pub fn send_material_sink_to_photo(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    channel: PbrChannel,
) -> Result<String, String> {
    ws.material_studio.ensure_initialized();
    ws.material_studio
        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));

    // Reuse an already-open linked PS tab for this sink (no duplicate docs).
    if let Some((doc_id, asset_id)) = ws
        .studio_bridge
        .link_for_channel(channel)
        .map(|l| (l.doc_id, l.asset_id.clone()))
        && focus_open_doc(app, doc_id)
    {
        app.ui.view.seam_heatmap = true;
        ws.material_studio.canvas.context_menu = None;
    app.studio_mode = StudioMode::Photo;
        app.ui.chrome.home = None;
        post_toast(
            app,
            &format!("已跳转到 {} 联动的 PS 文档", channel.card_header()),
            "修图完成后点击顶栏“同步回材质节点”或切回“材质节点”即可自动更新！",
            Tone::Neutral,
        );
        return Ok(asset_id);
    }

    // If this sink is already fed directly by an open LiveImage doc, jump straight to it.
    if let Some(in_ref) = channel.get_ref(&ws.material_studio.graph.outputs).cloned()
        && let Some((doc_id, asset_id)) = ws
            .studio_bridge
            .link_for_node(&in_ref.node)
            .map(|l| (l.doc_id, l.asset_id.clone()))
        && focus_open_doc(app, doc_id)
    {
        app.ui.view.seam_heatmap = true;
        ws.material_studio.canvas.context_menu = None;
    app.studio_mode = StudioMode::Photo;
        app.ui.chrome.home = None;
        post_toast(
            app,
            &format!("已跳转到 {} 对应的 PS 源文档", channel.card_header()),
            "修图完成后点击顶栏“同步回材质节点”或切回“材质节点”即可自动更新！",
            Tone::Neutral,
        );
        return Ok(asset_id);
    }

    let mat = ws
        .material_studio
        .material
        .as_ref()
        .ok_or_else(|| "当前材质尚未完成求值，无法发送到图像编辑".to_string())?;
    let color_buf = pbr_channel_value(mat, channel).as_color();
    let doc_name = format!(
        "[SD精修] {} · {}",
        channel.short_en(),
        ws.material_studio.graph.name
    );
    let (doc_id, doc_rev) = open_color_buf_in_photo(app, &doc_name, &color_buf)?;
    app.ui.view.seam_heatmap = true;

    let asset_id = ws
        .studio_bridge
        .next_asset_id(&format!("sink_{}", channel.slug()));
    ws.studio_bridge
        .upsert_asset(&asset_id, Arc::clone(&color_buf));
    let original_sink_input = channel.get_ref(&ws.material_studio.graph.outputs).cloned();

    // Drop any stale closed-document link for this channel before recording the fresh one.
    ws.studio_bridge.links.retain(|l| {
        !matches!(
            &l.role,
            BridgeLinkRole::OutputChannel { channel: c, .. } if *c == channel
        )
    });
    ws.studio_bridge.links.push(LiveBridgeLink {
        asset_id: asset_id.clone(),
        doc_id,
        label: format!("PS 精修 · {}", channel.title_zh()),
        role: BridgeLinkRole::OutputChannel {
            channel,
            live_node_id: None,
        },
        last_synced_rev: doc_rev,
        auto_sync: true,
        original_sink_input,
        restore_bindings: Vec::new(),
    });
    ws.studio_bridge
        .prune_unreferenced_assets(&ws.material_studio.graph);

    ws.material_studio.canvas.context_menu = None;
    app.studio_mode = StudioMode::Photo;
    app.ui.chrome.home = None;
    post_toast(
        app,
        &format!("已将 {} 发送至图像编辑 (PS)", channel.short_en()),
        "修图完成后点击顶栏“同步回材质节点”或直接切回“材质节点”即可自动更新！",
        Tone::Neutral,
    );
    Ok(asset_id)
}

/// Send any intermediate graph node (or jump to an existing `LiveImage` node's PS tab) from SD to
/// PS in pure RAM.
pub fn send_material_node_to_photo(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    node_id: &str,
) -> Result<String, String> {
    ws.material_studio.ensure_initialized();
    ws.material_studio
        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));

    let node_op = ws
        .material_studio
        .graph
        .nodes
        .iter()
        .find(|n| n.id == node_id)
        .map(|n| n.op.clone())
        .ok_or_else(|| format!("找不到材质节点: {node_id}"))?;

    // Case 1: Target node is already a `LiveImage`.
    if let NodeOp::LiveImage {
        asset_id, label, ..
    } = node_op
    {
        return reopen_or_focus_live_image_node(ws, app, node_id, &asset_id, &label);
    }

    // Case 2: An open PS document is already linked as `NodeOverride` for `node_id`.
    if let Some((doc_id, asset_id)) = ws
        .studio_bridge
        .links
        .iter()
        .find(|l| {
            matches!(
                &l.role,
                BridgeLinkRole::NodeOverride { source_node_id, .. } if source_node_id == node_id
            )
        })
        .map(|l| (l.doc_id, l.asset_id.clone()))
        && focus_open_doc(app, doc_id)
    {
        app.ui.view.seam_heatmap = true;
        ws.material_studio.canvas.context_menu = None;
    app.studio_mode = StudioMode::Photo;
        app.ui.chrome.home = None;
        post_toast(
            app,
            &format!("已跳转到节点 {node_id} 联动的 PS 文档"),
            "修图完成后点击顶栏“同步回材质节点”或切回“材质节点”即可自动更新！",
            Tone::Neutral,
        );
        return Ok(asset_id);
    }

    // Case 3: Fresh RAM extraction of the intermediate node's evaluated output.
    let node_out = ws
        .material_studio
        .node_outputs
        .get(node_id)
        .ok_or_else(|| format!("节点 {node_id} 尚未求值（请检查其必选输入端口是否已连接）"))?;
    let val = node_out
        .resolve(node_id, None)
        .map_err(|e| e.to_string())?;
    let color_buf = val.as_color();
    let doc_name = format!("[SD节点] {node_id}");
    let (doc_id, doc_rev) = open_color_buf_in_photo(app, &doc_name, &color_buf)?;
    app.ui.view.seam_heatmap = true;

    let asset_id = ws
        .studio_bridge
        .next_asset_id(&format!("node_{node_id}"));
    ws.studio_bridge
        .upsert_asset(&asset_id, Arc::clone(&color_buf));

    ws.studio_bridge.links.retain(|l| {
        !matches!(
            &l.role,
            BridgeLinkRole::NodeOverride { source_node_id, .. } if source_node_id == node_id
        )
    });
    ws.studio_bridge.links.push(LiveBridgeLink {
        asset_id: asset_id.clone(),
        doc_id,
        label: format!("PS 精修 · {node_id}"),
        role: BridgeLinkRole::NodeOverride {
            source_node_id: node_id.to_string(),
            live_node_id: None,
        },
        last_synced_rev: doc_rev,
        auto_sync: true,
        original_sink_input: None,
        restore_bindings: Vec::new(),
    });
    ws.studio_bridge
        .prune_unreferenced_assets(&ws.material_studio.graph);

    ws.material_studio.canvas.context_menu = None;
    app.studio_mode = StudioMode::Photo;
    app.ui.chrome.home = None;
    post_toast(
        app,
        &format!("已将节点 {node_id} 发送至图像编辑 (PS)"),
        "修图完成后点击顶栏“同步回材质节点”或直接切回“材质节点”即可自动更新！",
        Tone::Neutral,
    );
    Ok(asset_id)
}

fn reopen_or_focus_live_image_node(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    node_id: &str,
    asset_id: &str,
    label: &str,
) -> Result<String, String> {
    if let Some(doc_id) = ws
        .studio_bridge
        .link_for_asset(asset_id)
        .map(|l| l.doc_id)
        && focus_open_doc(app, doc_id)
    {
        app.ui.view.seam_heatmap = true;
        ws.material_studio.canvas.context_menu = None;
    app.studio_mode = StudioMode::Photo;
        app.ui.chrome.home = None;
        post_toast(
            app,
            &format!("已跳转到 {node_id} 对应的 PS 文档"),
            "修图完成后点击顶栏“同步回材质节点”或切回“材质节点”即可自动更新！",
            Tone::Neutral,
        );
        return Ok(asset_id.to_string());
    }

    // Re-open pixels from cached asset (or evaluated node output) if the previous PS tab was closed.
    let color_buf = ws
        .studio_bridge
        .assets
        .get(asset_id)
        .map(|a| Arc::clone(&a.image))
        .or_else(|| {
            ws.material_studio
                .node_outputs
                .get(node_id)
                .and_then(|out| out.resolve(node_id, None).ok())
                .map(|v| v.as_color())
        })
        .ok_or_else(|| format!("节点 {node_id} 当前没有可恢复的图像缓冲"))?;

    let display = if label.is_empty() { node_id } else { label };
    let doc_name = format!("[SD联动] {display}");
    let (doc_id, doc_rev) = open_color_buf_in_photo(app, &doc_name, &color_buf)?;
    app.ui.view.seam_heatmap = true;

    if let Some(existing) = ws
        .studio_bridge
        .links
        .iter_mut()
        .find(|l| l.asset_id == asset_id)
    {
        existing.doc_id = doc_id;
        existing.last_synced_rev = doc_rev;
    } else {
        ws.studio_bridge.links.push(LiveBridgeLink {
            asset_id: asset_id.to_string(),
            doc_id,
            label: display.to_string(),
            role: BridgeLinkRole::PhotoSource {
                live_node_id: node_id.to_string(),
            },
            last_synced_rev: doc_rev,
            auto_sync: true,
            original_sink_input: None,
            restore_bindings: Vec::new(),
        });
    }

    ws.material_studio.canvas.context_menu = None;
    app.studio_mode = StudioMode::Photo;
    app.ui.chrome.home = None;
    post_toast(
        app,
        &format!("已在图像编辑 (PS) 中重新打开 {display}"),
        "修图完成后点击顶栏“同步回材质节点”或切回“材质节点”即可自动更新！",
        Tone::Neutral,
    );
    Ok(asset_id.to_string())
}

/// Sync an open PhotoCraft PS document (`doc_id`) directly from RAM back into the Material Node
/// Graph (`SD`). Returns `Ok(true)` if synced, `Ok(false)` if `doc_id` has no registered link.
pub fn sync_doc_to_material(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    doc_id: DocId,
    switch_to_material: bool,
) -> Result<bool, String> {
    let Some(link_idx) = ws
        .studio_bridge
        .links
        .iter()
        .position(|l| l.doc_id == doc_id)
    else {
        return Ok(false);
    };

    let (doc_rev, image) = {
        let doc_state = app
            .session
            .documents()
            .iter()
            .find(|d| d.doc.id == doc_id)
            .ok_or_else(|| "联动的 PS 文档已关闭".to_string())?;
        (doc_state.revision, flatten_doc_to_color_buf(&doc_state.doc)?)
    };

    let (asset_id, link_label, role_snapshot) = {
        let link = ws
            .studio_bridge
            .links
            .get_mut(link_idx)
            .ok_or_else(|| "联动索引无效".to_string())?;
        link.last_synced_rev = doc_rev;
        (link.asset_id.clone(), link.label.clone(), link.role.clone())
    };

    ws.studio_bridge.upsert_asset(&asset_id, image);
    ws.material_studio.ensure_initialized();

    let select_node_id = materialize_link_node(
        ws,
        app,
        link_idx,
        &asset_id,
        &link_label,
        role_snapshot,
        switch_to_material,
    );

    ws.material_studio.mark_dirty_from_bridge(select_node_id);
    ws.material_studio
        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));

    if switch_to_material {
        app.studio_mode = StudioMode::MaterialGraph;
        post_toast(
            app,
            "已同步回材质节点图 (SD)",
            &format!("已更新 {link_label}，2D/3D PBR 材质球已实时刷新。"),
            Tone::Neutral,
        );
    }
    Ok(true)
}

#[allow(clippy::too_many_arguments)]
fn materialize_link_node(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    link_idx: usize,
    asset_id: &str,
    link_label: &str,
    role: BridgeLinkRole,
    recreate_if_deleted: bool,
) -> Option<String> {
    match role {
        BridgeLinkRole::OutputChannel {
            channel,
            live_node_id,
        } => materialize_output_channel_link(ws, app, link_idx, asset_id, channel, live_node_id),
        BridgeLinkRole::NodeOverride {
            source_node_id,
            live_node_id,
        } => materialize_node_override_link(ws, app, link_idx, asset_id, &source_node_id, live_node_id),
        BridgeLinkRole::PhotoSource { live_node_id } => materialize_photo_source_link(
            ws,
            app,
            asset_id,
            link_label,
            &live_node_id,
            recreate_if_deleted,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn materialize_output_channel_link(
    ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp,
    link_idx: usize,
    asset_id: &str,
    channel: PbrChannel,
    existing_live_id: Option<String>,
) -> Option<String> {
    let node_exists = existing_live_id
        .as_deref()
        .is_some_and(|id| ws.material_studio.graph.nodes.iter().any(|n| n.id == id));
    if node_exists {
        return existing_live_id;
    }

    let live_id = next_unique_live_id(&ws.material_studio.graph, &format!("ps_{}", channel.slug()));
    let label = format!("PS 精修 · {}", channel.title_zh());
    let desired = ws
        .material_studio
        .node_positions
        .get(channel.sink_id())
        .copied()
        .map(|p| pos2(p.x - COL_STEP_X * 0.92, p.y))
        .unwrap_or_else(|| pos2(0.0, 0.0));
    let pos = place_non_overlapping(&ws.material_studio.node_positions, desired);

    ws.material_studio.graph.nodes.push(NodeDef::new(
        live_id.clone(),
        NodeOp::LiveImage {
            asset_id: asset_id.to_string(),
            label,
            fallback_path: None,
        },
    ));
    ws.material_studio
        .node_positions
        .insert(live_id.clone(), pos);

    // Preserve the original procedural output binding on the link before wiring `LiveImage`.
    let prev_sink = channel.get_ref(&ws.material_studio.graph.outputs).cloned();
    *channel.get_mut(&mut ws.material_studio.graph.outputs) = Some(InputRef::node(&live_id));

    if let Some(link) = ws.studio_bridge.links.get_mut(link_idx) {
        if link.original_sink_input.is_none() {
            link.original_sink_input = prev_sink;
        }
        link.role = BridgeLinkRole::OutputChannel {
            channel,
            live_node_id: Some(live_id.clone()),
        };
    }
    Some(live_id)
}

#[allow(clippy::too_many_arguments)]
fn materialize_node_override_link(
    ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp,
    link_idx: usize,
    asset_id: &str,
    source_node_id: &str,
    existing_live_id: Option<String>,
) -> Option<String> {
    let node_exists = existing_live_id
        .as_deref()
        .is_some_and(|id| ws.material_studio.graph.nodes.iter().any(|n| n.id == id));
    if node_exists {
        return existing_live_id;
    }

    let live_id = next_unique_live_id(&ws.material_studio.graph, &format!("ps_{source_node_id}"));
    let label = format!("PS 精修 · {source_node_id}");
    let desired = ws
        .material_studio
        .node_positions
        .get(source_node_id)
        .copied()
        .map(|p| pos2(p.x + COL_STEP_X * 0.72, p.y + 24.0))
        .unwrap_or_else(|| pos2(120.0, 0.0));
    let pos = place_non_overlapping(&ws.material_studio.node_positions, desired);

    // Rewire downstream node inputs & PBR outputs from `source_node_id` -> `live_id`,
    // preserving `source_node_id` intact in the graph for non-destructive rollback.
    let mut restored = Vec::new();
    for node in &mut ws.material_studio.graph.nodes {
        for (slot, in_ref) in &mut node.inputs {
            if in_ref.node == source_node_id {
                restored.push(RestoreBinding::NodeSlot {
                    dst_node_id: node.id.clone(),
                    slot: slot.clone(),
                    original: in_ref.clone(),
                });
                *in_ref = InputRef::node(&live_id);
            }
        }
    }
    for ch in PbrChannel::ALL {
        let slot = ch.get_mut(&mut ws.material_studio.graph.outputs);
        if let Some(orig) = slot.as_ref().filter(|r| r.node == source_node_id).cloned() {
            restored.push(RestoreBinding::Sink {
                channel: ch,
                original: orig,
            });
            *slot = Some(InputRef::node(&live_id));
        }
    }
    if let Some(orig) = ws
        .material_studio
        .graph
        .outputs
        .emissive
        .as_ref()
        .filter(|r| r.node == source_node_id)
        .cloned()
    {
        restored.push(RestoreBinding::Emissive { original: orig });
        ws.material_studio.graph.outputs.emissive = Some(InputRef::node(&live_id));
    }

    ws.material_studio.graph.nodes.push(NodeDef::new(
        live_id.clone(),
        NodeOp::LiveImage {
            asset_id: asset_id.to_string(),
            label,
            fallback_path: None,
        },
    ));
    ws.material_studio
        .node_positions
        .insert(live_id.clone(), pos);

    if let Some(link) = ws.studio_bridge.links.get_mut(link_idx) {
        link.restore_bindings = restored;
        link.role = BridgeLinkRole::NodeOverride {
            source_node_id: source_node_id.to_string(),
            live_node_id: Some(live_id.clone()),
        };
    }
    Some(live_id)
}

#[allow(clippy::too_many_arguments)]
fn materialize_photo_source_link(
    ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp,
    asset_id: &str,
    link_label: &str,
    live_node_id: &str,
    recreate_if_deleted: bool,
) -> Option<String> {
    if ws
        .material_studio
        .graph
        .nodes
        .iter()
        .any(|n| n.id == live_node_id)
    {
        return Some(live_node_id.to_string());
    }
    if !recreate_if_deleted {
        return None;
    }
    let desired = pos2(-COL_STEP_X * 0.9, 0.0);
    let pos = place_non_overlapping(&ws.material_studio.node_positions, desired);
    ws.material_studio.graph.nodes.push(NodeDef::new(
        live_node_id.to_string(),
        NodeOp::LiveImage {
            asset_id: asset_id.to_string(),
            label: format!("PS 源 · {link_label}"),
            fallback_path: None,
        },
    ));
    ws.material_studio
        .node_positions
        .insert(live_node_id.to_string(), pos);
    Some(live_node_id.to_string())
}

/// Fast O(links) check executed automatically when `MaterialGraph` studio renders or becomes
/// active: syncs any `auto_sync == true` open PS document whose `revision` changed since the
/// last sync. Does zero allocations when nothing changed.
pub fn auto_sync_dirty_links(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp) -> usize {
    if ws.studio_bridge.links.is_empty() {
        return 0;
    }
    let mut dirty_docs: Vec<DocId> = Vec::new();
    for link in &ws.studio_bridge.links {
        if !link.auto_sync || !link_applies_to_graph(link, &ws.material_studio.graph) {
            continue;
        }
        let Some(doc_state) = app
            .session
            .documents()
            .iter()
            .find(|d| d.doc.id == link.doc_id)
        else {
            continue;
        };
        if doc_state.revision != link.last_synced_rev {
            dirty_docs.push(link.doc_id);
        }
    }

    let mut synced = 0usize;
    for doc_id in dirty_docs {
        if matches!(sync_doc_to_material(ws, app, doc_id, false), Ok(true)) {
            synced += 1;
        }
    }
    synced
}

fn link_applies_to_graph(link: &LiveBridgeLink, graph: &MaterialGraph) -> bool {
    match &link.role {
        BridgeLinkRole::OutputChannel { .. } => true,
        BridgeLinkRole::NodeOverride {
            source_node_id,
            live_node_id,
        } => {
            graph.nodes.iter().any(|n| n.id == *source_node_id)
                || live_node_id
                    .as_deref()
                    .is_some_and(|id| graph.nodes.iter().any(|n| n.id == id))
        }
        BridgeLinkRole::PhotoSource { live_node_id } => {
            graph.nodes.iter().any(|n| n.id == *live_node_id)
        }
    }
}

/// **PS -> SD**: Import the active PhotoCraft document directly from RAM into the Material Node
/// Graph studio.
/// - `build_starter_pbr_graph == false`: adds (or refreshes) a live `NodeOp::LiveImage` source
///   node in the current graph.
/// - `build_starter_pbr_graph == true`: builds a complete 7-node Substance PBR starter graph
///   (`BaseColor`, `Height`, `Normal`, `AO`, `Roughness`, `Metallic`, `Curvature`) driven live
///   by `ps_source` (`NodeOp::LiveImage`) and renders immediately on the 3D GGX Sphere.
pub fn import_active_photo_to_material(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    build_starter_pbr_graph: bool,
) -> Result<String, String> {
    let (doc_id, doc_rev, doc_name, doc_w, doc_h, image) = {
        let st = app
            .session
            .active()
            .ok_or_else(|| "当前没有打开的图像文档".to_string())?;
        let img = flatten_doc_to_color_buf(&st.doc)?;
        (
            st.doc.id,
            st.revision,
            st.doc.name.clone(),
            st.doc.size.width,
            st.doc.size.height,
            img,
        )
    };

    ws.material_studio.ensure_initialized();

    if !build_starter_pbr_graph {
        return import_as_single_live_node(ws, app, doc_id, doc_rev, &doc_name, image);
    }
    import_as_starter_pbr_graph(ws, app, doc_id, doc_rev, &doc_name, doc_w, doc_h, image)
}

#[allow(clippy::too_many_arguments)]
fn import_as_single_live_node(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    doc_id: DocId,
    doc_rev: u64,
    doc_name: &str,
    image: Arc<ColorBuf>,
) -> Result<String, String> {
    // Reuse an existing PhotoSource link for this PS doc if its node is still in the graph.
    if let Some(existing_idx) = ws.studio_bridge.links.iter().position(|l| {
        l.doc_id == doc_id
            && matches!(
                &l.role,
                BridgeLinkRole::PhotoSource { live_node_id }
                    if ws.material_studio.graph.nodes.iter().any(|n| n.id == *live_node_id)
            )
    }) {
        let (asset_id, node_id) = {
            let link = ws
                .studio_bridge
                .links
                .get_mut(existing_idx)
                .ok_or_else(|| "联动索引无效".to_string())?;
            link.last_synced_rev = doc_rev;
            let nid = match &link.role {
                BridgeLinkRole::PhotoSource { live_node_id } => live_node_id.clone(),
                _ => String::new(),
            };
            (link.asset_id.clone(), nid)
        };
        ws.studio_bridge.upsert_asset(&asset_id, image);
        ws.material_studio
            .mark_dirty_from_bridge(Some(node_id.clone()));
        ws.material_studio
            .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
        frame_node_on_canvas(ws, app, &node_id);
        app.studio_mode = StudioMode::MaterialGraph;
        post_toast(
            app,
            "已刷新材质节点中的 PS 图像源",
            &format!("节点 {node_id} 已同步 {doc_name} 最新画面。"),
            Tone::Neutral,
        );
        return Ok(node_id);
    }

    let asset_id = ws.studio_bridge.next_asset_id("ps_src");
    ws.studio_bridge.upsert_asset(&asset_id, image);
    let live_id = next_unique_live_id(&ws.material_studio.graph, "ps_src");
    let view_center = ws.material_studio.canvas.last_canvas_rect.center();
    let desired = ws.material_studio.canvas.screen_to_graph(
        ws.material_studio.canvas.last_canvas_rect.min,
        view_center,
    );
    let pos = place_non_overlapping(&ws.material_studio.node_positions, desired);

    ws.material_studio.graph.nodes.push(NodeDef::new(
        live_id.clone(),
        NodeOp::LiveImage {
            asset_id: asset_id.clone(),
            label: format!("PS 源 · {doc_name}"),
            fallback_path: None,
        },
    ));
    ws.material_studio
        .node_positions
        .insert(live_id.clone(), pos);

    ws.studio_bridge.links.push(LiveBridgeLink {
        asset_id,
        doc_id,
        label: doc_name.to_string(),
        role: BridgeLinkRole::PhotoSource {
            live_node_id: live_id.clone(),
        },
        last_synced_rev: doc_rev,
        auto_sync: true,
        original_sink_input: None,
        restore_bindings: Vec::new(),
    });

    ws.material_studio
        .mark_dirty_from_bridge(Some(live_id.clone()));
    ws.material_studio
        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
    frame_node_on_canvas(ws, app, &live_id);
    app.studio_mode = StudioMode::MaterialGraph;
    post_toast(
        app,
        "已将当前 PS 图像导入材质节点 (SD)",
        &format!("已创建实时联动节点 {live_id}，后续在 PS 中修改将自动同步。"),
        Tone::Neutral,
    );
    Ok(live_id)
}

#[allow(clippy::too_many_arguments)]
fn import_as_starter_pbr_graph(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    doc_id: DocId,
    doc_rev: u64,
    doc_name: &str,
    doc_w: u32,
    doc_h: u32,
    image: Arc<ColorBuf>,
) -> Result<String, String> {
    let resolution = pick_starter_resolution(doc_w, doc_h).min(512);
    let asset_id = ws.studio_bridge.next_asset_id("ps_pbr_src");
    ws.studio_bridge.upsert_asset(&asset_id, image);

    let graph = build_starter_pbr_material_graph(doc_name, &asset_id, resolution);
    let st = &mut ws.material_studio;
    st.active_preset = "custom_ps_pbr".to_string();
    st.graph = graph;
    st.eval_cache.clear();
    st.node_outputs.clear();
    st.canvas.thumb_cache.clear();
    st.canvas.context_menu = None;
    st.node_positions = auto_layout_graph(&st.graph);
    st.selected = Selection::Node("ps_source".to_string());
    st.selected_node_port = None;
    st.canvas.needs_initial_frame = false;
    st.canvas.fit_all_requested = true;
    st.dirty = true;
    st.last_error = None;
    st.initialized = true;

    ws.studio_bridge.links.clear();
    ws.studio_bridge.links.push(LiveBridgeLink {
        asset_id,
        doc_id,
        label: doc_name.to_string(),
        role: BridgeLinkRole::PhotoSource {
            live_node_id: "ps_source".to_string(),
        },
        last_synced_rev: doc_rev,
        auto_sync: true,
        original_sink_input: None,
        restore_bindings: Vec::new(),
    });
    ws.studio_bridge
        .prune_unreferenced_assets(&ws.material_studio.graph);

    ws.material_studio
        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
    app.studio_mode = StudioMode::MaterialGraph;
    post_toast(
        app,
        "已从当前 PS 图像一键生成完整 PBR 材质图",
        &format!("已自动派生 BaseColor / Height / Normal / AO / Roughness / Metallic（{resolution}px），在 PS 中继续绘画即可实时更新 3D 球！"),
        Tone::Neutral,
    );
    Ok("ps_source".to_string())
}

/// Build the 7-node Substance PBR starter DAG driven live by `ps_source` (`NodeOp::LiveImage`).
fn build_starter_pbr_material_graph(
    doc_name: &str,
    asset_id: &str,
    resolution: u32,
) -> MaterialGraph {
    let clean_name: String = doc_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let graph_name = if clean_name.trim_matches('_').is_empty() {
        "ps_live_pbr_material".to_string()
    } else {
        format!("ps_{}", clean_name.trim_matches('_'))
    };

    let nodes = vec![
        NodeDef::new(
            "ps_source",
            NodeOp::LiveImage {
                asset_id: asset_id.to_string(),
                label: format!("PS 源 · {doc_name}"),
                fallback_path: None,
            },
        ),
        NodeDef::new(
            "height_levels",
            NodeOp::Levels {
                in_low: 0.05,
                in_high: 0.95,
                gamma: 1.0,
                out_low: 0.0,
                out_high: 1.0,
            },
        )
        .with_input("input", "ps_source"),
        NodeDef::new(
            "pbr_normal",
            NodeOp::HeightToNormal {
                strength: 2.8,
                format: NormalFormat::Opengl,
                detail_weight: 0.65,
            },
        )
        .with_input("input", "height_levels"),
        NodeDef::new(
            "pbr_ao",
            NodeOp::HeightToAo {
                radius: 0.04,
                strength: 1.1,
                directions: 12,
                steps: 8,
            },
        )
        .with_input("input", "height_levels"),
        NodeDef::new(
            "pbr_roughness",
            NodeOp::RoughnessFromHeight {
                base_roughness: 0.62,
                variation: 0.22,
                invert: false,
                min_roughness: 0.10,
                max_roughness: 0.96,
            },
        )
        .with_input("input", "height_levels"),
        NodeDef::new("pbr_metallic", NodeOp::ConstantGray { value: 0.0 }),
        NodeDef::new(
            "pbr_curvature",
            NodeOp::HeightToCurvature {
                strength: 1.0,
                radius: 0.012,
            },
        )
        .with_input("input", "height_levels"),
    ];

    let outputs = PbrOutputMap {
        base_color: Some(InputRef::node("ps_source")),
        height: Some(InputRef::node("height_levels")),
        normal: Some(InputRef::node("pbr_normal")),
        roughness: Some(InputRef::node("pbr_roughness")),
        metallic: Some(InputRef::node("pbr_metallic")),
        ao: Some(InputRef::node("pbr_ao")),
        emissive: None,
    };

    MaterialGraph {
        name: graph_name,
        seed: 42,
        resolution,
        exposed_params: BTreeMap::new(),
        nodes,
        outputs,
    }
}

fn pick_starter_resolution(w: u32, h: u32) -> u32 {
    let max_dim = w.max(h);
    if max_dim <= 32 {
        32
    } else if max_dim <= 64 {
        64
    } else if max_dim <= 128 {
        128
    } else if max_dim <= 256 {
        256
    } else if max_dim <= 512 {
        512
    } else {
        1024
    }
}

/// Unlink a PBR Output Sink from its live PS document, optionally restoring the original
/// procedural upstream wire and removing the temporary `LiveImage` node if unused elsewhere.
pub fn unlink_channel(
    ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp,
    channel: PbrChannel,
    restore_original: bool,
) -> bool {
    let Some(idx) = ws.studio_bridge.links.iter().position(|l| {
        matches!(
            &l.role,
            BridgeLinkRole::OutputChannel { channel: c, .. } if *c == channel
        )
    }) else {
        return false;
    };
    let link = ws.studio_bridge.links.remove(idx);
    if restore_original {
        *channel.get_mut(&mut ws.material_studio.graph.outputs) = link.original_sink_input;
        if let BridgeLinkRole::OutputChannel {
            live_node_id: Some(live_id),
            ..
        } = &link.role
            && !node_is_referenced(&ws.material_studio.graph, live_id)
        {
            delete_node(
                &mut ws.material_studio.graph,
                &mut ws.material_studio.node_positions,
                live_id,
            );
            if ws.material_studio.selected == Selection::Node(live_id.clone()) {
                ws.material_studio.selected = Selection::OutputSink(channel);
            }
        }
    }
    ws.studio_bridge
        .prune_unreferenced_assets(&ws.material_studio.graph);
    ws.material_studio.dirty = true;
    ws.material_studio
        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
    true
}

/// Unlink a graph node (either a `LiveImage` node or an overridden procedural node) from its live
/// PS document, optionally restoring any rewired downstream connections.
pub fn unlink_node(ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp, node_id: &str, restore_original: bool) -> bool {
    let Some(idx) = ws.studio_bridge.links.iter().position(|l| match &l.role {
        BridgeLinkRole::OutputChannel { live_node_id, .. } => {
            live_node_id.as_deref() == Some(node_id)
        }
        BridgeLinkRole::NodeOverride {
            source_node_id,
            live_node_id,
        } => source_node_id == node_id || live_node_id.as_deref() == Some(node_id),
        BridgeLinkRole::PhotoSource { live_node_id } => live_node_id == node_id,
    }) else {
        return false;
    };

    let link = ws.studio_bridge.links.remove(idx);
    if restore_original {
        match &link.role {
            BridgeLinkRole::OutputChannel {
                channel,
                live_node_id,
            } => {
                *channel.get_mut(&mut ws.material_studio.graph.outputs) = link.original_sink_input;
                if let Some(live_id) = live_node_id
                    && !node_is_referenced(&ws.material_studio.graph, live_id)
                {
                    delete_node(
                        &mut ws.material_studio.graph,
                        &mut ws.material_studio.node_positions,
                        live_id,
                    );
                }
            }
            BridgeLinkRole::NodeOverride {
                source_node_id,
                live_node_id,
            } => {
                restore_override_bindings(&mut ws.material_studio.graph, &link.restore_bindings);
                if let Some(live_id) = live_node_id
                    && !node_is_referenced(&ws.material_studio.graph, live_id)
                {
                    delete_node(
                        &mut ws.material_studio.graph,
                        &mut ws.material_studio.node_positions,
                        live_id,
                    );
                    if ws.material_studio.selected == Selection::Node(live_id.clone()) {
                        ws.material_studio.selected = Selection::Node(source_node_id.clone());
                    }
                }
            }
            BridgeLinkRole::PhotoSource { .. } => {}
        }
    }
    ws.studio_bridge
        .prune_unreferenced_assets(&ws.material_studio.graph);
    ws.material_studio.dirty = true;
    ws.material_studio
        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
    true
}

/// Remove live links for closed PhotoCraft documents and reclaim unreferenced RAM asset buffers.
pub(crate) fn on_documents_closed(ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp, closed: &[DocId]) {
    if closed.is_empty() {
        return;
    }
    let before = ws.studio_bridge.links.len();
    ws.studio_bridge
        .links
        .retain(|l| !closed.contains(&l.doc_id));
    if ws.studio_bridge.links.len() != before || !ws.studio_bridge.assets.is_empty() {
        ws.studio_bridge
            .prune_unreferenced_assets(&ws.material_studio.graph);
    }
}

fn restore_override_bindings(graph: &mut MaterialGraph, bindings: &[RestoreBinding]) {
    for binding in bindings {
        match binding {
            RestoreBinding::NodeSlot {
                dst_node_id,
                slot,
                original,
            } => {
                if let Some(node) = graph.nodes.iter_mut().find(|n| n.id == *dst_node_id) {
                    node.inputs.insert(slot.clone(), original.clone());
                }
            }
            RestoreBinding::Sink { channel, original } => {
                *channel.get_mut(&mut graph.outputs) = Some(original.clone());
            }
            RestoreBinding::Emissive { original } => {
                graph.outputs.emissive = Some(original.clone());
            }
        }
    }
}

fn node_is_referenced(graph: &MaterialGraph, node_id: &str) -> bool {
    let used_by_node = graph
        .nodes
        .iter()
        .any(|n| n.inputs.values().any(|r| r.node == node_id));
    let used_by_sink = PbrChannel::ALL
        .iter()
        .any(|ch| ch.get_ref(&graph.outputs).is_some_and(|r| r.node == node_id))
        || graph
            .outputs
            .emissive
            .as_ref()
            .is_some_and(|r| r.node == node_id);
    used_by_node || used_by_sink
}

/// Prepare a portable copy of `graph` for disk export (`graph.json` / PBR map export): every
/// `NodeOp::LiveImage` whose asset lives in `bridge.assets` is written as `<asset_id>.png` inside
/// `export_dir` and its `fallback_path` is populated so headless `craft-studio.exe` evaluates the
/// exact same material seamlessly.
#[cfg(not(target_arch = "wasm32"))]
pub fn prepare_portable_graph(
    graph: &MaterialGraph,
    bridge: &StudioAssetBridge,
    export_dir: &Path,
) -> Result<MaterialGraph, String> {
    let mut portable = graph.clone();
    let mut saved_paths: HashMap<String, String> = HashMap::new();

    for node in &mut portable.nodes {
        let NodeOp::LiveImage {
            asset_id,
            fallback_path,
            ..
        } = &mut node.op
        else {
            continue;
        };
        if let Some(existing_path) = saved_paths.get(asset_id) {
            *fallback_path = Some(existing_path.clone());
            continue;
        }
        let Some(asset) = bridge.assets.get(asset_id) else {
            continue;
        };
        let clean: String = asset_id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
            .collect();
        let file_name = if clean.is_empty() {
            "live_asset.png".to_string()
        } else {
            format!("{clean}.png")
        };
        let png_path = export_dir.join(file_name);
        asset
            .image
            .save_png(&png_path)
            .map_err(|e| format!("保存联动贴图 {} 失败: {e}", png_path.display()))?;
        let path_str = png_path.to_string_lossy().into_owned();
        saved_paths.insert(asset_id.clone(), path_str.clone());
        *fallback_path = Some(path_str);
    }

    Ok(portable)
}

// ---------- Pure-RAM Pixel & Document Helpers ----------

/// Flatten a PhotoCraft [`photocraft_doc::Document`] composite directly in RAM into an
/// `Arc<ColorBuf>` without touching disk.
pub fn flatten_doc_to_color_buf(doc: &photocraft_doc::Document) -> Result<Arc<ColorBuf>, String> {
    let flat = photocraft_compose::flatten(doc);
    let w = flat.rect.width();
    let h = flat.rect.height();
    let expected = (w as usize).saturating_mul(h as usize);
    if w == 0 || h == 0 || flat.px.len() != expected {
        return Err("文档合成缓冲为空或尺寸无效".to_string());
    }
    Ok(Arc::new(ColorBuf {
        width: w,
        height: h,
        data: flat.px.clone(),
    }))
}

/// Encode a `ColorBuf` as straight RGBA8 PNG bytes in memory (`Vec<u8>`).
pub fn color_buf_to_png_bytes(buf: &ColorBuf) -> Result<Vec<u8>, String> {
    let count = (buf.width as usize).saturating_mul(buf.height as usize);
    if buf.width == 0 || buf.height == 0 || buf.data.len() != count {
        return Err("无效的贴图缓冲区尺寸".to_string());
    }
    let mut raw = Vec::with_capacity(count.saturating_mul(4));
    for p in &buf.data {
        raw.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        raw.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        raw.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        raw.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    let img = Image::from_raw(buf.width, buf.height, ChannelLayout::Rgba, CodecSample::U8, raw)
        .map_err(|e| e.to_string())?;
    photocraft_codecs::encode(&img, Format::Png, &EncodeOptions::default())
        .map_err(|e| e.to_string())
}

/// Construct a native 16-bit sRGB PhotoCraft [`photocraft_doc::Document`] directly in RAM from a
/// `ColorBuf` via `Surface::write_region` — eliminating lossy 8-bit PNG encode + zlib decode
/// quantization while keeping full PhotoCraft filter and blend-mode compatibility.
fn build_native_doc_from_color_buf(
    doc_name: &str,
    buf: &ColorBuf,
) -> Result<photocraft_doc::Document, String> {
    let count = (buf.width as usize).saturating_mul(buf.height as usize);
    if buf.width == 0 || buf.height == 0 || buf.data.len() != count {
        return Err("无效的贴图缓冲区尺寸".to_string());
    }
    let mut doc = photocraft_doc::Document::new(
        doc_name,
        photocraft_geom::Size::new(buf.width, buf.height),
        photocraft_doc::ColorMode::Rgb,
        photocraft_doc::SampleType::U16,
    );
    let fmt = doc.pixel_format();
    let ch = fmt.channels();
    let mut surface = photocraft_raster::Surface::new(fmt);
    let mut raw = Vec::with_capacity(count.saturating_mul(ch));
    for p in &buf.data {
        let rgba = [
            p[0].clamp(0.0, 1.0),
            p[1].clamp(0.0, 1.0),
            p[2].clamp(0.0, 1.0),
            p[3].clamp(0.0, 1.0),
        ];
        let encoded = photocraft_raster::from_rgba(&fmt, rgba);
        raw.extend_from_slice(&encoded[..ch]);
    }
    surface.write_region(doc.bounds(), &raw);
    doc.layers.push(photocraft_doc::Layer::new(
        "Layer 0",
        photocraft_doc::LayerContent::Raster(surface),
    ));
    Ok(doc)
}

/// Open an in-memory `ColorBuf` directly as a native 16-bit editable PhotoCraft document in RAM
/// without PNG encode/decode quantization or temporary disk files.
fn open_color_buf_in_photo(
    app: &mut PhotocraftApp,
    doc_name: &str,
    buf: &ColorBuf,
) -> Result<(DocId, u64), String> {
    let doc = build_native_doc_from_color_buf(doc_name, buf)?;
    app.session.add_document(doc, None);
    app.sync_views();
    let st = app
        .session
        .active()
        .ok_or_else(|| "无法打开内存贴图文档".to_string())?;
    Ok((st.doc.id, st.revision))
}

fn focus_open_doc(app: &mut PhotocraftApp, doc_id: DocId) -> bool {
    let Some(idx) = app
        .session
        .documents()
        .iter()
        .position(|d| d.doc.id == doc_id)
    else {
        return false;
    };
    app.session.set_active(idx);
    app.sync_views();
    true
}

fn next_unique_live_id(graph: &MaterialGraph, prefix: &str) -> String {
    let clean: String = prefix
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    let base = if clean.is_empty() { "ps_live" } else { clean.as_str() };
    let existing: HashSet<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
    for idx in 1..10_000usize {
        let cand = format!("{base}_{idx}");
        if !existing.contains(cand.as_str()) {
            return cand;
        }
    }
    format!("{base}_live")
}

fn place_non_overlapping(positions: &HashMap<String, Pos2>, desired: Pos2) -> Pos2 {
    let mut pos = desired;
    for _ in 0..32 {
        let collides = positions.values().any(|p| {
            (p.x - pos.x).abs() < NODE_WIDTH * 0.9 && (p.y - pos.y).abs() < 120.0
        });
        if !collides {
            return pos;
        }
        pos.y += 140.0 + ROW_GAP_Y;
    }
    pos
}

fn frame_node_on_canvas(ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp, node_id: &str) {
    let Some(&pos) = ws.material_studio.node_positions.get(node_id) else {
        return;
    };
    let rect = egui::Rect::from_min_size(pos, egui::vec2(NODE_WIDTH, 144.0)).expand(120.0);
    let view_sz = ws.material_studio.canvas.last_canvas_rect.size();
    if view_sz.x > 60.0 && view_sz.y > 60.0 {
        ws.material_studio.canvas.frame_rect(view_sz, rect, 0.55, 1.0);
    }
}

fn post_toast(app: &mut PhotocraftApp, title: &str, detail: &str, tone: Tone) {
    app.ui.status = format!("{title} — {detail}");
    app.ui.status_error = matches!(tone, Tone::Bad);
    photocraft_ui_egui::notices::post(app, title.to_string(), vec![detail.to_string()], tone, None);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use craft_matgraph::{MaterialGraph, NodeDef, NodeOp, PbrOutputMap, evaluate_graph};
    use photocraft_raster::from_rgba;
    use serde_json::json;

    use super::{
        auto_sync_dirty_links, import_active_photo_to_material, prepare_portable_graph,
        send_material_node_to_photo, send_material_sink_to_photo, sync_doc_to_material,
        unlink_channel, unlink_node,
    };
    use crate::material_studio::layout::auto_layout_graph;
    use crate::material_studio::node_meta::PbrChannel;
    use photocraft_ui_egui::{PhotocraftApp, Services, StudioMode};
    use craft_matgraph::InputRef;

    fn test_app() -> Box<PhotocraftApp> {
        let services = Services {
            import: Some(Box::new(|name: &str, bytes: &[u8], _opts| {
                photocraft_io::import(name, bytes)
                    .map(|r| (r.document, r.warnings))
                    .map_err(|e| e.to_string())
            })),
            ..Default::default()
        };
        PhotocraftApp::new(photocraft_engine::Session::new(), services)
    }

    fn paint_active_doc_solid(app: &mut PhotocraftApp, rgba: [f32; 4]) {
        app.session
            .edit("Bridge Test Paint", |doc, active| {
                let bounds = doc.bounds();
                let layer_id = active
                    .or_else(|| doc.top_layer())
                    .ok_or_else(|| photocraft_engine::EngineError::Other("no active layer".into()))?;
                let layer = doc
                    .layer_mut(layer_id)
                    .ok_or_else(|| photocraft_engine::EngineError::Other("missing layer".into()))?;
                let surf = layer
                    .surface_mut()
                    .ok_or_else(|| photocraft_engine::EngineError::Other("no surface".into()))?;
                let fmt = surf.format();
                let ch = surf.channels();
                let pixel = from_rgba(&fmt, rgba);
                let w = bounds.width() as usize;
                let h = bounds.height() as usize;
                let mut raw = vec![0.0f32; w * h * ch];
                for dst in raw.chunks_exact_mut(ch) {
                    dst.copy_from_slice(&pixel[..ch]);
                }
                surf.write_region(bounds, &raw);
                Ok(())
            })
            .unwrap();
    }

    fn paint_active_doc_stripes(app: &mut PhotocraftApp) {
        app.session
            .edit("Bridge Test Stripes", |doc, active| {
                let bounds = doc.bounds();
                let layer_id = active
                    .or_else(|| doc.top_layer())
                    .ok_or_else(|| photocraft_engine::EngineError::Other("no active layer".into()))?;
                let layer = doc
                    .layer_mut(layer_id)
                    .ok_or_else(|| photocraft_engine::EngineError::Other("missing layer".into()))?;
                let surf = layer
                    .surface_mut()
                    .ok_or_else(|| photocraft_engine::EngineError::Other("no surface".into()))?;
                let fmt = surf.format();
                for y in bounds.y0..bounds.y1 {
                    for x in bounds.x0..bounds.x1 {
                        let bright = ((x / 4) + (y / 4)) % 2 == 0;
                        let c = if bright { [0.92, 0.94, 0.98, 1.0] } else { [0.12, 0.16, 0.35, 1.0] };
                        surf.write_pixel(x, y, &from_rgba(&fmt, c));
                    }
                }
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn sd_sink_to_ps_edit_and_sync_back_updates_base_color() {
        let mut app = test_app();
        let mut ws = crate::WorkshopPlugin::default();
        ws.material_studio.load_preset("stylized_painted_tiles");
        ws.material_studio.graph.resolution = 32;
        ws.material_studio.dirty = true;
        ws.material_studio.evaluate_if_dirty();

        let original_bc_ref = ws.material_studio.graph.outputs.base_color.clone();
        assert!(original_bc_ref.is_some());
        let original_bc_node_id = original_bc_ref.as_ref().unwrap().node.clone();

        // 1. Send BaseColor PBR Sink from SD -> PS in RAM.
        let asset_id = send_material_sink_to_photo(&mut ws, &mut app, PbrChannel::BaseColor).unwrap();
        assert_eq!(app.studio_mode, StudioMode::Photo);
        assert!(app.ui.view.seam_heatmap);
        assert_eq!(app.session.documents().len(), 1);
        let doc_id = app.session.active().unwrap().doc.id;
        assert!(ws.studio_bridge.has_link_for_doc(doc_id));

        // Re-sending the same sink focuses the existing PS tab instead of duplicating docs.
        let asset_id_2 = send_material_sink_to_photo(&mut ws, &mut app, PbrChannel::BaseColor).unwrap();
        assert_eq!(asset_id, asset_id_2);
        assert_eq!(app.session.documents().len(), 1);

        // 2. Hand-paint bright red in PhotoCraft PS.
        paint_active_doc_solid(&mut app, [1.0, 0.0, 0.0, 1.0]);

        // 3. Sync back to Material Node Graph (SD).
        let synced = sync_doc_to_material(&mut ws, &mut app, doc_id, true).unwrap();
        assert!(synced);
        assert_eq!(app.studio_mode, StudioMode::MaterialGraph);
        assert!(ws.material_studio.last_error.is_none());

        // Original procedural node must stay alive untouched; outputs.base_color points to LiveImage.
        assert!(
            ws.material_studio
                .graph
                .nodes
                .iter()
                .any(|n| n.id == original_bc_node_id)
        );
        let wired_id = ws
            .material_studio
            .graph
            .outputs
            .base_color
            .as_ref()
            .unwrap()
            .node
            .clone();
        assert_ne!(wired_id, original_bc_node_id);
        let wired_node = ws
            .material_studio
            .graph
            .nodes
            .iter()
            .find(|n| n.id == wired_id)
            .unwrap();
        assert!(matches!(wired_node.op, NodeOp::LiveImage { .. }));

        let mat = ws.material_studio.material.as_ref().unwrap();
        let center = mat.base_color.data[mat.base_color.idx(16, 16)];
        assert!(center[0] > 0.95 && center[1] < 0.05 && center[2] < 0.05, "got {center:?}");

        // 4. Unlinking restores the original procedural BaseColor binding cleanly.
        assert!(unlink_channel(&mut ws, &mut app, PbrChannel::BaseColor, true));
        assert_eq!(ws.material_studio.graph.outputs.base_color, original_bc_ref);
    }

    #[test]
    fn sd_intermediate_node_to_ps_edit_and_sync_back_rewires_non_destructively() {
        let mut app = test_app();
        let mut ws = crate::WorkshopPlugin::default();
        let graph = MaterialGraph {
            name: "intermediate_bridge_test".to_string(),
            seed: 7,
            resolution: 32,
            exposed_params: BTreeMap::new(),
            nodes: vec![
                NodeDef::new(
                    "src_color",
                    NodeOp::ConstantColor {
                        rgba: [0.15, 0.25, 0.85, 1.0],
                    },
                ),
                NodeDef::new(
                    "hsl_pass",
                    NodeOp::HslAdjust {
                        hue_deg: 0.0,
                        saturation: 0.0,
                        lightness: 0.0,
                    },
                )
                .with_input("input", "src_color"),
            ],
            outputs: PbrOutputMap {
                base_color: Some(InputRef::node("hsl_pass")),
                ..Default::default()
            },
        };
        ws.material_studio.graph = graph;
        ws.material_studio.node_positions = auto_layout_graph(&ws.material_studio.graph);
        ws.material_studio.initialized = true;
        ws.material_studio.dirty = true;
        ws.material_studio.evaluate_if_dirty();

        // Send intermediate `src_color` node to PS.
        send_material_node_to_photo(&mut ws, &mut app, "src_color").unwrap();
        let doc_id = app.session.active().unwrap().doc.id;

        // Paint pure green in PS and sync back.
        paint_active_doc_solid(&mut app, [0.0, 1.0, 0.0, 1.0]);
        assert!(sync_doc_to_material(&mut ws, &mut app, doc_id, true).unwrap());

        // Original `src_color` stays intact; `hsl_pass.input` is rewired to the new LiveImage.
        assert!(
            ws.material_studio
                .graph
                .nodes
                .iter()
                .any(|n| n.id == "src_color")
        );
        let hsl = ws
            .material_studio
            .graph
            .nodes
            .iter()
            .find(|n| n.id == "hsl_pass")
            .unwrap();
        let rewired_src = &hsl.inputs.get("input").unwrap().node;
        assert_ne!(rewired_src, "src_color");
        let live_node = ws
            .material_studio
            .graph
            .nodes
            .iter()
            .find(|n| n.id == *rewired_src)
            .unwrap();
        assert!(matches!(live_node.op, NodeOp::LiveImage { .. }));

        let mat = ws.material_studio.material.as_ref().unwrap();
        let px = mat.base_color.data[mat.base_color.idx(12, 12)];
        assert!(px[1] > 0.95 && px[0] < 0.05 && px[2] < 0.05, "got {px:?}");

        // Unlinking restores `hsl_pass.input` back to `src_color`.
        assert!(unlink_node(&mut ws, &mut app, "src_color", true));
        let hsl_after = ws
            .material_studio
            .graph
            .nodes
            .iter()
            .find(|n| n.id == "hsl_pass")
            .unwrap();
        assert_eq!(hsl_after.inputs.get("input").unwrap().node, "src_color");
    }

    #[test]
    fn ps_doc_import_as_pbr_graph_and_auto_sync_subsequent_edits() {
        let mut app = test_app();
        let mut ws = crate::WorkshopPlugin::default();
        app.run("file.new", json!({"width": 32, "height": 32}))
            .unwrap();
        paint_active_doc_stripes(&mut app);

        let root_id = import_active_photo_to_material(&mut ws, &mut app, true).unwrap();
        assert_eq!(root_id, "ps_source");
        assert_eq!(app.studio_mode, StudioMode::MaterialGraph);
        assert_eq!(ws.material_studio.graph.nodes.len(), 7);
        assert!(ws.material_studio.last_error.is_none());

        // Verify PBR derivations were produced from the live PS image.
        let mat = ws.material_studio.material.as_ref().unwrap();
        let max_normal_dev = mat
            .normal
            .data
            .iter()
            .map(|n| (n[0] - 0.5).abs().max((n[1] - 0.5).abs()))
            .fold(0.0f32, f32::max);
        assert!(
            max_normal_dev > 0.015,
            "expected derived normal map variation from striped PS image, got max_dev={max_normal_dev}"
        );
        let ao_min = mat.ao.data.iter().copied().fold(1.0f32, f32::min);
        assert!(ao_min < 0.99, "expected AO darkening in crevices, got min={ao_min}");

        // Second evaluation with no PS edits must hit EvalCache 100%.
        assert_eq!(auto_sync_dirty_links(&mut ws, &mut app), 0);
        ws.material_studio.dirty = true;
        ws.material_studio
            .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
        assert_eq!(ws.material_studio.report.as_ref().unwrap().stats.cache_misses, 0);

        // Now paint solid yellow in PS and verify `auto_sync_dirty_links` propagates it live!
        paint_active_doc_solid(&mut app, [1.0, 1.0, 0.0, 1.0]);
        assert_eq!(auto_sync_dirty_links(&mut ws, &mut app), 1);
        let updated = ws.material_studio.material.as_ref().unwrap();
        let yellow = updated.base_color.data[updated.base_color.idx(8, 8)];
        assert!(
            yellow[0] > 0.95 && yellow[1] > 0.95 && yellow[2] < 0.05,
            "expected auto-synced yellow, got {yellow:?}"
        );
        assert_eq!(auto_sync_dirty_links(&mut ws, &mut app), 0);
    }

    #[test]
    fn portable_graph_export_writes_png_and_evaluates_headless() {
        let mut app = test_app();
        let mut ws = crate::WorkshopPlugin::default();
        app.run("file.new", json!({"width": 32, "height": 32}))
            .unwrap();
        paint_active_doc_solid(&mut app, [0.2, 0.8, 0.6, 1.0]);
        import_active_photo_to_material(&mut ws, &mut app, true).unwrap();

        let tmp = tempfile::tempdir().unwrap();
        let portable =
            prepare_portable_graph(&ws.material_studio.graph, &ws.studio_bridge, tmp.path())
                .unwrap();

        // Evaluating the portable graph WITHOUT any live external_assets map must load fallback PNG!
        let (mat, _rep) = evaluate_graph(&portable, None).unwrap();
        let px = mat.base_color.data[mat.base_color.idx(10, 10)];
        assert!(
            (px[0] - 0.2).abs() < 0.03 && (px[1] - 0.8).abs() < 0.03 && (px[2] - 0.6).abs() < 0.03,
            "expected fallback PNG color ~[0.2, 0.8, 0.6], got {px:?}"
        );
    }

    #[test]
    fn native_ram_bridge_preserves_16bit_precision_without_8bit_quantization() {
        let mut app = test_app();
        // Values strictly between 8-bit quantization steps (127/255 = 0.49804, 128/255 = 0.50196).
        let mid_val = [0.500_25_f32, 0.251_35_f32, 0.749_65_f32, 1.0];
        let buf = craft_matgraph::ColorBuf {
            width: 4,
            height: 4,
            data: vec![mid_val; 16],
        };
        let (doc_id, _rev) = super::open_color_buf_in_photo(&mut app, "high_precision_height", &buf)
            .unwrap();
        let active = app.session.active().unwrap();
        assert_eq!(active.doc.id, doc_id);
        assert_eq!(active.doc.depth, photocraft_doc::SampleType::U16);

        let roundtrip = super::flatten_doc_to_color_buf(&active.doc).unwrap();
        let got = roundtrip.data[0];
        for ch in 0..4 {
            assert!(
                (got[ch] - mid_val[ch]).abs() < 1e-4,
                "channel {ch} lost 16-bit precision: expected {}, got {}",
                mid_val[ch],
                got[ch]
            );
        }
    }

    #[test]
    fn unreferenced_bridge_assets_are_pruned_on_unlink_and_doc_close() {
        let mut app = test_app();
        let mut ws = crate::WorkshopPlugin::default();
        ws.material_studio.load_preset("stylized_painted_tiles");
        ws.material_studio.graph.resolution = 32;
        ws.material_studio.dirty = true;
        ws.material_studio.evaluate_if_dirty();

        // 1. Send BaseColor to PS -> asset stored; close doc without syncing -> link & asset pruned!
        let asset_a = send_material_sink_to_photo(&mut ws, &mut app, PbrChannel::BaseColor).unwrap();
        let doc_a = app.session.active().unwrap().doc.id;
        assert!(ws.studio_bridge.assets.contains_key(&asset_a));

        super::on_documents_closed(&mut ws, &mut app, &[doc_a]);
        assert!(
            !ws.studio_bridge.has_link_for_doc(doc_a),
            "closed document link must be removed"
        );
        assert!(
            !ws.studio_bridge.assets.contains_key(&asset_a),
            "unreferenced asset for closed unsynced doc must be reclaimed"
        );

        // 2. Send Roughness to PS, sync it (creating a LiveImage node), then unlink with restore_original=true -> asset reclaimed!
        let asset_b = send_material_sink_to_photo(&mut ws, &mut app, PbrChannel::Roughness).unwrap();
        let doc_b = app.session.active().unwrap().doc.id;
        paint_active_doc_solid(&mut app, [0.4, 0.4, 0.4, 1.0]);
        assert!(sync_doc_to_material(&mut ws, &mut app, doc_b, true).unwrap());
        assert!(ws.studio_bridge.assets.contains_key(&asset_b));

        assert!(unlink_channel(&mut ws, &mut app, PbrChannel::Roughness, true));
        assert!(
            !ws.studio_bridge.assets.contains_key(&asset_b),
            "unlinking and deleting the temporary LiveImage node must prune its asset buffer"
        );
    }
}
