//! State shared by every bundled craft: the engine, the derived summary, the
//! status line, locale, search filter, active palette and navigation requests.
//!
//! A craft receives `&mut SmbContext` in `SubApp::render` and owns only its
//! own form/selection state, so it can later move into its own crate.

use crate::live_metrics::LiveFleetMetrics;
use crate::ui::theme::{Palette, Skin};
use serde::{Deserialize, Serialize};
use smbcraft_core::attention::AttentionItem;
use smbcraft_core::auth::Permission;
use smbcraft_core::auth::Role;
use smbcraft_core::model::{format_money, CurrencyCode, LedgerSummary, SmbWorkspace};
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
    Backup,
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
            "backup" | "restore" => Some(Page::Backup),
            _ => None,
        }
    }
}

#[cfg(test)]
impl Page {
    pub const ALL: [Page; 24] = [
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
        Page::Backup,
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
    /// Figures derived from the engine and, when linked, from the embedded
    /// crafts' databases. Pages read these copies instead of opening the
    /// databases in every frame; [`SmbContext::recompute`] renews them.
    pub summary: LedgerSummary,
    pub view: SmbWorkspace,
    pub cockpit: serde_json::Value,
    pub attention: Vec<AttentionItem>,
    pub live: LiveFleetMetrics,
    live_refreshed_at: Option<Instant>,
    pub status_message: String,
    /// The status line reports a failure.
    pub status_error: bool,
    /// Why the last write to the database failed, until one succeeds. Shown
    /// ahead of the status line: a "Saved" message must not hide it.
    pub save_error: Option<String>,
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
        let view = engine.workspace_view().into_owned();
        let cockpit = engine.cockpit_from(&summary);
        let attention = engine.attention_from(&summary);
        let skin = Skin::default();
        Self {
            engine,
            summary,
            view,
            cockpit,
            attention,
            live: LiveFleetMetrics::default(),
            live_refreshed_at: None,
            status_message: "Ready - SMBCraft Backoffice Suite".into(),
            status_error: false,
            save_error: None,
            db_path: None,
            locale: AppLocale::English,
            search_query: String::new(),
            skin,
            pal: skin.palette(),
            nav_request: None,
        }
    }

    /// Renew every figure derived from the engine and the linked databases.
    pub fn recompute(&mut self) {
        self.summary = self.engine.compute_summary();
        self.view = self.engine.workspace_view().into_owned();
        self.cockpit = self.engine.cockpit_from(&self.summary);
        self.attention = self.engine.attention_from(&self.summary);
    }

    pub fn refresh_live_metrics(&mut self) {
        self.live = LiveFleetMetrics::collect(self.db_path.as_deref());
        self.live_refreshed_at = Some(Instant::now());
        self.recompute();
    }

    /// Read the embedded crafts again in the next frame.
    pub fn expire_live_metrics(&mut self) {
        self.live_refreshed_at = None;
    }

    pub fn set_role(&mut self, role: Role) {
        self.engine.set_role(role);
        self.recompute();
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

    /// How long the cash lasts at the recent monthly spending.
    pub fn runway(&self) -> String {
        let (cash, burn) = (
            self.summary.total_cash_cents,
            self.summary.monthly_burn_cents,
        );
        if self.summary.lacks(&["BuchCraft"]) {
            return self.t("Unreadable").to_string();
        }
        if burn <= 0 {
            return self.t("no recent spending").to_string();
        }
        format!("{:.1} {}", cash as f64 / burn as f64, self.t("months"))
    }

    /// An amount as shown on screen, in the workspace currency.
    pub fn money(&self, cents: i64) -> String {
        money(cents, self.engine.ws.currency, self.locale)
    }

    /// A summary amount made from these crafts' records, or a word in its
    /// place when one of them cannot be read.
    pub fn figure(&self, crafts: &[&str], cents: i64) -> String {
        if self.summary.lacks(crafts) {
            self.t("Unreadable").to_string()
        } else {
            self.money(cents)
        }
    }

    /// An amount from BillCraft, which keeps EUR whatever the company uses.
    pub fn euros(&self, cents: i64) -> String {
        money(cents, CurrencyCode::Eur, self.locale)
    }

    /// Run a command through the shared dispatcher, refresh the summary and
    /// persist on success. Errors go to the status line.
    pub fn run_cmd(&mut self, cmd: Command) -> serde_json::Value {
        let res = dispatch(&mut self.engine, cmd);
        self.recompute();
        if let Some(err) = res["error"].as_str() {
            self.fail(format!("Error: {err}"));
        } else if res["ok"].as_bool() == Some(true) {
            if let Some(path) = self.db_path.clone() {
                self.save_error = match self.engine.save_db(&path) {
                    Ok(()) => None,
                    Err(smbcraft_core::error::SmbError::Stale(_)) => {
                        return self.load_other_programs_changes(&path);
                    }
                    Err(err) => Some(format!("Not saved to disk: {err}")),
                };
            }
        }
        res
    }

    /// Another program (the MCP server, the CLI, a second window) saved since
    /// this window loaded. Saving now would erase its work, so the last
    /// change here is dropped, the saved data is loaded and the user is told.
    fn load_other_programs_changes(&mut self, path: &std::path::Path) -> serde_json::Value {
        let message = match self.engine.reload_db(path) {
            Ok(()) => {
                self.save_error = None;
                "Another program changed the data. Your last change was not applied; the current data is loaded. Please repeat it.".to_string()
            }
            Err(err) => {
                let message = format!(
                    "Another program changed the data and it could not be loaded ({err}). Nothing is saved until SMBCraft is restarted."
                );
                self.save_error = Some(message.clone());
                message
            }
        };
        self.recompute();
        self.fail(message.clone());
        serde_json::json!({ "ok": false, "error": message })
    }

    /// Write a dated copy of the workspace next to its database. `None` when
    /// SMBCraft runs in memory only.
    pub fn backup_db(&self) -> Result<Option<PathBuf>, String> {
        let Some(path) = &self.db_path else {
            return Ok(None);
        };
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let copy = path.with_file_name(format!("smbcraft-backup-{stamp}.db"));
        smbcraft_core::db::save_to_db(&self.engine.ws, &copy)
            .map_err(|e| format!("{}: {e}", copy.display()))?;
        Ok(Some(copy))
    }

    /// Run a command and set `msg` as the status line if it succeeded.
    pub fn run_ok(&mut self, cmd: Command, msg: &str) -> bool {
        let res = self.run_cmd(cmd);
        let ok = res["ok"].as_bool() == Some(true);
        if ok {
            self.status(msg);
        }
        ok
    }

    pub fn status(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
        self.status_error = false;
    }

    /// Report a failure in the status line.
    pub fn fail(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
        self.status_error = true;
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
            Page::Backup => r.has(Permission::AdminReset),
        }
    }
}

/// An amount with digit grouping: `EUR 4,200.00`, in German `EUR 4.200,00`.
pub fn money(cents: i64, currency: CurrencyCode, locale: AppLocale) -> String {
    let plain = format_money(cents, currency);
    let Some((head, fraction)) = plain.rsplit_once('.') else {
        return plain;
    };
    let start = head
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| i + 1);
    let (prefix, digits) = head.split_at(start);
    let (group, decimal) = match locale {
        AppLocale::English => (',', '.'),
        AppLocale::Deutsch => ('.', ','),
    };
    let mut out = String::from(prefix);
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(group);
        }
        out.push(d);
    }
    out.push(decimal);
    out.push_str(fraction);
    out
}

/// Parse a user-typed amount into positive cents. Point and comma both work as
/// the decimal mark, and the other one (or either, before exactly three
/// digits) as the thousands mark: "1200.50", "49,95", "1.200", "1.200,50".
pub fn parse_eur_cents(raw: &str) -> Option<i64> {
    let text: String = raw
        .trim()
        .trim_start_matches("EUR")
        .trim_end_matches("EUR")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{20AC}')
        .collect();
    if !text
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
    {
        return None;
    }
    let last = text.rfind(['.', ',']);
    let (whole, fraction) = match last {
        None => (text.as_str(), ""),
        Some(at) => {
            let mark = text.as_bytes()[at];
            let (whole, rest) = (&text[..at], &text[at + 1..]);
            let marks = text.bytes().filter(|b| *b == mark).count();
            let mixed = whole.contains(['.', ',']) && marks == 1;
            let grouped = rest.len() == 3 && !mixed && !whole.is_empty() && whole != "0";
            if grouped {
                (text.as_str(), "")
            } else if marks == 1 {
                (whole, rest)
            } else {
                return None;
            }
        }
    };
    if fraction.len() > 2 {
        return None;
    }
    let mut groups = whole.split(['.', ',']);
    let mut digits = groups.next().unwrap_or("").to_string();
    for group in groups {
        if digits.is_empty() || group.len() != 3 {
            return None;
        }
        digits.push_str(group);
    }
    if whole.contains(['.', ',']) && whole.find(['.', ',']).is_some_and(|i| i > 3) {
        return None;
    }
    if digits.is_empty() && fraction.is_empty() {
        return None;
    }
    let units: i64 = if digits.is_empty() {
        0
    } else {
        digits.parse().ok()?
    };
    let part: i64 = format!("{fraction:0<2}").parse().ok()?;
    let cents = units.checked_mul(100)?.checked_add(part)?;
    (cents > 0).then_some(cents)
}

/// An hourly rate: like [`parse_eur_cents`], but empty or zero means "none"
/// (0). `None` is text that is not an amount.
pub fn parse_rate_cents(raw: &str) -> Option<i64> {
    let zero = raw.trim().chars().all(|c| matches!(c, '0' | '.' | ','));
    if zero {
        Some(0)
    } else {
        parse_eur_cents(raw)
    }
}

/// Cents as euros for charting.
pub fn euros(cents: i64) -> f64 {
    cents as f64 / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_amounts_keep_their_size_in_both_notations() {
        for (typed, cents) in [
            ("1.200", 120_000),
            ("1,200", 120_000),
            ("1.200,50", 120_050),
            ("1,200.50", 120_050),
            ("1.234.567", 123_456_700),
            ("EUR 1 200,5", 120_050),
            ("0,50", 50),
            (",5", 50),
            ("12.5", 1250),
        ] {
            assert_eq!(parse_eur_cents(typed), Some(cents), "{typed}");
        }
        for wrong in ["1.2.3", "12.34.567", "1.200.50", "1,2345", ".", "1e5", ""] {
            assert_eq!(parse_eur_cents(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn an_empty_rate_is_zero_but_a_typo_is_refused() {
        assert_eq!(parse_rate_cents(" "), Some(0));
        assert_eq!(parse_rate_cents("0,00"), Some(0));
        assert_eq!(parse_rate_cents("85"), Some(8500));
        assert_eq!(parse_rate_cents("8o"), None);
    }

    #[test]
    fn shown_amounts_are_grouped_and_read_back() {
        for locale in [AppLocale::English, AppLocale::Deutsch] {
            for cents in [5, 99_999, 120_050, 123_456_789] {
                let shown = money(cents, CurrencyCode::Eur, locale);
                assert_eq!(parse_eur_cents(&shown), Some(cents), "{shown}");
            }
        }
        assert!(money(-120_050, CurrencyCode::Eur, AppLocale::English).starts_with('-'));
    }

    #[test]
    fn a_failed_save_stays_visible_until_one_succeeds() {
        let dir = std::env::temp_dir().join(format!("smbcraft_ctx_{}", uuid::Uuid::new_v4()));
        let mut ctx = SmbContext::new(SmbEngine::new_with_demo());
        // A folder cannot be opened as a database file.
        assert!(std::fs::create_dir_all(dir.join("x.db")).is_ok());
        ctx.db_path = Some(dir.join("x.db"));
        assert!(ctx.run_ok(Command::Summary, "Saved."));
        assert!(ctx.save_error.is_some());
        ctx.db_path = Some(dir.join("ok.db"));
        ctx.run_ok(Command::Summary, "Saved.");
        assert_eq!(ctx.save_error, None);
        let copy = ctx.backup_db().ok().flatten();
        assert!(copy.is_some_and(|p| p.is_file()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
