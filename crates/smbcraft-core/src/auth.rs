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
    Bookkeeper,
    Hr,
    TaxAdviser,
}

impl Role {
    pub fn all() -> &'static [Self] {
        &[
            Self::Ceo,
            Self::Finance,
            Self::Ops,
            Self::Stockroom,
            Self::Viewer,
            Self::Bookkeeper,
            Self::Hr,
            Self::TaxAdviser,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ceo => "CEO",
            Self::Finance => "Finance",
            Self::Ops => "Operations",
            Self::Stockroom => "Stockroom",
            Self::Viewer => "Viewer",
            Self::Bookkeeper => "Bookkeeper",
            Self::Hr => "HR",
            Self::TaxAdviser => "Tax adviser",
        }
    }

    pub fn from_str_strict(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ceo" | "admin" | "owner" => Some(Self::Ceo),
            "finance" | "cfo" | "accounting" => Some(Self::Finance),
            "ops" | "operations" => Some(Self::Ops),
            "stockroom" | "warehouse" | "inventory" => Some(Self::Stockroom),
            "viewer" | "readonly" => Some(Self::Viewer),
            "bookkeeper" => Some(Self::Bookkeeper),
            "hr" => Some(Self::Hr),
            "tax_adviser" | "tax adviser" => Some(Self::TaxAdviser),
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
            Self::Bookkeeper => matches!(
                perm,
                Permission::ViewDashboard
                    | Permission::ViewInvoices
                    | Permission::ViewExpenses
                    | Permission::EditExpenses
                    | Permission::ViewAccounts
                    | Permission::EditAccounts
                    | Permission::ViewContracts
                    | Permission::ViewClients
                    | Permission::ViewWiki
                    | Permission::ViewTime
            ),
            Self::Hr => matches!(
                perm,
                Permission::ViewTasks
                    | Permission::EditTasks
                    | Permission::ViewTeam
                    | Permission::EditTeam
                    | Permission::ViewWiki
                    | Permission::ViewTime
                    | Permission::EditTime
            ),
            Self::TaxAdviser => matches!(
                perm,
                Permission::ViewDashboard
                    | Permission::ViewInvoices
                    | Permission::ViewExpenses
                    | Permission::ViewAccounts
                    | Permission::ViewContracts
                    | Permission::ViewClients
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

#[cfg(test)]
mod tests {
    use super::{Permission as P, Role};

    #[test]
    fn each_new_role_sees_and_changes_exactly_the_table() {
        let table: [(&str, &[P]); 3] = [
            (
                "bookkeeper",
                &[
                    P::ViewDashboard,
                    P::ViewInvoices,
                    P::ViewExpenses,
                    P::EditExpenses,
                    P::ViewAccounts,
                    P::EditAccounts,
                    P::ViewContracts,
                    P::ViewClients,
                    P::ViewWiki,
                    P::ViewTime,
                ],
            ),
            (
                "hr",
                &[
                    P::ViewTasks,
                    P::EditTasks,
                    P::ViewTeam,
                    P::EditTeam,
                    P::ViewWiki,
                    P::ViewTime,
                    P::EditTime,
                ],
            ),
            (
                "tax_adviser",
                &[
                    P::ViewDashboard,
                    P::ViewInvoices,
                    P::ViewExpenses,
                    P::ViewAccounts,
                    P::ViewContracts,
                    P::ViewClients,
                ],
            ),
        ];
        for (name, want) in table {
            let role = Role::from_str_strict(name);
            assert!(role.is_some_and(|r| Role::all().contains(&r)), "{name}");
            let have: Vec<P> = P::ALL
                .into_iter()
                .filter(|p| role.is_some_and(|r| r.has(*p)))
                .collect();
            assert_eq!(have, want, "{name}");
        }
    }

    /// The name on the command line, in stored JSON and in the members table.
    #[test]
    fn every_role_is_found_again_under_each_of_its_names() {
        for role in Role::all() {
            let arg = crate::tools::role_arg(*role);
            assert_eq!(Role::from_str_strict(arg), Some(*role));
            assert_eq!(Role::from_str_strict(role.label()), Some(*role));
            assert_eq!(
                serde_json::to_value(role).ok(),
                Some(serde_json::Value::from(arg))
            );
        }
    }
}
