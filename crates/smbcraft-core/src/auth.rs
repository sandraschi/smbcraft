use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    Ceo,
    Finance,
    Ops,
    Stockroom,
    Viewer,
}

impl Role {
    pub fn all() -> &'static [Self] {
        &[
            Self::Ceo,
            Self::Finance,
            Self::Ops,
            Self::Stockroom,
            Self::Viewer,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ceo => "CEO",
            Self::Finance => "Finance",
            Self::Ops => "Operations",
            Self::Stockroom => "Stockroom",
            Self::Viewer => "Viewer",
        }
    }

    pub fn from_str_strict(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ceo" | "admin" | "owner" => Some(Self::Ceo),
            "finance" | "cfo" | "accounting" => Some(Self::Finance),
            "ops" | "operations" => Some(Self::Ops),
            "stockroom" | "warehouse" | "inventory" => Some(Self::Stockroom),
            "viewer" | "readonly" => Some(Self::Viewer),
            _ => None,
        }
    }

    pub fn has(self, perm: Permission) -> bool {
        match self {
            Self::Ceo => true,
            Self::Finance => matches!(
                perm,
                Permission::ViewDashboard
                    | Permission::ViewInvoices
                    | Permission::EditInvoices
                    | Permission::ViewExpenses
                    | Permission::EditExpenses
                    | Permission::ViewAccounts
                    | Permission::EditAccounts
                    | Permission::ViewContracts
                    | Permission::ViewClients
                    | Permission::ViewWiki
                    | Permission::ViewWorkflows
                    | Permission::EditWorkflows
                    | Permission::ViewTime
            ),
            Self::Ops => matches!(
                perm,
                Permission::ViewContracts
                    | Permission::EditContracts
                    | Permission::ViewClients
                    | Permission::EditClients
                    | Permission::ViewTasks
                    | Permission::EditTasks
                    | Permission::ViewAssets
                    | Permission::EditAssets
                    | Permission::ViewCatalog
                    | Permission::EditCatalog
                    | Permission::ViewWiki
                    | Permission::EditWiki
                    | Permission::ViewWorkflows
                    | Permission::EditWorkflows
                    | Permission::ViewTime
                    | Permission::EditTime
            ),
            Self::Stockroom => matches!(
                perm,
                Permission::ViewCatalog
                    | Permission::EditCatalog
                    | Permission::ViewAssets
                    | Permission::EditAssets
                    | Permission::ViewTasks
                    | Permission::EditTasks
                    | Permission::ViewWiki
                    | Permission::ViewWorkflows
                    | Permission::EditWorkflows
                    | Permission::ViewTime
                    | Permission::EditTime
            ),
            Self::Viewer => matches!(
                perm,
                Permission::ViewTasks
                    | Permission::ViewAssets
                    | Permission::ViewCatalog
                    | Permission::ViewWiki
                    | Permission::ViewWorkflows
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Permission {
    ViewDashboard,
    ViewCockpit,
    ManageSnapshots,
    ViewInvoices,
    EditInvoices,
    ViewExpenses,
    EditExpenses,
    ViewAccounts,
    EditAccounts,
    ViewContracts,
    EditContracts,
    ViewClients,
    EditClients,
    ViewTasks,
    EditTasks,
    ViewTeam,
    EditTeam,
    ViewAssets,
    EditAssets,
    ViewWiki,
    EditWiki,
    ViewCatalog,
    EditCatalog,
    ViewWorkflows,
    EditWorkflows,
    ViewTime,
    EditTime,
    AdminReset,
}

impl Permission {
    pub const ALL: [Permission; 28] = [
        Permission::ViewDashboard,
        Permission::ViewCockpit,
        Permission::ManageSnapshots,
        Permission::ViewInvoices,
        Permission::EditInvoices,
        Permission::ViewExpenses,
        Permission::EditExpenses,
        Permission::ViewAccounts,
        Permission::EditAccounts,
        Permission::ViewContracts,
        Permission::EditContracts,
        Permission::ViewClients,
        Permission::EditClients,
        Permission::ViewTasks,
        Permission::EditTasks,
        Permission::ViewTeam,
        Permission::EditTeam,
        Permission::ViewAssets,
        Permission::EditAssets,
        Permission::ViewWiki,
        Permission::EditWiki,
        Permission::ViewCatalog,
        Permission::EditCatalog,
        Permission::ViewWorkflows,
        Permission::EditWorkflows,
        Permission::ViewTime,
        Permission::EditTime,
        Permission::AdminReset,
    ];
}
