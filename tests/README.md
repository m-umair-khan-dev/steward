<!--
SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Tests

Everything runs in Docker through `make` (AGENTS.md rule 3). Only Docker with
Compose and `make` are needed on the host.

| Command | What runs | Time |
|---|---|---|
| `make lint` | Formatting, clippy, script and Compose checks | a few minutes |
| `make test` | Unit and integration tests (Rust, `cargo nextest`) | a few minutes |
| `make e2e` | End-to-end scenarios: the real app, driven through D-Bus and the accessibility tree | the longest; see below |
| `make check` | All three: the gate | |

## End-to-end tests

Each scenario starts its own D-Bus session, a headless compositor (mutter,
ADR 0002) and Steward, against a fresh copy of the fake home folder
(`harness/`). Nothing is shared between scenarios, so one can't break
another, but each pays for a start-up. There are several hundred, so the
suite takes a long time unless the machine helps. Two settings let it:

| Setting | `make e2e …` | `.env` | Values | Default |
|---|---|---|---|---|
| Parts side by side | `jobs=4` | `E2E_JOBS=4` | `1`, a number, or `auto` | `1` |
| What draws | `gpu=intel` | `E2E_GPU=intel` | `off`, `auto`, `intel`, `amd`, `nvidia` | `off` |

A value given to `make` wins over `.env`. Set them in `.env` once per machine
(`.env` is not committed), and leave both at their defaults on CI.

Useful filters: `k=E0_03` (one scenario, pytest `-k`), `mark="not slow"`,
`shard=2/4` (one part of four, as CI runs it).

### Parts side by side (`jobs`)

The suite is split into parts balanced by each scenario's measured time
(`e2e/durations.json`), the same split CI uses across its runners. Each part
runs in its own container, with its own screen, home folder and `/tmp`, so
they can't see each other. The app is built once, before the parts start.

- Each part's output goes to `artifacts/e2e/part-N-of-M.log`, and its summary
  to `artifacts/e2e/junit-N.xml`. At the end, `make e2e` prints each part's
  result and its failed scenarios. Failure details are in
  `artifacts/e2e/<test-id>/`, as always.
- `jobs=auto` takes half the processor's cores, at most one part per 2 GB of
  free memory, and at most 6.
- A part keeps about one core busy. More parts than half the cores makes
  scenarios that wait for animations or timers slower than their timeouts
  allow, and they fail for no real reason.
- A laptop that gets hot slows down under a long run. If timings matter
  (`make perf`), run with `jobs=1`.

### What draws (`gpu`)

Without a GPU, Qt and the compositor draw on the processor (Mesa's llvmpipe).
That's the path CI tests, and it's the slowest: measured on a Dell Precision
7560 (2026-12-31), Steward's window appeared in 1.66 s with llvmpipe, 0.73 s on
its Intel GPU and 1.13 s on its NVIDIA GPU, and used about 3× the processor
time on llvmpipe.

| Value | Uses | Needs on the host |
|---|---|---|
| `off` | The processor (llvmpipe) | Nothing |
| `auto` | Mesa on `/dev/dri` if there is a render node, else the processor | Nothing |
| `intel`, `amd` | Mesa on `/dev/dri` (any GPU Mesa drives, including nouveau) | `/dev/dri/renderD*` |
| `nvidia` | The NVIDIA driver | The NVIDIA Container Toolkit with CDI |

On a machine with two GPUs, `intel`/`amd` lets Mesa choose (normally the one
that drives the screen); `nvidia` draws on the NVIDIA one. The integrated GPU
is usually the better choice: it was faster here and keeps the discrete GPU
asleep.

The container's user joins the group that owns the render nodes on the host
(`render` on Ubuntu), found by `docker/scripts/e2e-run`, so nothing has to be
changed on the host.

#### NVIDIA

Install the NVIDIA Container Toolkit and generate its CDI description:

```bash
sudo nvidia-ctk cdi generate --output=/etc/cdi/nvidia.yaml
nvidia-ctk cdi list        # must show nvidia.com/gpu=all
```

Docker 25 and later read CDI devices. `make e2e gpu=nvidia` stops with an
explanation if the toolkit is missing.

#### Checking which GPU drew

```bash
make e2e k=E0_03 gpu=intel
```

The run ends with a line such as `drawn by: Mesa Intel(R) UHD Graphics (TGL
GT1) (1 app starts)`: the renderer Qt reported in each app's log. Look for
`llvmpipe` (the processor), `Mesa Intel(R) …`, `AMD …` or `NVIDIA …`. The
compositor's log (`compositor.log`) says `Created gbm renderer for
'/dev/dri/renderD…'` on a GPU and `surfaceless renderer without GPU` without.

### Setting up a new machine

1. `make init`
2. See what it has: `ls /dev/dri` (render nodes mean a GPU Docker can use),
   `nproc`, `free -g`, and for NVIDIA `nvidia-ctk cdi list`.
3. Put the settings in `.env`, for example:

   | Machine | `.env` |
   |---|---|
   | Laptop with an Intel or AMD GPU, 8 cores | `E2E_JOBS=4`, `E2E_GPU=intel` |
   | Desktop with only an NVIDIA GPU (toolkit installed) | `E2E_JOBS=auto`, `E2E_GPU=nvidia` |
   | Virtual machine or server without a GPU | `E2E_JOBS=auto`, `E2E_GPU=off` |
   | Docker Desktop (macOS, Windows) | `E2E_JOBS=2`, `E2E_GPU=off` (no `/dev/dri` in its VM) |

4. Run one scenario with the GPU and check the renderer (above), then the
   whole suite.

### The processor path stays tested

The GPU and parallel parts change how fast the suite runs, not what it
checks. CI runs every scenario with `gpu=off`, so software rendering, the
path a virtual machine or a computer without a working GPU driver takes,
stays covered. Before saying a scenario passes, it must pass on CI as well.
If a scenario passes with one renderer and fails with another, that's a bug
to fix (in the app or the scenario), not a reason to choose the renderer.
