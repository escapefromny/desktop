# Where the products log, and what they write

This is the evidence behind `src/product.rs` and `src/line.rs`. Each entry
comes from the product's own public source, at the revision named in its
link. The two paths that `keys.md` §Screen focus cites and that the source
doesn't confirm are marked as spec-cited, and the one inferred entry is
marked as inferred.

The watcher tries these candidates for each running server process:

1. The file named by the process's `--log` / `-l` argument, if it has one.
   Barrier and Input Leap's GUIs pass it when "log to file" is on.
2. The product's default paths below. Relative paths are relative to
   `$HOME`.

None of the products writes a log file unless the user turns on logging to
a file. Without one, the watcher reports `NoUsableLog`, and screen focus
stays on.

## Deskflow

| What | Value | Source |
|---|---|---|
| Default log, 1.20 | `~/deskflow.log` (home dir + `deskflow.log`) | [AppConfig.cpp#L382-L386](https://github.com/deskflow/deskflow/blob/v1.20.0/src/lib/gui/config/AppConfig.cpp#L382-L386), [AppConfig.h#L29](https://github.com/deskflow/deskflow/blob/v1.20.0/src/lib/gui/config/AppConfig.h#L29) |
| Default log, 1.22–1.25 | `~/deskflow.log` (`QDir::homePath()` + `kDefaultLogFile`) | [Settings.cpp#L100-L101](https://github.com/deskflow/deskflow/blob/v1.22.0/src/lib/common/Settings.cpp#L100-L101), [Constants.h.in#L16](https://github.com/deskflow/deskflow/blob/v1.24.0/src/lib/common/Constants.h.in#L16) |
| Default log, 1.26–1.27 | `~/deskflow.log` (`%1/%2.log` of home and `kAppId`) | [Settings.cpp#L328-L329](https://github.com/deskflow/deskflow/blob/v1.27.0/src/lib/common/Settings.cpp#L328-L329) |
| Spec-cited log | `~/.local/state/Deskflow/deskflow.log` | keys.md §Screen focus; not found in Deskflow's source |
| Binaries, 1.17–1.23 | `deskflow-server`, `deskflow-client`, `deskflow-core` | [Definitions.cmake#L141-L151](https://github.com/deskflow/deskflow/blob/v1.17.0/cmake/Definitions.cmake#L141-L151) |
| Binary, 1.24+ | `deskflow-core` with a positional `server` / `client` mode (case-insensitive) | [CMakeLists.txt#L4](https://github.com/deskflow/deskflow/blob/v1.27.0/src/lib/common/CMakeLists.txt#L4), [CoreArgParser.cpp#L21](https://github.com/deskflow/deskflow/blob/v1.27.0/src/apps/deskflow-core/CoreArgParser.cpp#L21), [CoreArgParser.cpp#L42-L44](https://github.com/deskflow/deskflow/blob/v1.27.0/src/apps/deskflow-core/CoreArgParser.cpp#L42-L44) |
| Stamp, through 1.24 | `[YYYY-MM-DDTHH:MM:SS] LEVEL: msg`, local time | [Log.cpp#L71-L83](https://github.com/deskflow/deskflow/blob/v1.24.0/src/lib/base/Log.cpp#L71-L83) |
| Stamp, 1.25+ | `[YYYY-MM-DDTHH:MM:SS.mmm] LEVEL: msg`, Qt `ISODateWithMs` of local time | [Log.cpp#L69](https://github.com/deskflow/deskflow/blob/v1.25.0/src/lib/base/Log.cpp#L69), [Log.cpp#L62](https://github.com/deskflow/deskflow/blob/v1.27.0/src/lib/base/Log.cpp#L62) |
| Focus lines, through 1.26 | `entering screen` / `leaving screen` | [Screen.cpp#L107](https://github.com/deskflow/deskflow/blob/v1.26.0/src/lib/deskflow/Screen.cpp#L107), [#L126](https://github.com/deskflow/deskflow/blob/v1.26.0/src/lib/deskflow/Screen.cpp#L126) |
| Focus lines, 1.27+ | `entering computer` / `leaving computer` | [Computer.cpp#L136](https://github.com/deskflow/deskflow/blob/v1.27.0/src/lib/deskflow/Computer.cpp#L136), [#L162](https://github.com/deskflow/deskflow/blob/v1.27.0/src/lib/deskflow/Computer.cpp#L162) |
| `started server` | NOTE through 1.22, IPC in 1.24–1.26, DEBUG from 1.27 (so it is absent at the default INFO level) | [ServerApp.cpp#L469](https://github.com/deskflow/deskflow/blob/v1.22.0/src/lib/deskflow/ServerApp.cpp#L469), [#L443](https://github.com/deskflow/deskflow/blob/v1.24.0/src/lib/deskflow/ServerApp.cpp#L443), [#L376](https://github.com/deskflow/deskflow/blob/v1.27.0/src/lib/deskflow/ServerApp.cpp#L376) |
| Rotation | over 1 MiB, the log is renamed to `<name>.1` and a new file started | [LogOutputters.cpp#L18](https://github.com/deskflow/deskflow/blob/v1.24.0/src/lib/base/LogOutputters.cpp#L18), [LogOutputters.cpp#L164-L166](https://github.com/deskflow/deskflow/blob/v1.22.0/src/lib/base/LogOutputters.cpp#L164-L166) |

## Synergy

Synergy 1's open source history is in Barrier's repository, which forked
from it. Its tag `v1.8.8-stable` is Synergy 1.8.8. Current Synergy is built
from Deskflow (see the [signpost repo](https://github.com/symless/synergy)).
Its public build, Synergy Stream, is Deskflow under another project name.

| What | Value | Source |
|---|---|---|
| Synergy 1 default log | `/var/log/synergy.log` | [AppConfig.cpp#L88-L97](https://github.com/debauchee/barrier/blob/v1.8.8-stable/src/gui/src/AppConfig.cpp#L88-L97), [#L148](https://github.com/debauchee/barrier/blob/v1.8.8-stable/src/gui/src/AppConfig.cpp#L148) |
| Synergy 1 binaries | `synergys`, `synergyc` | [src/cmd](https://github.com/debauchee/barrier/tree/v1.8.8-stable/src/cmd) |
| Synergy 1 stamp | `[YYYY-MM-DDTHH:MM:SS] LEVEL: msg`, local time | [Log.cpp#L180](https://github.com/debauchee/barrier/blob/v1.8.8-stable/src/lib/base/Log.cpp#L180) |
| Synergy 1 lines | `entering screen` / `leaving screen`; `started server, waiting for clients` at NOTE | [Screen.cpp#L113](https://github.com/debauchee/barrier/blob/v1.8.8-stable/src/lib/synergy/Screen.cpp#L113), [#L131](https://github.com/debauchee/barrier/blob/v1.8.8-stable/src/lib/synergy/Screen.cpp#L131), [ServerApp.cpp#L549](https://github.com/debauchee/barrier/blob/v1.8.8-stable/src/lib/synergy/ServerApp.cpp#L549) |
| Synergy Stream log | `~/synergy-stream.log` (Deskflow's `%1/%2.log` with project name `synergy-stream`) | [Synergy.cmake#L9](https://github.com/symless/synergy-stream/blob/c3f2e6942caec6a1faa77a498afbd1ddfb47c883/extra/cmake/Synergy.cmake#L9), [Settings.cpp#L328-L329](https://github.com/symless/synergy-stream/blob/c3f2e6942caec6a1faa77a498afbd1ddfb47c883/src/lib/common/Settings.cpp#L328-L329) |
| Synergy Stream binary | `synergy-stream-core` with a `server` / `client` mode (`${CMAKE_PROJECT_NAME}-core`) | as Deskflow 1.24+ above |
| Synergy Stream lines and stamps | as Deskflow 1.27 | [Computer.cpp#L162](https://github.com/symless/synergy-stream/blob/c3f2e6942caec6a1faa77a498afbd1ddfb47c883/src/lib/deskflow/Computer.cpp#L162) |
| Inferred | `~/synergy.log` and a `synergy-core` binary: Deskflow's naming applied to project name `synergy`. Synergy 1.15+ and Synergy 3 sources are not public, so these are not verified | inferred |
| Spec-cited log | `~/.config/Synergy/synergy.log` | keys.md §Screen focus; not found in public Synergy source |

## Input Leap

| What | Value | Source |
|---|---|---|
| Default log | `/var/log/input-leap.log` | [AppConfig.cpp#L88-L97](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/gui/src/AppConfig.cpp#L88-L97), [#L148](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/gui/src/AppConfig.cpp#L148) |
| `--log` from the GUI | `args << "--log" << logFilenameCmd()` | [MainWindow.cpp#L699](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/gui/src/MainWindow.cpp#L699) |
| Binaries | `input-leaps`, `input-leapc` | [server/CMakeLists.txt#L50](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/server/CMakeLists.txt#L50), [client/CMakeLists.txt#L50](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/client/CMakeLists.txt#L50) |
| Stamp | `[YYYY-MM-DDTHH:MM:SS] LEVEL: msg`, local time; PRINT messages have no prefix | [Log.cpp#L127-L134](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/lib/base/Log.cpp#L127-L134) |
| Lines | `entering screen` / `leaving screen`; `started server (%s), waiting for clients` at PRINT | [Screen.cpp#L105](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/lib/inputleap/Screen.cpp#L105), [#L123](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/lib/inputleap/Screen.cpp#L123), [ServerApp.cpp#L568](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/lib/inputleap/ServerApp.cpp#L568) |
| Rotation | renamed to `<name>.1` | [log_outputters.cpp#L278-L280](https://github.com/input-leap/input-leap/blob/34a34fb20b93113a6b26052cb5a54f9be2327775/src/lib/base/log_outputters.cpp#L278-L280) |

## Barrier

| What | Value | Source |
|---|---|---|
| Default log | `/var/log/barrier.log` | [AppConfig.cpp#L88-L96](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/gui/src/AppConfig.cpp#L88-L96), [#L148](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/gui/src/AppConfig.cpp#L148) |
| `--log` from the GUI | `args << "--log" << logFilenameCmd()`, quoted only on Windows | [MainWindow.cpp#L629](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/gui/src/MainWindow.cpp#L629), [AppConfig.cpp#L116-L124](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/gui/src/AppConfig.cpp#L116-L124), [ArgParser.cpp#L208](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/lib/barrier/ArgParser.cpp#L208) |
| Binaries | `barriers`, `barrierc` | [src/cmd](https://github.com/debauchee/barrier/tree/653e4badeb88f61de901581667d4465d7b1e2d52/src/cmd) |
| Stamp | `[YYYY-MM-DDTHH:MM:SS] LEVEL: msg`, local time; PRINT messages have no prefix | [Log.cpp#L167-L192](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/lib/base/Log.cpp#L167-L192) |
| Lines | `entering screen` / `leaving screen`; `started server (%s), waiting for clients` at PRINT | [Screen.cpp#L113](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/lib/barrier/Screen.cpp#L113), [#L131](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/lib/barrier/Screen.cpp#L131), [ServerApp.cpp#L577](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/lib/barrier/ServerApp.cpp#L577) |
| Rotation | renamed to `<name>.1` | [log_outputters.cpp#L275-L277](https://github.com/debauchee/barrier/blob/653e4badeb88f61de901581667d4465d7b1e2d52/src/lib/base/log_outputters.cpp#L275-L277) |

## How these become behavior

- **Timestamps.** Every product writes local wall-clock time with no
  offset. The watcher reads it in the injected time zone (the system zone
  outside tests). An explicit `Z` or `±HH:MM` is accepted too. The newest
  entry in a log is its last line with a valid stamp. Lines without one
  (PRINT lines, debug builds' `\tfile:line` continuations) are skipped.
- **Focus lines.** Matching is case-insensitive. `leaving screen` and
  `leaving computer` turn focus off; `entering screen` and
  `entering computer` turn it on.
- **Server role.** A role comes from the binary name (`*s` / `*-server` is
  the server, `*c` / `*-client` the client) or from the `*-core` mode
  argument. A core started without a mode counts as a server only if its
  log's tail has a `started server` line.
