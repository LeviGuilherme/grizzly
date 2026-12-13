# Contract: pull request description

The conformance check reads these parts of the description. The template prefills them.

```markdown
Path: full | short | release
Backlog: FEAT-012, BUG-003
Spec: specs/NNN-slug

I agree to the Contributor License Agreement in CONTRIBUTING.md.
```

- `Path:` is required, case-insensitive, first match wins.
- Backlog ids are found anywhere in the description (`(FEAT|BUG|IMP|ADJ)-\d+`).
- The agreement sentence is matched exactly, ignoring surrounding whitespace.

## Rules by path

| Path | Changed files under `src/`, `installer/`, `editors/`, `install.sh` | Required |
| --- | --- | --- |
| full | yes | A changed `specs/NNN-slug/` with `spec.md`, `plan.md`, `tasks.md`; a changed `docs/plans/*.md`; no open clarification marker of Spec Kit in the spec (the same test gate 3 runs) |
| full | no | A changed `specs/NNN-slug/` or `docs/plans/*.md` |
| short | any | A backlog id |
| release | any | Base `main`, head `dev` |
| any | a file added in `src/` | A changed `docs/adr/*.md` or `docs/architecture/compiler.md` |
