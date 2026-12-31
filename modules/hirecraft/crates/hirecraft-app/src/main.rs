#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]

use clap::Parser;
use eframe::egui;
use hirecraft_app::{resolve_db, run_smoke_checks, HireCraftApp};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "hirecraft-app",
    about = "Native egui desktop host for HireCraft"
)]
struct Args {
    #[arg(long)]
    smoke: bool,
    #[arg(long)]
    db: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let raw: Vec<String> = std::env::args().collect();
    if !raw.iter().any(|a| a == "--classic") {
        suite_window(raw);
        return Ok(());
    }
    let args = Args::parse_from(raw.iter().filter(|a| *a != "--classic"));
    if args.smoke {
        return run_smoke_checks();
    }
    let app = HireCraftApp::open(resolve_db(args.db))?;
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 760.0])
            .with_title("HireCraft - Hiring desk"),
        ..Default::default()
    };
    eframe::run_native(
        "HireCraft",
        native_options,
        Box::new(|cc| {
            craft_biz_ui::theme::install_fonts(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("Eframe runtime error: {e}").into())
}

/// The standard craft window (suite shell).
fn suite_window(raw: Vec<String>) {
    use craft_biz_ui::app::{self, Args as ShellArgs, Shell};
    use hirecraft_app::suite::{settings_file, HireSuite};
    let args = match ShellArgs::parse_from(raw.into_iter().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(if e == app::HELP { 0 } else { 2 });
        }
    };
    let suite = match HireSuite::open(resolve_db(args.db.clone())) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("hirecraft: {e}");
            std::process::exit(1);
        }
    };
    let settings = settings_file();
    if let Some(parent) = settings.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut sh = Shell::new(suite, Some(settings)).with_args(&args);
    if args.smoke {
        match sh.smoke() {
            Ok(v) => {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("smoke: {e}");
                std::process::exit(1);
            }
        }
    }
    if let Err(e) = sh.run(args.size.or(Some((1240.0, 800.0)))) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
