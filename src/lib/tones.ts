/**
 * Colours that mark a kind of value or section, from the validated chart
 * slots, so the same kind always wears the same colour (items are green,
 * cost is orange…). Used for icon chips, stripes and tints, never for text
 * that must be read, which stays in the text colours.
 */
export const TONES = {
    projects: 'var(--chart-7)',
    items: 'var(--chart-3)',
    cost: 'var(--chart-2)',
    pieces: 'var(--chart-1)',
    sold: 'var(--chart-5)',
    materials: 'var(--chart-1)',
    costs: 'var(--chart-2)',
    summary: 'var(--chart-7)',
    sales: 'var(--chart-3)',
} as const;

export type Tone = keyof typeof TONES;

/** A soft tint of a colour, e.g. for an icon chip's background. */
export const tint = (color: string, percent: number) =>
    `color-mix(in oklab, ${color} ${percent}%, transparent)`;

/** A list entry's own colour, by its place in the list (8 slots, repeating). */
export const accentAt = (index: number) => `var(--chart-${(index % 8) + 1})`;
