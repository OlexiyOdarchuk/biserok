# Working on Biser OK

Read ARCHITECTURE.md and the relevant design notes before changing behavior.
Keep the prototype disposable. Keep geometry and editing logic independent of
egui, I/O and the OS. Use Rust 2024. Explain new dependencies in ARCHITECTURE.md.
Do not use unsafe, unwrap, expect, panic or unchecked indexing in production.
Handle errors explicitly. Use Ukrainian UI text and English code comments.

For deterministic changes write tests first, derive expectations independently,
check the failing case, implement and recheck. Include boundaries and invariants.
Run focused tests during development. Follow CONTRIBUTING.md before submitting.
Keep documentation current in the same branch. Discuss changes to scope, file
formats or update trust with the owner. Never commit credentials or signing keys.
