#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]

mod app;
mod context;
mod i18n;
mod insights;
mod live_metrics;
mod prefs;
mod subapps;
mod ui;

use app::SmbCraftApp;
use smbcraft_core::auth::Role;
use smbcraft_core::{dispatch, Command, SmbEngine};
use std::path::PathBuf;

fn print_help() {
    println!(
        "smbcraft-app {}\n\nUSAGE:\n    smbcraft-app [OPTIONS]\n\nOPTIONS:\n    --db <PATH>              SQLite database path (default: per-user app data dir)\n    --role <ROLE>            Lock session role (ceo, finance, ops, stockroom, viewer, bookkeeper, hr, tax_adviser)\n    --skin <SKIN>            Launch with a specific skin (midnight, daylight, fjord, sakura, ember, carbon, starship, baroque, synthwave, highcontrast)\n    --page <CRAFT>           Open directly on a craft (overview, billcraft, buchcraft, spendcraft, moneycraft, gaincraft, contractcraft, assetcraft, stockcraft, shopcraft, taskcraft, deskcraft, teamcraft, hirecraft, timecraft, wikicraft, formcraft, flowcraft, assistant)\n    --smoke, --smoke-test    Run headless smoke checks and exit\n    -h, --help               Print this help message and exit\n    -V, --version            Print version and exit",
        env!("CARGO_PKG_VERSION")
    );
}

fn parse_flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == flag {
            return iter.next().cloned();
        }
        if let Some(rest) = arg.strip_prefix(&format!("{flag}=")) {
            return Some(rest.to_string());
        }
    }
    None
}

fn run_smoke() -> i32 {
    let mut engine = SmbEngine::new_with_demo();
    let checks = [
        Command::Status,
        Command::Summary,
        Command::ListClients,
        Command::ListInvoices,
        Command::ListExpenses,
        Command::ListContracts,
        Command::ListTasks,
    ];

    for (idx, cmd) in checks.into_iter().enumerate() {
        let res = dispatch(&mut engine, cmd);
        if !res["ok"].as_bool().unwrap_or(false) {
            eprintln!("Smoke check {idx} failed: {res}");
            return 1;
        }
    }

    let _app = SmbCraftApp::new_headless();
    eprintln!("SMBCraft --smoke passed (7/7 core dispatches + headless app init ok).");
    0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return;
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("smbcraft-app {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|a| a == "--smoke" || a == "--smoke-test") {
        std::process::exit(run_smoke());
    }

    let db_path = parse_flag_value(&args, "--db")
        .map(PathBuf::from)
        .unwrap_or_else(smbcraft_core::db::default_db_path);
    let raw_role =
        parse_flag_value(&args, "--role").or_else(|| std::env::var("SMBCRAFT_ROLE").ok());
    let (role, role_locked) = match raw_role {
        Some(raw) => match Role::from_str_strict(&raw) {
            Some(r) => (r, true),
            None => {
                eprintln!("Invalid role '{raw}' (expected: ceo, finance, ops, stockroom, viewer, bookkeeper, hr, tax_adviser)");
                std::process::exit(2);
            }
        },
        None => (Role::Ceo, false),
    };

    let cli_skin = match parse_flag_value(&args, "--skin") {
        Some(raw) => match ui::theme::Skin::from_str_loose(&raw) {
            Some(s) => Some(s),
            None => {
                eprintln!("Invalid skin '{raw}' (expected: midnight, daylight, fjord, sakura, ember, carbon, starship, baroque, synthwave, highcontrast)");
                std::process::exit(2);
            }
        },
        None => None,
    };
    let cli_page = match parse_flag_value(&args, "--page") {
        Some(raw) => match context::Page::from_str_loose(&raw) {
            Some(p) => Some(p),
            None => {
                eprintln!("Invalid page/craft '{raw}' (e.g. overview, billcraft, spendcraft, moneycraft, teamcraft, wikicraft)");
                std::process::exit(2);
            }
        },
        None => None,
    };

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([960.0, 620.0])
            .with_title("SMBCraft - Pure-Rust Small Business Suite"),
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "SMBCraft",
        native_options,
        Box::new(move |cc| {
            craft_biz_ui::theme::install_fonts(&cc.egui_ctx);
            let mut app = SmbCraftApp::new_with_db(cc, db_path, role, role_locked);
            app.apply_cli_overrides(&cc.egui_ctx, cli_skin, cli_page);
            Ok(Box::new(app))
        }),
    ) {
        eprintln!("Failed to launch SMBCraft UI: {err}");
        std::process::exit(1);
    }
}
