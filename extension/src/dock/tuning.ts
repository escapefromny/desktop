/**
 * Constants shared by the dock host, headless state layer and stacks.
 * Pure data: no `gi://` imports. Durations are milliseconds.
 */

/**
 * How long an app that is not pinned must have been running before it gets
 * a tile (`running-settle.ts`): a window that maps and closes at once does
 * not move the dock.
 */
export const RUNNING_SETTLE_MS = 300;

/** Icon names for the dock's own items. */
export const SHOW_APPS_ICON = 'view-app-grid-symbolic';
export const TRASH_ICON = 'user-trash';
/** The Trash's icon while the trash has something in it. */
export const TRASH_FULL_ICON = 'user-trash-full';
export const TRASH_URI = 'trash:///';

/** Resting icon size (`dock-icon-size`) in logical px. */
export const ICON_SIZE_MIN = 16;
export const ICON_SIZE_MAX = 128;
export const ICON_SIZE_DEFAULT = 48;

/**
 * Magnification (`dock-magnification`): magnified icon size in logical px,
 * 0 for Off.
 */
export const MAGNIFICATION_OFF = 0;
export const MAGNIFICATION_MIN = 16;
export const MAGNIFICATION_MAX = 128;
export const MAGNIFICATION_DEFAULT = 88;

/** The opacity of the dock's background (`dock-opacity`) and of a grid's (`dock-grid-opacity`) in percent. */
export const OPACITY_MAX = 100;
export const OPACITY_DEFAULT = 80;
export const GRID_OPACITY_DEFAULT = 82;

/** How many recent apps the dock keeps and shows. */
export const RECENT_MAX = 3;

/*
 * Stacks (`src/dock/stacks/`).
 */

/** How many items a stack tile set to Display as Stack piles on itself. */
export const STACK_PILE_ITEMS = 3;
/** Each item's side as a share of the tile's icon square. */
export const STACK_PILE_ITEM_SCALE = 0.8;
/** How far each layer behind the top one sits further from the screen edge. */
export const STACK_PILE_LAYER_SHIFT = 0.06;
/** Each layer's tilt in degrees, the top item first. */
export const STACK_PILE_ROTATIONS: readonly number[] = [0, -6, 5];

/** The Applications stack's Folder display glyph placement. */
export const STACK_APPS_GLYPH_SCALE = 0.36;
export const STACK_APPS_GLYPH_DROP = 0.08;

/** Folder change coalescing (`stacks/coalesce.ts`). */
export const STACK_STRUCTURE_QUIET = 250;
export const STACK_STRUCTURE_MAX_DELAY = 1000;
export const STACK_CONTENT_QUIET = 1000;
export const STACK_CONTENT_MAX_DELAY = 5000;
/** Files read per `next_files_async` call when a stacked folder is read. */
export const STACK_READ_BATCH = 100;

/** The most items sent in one stack page (`pages-shell.ts`). */
export const GRID_MAX_ITEMS = 1000;
