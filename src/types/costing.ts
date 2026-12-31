import type { SizeKey, SizeQuantities } from '@/lib/sizes';

/** Saved quantity per size, as stored on an item. */
type SizeQuantitiesData = { [K in keyof SizeQuantities]: number };

export type Cost = {
    material_cost: number;
    other_cost: number;
    total_cost: number;
    selling_price: number;
    profit: number;
};

export type Material = {
    id: number;
    name: string;
    unit: string;
    unit_price: number;
    items_count?: number;
};

export type Workspace = {
    id: number;
    name: string;
    description: string | null;
};

/** Workspaces show counts only; costs are shown on projects and items. */
export type WorkspaceSummary = Workspace & {
    projects_count: number;
    items_count: number;
};

/** Projects show their total cost; selling price and profit are per item. */
export type ProjectSummary = {
    id: number;
    name: string;
    description?: string | null;
    items_count: number;
    total_cost: number;
    /** Pieces made across its items, and how many of them are sold. */
    pieces: number;
    sold: number;
};

export type Project = {
    id: number;
    workspace_id: number;
    name: string;
    description: string | null;
};

/** A previously saved item whose costing a new item can start from. */
export type SavedItem = SizeQuantitiesData & {
    id: number;
    name: string;
    type: string;
    profit_margin: number;
    project: string;
    materials: { material_id: number; quantity: number }[];
    costs: { name: string; amount: number }[];
    cost_basis?: CostBasis;
    pricing?: Pricing;
    selling_price?: number | null;
};

export type ItemMaterialLine = {
    id: number;
    name: string;
    unit: string;
    unit_price: number;
    quantity: number;
    cost: number;
};

export type ItemCostLine = {
    id: number;
    name: string;
    amount: number;
};

export type ItemDetail = {
    id: number;
    name: string;
    type: string;
    /** When the item was saved; this dates its costs. */
    saved_on: string;
    profit_margin: number;
    /** Pieces to make per size, e.g. { small: 10, medium: 20, ... }. */
    quantities: Record<SizeKey, number>;
    /** Total pieces across all sizes. */
    quantity: number;
    materials: ItemMaterialLine[];
    costs: ItemCostLine[];
    /** Cost of one piece (every size costs the same). */
    cost: Cost;
    /** Cost of all the pieces. */
    all_pieces: Cost;
    /** What the material quantities and cost amounts below are for. */
    cost_basis: CostBasis;
    /** With 'fixed', `profit_margin` is worked out from the fixed price. */
    pricing: Pricing;
    /** Sales recorded for this item, newest first. */
    sales: Sale[];
    /** Pieces sold per size, over every sale. */
    sold: Record<SizeKey, number>;
    /** Pieces sold without a size (sales entered as a total). */
    sold_no_size: number;
    /** Every piece sold, with or without a size. */
    sold_total: number;
};

/** Pieces of an item sold on a day, recorded by hand. */
export type Sale = {
    id: number;
    /** "YYYY-MM-DD". */
    sold_on: string;
    quantities: Record<SizeKey, number>;
    /** Pieces sold without a size (a sale entered as a total). */
    no_size: number;
    pieces: number;
    note: string | null;
    /** When it was recorded, "YYYY-MM-DD HH:MM:SS". */
    recorded_at: string;
};

/** One week (Monday to Sunday) of the sales report. */
export type SalesWeek = {
    /** The Monday it starts, "YYYY-MM-DD". */
    week: string;
    /** "30 Nov – 6 Dec 2026". */
    label: string;
    /** "30 Nov". */
    short: string;
    pieces: number;
    /** At selling prices; missing without the profit permission. */
    sales_value?: number;
    /** Pieces compared with the week before; null for the first week. */
    change: number | null;
};

export type SalesItem = {
    id: number;
    name: string;
    project_id: number;
    project_name: string;
    made: number;
    /** Sold within the report's dates. */
    sold: number;
    /** Sold ever, which is what "left" counts. */
    sold_ever: number;
    left: number;
    /** Share of the pieces made that are sold (ever). */
    sell_through: number | null;
    sales_value?: number;
    first_sold_on: string | null;
    last_sold_on: string | null;
    /** Average pieces a week over the report's weeks. */
    per_week: number;
    /** Pieces sold in each of the report's weeks. */
    weekly: number[];
    sizes: {
        key: SizeKey;
        label: string;
        made: number;
        sold: number;
        left: number;
    }[];
};

export type SalesReport = {
    summary: {
        pieces: number;
        sales_value?: number;
        sales_count: number;
        items_sold: number;
        weeks: number;
        average_per_week: number;
        best_week: { week: string; label: string; pieces: number } | null;
        best_item: { id: number; name: string; pieces: number } | null;
    };
    weeks: SalesWeek[];
    items: SalesItem[];
    /** Pieces sold per size, then "none" for sales without a size. */
    sizes: {
        key: SizeKey | 'none';
        label: string;
        pieces: number;
        share: number | null;
    }[];
};

export type ItemMaterialRow = {
    material_id: number | '';
    quantity: number | '';
};

export type ItemCostRow = {
    name: string;
    amount: number | '';
};

/** What an item's material quantities and cost amounts are for. */
export type CostBasis = 'piece' | 'all';

/** How an item is priced: cost plus a margin, or a fixed selling price. */
export type Pricing = 'margin' | 'fixed';

export type ItemFormData = SizeQuantities & {
    name: string;
    type: string;
    profit_margin: number | '';
    /** 'all' when amounts are for all pieces together, like a budget sheet. */
    cost_basis?: CostBasis;
    /** Priced by a margin, or at a fixed selling price for one piece. */
    pricing?: Pricing;
    selling_price?: number | '' | null;
    materials: ItemMaterialRow[];
    costs: ItemCostRow[];
};

export type Option = {
    id: number;
    name: string;
};

/** A project with its full name ("2026 Fashion › Summer collection") and its own name. */
export type ProjectOption = Option & {
    short_name: string;
    workspace_id: number;
};

export type ReportFilters = {
    workspace_id: number | null;
    project_id: number | null;
    cost_type: string | null;
    from: string | null;
    to: string | null;
};

/** Selling price and profit are null when the report is filtered by costing type. */
export type CostTotals = {
    items_count: number;
    total_cost: number;
    selling_price: number | null;
    profit: number | null;
};

export type ReportSummary = CostTotals & {
    projects_count: number;
    pieces: number;
};

export type CategoryTotal = {
    name: string;
    amount: number;
};

export type ProjectBreakdown = CostTotals & {
    id: number;
    name: string;
    last_saved_on: string | null;
    categories: CategoryTotal[];
    items: {
        id: number;
        name: string;
        type: string;
        saved_on: string;
        total_cost: number;
    }[];
};

/** Costs of the items saved in one year. */
export type YearTotal = {
    year: string;
    items_count: number;
    pieces: number;
    total_cost: number;
    cost_per_piece: number | null;
};

/** Costs of the items saved in one month ("2026-03") or quarter ("2026-Q1"). */
export type PeriodTotal = {
    label: string;
    items_count: number;
    pieces: number;
    total_cost: number;
    cost_per_piece: number | null;
    categories: CategoryTotal[];
};

export type MonthTotal = PeriodTotal & { month: string };
export type QuarterTotal = PeriodTotal & { quarter: string };

/**
 * A material's use across the report's items. `selling` is what it adds to
 * their selling prices; `projects` splits cost and selling by project.
 */
export type MaterialUsage = {
    id: number;
    name: string;
    unit: string;
    unit_price: number;
    quantity: number;
    cost: number;
    /** Left out for users who may not see selling prices. */
    selling?: number;
    share: number;
    projects: { id: number; name: string; cost: number; selling?: number }[];
};

export type UnusedMaterial = {
    id: number;
    name: string;
    unit: string;
    unit_price: number;
};

/** A workspace, project or item at the report's current level. */
export type ProfitRow = {
    kind: ReportLevel | 'item';
    id: number;
    name: string;
    items_count: number;
    pieces: number;
    material_cost: number;
    other_cost: number;
    total_cost: number;
    selling_price: number;
    profit: number;
    /** Profit as a percentage of cost; null without costs. */
    margin: number | null;
    material_share: number;
};

export type ProfitItem = {
    id: number;
    name: string;
    type: string;
    project_id: number;
    project_name: string;
    saved_on: string;
    pieces: number;
    margin: number;
    cost_per_piece: number;
    profit_per_piece: number;
    selling_price_per_piece: number;
    material_cost: number;
    other_cost: number;
    total_cost: number;
    selling_price: number;
    profit: number;
    material_share: number;
};

export type MarginBand = {
    key: 'low' | 'medium' | 'high';
    label: string;
    items_count: number;
    pieces: number;
    total_cost: number;
    profit: number;
};

export type ProfitReport = {
    total: Omit<ProfitRow, 'kind' | 'id' | 'name' | 'material_share'>;
    rows: ProfitRow[];
    least_profitable: ProfitItem[];
    bands: MarginBand[];
    /** Every item, highest material share first. */
    material_heavy: ProfitItem[];
};

export type SizeRow = {
    kind: ReportLevel | 'item' | 'type';
    id: number | null;
    name: string;
    quantities: [number, number, number, number];
    pieces: number;
};

export type ItemRef = {
    id: number;
    name: string;
    project_id: number;
    amount: number;
};

export type TypeCost = {
    type: string;
    label: string;
    items_count: number;
    pieces: number;
    total_cost: number;
    average: number;
    lowest: ItemRef;
    highest: ItemRef;
};

export type BigItem = {
    id: number;
    name: string;
    type: string;
    project_id: number;
    project_name: string;
    pieces: number;
    total_cost: number;
    cost_per_piece: number;
};

export type ProductionReport = {
    sizes: { key: string; label: string; pieces: number; share: number }[];
    sizes_by_unit: SizeRow[];
    sizes_by_type: SizeRow[];
    cost_by_type: TypeCost[];
    biggest_by_cost: BigItem[];
    biggest_by_pieces: BigItem[];
};

/** One side of a project comparison, including the project's sub-projects. */
export type ComparisonSide = {
    id: number;
    /** Short display name, e.g. the item's name. */
    name: string;
    /** Where it lives, e.g. "2026 Fashion › Summer collection, saved 9 Oct 2026". */
    detail: string | null;
    items_count: number;
    total_cost: number;
    categories: CategoryTotal[];
};

export type ReportItemRow = {
    id: number;
    name: string;
    type: string;
    saved_on: string;
    total_cost: number;
};

export type ReportLevel = 'workspace' | 'project';

/** A workspace (with its projects) or a project (with its items), costs rolled up. */
export type ReportNode = {
    kind: ReportLevel;
    id: number;
    name: string;
    items_count: number;
    total_cost: number;
    categories: CategoryTotal[];
    children: ReportNode[];
    items: ReportItemRow[];
};

export type ReportPathStep = {
    kind: ReportLevel;
    id: number;
    name: string;
};

/** The workspace or project a report is focused on, with its path. */
export type ReportScope = {
    kind: ReportLevel;
    name: string;
    path: ReportPathStep[];
};

export type CompareKind = 'workspace' | 'project' | 'item';
