# The dock's protocol: settings

Part of the protocol's description, with [PROTOCOL.md](PROTOCOL.md) (its
"Settings" points here): which of the extension's `dock-*` settings each
end follows, and how. "Program" means the host sends the value and the
program draws by it; "host" means the host acts on it and the program
sees only the result; "not yet" means neither end follows it while the
dock program runs.

| Key | Owner | How |
|---|---|---|
| `dock-magnification` | program | `config.magnification` (the host clamps it as `clampMagnification`) |
| `dock-show-indicators` | program | `config.showIndicators` |
| `dock-animate-opening` | program | `config.animateOpening` |
| `dock-icon-normalize-skip` | host | per tile, `normalize` |
| `dock-show-apps-button`, `dock-show-recent`, `dock-recent-apps` | host | which tiles it sends |
| `dock-stacks`, `dock-stacks-*` | host | which stack tiles, their faces and pages, `view`, `display` (a `list` view opens as a grid) |
| `dock-replaced-docks` | host | coexistence with other docks; nothing to send |
| `dock-icon-size` | not yet | the ported geometry has the icon size as a constant, and the dock does not shrink to fit a narrow monitor; adding it is a version bump |
| `dock-position` | not yet | the host never reads it: the dock window is placed at the bottom centre of the primary monitor (`window-shell.ts`) and the program lays out along the bottom only; side docks are a version bump |
| `dock-autohide` | not yet | the host never reads it: the dock is always shown, and the host's strip along its edge keeps maximized windows off it |
| `dock-debug-overlay` | not yet | the host never reads it and the program draws no overlay; it stays the in-shell dock's |

`dock-enabled` and `dock-renderer` are the switches (DP-1): whether a dock
runs and which; neither is sent. The host's own lists of the same keys are
`FOLLOWED` and `NOT_FOLLOWED` in `extension/src/dock-process/prefs-model.ts`
(the Preferences row names the not-yet ones);
`extension/tests/dock-process-prefs.test.ts` holds this table, those lists
and the schema to each other. What the dock program does not do yet is in
[docs/plans/dock.md](../../docs/plans/dock.md) ("Not yet in the dock
program").
