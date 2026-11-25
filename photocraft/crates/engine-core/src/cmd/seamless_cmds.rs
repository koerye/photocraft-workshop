//! Four-way / unidirectional seamless texture commands (`tile.analyze`, `tile.makeSeamless`,
//! `tile.offsetHalf`), powered by the decoupled `craft-seamless` engine.
//!
//! All mutating commands run on the active pixel layer, preserve its native pixel format
//! (8/16/32-bit RGB or Grayscale), and commit a single Undo/Redo history step.

use craft_seamless::{
    ImageF32, SeamlessOptions, SeamlessStrategy, TileAxis, analyze_seams, make_seamless,
    offset_half,
};
use photocraft_color::ColorMode;
use photocraft_geom::Rect;
use photocraft_raster::{Surface, from_rgba_into};
use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{EngineError, Result, Session};

pub const ID_ANALYZE: &str = "tile.analyze";
pub const ID_MAKE_SEAMLESS: &str = "tile.makeSeamless";
pub const ID_OFFSET_HALF: &str = "tile.offsetHalf";

fn bad(cmd: &str, msg: impl Into<String>) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.into() }
}

fn parse_axis(cmd: &str, p: &Value) -> Result<TileAxis> {
    match p.get("axis") {
        None | Some(Value::Null) => Ok(TileAxis::Both),
        Some(Value::String(s)) => match s.as_str() {
            "both" => Ok(TileAxis::Both),
            "horizontal" | "x" => Ok(TileAxis::Horizontal),
            "vertical" | "y" => Ok(TileAxis::Vertical),
            other => Err(bad(cmd, format!("`axis` must be \"both\", \"horizontal\" or \"vertical\", not {other:?}"))),
        },
        Some(_) => Err(bad(cmd, "`axis` must be a string")),
    }
}

fn parse_strategy(cmd: &str, p: &Value) -> Result<SeamlessStrategy> {
    match p.get("strategy") {
        None | Some(Value::Null) => Ok(SeamlessStrategy::Auto),
        Some(Value::String(s)) => match s.as_str() {
            "auto" => Ok(SeamlessStrategy::Auto),
            "multiband_pyramid" | "pyramid" => Ok(SeamlessStrategy::MultibandPyramid),
            "min_cut_quilt" | "quilt" => Ok(SeamlessStrategy::MinCutQuilt),
            "offset_inpaint" | "inpaint" => Ok(SeamlessStrategy::OffsetInpaint),
            other => Err(bad(
                cmd,
                format!("`strategy` must be \"auto\", \"multiband_pyramid\", \"min_cut_quilt\" or \"offset_inpaint\", not {other:?}"),
            )),
        },
        Some(_) => Err(bad(cmd, "`strategy` must be a string")),
    }
}

fn opt_f32_range(cmd: &str, p: &Value, key: &str, lo: f32, hi: f32) -> Result<Option<f32>> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64() {
            Some(x) if x.is_finite() && (f64::from(lo)..=f64::from(hi)).contains(&x) => Ok(Some(x as f32)),
            _ => Err(bad(cmd, format!("`{key}` must be a number in {lo}..{hi}"))),
        },
    }
}

fn opt_usize_range(cmd: &str, p: &Value, key: &str, lo: usize, hi: usize, default: usize) -> Result<usize> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => match v.as_u64() {
            Some(x) if (lo as u64..=hi as u64).contains(&x) => Ok(x as usize),
            _ => Err(bad(cmd, format!("`{key}` must be an integer in {lo}..{hi}"))),
        },
    }
}

fn opt_u64(cmd: &str, p: &Value, key: &str, default: u64) -> Result<u64> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_u64().ok_or_else(|| bad(cmd, format!("`{key}` must be a non-negative integer"))),
    }
}

fn opt_bool(cmd: &str, p: &Value, key: &str, default: bool) -> Result<bool> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(bad(cmd, format!("`{key}` must be a boolean"))),
    }
}

fn surface_to_image(surface: &Surface, bounds: Rect) -> Result<ImageF32> {
    let w = bounds.width().max(0) as u32;
    let h = bounds.height().max(0) as u32;
    let len = (w as usize).saturating_mul(h as usize);
    let mut px = vec![[0.0f32; 4]; len];
    surface.read_rgba_into(bounds, &mut px);
    ImageF32::from_pixels(w, h, px).map_err(|e| EngineError::Other(e.to_string()))
}

fn write_image_to_surface(surface: &mut Surface, bounds: Rect, img: &ImageF32) {
    let fmt = surface.format();
    let ch = surface.channels();
    let mut raw = vec![0.0f32; img.pixels.len() * ch];
    for (i, &rgba) in img.pixels.iter().enumerate() {
        let base = i * ch;
        from_rgba_into(&fmt, rgba, &mut raw[base..base + ch]);
    }
    surface.write_region(bounds, &raw);
}

fn has_open_doc(s: &Session) -> std::result::Result<(), String> {
    let d = s.active().ok_or("no document open")?;
    let b = d.doc.bounds();
    if b.width() < 4 || b.height() < 4 {
        return Err("document must be at least 4×4 pixels for seamless analysis".into());
    }
    Ok(())
}

fn can_edit_pixels(s: &Session) -> std::result::Result<(), String> {
    has_open_doc(s)?;
    if crate::channel_cmds::edits_channel(s) {
        return Err("seamless pixel edits operate on a layer, not a channel or Quick Mask".into());
    }
    let d = s.active().ok_or("no document open")?;
    match d.doc.mode {
        ColorMode::Rgb | ColorMode::Grayscale => {}
        m => return Err(format!("seamless commands need an RGB or Grayscale document (this one is {m:?})")),
    }
    let l = crate::active_layer_of(s)?;
    if l.surface().is_none() {
        return Err(format!("the layer \"{}\" has no editable pixel surface", l.name));
    }
    let locks = d.doc.effective_locks(l.id);
    if locks.pixels || locks.all {
        return Err(format!("the layer \"{}\" is locked", l.name));
    }
    Ok(())
}

fn run_analyze(s: &mut Session, p: &Value) -> Result<Value> {
    if !p.is_object() && !p.is_null() {
        return Err(bad(ID_ANALYZE, "params must be a JSON object"));
    }
    has_open_doc(s).map_err(EngineError::Other)?;
    let axis = parse_axis(ID_ANALYZE, p)?;
    let include_profile = opt_bool(ID_ANALYZE, p, "includeProfile", false)?;
    let use_layer = match p.get("source") {
        None | Some(Value::Null) => false,
        Some(Value::String(src)) if src == "composite" => false,
        Some(Value::String(src)) if src == "layer" => true,
        Some(_) => return Err(bad(ID_ANALYZE, "`source` must be \"composite\" or \"layer\"")),
    };

    let d = s.active().ok_or(EngineError::NoDocument)?;
    let bounds = d.doc.bounds();
    let img = if use_layer {
        let l = crate::active_layer_of(s).map_err(EngineError::Other)?;
        let surf = l.surface().ok_or_else(|| EngineError::Other("active layer has no pixel surface".into()))?;
        surface_to_image(surf, bounds)?
    } else {
        let flat = photocraft_compose::flatten(&d.doc);
        let w = flat.rect.width().max(0) as u32;
        let h = flat.rect.height().max(0) as u32;
        ImageF32::from_pixels(w, h, flat.px.clone()).map_err(|e| EngineError::Other(e.to_string()))?
    };

    let report = analyze_seams(&img, axis, include_profile);
    serde_json::to_value(report).map_err(|e| EngineError::Other(e.to_string()))
}

fn run_make_seamless(s: &mut Session, p: &Value) -> Result<Value> {
    if !p.is_object() && !p.is_null() {
        return Err(bad(ID_MAKE_SEAMLESS, "params must be a JSON object"));
    }
    can_edit_pixels(s).map_err(EngineError::Other)?;

    let opts = SeamlessOptions {
        axis: parse_axis(ID_MAKE_SEAMLESS, p)?,
        strategy: parse_strategy(ID_MAKE_SEAMLESS, p)?,
        equalize_lighting: opt_f32_range(ID_MAKE_SEAMLESS, p, "equalizeLighting", 0.0, 1.0)?,
        overlap: opt_f32_range(ID_MAKE_SEAMLESS, p, "overlap", 0.03, 0.36)?,
        pyramid_levels: None,
        poisson_iters: opt_usize_range(ID_MAKE_SEAMLESS, p, "poissonIters", 20, 400, 120)?,
        seed: opt_u64(ID_MAKE_SEAMLESS, p, "seed", 42)?,
    };

    let (bounds, img) = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        let bounds = d.doc.bounds();
        let l = crate::active_layer_of(s).map_err(EngineError::Other)?;
        let surf = l.surface().ok_or_else(|| EngineError::Other("active layer has no pixel surface".into()))?;
        (bounds, surface_to_image(surf, bounds)?)
    };

    let outcome = make_seamless(&img, &opts).map_err(|e| EngineError::Other(e.to_string()))?;
    let summary = outcome.summary();

    s.edit("Make Seamless", |doc, active| {
        let id = active.ok_or_else(|| EngineError::Other("no active layer".into()))?;
        let layer = doc.layer_mut(id).ok_or_else(|| EngineError::Other("active layer missing".into()))?;
        let surf = layer.surface_mut().ok_or_else(|| EngineError::Other("active layer has no pixel surface".into()))?;
        write_image_to_surface(surf, bounds, &outcome.image);
        Ok(())
    })?;

    serde_json::to_value(summary).map_err(|e| EngineError::Other(e.to_string()))
}

fn run_offset_half(s: &mut Session, p: &Value) -> Result<Value> {
    if !p.is_object() && !p.is_null() {
        return Err(bad(ID_OFFSET_HALF, "params must be a JSON object"));
    }
    can_edit_pixels(s).map_err(EngineError::Other)?;
    let axis = parse_axis(ID_OFFSET_HALF, p)?;

    let (bounds, img) = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        let bounds = d.doc.bounds();
        let l = crate::active_layer_of(s).map_err(EngineError::Other)?;
        let surf = l.surface().ok_or_else(|| EngineError::Other("active layer has no pixel surface".into()))?;
        (bounds, surface_to_image(surf, bounds)?)
    };

    let shifted = offset_half(&img, axis);
    let dx = if axis.wraps_x() { img.width / 2 } else { 0 };
    let dy = if axis.wraps_y() { img.height / 2 } else { 0 };

    s.edit("Offset 50% (Wrap)", |doc, active| {
        let id = active.ok_or_else(|| EngineError::Other("no active layer".into()))?;
        let layer = doc.layer_mut(id).ok_or_else(|| EngineError::Other("active layer missing".into()))?;
        let surf = layer.surface_mut().ok_or_else(|| EngineError::Other("active layer has no pixel surface".into()))?;
        write_image_to_surface(surf, bounds, &shifted);
        Ok(())
    })?;

    Ok(json!({"dx": dx, "dy": dy, "axis": axis}))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: ID_ANALYZE,
            label: "Analyze Seamless",
            menu: &["Filter", "Other"],
            shortcut: None,
            params: r#"{"axis":"both|horizontal|vertical"="both","source":"composite|layer"="composite","includeProfile":bool=false}"#,
            enabled: has_open_doc,
            run: run_analyze,
            journal: false,
        },
        CommandSpec {
            id: ID_MAKE_SEAMLESS,
            label: "Make Seamless",
            menu: &["Filter", "Other"],
            shortcut: None,
            params: r#"{"axis":"both|horizontal|vertical"="both","strategy":"auto|multiband_pyramid|min_cut_quilt|offset_inpaint"="auto","equalizeLighting":0..1?,"overlap":0.03..0.36?,"poissonIters":20..400=120,"seed":u64=42}"#,
            enabled: can_edit_pixels,
            run: run_make_seamless,
            journal: true,
        },
        CommandSpec {
            id: ID_OFFSET_HALF,
            label: "Offset 50% (Wrap)",
            menu: &["Filter", "Other"],
            shortcut: None,
            params: r#"{"axis":"both|horizontal|vertical"="both"}"#,
            enabled: can_edit_pixels,
            run: run_offset_half,
            journal: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp_session(w: i32, h: i32, depth: u32, mode: &str) -> Session {
        let mut s = crate::session();
        s.execute("file.new", json!({"width": w, "height": h, "depth": depth, "mode": mode})).unwrap();
        s.edit("fill ramp", |doc, active| {
            let surf = doc.layer_mut(active.unwrap()).unwrap().surface_mut().unwrap();
            let fmt = surf.format();
            for y in 0..h {
                let yn = y as f32 / (h - 1) as f32;
                for x in 0..w {
                    let xn = x as f32 / (w - 1) as f32;
                    let r = (0.2 + 0.6 * xn + 0.1 * (yn * 9.0).sin()).clamp(0.0, 1.0);
                    let g = (0.25 + 0.5 * yn + 0.1 * (xn * 7.0).cos()).clamp(0.0, 1.0);
                    let b = (0.3 + 0.4 * (xn * yn)).clamp(0.0, 1.0);
                    surf.write_pixel(x, y, &photocraft_raster::from_rgba(&fmt, [r, g, b, 1.0]));
                }
            }
            Ok(())
        })
        .unwrap();
        s
    }

    #[test]
    fn make_seamless_reduces_seam_at_all_depths_and_undoes_in_one_step() {
        for (depth, mode) in [(8, "rgb"), (16, "rgb"), (32, "rgb"), (8, "gray")] {
            let mut s = ramp_session(64, 64, depth, mode);
            let before_px = {
                let d = s.active().unwrap();
                d.doc.layer(d.active_layer.unwrap()).unwrap().surface().unwrap().read_region(Rect::new(0, 0, 64, 64))
            };

            let report_before = s.execute(ID_ANALYZE, json!({"axis": "both"})).unwrap();
            let score_before = report_before["overall_seam_score"].as_f64().unwrap();
            assert!(score_before > 0.35, "expected non-seamless ramp before fix, got {score_before}");

            let res = s.execute(ID_MAKE_SEAMLESS, json!({"axis": "both", "strategy": "multiband_pyramid", "equalizeLighting": 0.7})).unwrap();
            let score_after = res["after"]["overall_seam_score"].as_f64().unwrap();
            assert!(score_after < 0.12, "expected seamless after fix ({depth}b {mode}), got {score_after}");

            // Single undo step restores original pixels completely.
            s.execute("edit.undo", json!({})).unwrap();
            let undone_px = {
                let d = s.active().unwrap();
                d.doc.layer(d.active_layer.unwrap()).unwrap().surface().unwrap().read_region(Rect::new(0, 0, 64, 64))
            };
            assert_eq!(before_px, undone_px, "undo must restore exact pixels ({depth}b {mode})");
        }
    }

    #[test]
    fn offset_half_twice_restores_even_sized_layer() {
        let mut s = ramp_session(64, 48, 8, "rgb");
        let orig = {
            let d = s.active().unwrap();
            d.doc.layer(d.active_layer.unwrap()).unwrap().surface().unwrap().read_region(Rect::new(0, 0, 64, 48))
        };
        s.execute(ID_OFFSET_HALF, json!({"axis": "both"})).unwrap();
        let mid = {
            let d = s.active().unwrap();
            d.doc.layer(d.active_layer.unwrap()).unwrap().surface().unwrap().read_region(Rect::new(0, 0, 64, 48))
        };
        assert_ne!(orig, mid);
        s.execute(ID_OFFSET_HALF, json!({"axis": "both"})).unwrap();
        let back = {
            let d = s.active().unwrap();
            d.doc.layer(d.active_layer.unwrap()).unwrap().surface().unwrap().read_region(Rect::new(0, 0, 64, 48))
        };
        assert_eq!(orig, back);
    }

    #[test]
    fn bad_params_are_rejected_without_mutating() {
        let mut s = ramp_session(32, 32, 8, "rgb");
        assert!(s.execute(ID_MAKE_SEAMLESS, json!({"axis": "diagonal"})).is_err());
        assert!(s.execute(ID_MAKE_SEAMLESS, json!({"strategy": "unknown"})).is_err());
        assert!(s.execute(ID_MAKE_SEAMLESS, json!({"equalizeLighting": 2.0})).is_err());
        assert!(s.execute(ID_ANALYZE, json!({"source": "mars"})).is_err());
    }
}
