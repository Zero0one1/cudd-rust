# Review queue for destructive scripts

Subagents NEVER delete files or stop processes themselves, not even with a Python script. Instead:

1. Write a Python script here named `<agent>-<short-purpose>.py`. It must:
   - list explicit absolute paths or PIDs (no globbing outside one named directory);
   - print what it would do when given `--dry-run`;
   - refuse to touch anything outside `/utils/trans_proj/.temp/`, unless clearly justified.
2. Put a matching `<agent>-<short-purpose>.md`: why it's needed and what it affects.
3. Continue with other work; don't wait. The manager reviews the queue on every tick, runs only
   approved scripts (`python3 -I`), and moves them to `done/` or `rejected/` with a note.
