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

## Documents and printing

`project.rs` encodes versioned JSON with serde and serde_json. A coordinate is
valid only with its exact grid. Validate geometry, unique positions, palette
indices and measurements before installing a drawing. Limit input to 8 MiB.
Use tempfile to stage and replace files on the destination volume.
`app/files.rs` uses rfd for native dialogs and directories for the local
recovery slot. An exclusive file lock protects that slot across instances.
Recovery reopens as an unnamed, modified drawing. Saving and printing run
synchronously. A revision counter schedules recovery checkpoints. Each committed
edit gets a unique history ID within the document. Undo and redo restore the
corresponding ID, so returning to the saved step clears the dirty flag even
though the revision counter advanced. An unfinished stroke is dirty. Saving
closes it before recording the ID, dimensions and view mode.

`print.rs` uses pdf-writer for vector A4 output and ttf-parser to outline
Ukrainian headings from the bundled Noto Sans. The key covers the entire
project. Partition flat layout coordinates into sheets before drawing.

## Future work

The planned production workspace separates geometry (biser-core), commands
(biser-editor), files (biser-io) and UI (biser-app). Keep the prototype
disposable. Preserve the behavior tests when implementing each scenario.

Resize a painted piece with a preview of lost beads and reversible changes.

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

After a stroke, search the ordered bead positions on the final row and column in both
directions. The shortest repeated suffix predicts the next colors. For a
constant translation, include matching pairs from other rows at valid
destinations. Reflection is an alternative across the vertical center line.
Suggestions never overwrite an existing bead. The overlay is local and
transient. Only the accepted changes enter history as one stroke.

## Collar projection and extensions

`layout.rs` maps the same lattice to a plane or circular sector for both
drawing and picking. Curvature is illustrative. An appended tier preserves
the old lattice as a prefix. Rectangular resizing keeps the top-left origin. Crop requires its own explicit action.
A single command history interleaves color deltas with grid replacements.
Undo and redo swap the stored values with the active ones. A new edit clears
the redo stack. A no-op stroke leaves it intact.

`app/recent.rs` persists up to eight unique paths in recent.json beside the
recovery file. Only the window owning the recovery lock writes the list.
Clearing history never removes a project.

## Motifs

`motif.rs` normalizes painted coordinates around the first occupied point in
column order. Reflection and rotation transform offsets. Loom rotations are
quarter turns. Mesh rotations are half turns because the axes use different
units. Vertical copies use the next actual anchor beyond the previous height.
Horizontal mesh copies use whole diamond pitches. Every destination must
exist and may only replace its own source or an identical color.

`app/selection.rs` handles selection gestures, preview and clipboard events.
Only the current window retains the structured motif. System copy writes
a plain text table. Pasting places a preview before committing. The editor
checks source and destination again, then submits all changed points as
one stroke independent of mirror drawing.

## 0.2.1 editor and local data

The only accepted format is version 3. Read the version header before decoding
the payload, including the required palette of 24 RGB colors with optional
article codes up to 32 characters. Use draft-v3.biser for recovery. The
one-time 0.2.0 greeting and its asset are absent from this build.

Strands are relative to the bottom of their column. Extension remaps their
ink to the new edge. Shape and paint changes share a single undo step.
Pending grid edits have their own history, invalidated on a new committed
revision. Palette edits swap a single swatch. Replacing a color uses the same
atomic fragment operation as a motif.

The image dependency decodes local PNG, JPEG and WebP photos on a worker
with file and pixel limits. The UI stores a scaled preview and normalized
offsets for optional tracing. Photos are excluded from serialization and
exports. png.rs renders the layout on transparent pixels with a 4096 pixel
side limit. materials.rs shares a histogram with PDF output. A shopping
reserve applies per color and never changes the project or the PDF counts.
brush.rs provides integer lines and iterative four-connected fills on
rectangular grids. Both commit through the regular stroke history.

Diagnostics keep up to 200 recent events in memory and periodically compact
the local log. Record static event labels, error categories and panic source
locations only. Clipboard export is explicit. The updater uses the existing
release verification path independently of these UI features.

The resize preview in editor/resize.rs is keyed by draft grid and revision.
Only compatible shared tier prefixes can retain drawing coordinates. Strand
paint is copied by offset into a fresh map to avoid overwriting old colors
during a move. Deleting the right or bottom edge is a separate command.

rows.rs compresses positions into runs by row and preserves empty slots.
The PDF row instructions and the read-only guide use the same run labels.
The guide restores the editor view when closed. Explicit local bookmarks
store a row, optional group range and reading order in bookmarks.json,
under the draft lock. Up to 32 entries are keyed by SHA-256 of the canonical
path, a zero separator and the encoded project. The existing ring dependency
is now used across desktop targets for this identifier. No path, image or
project data is copied into the bookmark store. This horizontal ordering does not model a thread route.

A tier's signed pairs field in v3 is the difference from neckline width
in units of two diamonds. Tier zero always has zero pairs. The largest
positive value sets a shared horizontal offset. Resizing translates existing
beads and strand anchors by the change in that offset. Bridge edges exist
only in the intersection of the upper and lower diamond spans.

Grid::mesh_edges emits the same links for point generation, fills and
inspection. connections.rs adds manual strands and uses four neighbors for
rectangular grids. Connected components ignore empty positions and use all
paint colors. A shortest path uses breadth-first search. Neither test
determines the physical feasibility of a stitch.

The reference photo worker keeps a single shared downsampled image and
bins at most 65,536 samples to suggest distinct colors. The picker maps
window coordinates back through the image transform. app/photo/trace.rs
uses the same normalized transform as the underlay. It samples bead
centers, finds nearby palette colors with weighted RGB distance and stages
only empty positions. A bounded PNG raster preview precedes a single
undoable fragment. The source remains local and is never serialized.

Two-click figures cache the hovered path until the target or options change.
A revision change cancels the anchor. Rectangular shapes use integer cell
centers and four-neighbor boundaries. Mesh lines use graph edges including
unpainted points. Connection inspection still requires painted paths.
Both use the same breadth-first traversal with different membership tests.

Canvas rulers use logical coordinates before applying the display scale.
The independent PDF option labels document rows across tile boundaries.
Neither setting belongs to the project. Color exchange uses one fragment
computed from the original color map. Stamp placement preserves the staged
motif only after its own edits. Each click commits one history entry.

Windows progress comes from bounded streaming reads, with a byte count
when the response has no declared length. The download worker reports
readiness only after verification and staging. The restart action requires
successful saving of dirty work, closes the UI and lets the existing cache
launcher verify the package again after eframe returns.

The bow view raises both ends of a rectangular strip with a symmetric
parabolic offset. Rendering and pointer inversion use the same offset.
Growing upward translates ink and retains turn beads at the neckline.
Fringe generation uses last-tier tips only and skips existing strands.
Each operation records one geometry and color change without a format bump.

## Connection proposals

For disconnected painted endpoints, Connections::bridge runs Dijkstra
with lexicographic costs (empty positions, steps). Automatic search seeds
every point in the selected component and stops at the first painted point
outside it. Each incoming edge has the same cost for a given destination.
The inspector retains a preview for one editor revision. Acceptance inserts
only the missing points via a single Fragment, independent of mirror mode.
Neither the route nor the suggestion is stored in the project file.

The single-bead scan groups boundary contacts by empty position and
deduplicates adjacent component IDs. Candidates join at least two components.
The inspector sorts by descending component count, then row and column.
Navigation requests a one-time pan for off-screen positions and reuses
the revision-bound fragment insertion.

## Local motif library

Each named entry is a v3 project under the local data directory in motifs/.
Project::selection includes only selected ink and keeps the source grid,
strand geometry and palette for validation. Save uses a temporary file with
persist_noclobber. The library lists regular files with a fixed name prefix
and loads only the current result through the existing bounded project loader.
The preview and insertion share a motif cached by selection, palette mode
and target revision. RGB matching uses the photo sampling distance with
article codes as a tie breaker. Index mode preserves palette letters.
Insertion reuses the selection placement and undo logic.

## Manual thread walk

route.rs holds the ordered painted points, visit counts, proposed segment
and independent undo boundaries for a single drawing revision. Nonadjacent
clicks reuse Connections::path and require explicit acceptance. Repeated
visits are valid. No thread capacity, technique or fastening is inferred.
The inspector keeps this state across tab switches and invalidates it on
revision changes and document replacement. Copying exports row-local
one-based positions, including empty sites, and per-point pass numbers.

Explicit local saves write confirmed segments atomically under routes/ in
the local data directory. The filename uses the same canonical path and
saved project digest as reading bookmarks. The payload contains integer lattice coordinates in action order and an
optional weaving cursor. It contains no project names, paths or colors. The reader enforces an 8 MiB
limit and checks each step against the painted graph before installing the
whole walk. Reopening the thread panel restores the last saved walk, with
undo boundaries. Pending suggestions and redo history remain transient.
