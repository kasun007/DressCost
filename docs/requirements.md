# DressCost — Business Requirements

## Purpose

Work out what it costs to make a dress (or any other garment) and what to sell it for. Costs are organised as workspaces → projects → items, so a season, a collection or an order can be priced as a whole.

## Users & roles

- DressCost is a desktop app (Tauri) shared by the people of one business on one computer. Everyone signs in with a **username and password**.
- **Super admin**: on the first launch DressCost asks for the super admin's username and password (at least 8 characters). The super admin can do everything, is the only one who can open **Users** and **Settings**, and can't be turned off or deleted.
- **Users**: the super admin adds users, sets or resets their passwords, turns accounts off (they can't sign in, nothing is deleted) or deletes them, and ticks what each user may do:
    - **Manage workspaces & projects**: add, rename, move and delete workspaces and projects
    - **Manage items**: add, edit and delete items
    - **Manage materials & prices**
    - **Record sales**: record, change and delete sales on items
    - **View reports**: Reports and Compare
    - **See selling prices & profit**: without it, margins, selling prices and profit are hidden everywhere, including exported files. If such a user edits an item, its margin stays as it was; a new item takes the margin of the latest item with the same name, or 0
    - **Export & send files**: PDF and Excel exports, sending and printing
- Without any permission a user can still view the dashboard, workspaces, projects, items and materials.
- Permission changes apply straight away, even to someone signed in. Everyone can change their own password (sidebar → their name). A forgotten password is reset by the super admin; the super admin's own password can't be recovered.
- Passwords are stored as Argon2 hashes. Signing in lasts until the user signs out or the app is closed.
- All data is kept on the owner's computer, in a SQLite file in the app's data folder (on macOS, `~/Library/Application Support/com.dresscost.desktop/dresscost.sqlite`). Nothing is sent over the network.

## Backups

- A **backup** is a copy of everything: workspaces, projects, items, materials, settings and user accounts, saved as one file with a readable name, e.g. **DressCost Backup 24 Nov 2026 at 11.23.dresscost**. Only the super admin can see and use it (Settings → Backup).
- **Only the latest backup is kept**: each new backup replaces the one before.
- It is saved in **Documents/DressCost Backups**, or a folder the super admin picks (e.g. a USB drive, or an iCloud or Google Drive folder that syncs). The folder choice isn't part of the backup, so restoring doesn't change it.
- **Automatic**: when DressCost opens and the backup is more than 20 hours old, it backs up. Nothing is backed up while DressCost is still empty, and if the folder can't be used (an unplugged drive) the app opens anyway.
- **Back up now** backs up straight away.
- **Before** restoring, loading demo data or deleting all data, the current data is backed up first. If that fails, nothing is changed.
- Settings shows the backup's name, date and time, size and what it holds (workspaces, items, materials, users), with **AirDrop** (opens the AirDrop window to pick a nearby Mac, iPhone or iPad), **Send…** (the Share menu: Mail, WhatsApp, Messages…), **Show in Finder** and **Restore…**.
- **Restore from a file…** restores any `.dresscost` file, e.g. one AirDropped from another Mac (it arrives in Downloads). The file is checked first; a file that isn't a backup, or one made by a newer version of DressCost, is refused. A backup from an older version is brought up to date.
- Restoring replaces all data with the backup, after a confirmation showing what it holds. The data from just before becomes the latest backup, so a restore can be undone. Everyone is signed out, and usernames and passwords become the ones in the backup.

## Syncing between Macs

- DressCost can keep two or more Macs **on the same Wi-Fi** the same, with no server and no internet: e.g. an Apple Silicon Mac and an Intel Mac. Only the super admin can set it up (Settings → Sync with other Macs).
- **Joining** is guided (Settings → Sync with other Macs → **Set up sync…**): first choose which Mac this is. On the Mac that has the data, **This Mac has my data** shows a 6-digit code (it works for 5 minutes, once, and stops after 5 wrong tries). On the other Mac, **This is the new Mac** lists the Macs on the Wi-Fi showing a code (with tips if none appears within a few seconds); pick one and enter its code. A wrong code can be retried straight away. The joining Mac is backed up first, then gets the other Mac's data (see What syncs). More Macs can join the same way (**Add another Mac**).
- **Syncing**: each Mac keeps its own full copy and works on its own. While DressCost is open on both Macs on the same Wi-Fi, a change on either one reaches the other within a few seconds (they check for changes every 2 seconds and sync every 20 seconds anyway), and the screen on the other Mac refreshes with a note "Updated from …". A Mac that was closed or away catches up when it is back.
- **What syncs** is chosen per Mac, in three parts: **Costings** (workspaces, projects, items with their materials, other costs and sales, and materials with their prices; they go together, as items need their materials), **Users & passwords** (accounts and permissions) and **Settings** (the currency). All three are ticked by default. Two Macs sync only what both have ticked; the rest stays separate on each. Ticking users later adds the other Mac's users to this one's. Backups, the backup folder and who is signed in always stay per Mac.
- When joining, the joining Mac picks what to sync, and **only those parts are replaced** with the other Mac's (e.g. it can keep its own users). Everyone is signed out only if users are replaced.
- **When both Macs change the same thing** before they sync, the later change wins, per record (an item with its materials and costs counts as one record). Deleting wins over earlier changes; deleting a workspace or project also removes what the other Mac added inside it. A material deleted on one Mac but still used by an item on the other is kept.
- **Same name on both Macs**: two materials added with the same name on different Macs are both kept; one becomes "Linen (2)". Usernames the same way ("kasun-2").
- Loading demo data, deleting all data or restoring a backup on one Mac reaches the others too (a restored backup wins over what they have; anything only they have is kept).
- **Stop syncing on this Mac** leaves its data as it is.
- **Security**: the Macs find each other with Bonjour and only talk on the local network. The code is exchanged with SPAKE2, so it can't be read or guessed from the network; after that the Macs share a random key and every message is encrypted (ChaCha20-Poly1305). A Mac without the key can't read or send changes. macOS asks once whether DressCost may find devices on the local network: click Allow.

## Core concepts

- **Workspace**: the top level, e.g. "2026 Fashion" or "Bespoke orders". A workspace holds any number of projects.
- **Project**: a group of items inside a workspace, e.g. "Summer collection" or "Perera wedding party". A project can be moved to another workspace.
- **Item**: something made within a project. It has a type (dress, top, skirt, trousers, accessory or other), a list of materials with the quantity of each, a list of other costs, a profit margin, and **how many pieces to make in each size: Small, Medium, Large and XL** (at least one piece in total).
- **How an item is priced**: by a **profit margin** (% on top of cost; the selling price follows the cost), or at a **fixed selling price** for one piece (e.g. Rs 4,000; the profit and the margin are worked out from it, and change when costs change). Users without See selling prices & profit can't change either; editing keeps the item's pricing.
- **How amounts are entered** (per item): material quantities and cost amounts are either **for one piece** (the default, e.g. 0.78 yards, Stitching 700) or **for all pieces** together, as in a budget sheet (e.g. 35 yards, Stitching 31,500). With "for all pieces" the item's totals are exactly the amounts entered, so they match the sheet, and one piece costs those totals ÷ the pieces.
- **Material**: anything bought to make an item, such as a fabric, lining, zip or button. It has a name, a unit (metre, yard, piece, roll or kg) and a price per unit.
- **Cost line**: a non-material cost on an item. It has a costing type and an amount (e.g. Labour 1,500, Hand embroidery 800). The costing type is picked from existing types or typed in as a new one.

## Sales

- **Recording a sale**: on a project page, opening an item shows its **Sales**. **Record sale** asks for the day the pieces were sold (today by default, never in the future), how many pieces were sold (at least one) and an optional note (e.g. "Shop 47, Galle Fort"). A sale can be changed or deleted later. The time it was recorded is kept too.
- **Total or by size**: the pieces are entered as **one total** by default (a number with − and + buttons; no sizes needed). **By size** splits them into Small, Medium, Large and XL instead. Pieces sold as a total have **no size**: they count in sold and left in total, show as "No size given" in an item's sizes, in Sold by size and in the exports, and aren't taken off any one size (so the sizes' "left" only counts sales with sizes).
- While a sale is typed in, the form shows the **total sold in this sale** in pieces and (with See selling prices & profit) in money at the item's selling price ("3 pieces · LKR 12,000.00 (3 × LKR 4,000.00)"); by size, each size shows what will be **left after it** ("12 of 15 left", or "2 more than made"), with **Left now − This sale = Left after** in total; changing a sale counts its old pieces back first.
- **Without opening anything**: each project card on a workspace page shows **Sold "30 of 87"** with the share sold, what is left and a bar; each item row on a project page shows **Sold "12 of 45"** with a bar and what is left.
- An item's Sales shows **Made**, **Sold** (with % of made), **Left** and **Sold for** (sold pieces × selling price) as big figures with a progress bar, then sold and left per size, then its sales newest first, each with its value and the pieces left after it. Selling more than was made is allowed (the count shows in amber), as pieces can be remade.
- Sales belong to their item: deleting an item deletes its sales. Sales sync between Macs with the costings.
- **Reports → Sales** shows sales **week by week** (weeks run Monday to Sunday), following the workspace and project filters; the date range applies to the **day sold** (not the day an item was saved), and "This month" etc. work the same way:
    - **At a glance**: pieces sold (number of sales and items), the average a week, the best week, the best seller and (with See selling prices & profit) the sales value at each item's selling price
    - **Pieces sold each week**: a column per week from the first to the last week with sales (or the chosen dates, up to this week; at most 104 weeks); weeks without sales show as gaps, so the pattern is visible. A picker shows one item's weeks instead of all items'. Clicking a week limits the report to that week
    - **Sales by item**: each item's weekly pattern as a strip of small bars, pieces sold, the average a week, made, left (counting every sale ever), sold % of made, the last day sold and the sales value; best sellers first, unsold items last
    - **Sold by size**: pieces sold per size and their share
    - **Week by week**: latest week first, with pieces, the change from the week before and the sales value; the last 12 weeks, or all
- When no items were saved in the chosen dates but there are sales, the report shows only the Sales tab.

## Business rules

- **Every size costs the same per piece.** An item's costing (materials, other costs, selling price, profit) is per piece; **all pieces** = per piece × total pieces across sizes. For an item entered **for all pieces**, it is the other way round: all pieces = the amounts entered, and per piece = all pieces ÷ total pieces, rounded once (115,359 ÷ 42 = 2,746.64, as a spreadsheet does); other costs per piece are then the total less materials, so the parts add up.
- **Material cost** = sum of (quantity × material unit price) across the item's materials.
- **Other costs** = sum of the item's cost line amounts.
- **Total cost** = material cost + other costs.
- **Selling price** = total cost × (1 + profit margin % / 100), or the fixed selling price (all pieces = fixed price × pieces). With a fixed price, **margin** = (selling price ÷ total cost − 1) × 100.
- **Profit** = selling price − total cost.
- All money is rounded to 2 decimal places.
- Costs always use a material's current unit price, so changing a price updates every item that uses that material.
- A material that is used by an item cannot be deleted. Remove it from those items first.
- Deleting a workspace deletes its projects and their items. Deleting a project deletes its items. **Settings → Delete all data** deletes every workspace, project, item and material (after a safety backup).
- **What each level shows**: a workspace shows only its number of projects and items (no money). A project shows its **total cost** (the sum of every item's total cost for all its pieces). Only an **item** shows **total cost, selling price and profit**, per piece and for all its pieces (the Reports → Profit tab is the exception, adding up expected profit at every level). Workspace totals, reports and Compare count every piece; material usage multiplies each material by the number of pieces. The dashboard shows total cost, cost by year and the most recently updated projects.
- An item lists each material at most once.
- An item lists each costing type at most once (ignoring upper/lower case).
- The costing types offered are Labour and Overhead plus every type used before. A new type typed on an item is offered from then on. There is no separate page for managing types.
- A new item starts with empty Labour and Overhead lines, which can be filled in or removed.
- **Reusing saved items**: when adding an item, the owner can start from any item saved before (one per name, ignoring case, using its most recently costed version). This copies its name, type, materials, other costs and margin into the form; it is dated when saved. The new item is an independent copy.
- An item is **dated by when it was saved**. Cost by year and the date filters use that date; editing an item later doesn't change it.
- On a project page, opening an item shows all its costing details: each material line, each other cost, and how they add up to the selling price.
- **Costing categories** in reports are "Materials" (all of an item's material cost) plus each costing type, such as Labour.
- **Reports** look at one level at a time: all workspaces (split by workspace), one workspace (split by its projects), or one project (split by its items). A path ("All workspaces › 2026 Fashion › Summer collection") shows the focus, and each step goes back up. The report has six tabs:
    - **Overview**:
        - **At a glance**: items costed (and in how many projects), the biggest costing type, and the most costly workspace or project at this level
        - **Where the money goes**: workspaces and projects with costs rolled up, each one's share and what its cost is made of (each costing type's share, largest first). Each share is **of the group it is in**: an item's of its project (a project's items add up to 100%), a project's of its workspace, and a top-level row's of everything shown; each says so ("18% of project"). Workspaces expand to projects and projects to items, and clicking a name focuses the report on it
        - **What the money is spent on**: each costing type's total and share, and the costing types of each workspace or project side by side
    - **Profit**: total cost, selling value, expected profit and average margin; profit and margin for each row at this level; the five least profitable items (lowest margin); and the **margin spread**: how many items are priced under 15%, at 15–30% and over 30%. Margin here is profit as a share of cost, the same as the margin entered on items. Profit always counts every costing type, so it ignores the costing type filter
    - **Materials**:
        - **What if a material's price changes?** Pick one material (or all) and a price change in %. It shows the extra cost, the profit lost if selling prices stay the same, the rise in selling prices if margins stay the same, and each affected project
        - **Materials used**, with each material's share of the material spend
        - **Materials or labour?** How much of each row's and each item's cost is materials
        - **Materials not in use**: materials no item uses (ignoring the filters)
    - **Over time**: **cost by month** (stacked by costing type, every month between the first and last item), **average cost per piece** by month, **cost by quarter** (by costing type) and **cost by year** (items, pieces, total cost, cost per piece and the change from the previous year, with an all-years total)
    - **Production**: **pieces by size** (overall, per row and per item type), **cost per piece by item type** (average, lowest and highest, with the items) and the **biggest items**, the top 10 by total cost or by pieces
    - **Sales**: pieces sold week by week (see Sales)
- **Report filters**: workspace, project (listed within the chosen workspace), costing type and date range (from/to, inclusive). They can be combined and are kept in the URL.
- **Date presets**: This month, Last month, This quarter, Last quarter, This year, Last year and Last 12 months fill in the date range.
- **Clicking to filter**: clicking a costing type shows only its costs; a bar in "Costing types side by side" or a row name focuses on that workspace or project; a month column, a quarter, a year or a sales week limits the dates to it.
- **Compare** (Reports → Compare): compare two **workspaces**, two **projects** or two **items**. Each side shows its total cost (plus item count and average cost per item for workspaces and projects); which costs more and by how much; and a chart and table by costing type with the difference (second minus first). The first two of the chosen kind are compared by default.
- **Demo data**: **Settings → Load demo data** loads 13 materials and 3 workspaces (2025 Fashion, 2026 Fashion and Bespoke orders) holding 7 projects and 27 items, saved about two weeks apart over the past year, each with sales every few days from a week after it was saved until about three quarters of its pieces are sold. It replaces all existing data, after a confirmation. Development builds (`npm run desktop:dev`) load it automatically when the database is empty; release builds start empty.
- **Currency**: one currency for all money, set in Settings as a 3-letter code (default LKR).

## Exporting a project

- On a project page, **Stock & sales** exports what is made, sold and left as a **PDF** (the totals, then each item with made, sold, left and sold %, what is left of each size, and every sale with its date, sizes, note and value) or an **Excel** file (a Stock sheet with each item's made, sold and left in total and per size, and a Sales sheet with every sale). Sales values only appear with See selling prices & profit. **Costing** exports the costing (below).

- On the Reports page, **Export** turns the report, with its current focus and filters, into a **PDF** (every section, one after another) or an **Excel** file (a sheet per section: Summary, Where the money goes, Costing types, Profit, Item margins, Years, Quarters, Months, Item types, Sizes, Biggest items, Materials, Sales by week, Sales by item).
- **Print…** saves the PDF and opens it in Preview, where it can be printed with ⌘P.
- On a project page, **Costing** exports the project's full costing as a **PDF** or an **Excel** file. The PDF starts with the project's totals and **Items at a glance** (each item's pieces, cost, selling price and profit each, and total cost), then gives **each item its own page laid out like its panel in the app**: what it is (type, saved date, pieces per size), the selling price, cost and profit each (and how it is priced), then **Materials** (blue; each with quantity × price and its cost, and the total), **Other costs** (orange, with the total), **Cost summary** (violet; one piece and all pieces side by side) and **Sales** (green; made, sold, left, sold for, and per size). Amounts say whether they are per piece or for all pieces, as entered.
- The Excel file has three sheets (Items, Materials, Other costs). Amounts are numbers in the app's currency, so they can be summed and sorted.
- **Send…** opens the macOS Share menu, where the owner can send the file with WhatsApp, Mail, AirDrop, Messages and so on. **Save to Downloads** saves it and shows it in Finder. Either way a copy is kept in `Downloads/DressCost/`; exporting again replaces it.

## Out of scope (for now)

- Customers, orders and payments
- Syncing over the internet (Macs sync on the same Wi-Fi only), or limiting users to certain workspaces
- Live share links (send an exported file instead)
- Price history or snapshots of past material prices
- Stock or inventory tracking beyond made, sold and left (no restocking, damages or shops' stock)
- Multiple currencies (one currency, set in Settings)
