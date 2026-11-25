use craft::ui::buttons::ToggleButton;
use craft::ui::contract::{Bind, Props as _, Show as _};
use craft::ui::shell::{Title, TitleBar};

use super::{PhotocraftApp, brand};
use crate::StudioMode;
use crate::menus::workshop::{CMD_MODE_MATERIAL, CMD_MODE_PHOTO, CMD_MODE_UI};

// ----------------------------------------------------------------------------- title bar

/// The app's top bar, in the shell's title slot: brand mark, menus, document title, and the
/// three-studio mode switcher (`Photo & Seamless` | `Material Graph` | `UI Studio`) on the right.
pub fn title_bar(app: &mut PhotocraftApp, ui: &mut egui::Ui) {
    let title = title_text(app);
    let current = app.studio_mode;
    let mut next_cmd: Option<&'static str> = None;
    let out = TitleBar::new().show_titled(
        ui,
        Title::new(title),
        |ui, _| {
            brand::mark().show(ui);
            // With the macOS menu bar the menus are at the top of the screen instead.
            if app.services.native_menu.is_none() {
                crate::menus::menu_bar(app, ui);
            }
        },
        |ui, _| {
            if let Some(cmd) = studio_mode_switcher(ui, current) {
                next_cmd = Some(cmd);
            }
        },
    );
    if let Some(cmd) = next_cmd {
        let _ = crate::menus::invoke(app, ui.ctx(), cmd, serde_json::json!({}));
    }
    // The bar never closes the window: File › Exit asks about unsaved work first.
    if out.close_requested {
        let _ = crate::menus::invoke(app, ui.ctx(), "file.exit", serde_json::json!({}));
    }
}

/// Top-right studio switcher allowing instant switching between the three separate full-window
/// workspaces inside PhotoCraft: Photo & Seamless, Material Node Graph, and Game UI Studio.
fn studio_mode_switcher(ui: &mut egui::Ui, current: StudioMode) -> Option<&'static str> {
    let mut picked = None;
    let modes = [
        (StudioMode::Photo, CMD_MODE_PHOTO, tl!("Photo & Seamless")),
        (StudioMode::MaterialGraph, CMD_MODE_MATERIAL, tl!("Material Graph")),
        (StudioMode::UiStudio, CMD_MODE_UI, tl!("UI Studio")),
    ];
    for (mode, cmd, label) in modes {
        let out = ToggleButton::new(label.to_owned(), Bind::given(current == mode)).id_salt(cmd).show(ui);
        if out.value().is_some() && current != mode {
            picked = Some(cmd);
        }
    }
    picked
}

/// The title the bar shows: the active document's name with a dot when it has unsaved changes, or the app name with
/// no document open. With Preferences › Interface › Show File Name In Title off, the file name drops out and the app
/// name (and the dot) remains, since the tabs already name the file (#5037).
pub(crate) fn title_text(app: &PhotocraftApp) -> String {
    let show_name = app.session.prefs().interface.show_file_name_in_title;
    app.session
        .active()
        .map(|d| format!("{}{}", if show_name { d.doc.name.as_str() } else { "PhotoCraft" }, if d.is_dirty() { "  •" } else { "" }))
        .unwrap_or_else(|| "PhotoCraft".into())
}

/// The OS window title: the active document's name suffixed with the app name (a `*` prefix
/// marks unsaved changes, like the `•` in the app-drawn title), or just the app name with no
/// document open. With Preferences › Interface › Show File Name In Title off, the file name
/// drops out and only the app name (and the `*`) remains (#5037).
pub fn window_title(app: &PhotocraftApp) -> String {
    if !app.session.prefs().interface.show_file_name_in_title {
        return format!("{}PhotoCraft", if app.session.active().is_some_and(|d| d.is_dirty()) { "*" } else { "" });
    }
    app.session.active().map(|d| format!("{}{} \u{2014} PhotoCraft", if d.is_dirty() { "*" } else { "" }, d.doc.name)).unwrap_or_else(|| "PhotoCraft".into())
}

#[cfg(test)]
mod tests;
