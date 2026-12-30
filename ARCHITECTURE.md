# Biser OK

The disposable desktop prototype has one binary. The UI owns the viewport, tools
and draft parameters. The grid and stroke history in `src/pattern.rs` operate on
integer lattice coordinates without platform APIs. A shared vertex has one key.
Tiers share a horizontal pitch of 5040 logical units. Each half-span divides exactly into 1 through 9 steps. Each bridge inserts extra beads strictly between adjacent tips. These coordinates are unsuitable as persistent
identifiers when tiers change size. The production workspace will separate
geometry (biser-core), commands (biser-editor), files (biser-io) and UI (biser-app).

## Dependencies

eframe supplies egui, window management and rendering. The prototype selects
Glow and bundled fonts. The links feature opens the releases page on request.
Cargo.lock pins the build.

## Updates

The portable prototype has no network client or self-replacement code.
The proposed Windows channel uses a signed x64 MSIX and Windows App Installer.
The template in `packaging/windows` is not an installable feed yet.

For each stable release, render the template with an XML writer. TAG is a
stable Cargo version without v, VERSION is the same version with a fourth
component of zero, and PUBLISHER is the certificate subject. Match the package
identity and architecture exactly. Keep signing keys outside Git. Publish the
signed package, corresponding source and license with the descriptor in one
GitHub release. Keep the descriptor URL stable and the package URL versioned.
Verify GitHub redirects and content types on Windows before enabling the feed.
If incompatible, host the descriptor at a stable HTTPS endpoint with the
correct MIME type. Test installation, upgrade across two signed versions,
offline startup, rejection of tampered packages and retention of user files.
Only installations made through the descriptor are intended to auto-update.

## Sample sizing

The prototype sizes a new grid using measured pitches in tenths of a millimeter.
Mesh length follows columns, loom length follows rows. Add the clasp once on
that axis. The UI offers whole counts on either side of the target, subject
to the prototype grid limits. It does not resize an existing painting.
