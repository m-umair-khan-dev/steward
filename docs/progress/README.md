# Progress, phase by phase

The detail behind [docs/PROGRESS.md](../PROGRESS.md), which is the overview
to read first.

- `phase-NN-….md`: one file per phase. A table row per task: its ID (used
  in commit messages, `P14-T65: …`), the task, its status, and notes on what
  was done, what was measured and why. A task is done when its status starts
  with "done".
- `human-checks.md`: what waits for a person (real hardware, a real desktop
  session, a naming or legal decision, or a secret).

After changing a file here, run `python3 tests/tools/progress_summary.py` to
refresh the overview's tables; `make lint` checks that they are current.
