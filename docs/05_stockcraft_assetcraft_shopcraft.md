# Assets, Warehouse Stock & Omnichannel POS (`AssetCraft` + `StockCraft` + `ShopCraft`)

Physical inventory, depreciation, barcode fulfillment, and omnichannel retail commerce connected through the `craft-biz` event bus.

![StockCraft Warehouse](screenshots/09_stockcraft.png)

## StockCraft (Catalog, Warehouse Lots, Pick Lists & Inventur)

- **Pages**: `Sales & Operations > AssetCraft + StockCraft` (`Catalog & Stock`)
- **Embedded Crate**: `stockcraft-app` (`%LOCALAPPDATA%\stockcraft\stockcraft.db`)
- **Capabilities**: Moving-average inventory valuation, goods receipt/issue/bin transfer/storno, lot & MHD expiry tracking, pick list fulfillment, **Inventur** stocktaking counts, Niederstwert write-downs, USB-HID barcode scanning, and `ShopCraft` bus inbox integration.
- **Live Integration**: Low-stock SKU alerts drive the sidebar badge, Live Craft Fleet Pulse, sidebar footer, AI Assistant grounding, and `Ctrl+K` SKU search.

## AssetCraft (Hardware, Software Licenses & AfA Depreciation)

- **Pages**: `Sales & Operations > AssetCraft + StockCraft` (`Asset Registry`, `AfA Depreciation`, `Licenses & Seats`, `Expiries`, `QR Labels`)
- **Embedded Crate**: `assetcraft-app` (`%LOCALAPPDATA%\assetcraft\assetcraft.db`)
- **Capabilities**: Hardware and equipment inventory, Austrian **AfA linear depreciation** schedules, software license seat assignment, certificate/warranty expiry radar, and QR/barcode label generation.

![AssetCraft Registry](screenshots/08_assetcraft.png)

## ShopCraft (Omnichannel POS & Storefront)

- **Embedded Crate**: `shopcraft-app`
- **Capabilities**: Retail POS (shifts, Z-Bon, 42-col ESC/POS receipts, hours, calendar, roster), Webshop, Amazon, Subscriptions, Digital Vault, Wholesale, Box Office, and Rental Fleet.
- **Craft-Biz Bus**: Paid orders and returns drain automatically into `BillCraft` (invoicing) and `StockCraft` (stock movements).
