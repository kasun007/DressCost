export const create = (projectId: number): string =>
    `/projects/${projectId}/items/create`;

export const edit = (projectId: number, itemId: number): string =>
    `/projects/${projectId}/items/${itemId}/edit`;
