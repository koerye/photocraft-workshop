//! Pane 1 (Left): Recursive Widget Hierarchy Tree (`控件层级树`) with stable `Vec<usize>` path
//! selection, hover synchronization with the live canvas, and full structural editing controls
//! (add child/sibling, duplicate, reorder up/down, delete).

use std::collections::HashSet;

use craft_ui_composer::UINode;
use egui::{Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2};

use super::ops::{
    WidgetKind, can_move_down, can_move_up, count_nodes, node_children, node_display_label,
    node_type_badge,
};

/// Structural or selection action emitted by the Hierarchy pane.
#[derive(Clone, Debug)]
pub enum HierarchyAction {
    None,
    Select(Vec<usize>),
    AddWidget(WidgetKind),
    Duplicate,
    MoveUp,
    MoveDown,
    Delete,
    ExpandAll,
    CollapseContainers,
}

/// Parameters borrowed by the Hierarchy view for one frame.
pub struct HierarchyInput<'a> {
    pub root: &'a UINode,
    pub selected_path: &'a [usize],
    pub hovered_path: Option<&'a [usize]>,
    pub collapsed: &'a mut HashSet<Vec<usize>>,
}

/// Result returned by [`show_hierarchy`].
pub struct HierarchyOutput {
    pub action: HierarchyAction,
    pub tree_hovered: Option<Vec<usize>>,
}

/// Render the Left Hierarchy pane (`控件层级树`).
pub fn show_hierarchy(ui: &mut egui::Ui, input: HierarchyInput<'_>) -> HierarchyOutput {
    let mut action = HierarchyAction::None;
    let mut tree_hovered = None;
    let total = count_nodes(input.root);

    // Header row
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("控件层级树")
                .strong()
                .size(13.0)
                .color(Color32::from_rgb(0xEA, 0xEE, 0xF5)),
        );
        ui.label(
            RichText::new(format!("({total})"))
                .size(11.5)
                .color(Color32::from_rgb(0x8C, 0x96, 0xA6)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button("折叠")
                .on_hover_text("折叠除根节点外的容器")
                .clicked()
            {
                action = HierarchyAction::CollapseContainers;
            }
            if ui
                .small_button("展开")
                .on_hover_text("展开全部控件层级")
                .clicked()
            {
                action = HierarchyAction::ExpandAll;
            }
        });
    });
    ui.add_space(4.0);
    ui.separator();

    // Reserve fixed height at bottom for the structural editing bar
    let footer_h = 68.0;
    let scroll_h = (ui.available_height() - footer_h).max(120.0);

    ScrollArea::vertical()
        .id_salt("ui_studio_hierarchy_scroll")
        .max_height(scroll_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut path_buf = Vec::new();
            let mut ctx = TreeDrawCtx {
                selected_path: input.selected_path,
                canvas_hovered: input.hovered_path,
                collapsed: input.collapsed,
                action: &mut action,
                tree_hovered: &mut tree_hovered,
            };
            draw_node_row(ui, input.root, &mut path_buf, 0, &mut ctx);
        });

    ui.separator();
    ui.add_space(4.0);

    draw_footer_bar(ui, input.root, input.selected_path, &mut action);

    HierarchyOutput {
        action,
        tree_hovered,
    }
}

struct TreeDrawCtx<'a> {
    selected_path: &'a [usize],
    canvas_hovered: Option<&'a [usize]>,
    collapsed: &'a mut HashSet<Vec<usize>>,
    action: &'a mut HierarchyAction,
    tree_hovered: &'a mut Option<Vec<usize>>,
}

fn draw_node_row(
    ui: &mut egui::Ui,
    node: &UINode,
    path: &mut Vec<usize>,
    depth: usize,
    ctx: &mut TreeDrawCtx<'_>,
) {
    let is_selected = path.as_slice() == ctx.selected_path;
    let is_canvas_hovered = ctx.canvas_hovered.is_some_and(|h| h == path.as_slice());
    let children = node_children(node);
    let has_children = children.is_some_and(|c| !c.is_empty());
    let is_collapsed = ctx.collapsed.contains(path.as_slice());

    let (badge, badge_col) = node_type_badge(node);
    let display = node_display_label(node);

    let row_h = 24.0;
    let avail_w = ui.available_width().max(120.0);
    let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::click());

    let bg = if is_selected {
        Color32::from_rgba_unmultiplied(0xFF, 0xB7, 0x4D, 46)
    } else if is_canvas_hovered || row_resp.hovered() {
        Color32::from_rgba_unmultiplied(0x4D, 0xD0, 0xE1, 28)
    } else {
        Color32::TRANSPARENT
    };

    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(row_rect, CornerRadius::same(4), bg);
    }
    if is_selected {
        let accent_bar = egui::Rect::from_min_size(
            row_rect.min,
            Vec2::new(3.0, row_rect.height()),
        );
        painter.rect_filled(accent_bar, CornerRadius::same(2), Color32::from_rgb(0xFF, 0xB7, 0x4D));
        painter.rect_stroke(
            row_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xB7, 0x4D, 140)),
            StrokeKind::Inside,
        );
    } else if is_canvas_hovered {
        painter.rect_stroke(
            row_rect,
            CornerRadius::same(4),
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x4D, 0xD0, 0xE1, 130)),
            StrokeKind::Inside,
        );
    }

    let indent = 6.0 + (depth as f32) * 14.0;

    // Expand / collapse toggle button area
    let chevron_rect = egui::Rect::from_min_size(
        egui::pos2(row_rect.left() + indent, row_rect.top() + 3.0),
        Vec2::new(16.0, 18.0),
    );
    let mut toggled_collapse = false;
    if has_children {
        let chevron_resp = ui.interact(
            chevron_rect,
            ui.scope_id().with(("ui_tree_chev", path.as_slice())),
            Sense::click(),
        );
        let c = chevron_rect.center();
        let col = Color32::from_rgb(0xB8, 0xC2, 0xD0);
        let pts = if is_collapsed {
            vec![egui::pos2(c.x - 2.5, c.y - 4.0), egui::pos2(c.x + 3.5, c.y), egui::pos2(c.x - 2.5, c.y + 4.0)]
        } else {
            vec![egui::pos2(c.x - 4.0, c.y - 2.5), egui::pos2(c.x + 4.0, c.y - 2.5), egui::pos2(c.x, c.y + 3.5)]
        };
        painter.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
        if chevron_resp.clicked() {
            toggled_collapse = true;
            if is_collapsed {
                ctx.collapsed.remove(path.as_slice());
            } else {
                ctx.collapsed.insert(path.clone());
            }
        }
    }

    // Colored type badge pill
    let badge_x = chevron_rect.right() + 2.0;
    let badge_font = egui::FontId::proportional(10.5);
    let badge_galley = painter.layout_no_wrap(format!("[{badge}]"), badge_font, badge_col);
    let badge_pos = egui::pos2(badge_x, row_rect.center().y - badge_galley.size().y * 0.5);
    let badge_w = badge_galley.size().x;
    painter.galley(badge_pos, badge_galley, badge_col);

    // Display label
    let text_x = badge_x + badge_w + 5.0;
    let text_col = if is_selected {
        Color32::from_rgb(0xFF, 0xF4, 0xDC)
    } else {
        Color32::from_rgb(0xD8, 0xDE, 0xE8)
    };
    let max_text_w = (row_rect.right() - text_x - 6.0).max(20.0);
    let label_galley = painter.layout(
        display,
        egui::FontId::proportional(12.0),
        text_col,
        max_text_w,
    );
    let label_pos = egui::pos2(text_x, row_rect.center().y - label_galley.size().y * 0.5);
    let clipped = painter.with_clip_rect(egui::Rect::from_min_max(
        egui::pos2(text_x, row_rect.top()),
        egui::pos2(row_rect.right() - 4.0, row_rect.bottom()),
    ));
    clipped.galley(label_pos, label_galley, text_col);

    if row_resp.hovered() {
        *ctx.tree_hovered = Some(path.clone());
    }
    if row_resp.clicked() && !toggled_collapse {
        *ctx.action = HierarchyAction::Select(path.clone());
    }

    // Recurse into children when expanded
    if let Some(kids) = children
        && !is_collapsed
    {
        for (idx, child) in kids.iter().enumerate() {
            path.push(idx);
            draw_node_row(ui, child, path, depth + 1, ctx);
            path.pop();
        }
    }
}

fn draw_footer_bar(
    ui: &mut egui::Ui,
    root: &UINode,
    selected_path: &[usize],
    action: &mut HierarchyAction,
) {
    let is_root = selected_path.is_empty();
    let up_ok = can_move_up(root, selected_path);
    let down_ok = can_move_down(root, selected_path);

    Frame::NONE
        .inner_margin(Margin::symmetric(2, 2))
        .show(ui, |ui| {
            // Row 1: + 添加控件 dropdown menu
            let add_btn = ui
                .add_sized(
                    Vec2::new(ui.available_width(), 24.0),
                    egui::Button::new(RichText::new("+ 添加控件...").strong().size(12.0)),
                )
                .on_hover_text("向选中容器添加子控件，或在选中叶子控件后添加同级控件");
            egui::Popup::menu(&add_btn).show(|ui| {
                ui.set_min_width(172.0);
                for kind in WidgetKind::ALL {
                    if ui.button(kind.menu_label_zh()).clicked() {
                        *action = HierarchyAction::AddWidget(kind);
                        ui.close();
                    }
                }
            });

            ui.add_space(4.0);

            // Row 2: 复制 / 上移 / 下移 / 删除
            ui.columns(4, |cols| {
                if cols[0]
                    .add_enabled(
                        !is_root,
                        egui::Button::new(RichText::new("复制").size(11.5))
                            .min_size(Vec2::new(cols[0].available_width(), 22.0)),
                    )
                    .on_hover_text("复制当前控件为下一个同级控件")
                    .clicked()
                {
                    *action = HierarchyAction::Duplicate;
                }
                if cols[1]
                    .add_enabled(
                        up_ok,
                        egui::Button::new(RichText::new("上移").size(11.5))
                            .min_size(Vec2::new(cols[1].available_width(), 22.0)),
                    )
                    .on_hover_text("在同级控件中向前移动一位")
                    .clicked()
                {
                    *action = HierarchyAction::MoveUp;
                }
                if cols[2]
                    .add_enabled(
                        down_ok,
                        egui::Button::new(RichText::new("下移").size(11.5))
                            .min_size(Vec2::new(cols[2].available_width(), 22.0)),
                    )
                    .on_hover_text("在同级控件中向后移动一位")
                    .clicked()
                {
                    *action = HierarchyAction::MoveDown;
                }
                let del_text = RichText::new("删除")
                    .size(11.5)
                    .color(if is_root {
                        Color32::from_rgb(0x70, 0x76, 0x82)
                    } else {
                        Color32::from_rgb(0xFF, 0x80, 0x80)
                    });
                if cols[3]
                    .add_enabled(
                        !is_root,
                        egui::Button::new(del_text)
                            .min_size(Vec2::new(cols[3].available_width(), 22.0)),
                    )
                    .on_hover_text("删除当前控件（不可删除根节点）")
                    .clicked()
                {
                    *action = HierarchyAction::Delete;
                }
            });
        });
}

/// Collect every non-root container path into `collapsed` for quick collapse-all.
pub fn collect_non_root_containers(root: &UINode, out: &mut HashSet<Vec<usize>>) {
    out.clear();
    let mut path = Vec::new();
    collect_containers_rec(root, &mut path, out);
}

fn collect_containers_rec(node: &UINode, path: &mut Vec<usize>, out: &mut HashSet<Vec<usize>>) {
    if let Some(children) = node_children(node) {
        if !path.is_empty() && !children.is_empty() {
            out.insert(path.clone());
        }
        for (idx, child) in children.iter().enumerate() {
            path.push(idx);
            collect_containers_rec(child, path, out);
            path.pop();
        }
    }
}
