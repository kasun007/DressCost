# DressCost — Frontend Design

## Look & feel

**Restrained glassmorphism & soft surfaces.** Premium, calm and functional: solid soft cards for content, glass only for floating chrome. All tokens live in `src/app.css` (`:root` and `.dark`).

- **Palette ("plum, petal and sand"):** deep plum `#4B2142` (primary actions, the hero, focus rings, active indicators), petal pink `#D8A3B4` and sand `#D9CBB8` (decorative accents), warm paper background `#FAF7F3`, white raised surfaces, sunken surface `#F1EBE4`, ink text `#241A22` / muted `#675B63`, hairlines `#E5DDD3` and control borders `#8A7F78` (3:1). Status: success `#1B665C` (soft `#DCECE8`), warning `#7A4F0C` (`#F7E8CB`), danger `#A3301A` (`#FAE2DB`); every status and text shade passes WCAG AA on its surface. The scrim is ink at 48%.
- **Tokens:** shadcn names map onto the palette in `src/app.css` (`background` = surface, `card` = surface-raised, `muted`/`secondary` = surface-sunken, `accent`/`brand-soft` = brand-tint, `border` = line, `input` = border, `ring` = focus, `positive` = success); `brand-foreground` is the text on a `brand` fill. `navy` is the hero surface (plum in both themes, white text).
- **Dark theme:** plum-charcoal surfaces (`#1A1518` background, `#262024` cards, `#120E11` sunken), pink brand `#E3ADC7` with dark plum text on it, light status shades (success `#7FCBBD`, warning `#E8C077`, danger `#F49C86` for text; destructive buttons keep the deep fill so their white text stays readable).
- **Type:** Hanken Grotesk (variable, via `@fontsource-variable/hanken-grotesk`) for everything, with tabular figures for money; **Tenor Sans** (`font-title`, one weight, never bold) for page titles and the dashboard and sign-in headings. Icons: Lucide outline.
- **Radii:** buttons and inputs 10px, cards 16px, dialogs 20px, mobile bottom sheets 24px (top corners).
- **Depth:** `shadow-soft` on cards, `shadow-lift` on hover and floating panels; minimal and diffuse.
- **Glass (`glass`, `glass-strong`):** only the sticky top bar, the mobile tab bar, dropdowns/selects/popovers and the dialog overlay blur. Tables, figures, forms and dialogs stay solid.
- **Motion:** 150–250ms transitions (hover lift on linked cards, pressed tabs); everything is disabled under `prefers-reduced-motion`.
- All money uses `useMoney()` in the currency set in Settings, right-aligned in tables.

## Shell & responsive behaviour

- **Window:** opens centred at 1360×880 (minimum 900×600). On a smaller screen (e.g. a 13" MacBook Air) it shrinks to 96% of the space left by the menu bar and Dock, so it always fits. A solid white collapsible sidebar (brand-tint + plum indicator for the active page, Settings at its foot) and a sticky glass top bar with breadcrumbs. Content is centred up to 7xl.
- **Narrow windows** (below `md`): the sidebar gives way to a floating glass bottom tab bar (Dashboard, Workspaces, Materials, Reports, More); "More" opens the full menu. Dialogs become bottom sheets. Bento grids stack.
- A thin plum bar at the top shows while a page's data loads.
- **Dashboard:** bento grid: plum hero with the total cost, four metric tiles (workspaces, projects, items, pieces), cost by year, costing-type shares and recent projects.

## Charts

- Recharts via the shadcn `chart` component.
- Colours come from 8 validated categorical slots (`--chart-1` to `--chart-8`), with separate light and dark versions. `lib/chart-series.ts` assigns them in the fixed order of the full project or costing-type list, so a colour always follows the same entity when filters change. Past 8 names, the tail folds into a grey "Other".
- Costs over time use stacked monthly columns; projects are compared with horizontal stacked bars. Segments have a 2px card-coloured gap. Average cost per piece is a single-series line (no legend; months without items leave a gap). Pieces sold per week are single-colour columns (weeks without sales stay as gaps); each item's weeks also show as a strip of small bars in the Sales by item table.
- Charts that filter the report on click (monthly columns, costing-type bars) show a pointer cursor and say so in their description.
- Every chart has a legend and a money tooltip. `category-totals` and the breakdown tables act as the table view, which matters because three light-mode slots are below 3:1 contrast.

## Startup

- The first launch shows **Welcome to DressCost**, which creates the super admin; after that the app opens on **Sign in**. Both are a centred card with the DressCost mark on a soft gradient.
- After signing in the app opens on the dashboard. The signed-in user's name and role sit at the foot of the sidebar, with Change password and Sign out.
- Navigation, buttons and tabs a user may not use are hidden (e.g. no Reports without View reports, no Profit tab without See selling prices & profit); the backend refuses them too.

## Navigation

The sidebar and the bottom tab bar share one list, `mainNavItems` in `src/lib/navigation.ts`: Dashboard, Workspaces, Materials, Reports. `settingsNavItems` (Users and Settings, super admin only) sits at the foot of the sidebar, above the signed-in user. Items can require a permission (`requires`), and `useNavItems` filters them.

## Pages & layouts

| Page                         | Purpose                                                                                                                                                        |
| ---------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `dashboard`                  | Total cost, cost by year, and the 5 most recently updated projects                                                                                             |
| `workspaces/index`           | Workspace cards with project and item counts (no money). New workspace in a dialog. Cards grow to fit their content (the full name and description wrap; value tiles wrap onto a new row when a value is long). Each card has an accent colour (top stripe and initial badge, chart slots in list order) and each value a coloured icon chip for its kind: projects violet (`--chart-7`), items green (`--chart-3`), cost orange (`--chart-2`); the values stay in text colours. A pencil in each card's corner renames the workspace (with Manage workspaces & projects) |
| `workspaces/show`            | The workspace's project cards (items and total cost), coloured the same way; a pencil on each renames or moves the project. Edit (rename) and Delete for the workspace at the top. New project in a dialog |
| `projects/show`              | Total cost tile and an accordion of items showing cost, profit and selling price; each item is its own card with an accent colour (side stripe, initial badge, a soft tint when open; chart slots in list order). Opening one shows its full breakdown as a stack of collapsible, colour-coded sections (Materials, Other costs, Cost summary, Sales; click a header to open or close it). Each header shows its key figure even when closed (materials total, other costs total, selling price or cost each, sold and left); only the Cost summary starts open. Materials and Other costs are wrapping lists — name and amount on one line, quantity × price beneath, a total row (`panel-section`, colours in `lib/tones.ts`): Materials blue, Other costs orange, Cost summary violet (`cost-summary-panel`: the selling price each on top with the profit in a sentence, a bar of what the price is made of — materials, other costs, profit — then One piece and All pieces as two blocks, side by side when the panel is wide enough (container query) and stacked otherwise, so amounts never get cut off), Sales green (Made / Sold / Left / Sold for as big figures with a progress bar, sold and left per size as small tiles, each sale with its value and change/delete, Record sale in a dialog whose "Total sold in this sale" shows pieces and money). Two export menus at the top: Stock & sales and Costing |
| `items/create`, `items/edit` | Full-page item form with a live cost estimate. Adding an item can start from a saved item. "Price by" toggles Profit margin % / Fixed selling price (with the margin it gives shown under the price). "How are the amounts entered?" toggles For one piece / For all N pieces; the Materials and Other costs headers, field hints and the estimate follow it. The item page labels Materials and Other costs "per piece" or "for all N pieces" accordingly |
| `materials/index`            | Materials table. Add and edit in a dialog                                                                                                                      |
| `reports/index`              | Filters (with date presets) and focus path, then tabs (Overview's **Where the money goes** is a stack of cards, not a table: each workspace — or project when focused deeper — in its own accent colour with an initial badge, its project and item counts, a "made of" bar split by costing type with labelled shares, and on the right its cost, its share in large type and a thick bar; projects nest inside as smaller cards with a folder icon, items as lines with a shirt icon; Expand all / Collapse all; a total bar at the foot): Overview, Profit, Materials (price-change what-if), Over time (monthly chart, cost per piece), Production, Sales (weekly columns with an item picker, items with a weekly bar strip, sizes, week by week). Export menu (PDF, Excel, Print) |
| `users`                      | Super admin only: users with their role, permissions and last sign-in. Add and edit in a dialog with a permission checklist                                       |
| `settings`                   | Currency, appearance (light/dark/system), sync with other Macs (before: three numbered steps and **Set up sync…**, a guided dialog with a step indicator — Which Mac → Code → Done: two big choices, *This Mac has my data* (a large 6-digit code, a live checklist, instructions for the other Mac, a new code when it expires, a success screen when a Mac joins) or *This is the new Mac* (Macs found on the Wi-Fi to click, troubleshooting tips after 8 seconds, six code boxes with paste, what will be replaced, what to sync under Change, wrong codes shown inline, a success screen); after: an in-sync banner, the Macs with a status dot, sync now, add another Mac, stop syncing, and what this Mac syncs under Change), backup (the latest backup with AirDrop, Send…, Show in Finder and Restore…; back up now; restore from a file; the backup folder), load demo data, delete all data |
| `reports/compare`            | Workspaces / Projects / Items toggle, two pickers (with swap), side-by-side totals, the difference, a grouped bar chart and a difference table by costing type |

Every page is rendered inside `AppLayout` by the router (`src/lib/router.tsx`). Breadcrumbs are set with `Page.layout`, as a function of the page props when they need record names.

## Components

- `cost-summary-cards`: the total cost / selling value / profit cards
- `action-form`: a form whose named inputs are sent to a backend command, with field errors and a success toast
- `confirm-delete-button`: a delete button behind a confirmation dialog
- `material-form-dialog`, `project-form-dialog`: one dialog each for create and edit
- `item-form`: shared by item create and edit

## Responsive behaviour

- Card grids go from 1 to 2 to 3 columns (`md`, `xl`).
- Tables scroll horizontally on small screens.
- On the item form, the cost estimate sits beside the form and stays in view from `lg` up, and moves below the form on smaller screens.

## References

- Pricing rules: `docs/requirements.md`
