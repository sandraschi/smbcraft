//! The bundled crafts. Each craft owns its form and selection state and draws
//! its subpages through [`SubApp::render`], given only the shared
//! [`SmbContext`]. That boundary is what lets a craft move into its own
//! `<craft>-ui` crate later without touching the shell.

mod assets;
mod assistant;
pub mod backup;
mod bill;
mod buch;
mod deal;
mod desk;
pub mod flows;
mod form;
mod gain;
mod helm;
mod hire;
mod money;
pub mod overview;
mod setup;
mod shop;
mod spend;
mod task;
mod team;
mod time;
mod wiki;

#[cfg(test)]
pub use assistant::{ChatEntry, EntryKind};

use crate::context::{AppLocale, Page, SmbContext};
use eframe::egui::{RichText, Ui};

/// One selectable entry under a craft: a page and a section inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubPage {
    pub page: Page,
    pub sub: usize,
    /// English label; translated through the catalogs.
    pub en: &'static str,
}

impl SubPage {
    pub fn label(&self, locale: AppLocale) -> &'static str {
        locale.t(self.en)
    }
}

pub const fn sp(page: Page, sub: usize, en: &'static str) -> SubPage {
    SubPage { page, sub, en }
}

/// On the BillCraft and BuchCraft pages of a company without Austrian books:
/// what is entered there is not part of its figures.
fn austrian_books_notice(ui: &mut Ui, ctx: &SmbContext) {
    if !ctx.engine.keeps_austrian_books() {
        let text = ctx.t("This page works in EUR with Austrian VAT only. What you enter here is not part of your company's figures.");
        ui.label(RichText::new(text).color(ctx.pal.warn).strong());
    }
}

pub trait SubApp {
    /// Stable identifier (also the collapsing-header id).
    fn id(&self) -> &'static str;
    /// Two-letter mark for the compact rail layout.
    fn monogram(&self) -> &'static str;
    fn title(&self, locale: AppLocale) -> &'static str;
    fn subpages(&self) -> &'static [SubPage];
    /// Draw `page`/`sub`. Only called for pairs listed in `subpages`.
    fn render(&mut self, ui: &mut Ui, page: Page, sub: usize, ctx: &mut SmbContext);
    /// Buttons at the right end of the page header, laid out from the right.
    fn header_actions(&mut self, _ui: &mut Ui, _page: Page, _sub: usize, _ctx: &mut SmbContext) {}
    /// Items waiting for the active role (shown next to the craft's name).
    fn badge(&self, _ctx: &SmbContext) -> usize {
        0
    }
}

/// Every bundled craft, with typed access for the shell and tests.
#[derive(Default)]
pub struct Crafts {
    pub helm: helm::HelmCraft,
    pub setup: setup::SetupCraft,
    pub bill: bill::BillCraft,
    pub buch: buch::BuchCraft,
    pub spend: spend::SpendCraft,
    pub money: money::MoneyCraft,
    pub team: team::TeamCraft,
    pub hire: hire::HireCraft,
    pub gain: gain::GainCraft,
    pub deal: deal::DealCraft,
    pub assets: assets::AssetCraft,
    pub shop: shop::ShopCraft,
    pub task: task::TaskCraft,
    pub desk: desk::DeskCraft,
    pub time: time::TimeCraft,
    pub wiki: wiki::WikiCraft,
    pub form: form::FormCraft,
    pub flows: flows::FlowCraft,
    pub assistant: assistant::AssistantCraft,
}

impl Crafts {
    /// Sidebar order (grouped contiguously by domain).
    pub fn list(&self) -> [&dyn SubApp; 19] {
        [
            // EXECUTIVE
            &self.helm,
            &self.setup,
            // FINANCE & BILLING
            &self.bill,
            &self.buch,
            &self.spend,
            &self.money,
            // SALES & OPERATIONS
            &self.deal,
            &self.gain,
            &self.assets,
            &self.shop,
            &self.task,
            &self.desk,
            // PEOPLE & KNOWLEDGE
            &self.team,
            &self.hire,
            &self.time,
            &self.wiki,
            &self.form,
            // AUTOMATION & AI
            &self.flows,
            &self.assistant,
        ]
    }

    /// The craft that owns a page.
    pub fn owner_mut(&mut self, page: Page) -> &mut dyn SubApp {
        match page {
            Page::Dashboard | Page::Cockpit => &mut self.helm,
            Page::Founding | Page::Backup => &mut self.setup,
            Page::Invoices => &mut self.bill,
            Page::Bookkeeping => &mut self.buch,
            Page::Expenses => &mut self.spend,
            Page::Accounts => &mut self.money,
            Page::Team => &mut self.team,
            Page::Hiring => &mut self.hire,
            Page::Deals => &mut self.deal,
            Page::Clients | Page::Contracts => &mut self.gain,
            Page::Assets | Page::Catalog => &mut self.assets,
            Page::Shop => &mut self.shop,
            Page::Tasks => &mut self.task,
            Page::Helpdesk => &mut self.desk,
            Page::Timesheet => &mut self.time,
            Page::Wiki => &mut self.wiki,
            Page::Forms => &mut self.form,
            Page::Workflows => &mut self.flows,
            Page::Chat | Page::Help => &mut self.assistant,
        }
    }

    /// Index of the owning craft in [`Crafts::list`], for its accent colour.
    pub fn owner_index(&self, page: Page) -> usize {
        self.list()
            .iter()
            .position(|c| c.subpages().iter().any(|s| s.page == page))
            .unwrap_or(0)
    }

    /// Craft title and subpage label for the header.
    pub fn titles(
        &self,
        page: Page,
        sub: usize,
        locale: AppLocale,
    ) -> (&'static str, &'static str) {
        for c in self.list() {
            if let Some(s) = c.subpages().iter().find(|s| s.page == page && s.sub == sub) {
                return (c.title(locale), s.label(locale));
            }
        }
        ("SMBCraft", "")
    }

    /// All subpages in sidebar order.
    pub fn flat(&self) -> Vec<SubPage> {
        self.list()
            .iter()
            .flat_map(|c| c.subpages().iter().copied())
            .collect()
    }
}
