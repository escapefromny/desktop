/**
 * The stacks' settings keys and their values (DK-40): the folder stacks in
 * `dock-stacks`, the Applications stack in keys of its own.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

/** The folder stacks, in dock order (`aa{ss}`; `entries.ts` reads it, `edit.ts` writes it). */
export const STACKS_KEY = 'dock-stacks';
/** Show the Applications stack first among the stacks. */
export const SHOW_APPLICATIONS_KEY = 'dock-stacks-show-applications';
export const APPLICATIONS_ORDER_KEY = 'dock-stacks-applications-order';
export const APPLICATIONS_DISPLAY_KEY = 'dock-stacks-applications-display';
export const APPLICATIONS_VIEW_KEY = 'dock-stacks-applications-view';

/** Every key the stacks read. */
export const STACK_KEYS = [
    STACKS_KEY, SHOW_APPLICATIONS_KEY, APPLICATIONS_ORDER_KEY, APPLICATIONS_DISPLAY_KEY, APPLICATIONS_VIEW_KEY,
] as const;

export type SortField = 'name' | 'date-modified' | 'date-created' | 'kind';
export type SortOrder = 'ascending' | 'descending';
export type StackDisplay = 'folder' | 'stack';
export type StackView = 'fan' | 'grid' | 'list';

export const SORT_FIELDS: readonly SortField[] = ['name', 'date-modified', 'date-created', 'kind'];
export const SORT_ORDERS: readonly SortOrder[] = ['ascending', 'descending'];
export const STACK_DISPLAYS: readonly StackDisplay[] = ['folder', 'stack'];
export const STACK_VIEWS: readonly StackView[] = ['fan', 'grid', 'list'];

/** The `path` token for the XDG download dir, resolved at run time. */
export const DOWNLOAD_TOKEN = 'xdg:download';

/** Field names inside one `dock-stacks` entry. */
export const FIELD = {
    path: 'path',
    sort: 'sort',
    order: 'order',
    display: 'display',
    view: 'view',
} as const;

/** One stack's four choices. */
export interface StackChoices {
    sort: SortField;
    order: SortOrder;
    display: StackDisplay;
    view: StackView;
}

/**
 * A sort field's own order (DK-41): dates newest first, Name and Kind
 * A to Z. Choosing a new Sort by also sets this order.
 */
export function defaultOrder(sort: SortField): SortOrder {
    return sort === 'date-modified' || sort === 'date-created' ? 'descending' : 'ascending';
}

/** The plan's defaults: Downloads is Date Created, Stack, Fan; any other folder Name, Folder, Grid. */
export function folderDefaults(downloads: boolean): StackChoices {
    const sort: SortField = downloads ? 'date-created' : 'name';
    return {
        sort,
        order: defaultOrder(sort),
        display: downloads ? 'stack' : 'folder',
        view: downloads ? 'fan' : 'grid',
    };
}

/** `value` when it is one of `allowed`, else `fallback` (missing, unknown, wrong type). */
export function pick<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
    return typeof value === 'string' && (allowed as readonly string[]).includes(value) ? value as T : fallback;
}

/** The Applications stack's settings. It sorts by name only (apps have no useful dates). */
export interface ApplicationsStackConfig extends StackChoices {
    show: boolean;
    sort: 'name';
}

export const APPLICATIONS_DEFAULTS: Readonly<ApplicationsStackConfig> = {
    show: true, sort: 'name', order: 'ascending', display: 'folder', view: 'grid',
};

export interface StackSettingsReader {
    get_boolean(key: string): boolean;
    get_string(key: string): string | null;
}

/** The Applications stack's keys, each falling back to its default when out of schema. */
export function readApplicationsStack(settings: StackSettingsReader): ApplicationsStackConfig {
    return {
        show: settings.get_boolean(SHOW_APPLICATIONS_KEY),
        sort: 'name',
        order: pick(settings.get_string(APPLICATIONS_ORDER_KEY), SORT_ORDERS, APPLICATIONS_DEFAULTS.order),
        display: pick(settings.get_string(APPLICATIONS_DISPLAY_KEY), STACK_DISPLAYS, APPLICATIONS_DEFAULTS.display),
        view: pick(settings.get_string(APPLICATIONS_VIEW_KEY), STACK_VIEWS, APPLICATIONS_DEFAULTS.view),
    };
}

/** The key a change to one of the Applications stack's choices is written to. */
export function applicationsKeyFor(field: 'order' | 'display' | 'view'): string {
    switch (field) {
    case 'order': return APPLICATIONS_ORDER_KEY;
    case 'display': return APPLICATIONS_DISPLAY_KEY;
    case 'view': return APPLICATIONS_VIEW_KEY;
    }
}
