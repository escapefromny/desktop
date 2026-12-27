/**
 * The slice of snake's FocusChanged JSON the headless bridge inspects to
 * decide whether an app may register its menus late and should be retried.
 *
 * Pure logic: no `gi://` imports, so it runs under the Node unit tests.
 */

export interface MenuResponse {
    app_name?: string;
    items: unknown[];
    /** An exported menu matched the window but had no menus yet. */
    source_empty?: boolean;
}

/** Whether focus should be asked again later: the app may register late. */
export function needsRetry(response: MenuResponse): boolean {
    return !Array.isArray(response.items) || response.items.length === 0 || response.source_empty === true;
}
