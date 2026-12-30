# Biser OK

The prototype is a single Rust binary. Unit tests live beside the behavior
they check. The UI tests exercise egui without requiring a display.

| Module | Responsibility |
| --- | --- |
| `main.rs` | Window startup, icon, portable update bootstrap |
| `app.rs`, `app/` | Window state, shortcuts, canvas hit testing, toolbars, construction form, sizing and theme |
| `editor.rs` | Active grid, draft, commands, suggestion lifecycle and undo |
| `pattern.rs` | Integer lattice geometry, measurements and reversible strokes |
| `completion.rs` | Read-only repeat detection and reflection proposals |
| `update.rs`, `update/windows.rs` | Release eligibility, signature verification, transport and cache |

The UI may change draft parameters. Only the editor replaces the active grid
and derived points together. A shared vertex has one key. Tiers share a
horizontal pitch of 5040 logical units. Each half-span divides exactly into
one through nine steps. Each bridge inserts beads strictly between adjacent
tips. Coordinates are unsuitable as persistent identifiers across resizes.

## Path to the first usable release

The planned production workspace separates geometry (biser-core), commands
(biser-editor), files (biser-io) and UI (biser-app). Keep the prototype
disposable. Preserve the behavior tests when implementing each scenario.

1. Agree on stable bead identities and a versioned project format. Verify
   round trips, failed saves and recovery before relying on it for real work.
2. Resize a painted piece with a preview of lost beads and reversible changes.
3. Export a printable chart and legend, checking totals against the editor.

Weaving advice requires technique and thread route data. A blank bead alone
cannot distinguish an unfinished design from intentional openwork.

## Dependencies

eframe supplies egui, window management and rendering. The prototype selects
Glow and bundled fonts. The links feature opens the releases page on request.
Cargo.lock pins the build.

On Windows x64 ureq with rustls downloads release assets. ring verifies
Ed25519 signatures and computes SHA-256. semver orders stable releases.
tempfile creates private staging directories on the cache volume.

## Updates

The portable executable checks the local cache before opening a window.
Only signed higher stable versions are eligible. A worker requests
BiserOK.version from the latest GitHub release, then BiserOK.sig and
BiserOK.exe from the corresponding version tag. The signature covers
the ASCII string `BiserOK-windows-x64 VERSION SHA256` plus LF, using lowercase
hex for the digest. The executable is limited to 128 MiB. A successful
verification permits a directory rename into LOCALAPPDATA/BiserOK/versions.
The next launch verifies again before spawning. The original binary stays
intact. If a download fails or the cache is unreadable, editing still works.
Local accounts with write access to the installation are outside this trust
boundary. This signature does not provide Windows Authenticode reputation.

## Sample sizing

The prototype sizes a new grid using measured pitches in tenths of a millimeter.
Mesh length follows columns, loom length follows rows. Add the clasp once on
that axis. The UI offers whole counts on either side of the target, subject
to the prototype grid limits. It does not resize an existing painting.

## Desktop appearance

The theme uses bundled Noto Sans Regular and Bold for consistent Ukrainian
text. The window and header share the PNG generated from the original SVG.
The winresource build dependency embeds the multi-resolution ICO in Windows
executables. The build uses the checked-in images. To regenerate them, run
`assets/brand/render.sh` with librsvg and icoutils installed.

## Pattern completion

After a stroke, search the ordered bead positions on the final row in both
directions. The shortest repeated suffix predicts the next colors. For a
constant translation, include matching pairs from other rows at valid
destinations. Reflection is an alternative across the vertical center line.
Suggestions never overwrite an existing bead. The overlay is local and
transient. Only the accepted changes enter history as one stroke.

## Collar projection and extensions

`layout.rs` maps the same lattice to a plane or circular sector for both
drawing and picking. Curvature is illustrative. An appended tier preserves
the old lattice as a prefix. The editor stores the previous grid at the
corresponding stroke history depth so undo can restore it in order.
