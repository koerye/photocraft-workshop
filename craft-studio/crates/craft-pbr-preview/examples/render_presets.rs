use std::path::PathBuf;
use std::process::ExitCode;

use craft_matgraph::{EnginePack, builtin_presets, evaluate_graph};
use craft_pbr_preview::{PreviewOptions, save_pbr_sheet};

fn main() -> ExitCode {
    let out_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("m2_verify"));

    if let Err(e) = run(&out_dir) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run(out_dir: &PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let opts = PreviewOptions {
        sphere_size: 560,
        tiling_sphere: 1.5,
        tiling_plane: 2.0,
        parallax_depth: 0.024,
        exposure: 1.22,
        msaa_2x2: true,
        material_name: None,
        ..Default::default()
    };

    for mut preset in builtin_presets() {
        preset.resolution = 512;
        let (mat, report) = evaluate_graph(&preset, None).map_err(|e| e.to_string())?;

        // Export individual PBR maps + packed Unity MaskMap + Unreal/Godot ORM into preset subdir
        let mat_dir = out_dir.join(&preset.name);
        let manifest = mat
            .save_to_dir(&mat_dir, EnginePack::All)
            .map_err(|e| e.to_string())?;

        // Render 3D PBR Verification Contact Sheet
        let sheet_path = out_dir.join(format!("{}_pbr_sheet.png", preset.name));
        save_pbr_sheet(&mat, &opts, &sheet_path).map_err(|e| e.to_string())?;

        println!(
            "{{\"preset\":\"{}\",\"resolution\":{},\"eval_ms\":{:.2},\"base_color_seam\":{:.4},\"height_seam\":{:.4},\"files\":{},\"sheet\":\"{}\"}}",
            preset.name,
            preset.resolution,
            report.stats.eval_ms,
            report.base_color_seam.overall_seam_score,
            report.height_seam.overall_seam_score,
            manifest.files.len(),
            sheet_path.display()
        );
    }

    Ok(())
}
