/** A named date range for the report filters, both ends inclusive. */
export type DatePreset = {
    key: string;
    label: string;
    from: string;
    to: string;
};

const pad = (n: number) => String(n).padStart(2, '0');
const iso = (date: Date) =>
    `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;

/** The first and last day of a month (month may be out of range, e.g. -1). */
function monthRange(year: number, month: number, months = 1) {
    return {
        from: iso(new Date(year, month, 1)),
        to: iso(new Date(year, month + months, 0)),
    };
}

/** This month, last quarter, last 12 months and so on, relative to `now`. */
export function datePresets(now = new Date()): DatePreset[] {
    const year = now.getFullYear();
    const month = now.getMonth();
    const quarterStart = month - (month % 3);

    return [
        { key: 'this-month', label: 'This month', ...monthRange(year, month) },
        {
            key: 'last-month',
            label: 'Last month',
            ...monthRange(year, month - 1),
        },
        {
            key: 'this-quarter',
            label: 'This quarter',
            ...monthRange(year, quarterStart, 3),
        },
        {
            key: 'last-quarter',
            label: 'Last quarter',
            ...monthRange(year, quarterStart - 3, 3),
        },
        { key: 'this-year', label: 'This year', ...monthRange(year, 0, 12) },
        {
            key: 'last-year',
            label: 'Last year',
            ...monthRange(year - 1, 0, 12),
        },
        {
            key: 'last-12-months',
            label: 'Last 12 months',
            from: iso(new Date(year, month - 11, 1)),
            to: iso(new Date(year, month + 1, 0)),
        },
    ];
}

/** The first and last day of a "YYYY-MM" month. */
export function monthBounds(month: string): { from: string; to: string } {
    const [year, number] = month.split('-').map(Number);

    return monthRange(year, number - 1);
}

/** The first and last day of a "YYYY-Q1" quarter. */
export function quarterBounds(quarter: string): { from: string; to: string } {
    const year = Number(quarter.slice(0, 4));
    const number = Number(quarter.slice(-1));

    return monthRange(year, (number - 1) * 3, 3);
}

/** The first and last day of a year. */
export function yearBounds(year: string): { from: string; to: string } {
    return { from: `${year}-01-01`, to: `${year}-12-31` };
}

/** The Monday-to-Sunday week starting on a "YYYY-MM-DD" Monday. */
export function weekBounds(monday: string): { from: string; to: string } {
    const [year, month, day] = monday.split('-').map(Number);

    return { from: monday, to: iso(new Date(year, month - 1, day + 6)) };
}
