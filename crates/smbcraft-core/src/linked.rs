//! Which embedded crafts SMBCraft reads its records from, and what happens
//! when it cannot read them.
//!
//! - A craft without a database has not been used yet: that is an empty list.
//! - A database that is there but cannot be read (damaged, locked, unknown
//!   layout) is an error. Commands that need it fail and name it; the summary
//!   and the attention list name it in place of its figures. It is never
//!   shown as zero records.
//! - BillCraft invoices and BuchCraft books only follow Austrian rules in EUR.
//!   A company elsewhere, or with another currency, keeps SMBCraft's own
//!   invoices and expenses: its currency, amounts as entered, no VAT split.

use crate::model::{CurrencyCode, Jurisdiction, UnreadableCraft};
use crate::{Command, CraftLinks, SmbEngine, SmbError};

/// The crafts whose records stand in for SMBCraft's own when linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkedCraft {
    Bill,
    Buch,
    Contract,
    Stock,
    Task,
}

impl LinkedCraft {
    pub const ALL: [Self; 5] = [
        Self::Bill,
        Self::Buch,
        Self::Contract,
        Self::Stock,
        Self::Task,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Bill => "BillCraft",
            Self::Buch => "BuchCraft",
            Self::Contract => "ContractCraft",
            Self::Stock => "StockCraft",
            Self::Task => "TaskCraft",
        }
    }
}

/// The crafts a command's answer depends on.
fn needed_by(cmd: &Command) -> &'static [LinkedCraft] {
    use LinkedCraft::{Bill, Buch, Contract, Stock, Task};
    match cmd {
        Command::Status
        | Command::Summary
        | Command::ExecutiveCockpit
        | Command::SaveSnapshot { .. }
        | Command::Insights { .. } => &LinkedCraft::ALL,
        Command::SearchAll { .. } => &[Bill, Buch, Contract, Task],
        Command::ListInvoices => &[Bill],
        Command::ListExpenses => &[Buch],
        Command::ListContracts
        | Command::LogTime { .. }
        | Command::ListTimeEntries { .. }
        | Command::TimeSummary { .. } => &[Contract],
        Command::ListProducts => &[Stock],
        Command::ListTasks => &[Task],
        Command::DeleteClient { .. } => &[Bill, Contract],
        Command::ExportCsv { entity } => match entity.trim().to_ascii_lowercase().as_str() {
            "invoices" => &[Bill],
            "expenses" => &[Buch],
            "contracts" => &[Contract],
            "tasks" => &[Task],
            "products" => &[Stock],
            _ => &[],
        },
        _ => &[],
    }
}

impl SmbEngine {
    /// The company's invoices and books follow Austrian rules in EUR, the
    /// only ones BillCraft and BuchCraft know.
    pub fn keeps_austrian_books(&self) -> bool {
        self.ws.jurisdiction == Jurisdiction::Austria && self.ws.currency == CurrencyCode::Eur
    }

    /// The links for invoices and expenses: only with Austrian books.
    pub(crate) fn book_links(&self) -> Option<&CraftLinks> {
        self.links.as_ref().filter(|_| self.keeps_austrian_books())
    }

    fn check(&self, craft: LinkedCraft) -> Result<(), SmbError> {
        match craft {
            LinkedCraft::Bill => self.read_invoices().map(drop),
            LinkedCraft::Buch => self.read_expenses().map(drop),
            LinkedCraft::Contract => self.read_contracts().map(drop),
            LinkedCraft::Stock => self.read_products().map(drop),
            LinkedCraft::Task => self.read_tasks().map(drop),
        }
    }

    /// Fail when `cmd` needs a craft that cannot be read.
    pub(crate) fn check_linked_data(&self, cmd: &Command) -> Result<(), SmbError> {
        if self.links.is_none() {
            return Ok(());
        }
        needed_by(cmd).iter().try_for_each(|c| self.check(*c))
    }

    /// The linked crafts whose database is there but cannot be read.
    pub fn unreadable_crafts(&self) -> Vec<UnreadableCraft> {
        if self.links.is_none() {
            return Vec::new();
        }
        LinkedCraft::ALL
            .iter()
            .filter_map(|c| {
                self.check(*c).err().map(|e| UnreadableCraft {
                    craft: c.name().into(),
                    reason: e.to_string(),
                })
            })
            .collect()
    }
}
