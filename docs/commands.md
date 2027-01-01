# Commands

Generated from the command registry in `crates/smbcraft-core/src/registry.rs`.
Do not edit by hand: run `cargo run -p smbcraft-mcp -- commands --markdown > docs/commands.md`.

Every id is the serde `command` tag, so `execute` takes the same JSON the CLI prints.

## `status`

Status

No parameters.

## `summary`

Summary

No parameters.

## `list_clients`

List clients

No parameters.

## `add_client`

Add client

Parameters: `id`, `name`, `company`, `email`, `notes`

## `delete_client`

Delete client (changes data)

Parameters: `id`

## `set_client_address`

Set client address

Parameters: `id`, `street`, `postcode`, `city`, `country`, `uid`

## `company_details`

Company details

No parameters.

## `set_company_details`

Set company details

Parameters: `name`, `street`, `postcode`, `city`, `country`, `uid`, `email`, `iban`, `legal_form`, `seat`, `register_number`, `register_court`, `small_business`

## `list_invoices`

List invoices

No parameters.

## `add_invoice`

Add invoice

Parameters: `id`, `client_id`, `title`, `amount_cents`, `due_date`, `tax`, `net`

## `send_invoice`

Send invoice

Parameters: `id`

## `mark_invoice_paid`

Mark invoice paid

Parameters: `id`

## `list_expenses`

List expenses

No parameters.

## `add_expense`

Add expense

Parameters: `id`, `vendor`, `category`, `amount_cents`, `date`, `deductible`, `notes`, `tax`, `vendor_country`

## `delete_expense`

Delete expense (changes data)

Parameters: `id`

## `list_contracts`

List contracts

No parameters.

## `add_contract`

Add contract

Parameters: `id`, `client_id`, `title`, `value_cents`, `renewal_date`

## `complete_contract`

Complete contract

Parameters: `id`

## `list_tasks`

List tasks

No parameters.

## `add_task`

Add task

Parameters: `id`, `title`, `project`, `priority`

## `toggle_task`

Toggle task

Parameters: `id`

## `list_accounts`

List accounts

No parameters.

## `add_account`

Add account

Parameters: `id`, `name`, `institution`, `balance_cents`

## `adjust_account_balance`

Adjust account balance

Parameters: `id`, `delta_cents`

## `list_assets`

List assets

No parameters.

## `add_asset`

Add asset

Parameters: `id`, `name`, `category`, `serial`, `value_cents`, `assigned_to`

## `delete_asset`

Delete asset (changes data)

Parameters: `id`

## `assign_asset`

Assign asset

Parameters: `id`, `assigned_to`

## `list_members`

List members

No parameters.

## `add_member`

Add member

Parameters: `id`, `name`, `role`, `hourly_rate_cents`

## `onboard_employee`

Onboard employee

Parameters: `name`, `role_title`, `department`, `email`, `hourly_rate_cents`, `rbac_role`, `assign_asset_id`

## `update_member`

Update member

Parameters: `id`, `role`, `department`, `email`, `hourly_rate_cents`, `cost_rate_cents`, `rbac_role`, `notes`

## `toggle_onboarding_step`

Toggle onboarding step

Parameters: `member_id`, `step_index`

## `toggle_member_active`

Toggle member active

Parameters: `id`

## `list_wiki_pages`

List wiki pages

No parameters.

## `add_wiki_page`

Add wiki page

Parameters: `id`, `title`, `category`, `body`

## `delete_wiki_page`

Delete wiki page (changes data)

Parameters: `id`

## `list_products`

List products

No parameters.

## `add_product`

Add product

Parameters: `id`, `sku`, `name`, `unit_price_cents`, `stock_qty`

## `adjust_stock`

Adjust stock

Parameters: `id`, `delta_qty`

## `executive_cockpit`

Executive cockpit

No parameters.

## `save_snapshot`

Save snapshot

Parameters: `note`

## `list_snapshots`

List snapshots

No parameters.

## `search_all`

Search all

Parameters: `query`

## `export_csv`

Export CSV

Parameters: `entity`

## `insights`

Insights

Parameters: `months`

## `assistant_context`

Assistant context

No parameters.

## `attention`

Needs attention

No parameters.

## `backup_status`

Backup status

No parameters.

## `record_reminder`

Record reminder

Parameters: `id`

## `list_workflows`

List workflows

No parameters.

## `get_workflow`

Get workflow

Parameters: `id`

## `save_workflow`

Save workflow

Parameters: `workflow`

## `delete_workflow`

Delete workflow (changes data)

Parameters: `id`

## `set_workflow_enabled`

Set workflow enabled

Parameters: `id`, `enabled`

## `workflow_templates`

Workflow templates

No parameters.

## `add_workflow_from_template`

Add workflow from template

Parameters: `template`

## `run_workflow`

Run workflow

Parameters: `id`, `dry_run`

## `approve_run`

Approve run

Parameters: `id`

## `reject_run`

Reject run (changes data)

Parameters: `id`

## `answer_run`

Answer run

Parameters: `id`, `answers`

## `list_runs`

List runs

Parameters: `workflow_id`

## `get_run`

Get run

Parameters: `id`

## `run_due_workflows`

Run due workflows

No parameters.

## `workflow_event`

Workflow event

Parameters: `event`, `payload`

## `log_time`

Log time

Parameters: `id`, `member_id`, `date`, `minutes`, `contract_id`, `client_id`, `project`, `note`, `billable`

## `delete_time_entry`

Delete time entry (changes data)

Parameters: `id`

## `list_time_entries`

List time entries

Parameters: `member_id`, `from`, `to`, `unbilled_only`

## `time_summary`

Time summary

Parameters: `from`, `to`

## `bill_time`

Bill time

Parameters: `client_id`, `until`

## `bus_status`

Bus status

Parameters: `root`

## `watch_bus`

Watch bus

Parameters: `root`, `dry_run`

## `request_task`

Request task

Parameters: `title`, `description`, `project`, `priority`, `due_date`, `assignee`

## `fleet_status`

Fleet status

Parameters: `db_dir`

## `fleet_search`

Fleet search

Parameters: `query`, `limit`, `db_dir`

## `founding_guide`

Founding guide

Parameters: `country`, `mode`

## `set_jurisdiction`

Set jurisdiction

Parameters: `country`, `currency`

## `bootstrap_company`

Bootstrap company

Parameters: `company_name`, `country`, `mode`, `form_id`, `currency`, `reset_demo`

## `list_shareholders`

List shareholders

No parameters.

## `add_shareholder`

Add shareholder

Parameters: `id`, `name`, `role`, `shares`, `vesting_months`, `cliff_months`, `start_date`, `paid_in_cents`, `eighty_three_b_filed`

## `remove_shareholder`

Remove shareholder (changes data)

Parameters: `id`

## `toggle_shareholder83b`

Toggle shareholder83b

Parameters: `id`

## `reset_demo_seed`

Reset demo seed (changes data)

No parameters.

## `undo`

Undo

No parameters.

## `redo`

Redo

No parameters.

