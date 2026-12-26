# `tests/fixtures`

Deterministic, offline test fixtures shared by unit, integration, and CLI evaluation suites.

- **Responsibility**: Synthetic short WAV audio clips, sample Markdown/PDF/DOCX/ICS knowledge docs, expected transcript JSON, and golden shorthand-expansion/citation test cases.
- **Allowed Dependencies**: Public/synthetic test assets only.
- **Forbidden Dependencies**: **Never** commit personal meeting recordings, private documents, large binary models, or sensitive data.
- **Files & Naming Convention**: `<scenario>/<name>.{wav,md,pdf,docx,ics,json}` (`kebab-case` scenario directories).
