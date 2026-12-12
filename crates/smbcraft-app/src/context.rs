//! State shared by every bundled craft: the engine, the derived summary, the
//! status line, locale, search filter, active palette and navigation requests.
//!
//! A craft receives `&mut SmbContext` in `SubApp::render` and owns only its
//! own form/selection state, so it can later move into its own crate.

use crate::live_metrics::LiveFleetMetrics;
use crate::ui::theme::{Palette, Skin};
use serde::{Deserialize, Serialize};
use smbcraft_core::auth::Permission;
use smbcraft_core::model::LedgerSummary;
use smbcraft_core::{dispatch, Command, SmbEngine};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Page {
    Dashboard,
    Founding,
    Cockpit,
    Invoices,
    Expenses,
    Contracts,
    Deals,
    Clients,
    Tasks,
    Helpdesk,
    Accounts,
    Bookkeeping,
    Assets,
    Team,
    Hiring,
    Wiki,
    Forms,
    Catalog,
    Shop,
    Timesheet,
    Workflows,
    Chat,
    Help,
}

impl Page {
    pub fn from_str_loose(raw: &str) -> Option<Page> {
        match raw
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_', ' '], "")
            .as_str()
        {
            "overview" | "dashboard" | "helm" | "helmcraft" => Some(Page::Dashboard),
            "setup" | "setupcraft" | "founding" | "start" | "einzelfirma" | "startup" => {
                Some(Page::Founding)
            }
            "cockpit" | "treasury" => Some(Page::Cockpit),
            "bill" | "billcraft" | "invoices" | "invoicing" => Some(Page::Invoices),
            "buch" | "buchcraft" | "bookkeeping" | "ledger" => Some(Page::Bookkeeping),
            "spend" | "spendcraft" | "expenses" => Some(Page::Expenses),
            "money" | "moneycraft" | "accounts" | "wealth" => Some(Page::Accounts),
            "deal" | "dealcraft" | "deals" | "pipeline" | "sales" | "leads" => Some(Page::Deals),
            "gain" | "gaincraft" | "clients" | "crm" => Some(Page::Clients),
            "contract" | "contractcraft" | "contracts" => Some(Page::Contracts),
            "asset" | "assetcraft" | "assets" => Some(Page::Assets),
            "stock" | "stockcraft" | "catalog" | "inventory" => Some(Page::Catalog),
            "shop" | "shopcraft" | "pos" | "storefront" | "retail" => Some(Page::Shop),
            "task" | "taskcraft" | "tasks" | "kanban" => Some(Page::Tasks),
            "desk" | "deskcraft" | "helpdesk" | "tickets" => Some(Page::Helpdesk),
            "team" | "teamcraft" | "hr" => Some(Page::Team),
            "hire" | "hirecraft" | "hiring" | "recruiting" => Some(Page::Hiring),
            "time" | "timecraft" | "timesheet" | "timesheets" => Some(Page::Timesheet),
            "wiki" | "wikicraft" | "handbook" | "sops" => Some(Page::Wiki),
            "form" | "formcraft" | "forms" | "nps" => Some(Page::Forms),
            "flow" | "flowcraft" | "flows" | "workflows" => Some(Page::Workflows),
            "ai" | "chat" | "assistant" => Some(Page::Chat),
            "help" => Some(Page::Help),
            _ => None,
        }
    }
}

#[cfg(test)]
impl Page {
    pub const ALL: [Page; 23] = [
        Page::Dashboard,
        Page::Founding,
        Page::Cockpit,
        Page::Invoices,
        Page::Expenses,
        Page::Contracts,
        Page::Deals,
        Page::Clients,
        Page::Tasks,
        Page::Helpdesk,
        Page::Accounts,
        Page::Bookkeeping,
        Page::Assets,
        Page::Team,
        Page::Hiring,
        Page::Wiki,
        Page::Forms,
        Page::Catalog,
        Page::Shop,
        Page::Timesheet,
        Page::Workflows,
        Page::Chat,
        Page::Help,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppLocale {
    #[default]
    English,
    Deutsch,
}

impl AppLocale {
    /// craft-i18n locale code.
    pub fn code(self) -> &'static str {
        match self {
            AppLocale::English => "en",
            AppLocale::Deutsch => "de",
        }
    }

    /// Translate English interface text through the craft-i18n catalogs.
    pub fn t(self, en: &'static str) -> &'static str {
        crate::i18n::t(self.code(), en)
    }

    /// Translate a stable id, falling back to the English label.
    pub fn tid(self, id: &str, label: &'static str) -> &'static str {
        crate::i18n::tid(self.code(), id, label)
    }
}

pub struct SmbContext {
    pub engine: SmbEngine,
    pub summary: LedgerSummary,
    pub live: LiveFleetMetrics,
    live_refreshed_at: Option<Instant>,
    pub status_message: String,
    pub db_path: Option<PathBuf>,
    pub locale: AppLocale,
    pub search_query: String,
    pub skin: Skin,
    pub pal: Palette,
    nav_request: Option<(Page, usize)>,
}

impl SmbContext {
    pub fn new(engine: SmbEngine) -> Self {
        let summary = engine.compute_summary();
        let skin = Skin::default();
        Self {
            engine,
            summary,
            live: LiveFleetMetrics::default(),
            live_refreshed_at: None,
            status_message: "Ready - SMBCraft Backoffice Suite".into(),
            db_path: None,
            locale: AppLocale::English,
            search_query: String::new(),
            skin,
            pal: skin.palette(),
            nav_request: None,
        }
    }

    pub fn refresh_live_metrics(&mut self) {
        self.live = LiveFleetMetrics::collect(self.db_path.as_deref());
        self.live_refreshed_at = Some(Instant::now());
    }

    pub fn maybe_refresh_live_metrics(&mut self) {
        if self.db_path.is_none() {
            return;
        }
        let stale = self
            .live_refreshed_at
            .map(|t| t.elapsed() >= Duration::from_secs(5))
            .unwrap_or(true);
        if stale {
            self.refresh_live_metrics();
        }
    }

    pub fn t(&self, en: &'static str) -> &'static str {
        self.locale.t(en)
    }

    pub fn set_skin(&mut self, skin: Skin) {
        self.skin = skin;
        self.pal = skin.palette();
    }

    /// Run a command through the shared dispatcher, refresh the summary and
    /// persist on success. Errors go to the status line.
    pub fn run_cmd(&mut self, cmd: Command) -> serde_json::Value {
        let res = dispatch(&mut self.engine, cmd);
        self.summary = self.engine.compute_summary();
        if let Some(err) = res["error"].as_str() {
            self.status_message = format!("Error: {err}");
        } else if res["ok"].as_bool() == Some(true) {
            if let Some(ref path) = self.db_path {
                if let Err(err) = self.engine.save_db(path) {
                    self.status_message = format!("DB save error: {err}");
                }
            }
        }
        res
    }

    /// Run a command and set `msg` as the status line if it succeeded.
    pub fn run_ok(&mut self, cmd: Command, msg: &str) -> bool {
        let res = self.run_cmd(cmd);
        let ok = res["ok"].as_bool() == Some(true);
        if ok {
            self.status_message = msg.to_string();
        }
        ok
    }

    pub fn status(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
    }

    /// Ask the shell to navigate after the current frame's render.
    pub fn navigate(&mut self, page: Page, sub: usize) {
        self.nav_request = Some((page, sub));
    }

    pub fn take_nav(&mut self) -> Option<(Page, usize)> {
        self.nav_request.take()
    }

    pub fn can_view(&self, page: Page) -> bool {
        let r = self.engine.role();
        match page {
            Page::Dashboard | Page::Founding => r.has(Permission::ViewDashboard),
            Page::Cockpit => r.has(Permission::ViewCockpit),
            Page::Invoices => r.has(Permission::ViewInvoices),
            Page::Expenses => r.has(Permission::ViewExpenses),
            Page::Contracts => r.has(Permission::ViewContracts),
            Page::Deals | Page::Clients => r.has(Permission::ViewClients),
            Page::Tasks | Page::Helpdesk => r.has(Permission::ViewTasks),
            Page::Accounts | Page::Bookkeeping => r.has(Permission::ViewAccounts),
            Page::Assets => r.has(Permission::ViewAssets),
            Page::Team | Page::Hiring => r.has(Permission::ViewTeam),
            Page::Wiki | Page::Forms => r.has(Permission::ViewWiki),
            Page::Catalog | Page::Shop => r.has(Permission::ViewCatalog),
            Page::Workflows => r.has(Permission::ViewWorkflows),
            Page::Timesheet => r.has(Permission::ViewTime),
            Page::Chat | Page::Help => true,
        }
    }
}

/// Parse a user-typed euro amount ("1200.50", "49,95") into positive cents.
pub fn parse_eur_cents(raw: &str) -> Option<i64> {
    let trimmed = raw.trim().replace(',', ".");
    let val: f64 = trimmed.parse().ok()?;
    if !val.is_finite() || val <= 0.0 {
        return None;
    }
    Some((val * 100.0).round() as i64)
}

/// Cents as euros for charting.
pub fn euros(cents: i64) -> f64 {
    cents as f64 / 100.0
}
