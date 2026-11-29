//! re799: the owned job point menu text; private outputs only.
//! `ui_job_points bake <owned-root> <job-points-out>` |
//! `ui_job_points check <job_points.ui>` | `ui_job_points gifts <job_points.ui> <job>`.
use asset_cache::ui_job_points;
use std::path::Path;

fn private(path: &Path, root: &Path) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo) || parent.starts_with(root) {
        return Err("Job point text must be outside the repository and owned installation.".into());
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["bake", root, out] => {
            let root = Path::new(root).canonicalize().map_err(|e| e.to_string())?;
            let out = Path::new(out);
            private(out, &root)?;
            let text = ui_job_points::bake(&root)?;
            std::fs::write(out, ui_job_points::encode(&text)?).map_err(|e| e.to_string())?;
            let owned = text.gifts.iter().filter(|e| !e.name.is_empty()).count();
            println!(
                "job_points.ui: {} jobs, {} types, {owned} of {} gifts with owned text",
                text.jobs.len(),
                text.types.len(),
                text.gifts.len()
            );
            Ok(())
        }
        ["check", path] => {
            let text = ui_job_points::read(Path::new(path))?;
            println!("menu: {} | {}", text.menu[0], text.menu[1]);
            for (j, e) in text.jobs.iter().enumerate().take(2) {
                println!("job {}: {} | {}", j + 1, e.name, e.help);
            }
            println!(
                "{} types, first {}; {} gifts, first {}",
                text.types.len(),
                text.types[0].name,
                text.gifts.len(),
                text.gifts[0].name
            );
            Ok(())
        }
        ["gifts", path, job] => {
            let text = ui_job_points::read(Path::new(path))?;
            let job: u8 = job.parse().map_err(|_| "job number")?;
            for (g, e) in world_core::job_points::catalog()
                .gifts
                .iter()
                .zip(&text.gifts)
                .filter(|(g, _)| g.job as u8 == job)
            {
                println!(
                    "{:>4} {:>4} {:>3} {:<28} | {} | {}",
                    g.spent,
                    g.modifier,
                    g.value,
                    g.description,
                    e.name,
                    e.help.replace('\n', " / ")
                );
            }
            Ok(())
        }
        _ => Err(
            "usage: ui_job_points bake <owned-root> <out> | ui_job_points check <job_points.ui>"
                .into(),
        ),
    }
}
