// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The job queue: requests wait their turn and run on a few worker threads,
//! and each job can be watched and cancelled. Pivot's window, its D-Bus
//! service and any app that embeds Pivot share one queue, so a job started
//! one way shows up everywhere.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::job::{Cancel, JobResult, Request, Runner, State};
use crate::uri;

pub type JobId = u64;

/// A job's state, as the `Pivot1.Job` `State` property names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn as_str(self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Running => "running",
            JobState::Done => "done",
            JobState::Failed => "failed",
            JobState::Cancelled => "cancelled",
        }
    }

    pub fn is_finished(self) -> bool {
        matches!(
            self,
            JobState::Done | JobState::Failed | JobState::Cancelled
        )
    }
}

impl From<State> for JobState {
    fn from(state: State) -> Self {
        match state {
            State::Done => JobState::Done,
            State::Failed => JobState::Failed,
            State::Cancelled => JobState::Cancelled,
        }
    }
}

/// What anyone watching a job can know about it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JobInfo {
    pub id: JobId,
    pub operation: String,
    /// The inputs as `file://` URIs.
    pub inputs: Vec<String>,
    pub state: JobState,
    /// 0 to 1, or `None` while the engine cannot tell.
    pub progress: Option<f64>,
    /// The name of the file being worked on.
    pub detail: String,
    /// Set once, when the job finishes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<JobResult>,
}

#[derive(Debug, Clone)]
pub enum Event {
    Added(JobInfo),
    /// The state or the progress changed.
    Changed(JobInfo),
    /// Sent exactly once per job; `result` is set.
    Finished(JobInfo),
}

type Listener = Arc<dyn Fn(&Event) + Send + Sync>;

/// How many finished jobs are kept, so a slow client can still read one.
const KEEP_FINISHED: usize = 50;
/// Progress is passed on at most this often.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

pub struct Queue {
    shared: Arc<Shared>,
}

struct Shared {
    runner: Runner,
    inner: Mutex<Inner>,
    wake: Condvar,
    listeners: Mutex<Vec<Listener>>,
}

struct Inner {
    next: JobId,
    pending: VecDeque<JobId>,
    jobs: BTreeMap<JobId, Slot>,
    closing: bool,
}

struct Slot {
    info: JobInfo,
    request: Option<Request>,
    cancel: Cancel,
}

impl Queue {
    /// A queue running jobs on `workers` threads (at least one).
    pub fn new(runner: Runner, workers: usize) -> Arc<Queue> {
        let shared = Arc::new(Shared {
            runner,
            inner: Mutex::new(Inner {
                next: 1,
                pending: VecDeque::new(),
                jobs: BTreeMap::new(),
                closing: false,
            }),
            wake: Condvar::new(),
            listeners: Mutex::new(Vec::new()),
        });
        for n in 0..workers.max(1) {
            let shared = Arc::clone(&shared);
            std::thread::Builder::new()
                .name(format!("pivot-job-{n}"))
                .spawn(move || worker(&shared))
                .expect("a job thread starts");
        }
        Arc::new(Queue { shared })
    }

    /// Two workers: enough to keep a long video from blocking a quick
    /// picture, without starving the rest of the computer.
    pub fn with_default_workers(runner: Runner) -> Arc<Queue> {
        Queue::new(runner, 2)
    }

    pub fn runner(&self) -> &Runner {
        &self.shared.runner
    }

    /// Calls `listener` for every event from now on, on the thread that
    /// caused it (a worker, or the caller of `start` and `cancel`).
    pub fn subscribe(&self, listener: impl Fn(&Event) + Send + Sync + 'static) {
        lock(&self.shared.listeners).push(Arc::new(listener));
    }

    pub fn start(&self, request: Request) -> JobId {
        let info = {
            let mut inner = lock(&self.shared.inner);
            let id = inner.next;
            inner.next += 1;
            let info = JobInfo {
                id,
                operation: request.operation.0.clone(),
                inputs: request.inputs.iter().map(|p| uri::from_path(p)).collect(),
                state: JobState::Queued,
                progress: Some(0.0),
                detail: String::new(),
                result: None,
            };
            inner.jobs.insert(
                id,
                Slot {
                    info: info.clone(),
                    request: Some(request),
                    cancel: Cancel::default(),
                },
            );
            inner.pending.push_back(id);
            prune(&mut inner);
            info
        };
        self.shared.wake.notify_one();
        self.shared.emit(&Event::Added(info.clone()));
        info.id
    }

    /// Stops a job: a queued one at once, a running one as soon as its
    /// engine stops. False when there is no such job or it has finished.
    pub fn cancel(&self, id: JobId) -> bool {
        let finished = {
            let mut inner = lock(&self.shared.inner);
            let Some(slot) = inner.jobs.get_mut(&id) else {
                return false;
            };
            match slot.info.state {
                JobState::Queued => {
                    slot.request = None;
                    slot.info.state = JobState::Cancelled;
                    slot.info.result = Some(JobResult::cancelled());
                    let info = slot.info.clone();
                    inner.pending.retain(|p| *p != id);
                    Some(info)
                }
                JobState::Running => {
                    slot.cancel.cancel();
                    None
                }
                _ => return false,
            }
        };
        if let Some(info) = finished {
            self.shared.emit(&Event::Finished(info));
        }
        true
    }

    pub fn job(&self, id: JobId) -> Option<JobInfo> {
        lock(&self.shared.inner)
            .jobs
            .get(&id)
            .map(|s| s.info.clone())
    }

    /// Every job still known, oldest first.
    pub fn jobs(&self) -> Vec<JobInfo> {
        lock(&self.shared.inner)
            .jobs
            .values()
            .map(|s| s.info.clone())
            .collect()
    }
}

impl Drop for Queue {
    /// Running jobs are cancelled and the workers end.
    fn drop(&mut self) {
        let mut inner = lock(&self.shared.inner);
        inner.closing = true;
        for slot in inner.jobs.values() {
            slot.cancel.cancel();
        }
        drop(inner);
        self.shared.wake.notify_all();
    }
}

impl Shared {
    fn emit(&self, event: &Event) {
        let listeners: Vec<Listener> = lock(&self.listeners).clone();
        for listener in listeners {
            listener(event);
        }
    }

    fn update(&self, id: JobId, change: impl FnOnce(&mut JobInfo)) -> Option<JobInfo> {
        let mut inner = lock(&self.inner);
        let slot = inner.jobs.get_mut(&id)?;
        change(&mut slot.info);
        Some(slot.info.clone())
    }
}

fn worker(shared: &Shared) {
    loop {
        let (id, request, cancel, info) = {
            let mut inner = lock(&shared.inner);
            loop {
                if inner.closing {
                    return;
                }
                if let Some(id) = inner.pending.pop_front()
                    && let Some(slot) = inner.jobs.get_mut(&id)
                    && let Some(request) = slot.request.take()
                {
                    slot.info.state = JobState::Running;
                    break (id, request, slot.cancel.clone(), slot.info.clone());
                }
                if inner.pending.is_empty() {
                    inner = shared.wake.wait(inner).unwrap_or_else(|e| e.into_inner());
                }
            }
        };
        shared.emit(&Event::Changed(info));
        let mut last: Option<Instant> = None;
        let result = shared.runner.run(&request, &cancel, &mut |progress, name| {
            if last.is_some_and(|t| t.elapsed() < PROGRESS_EVERY) {
                return;
            }
            last = Some(Instant::now());
            if let Some(info) = shared.update(id, |info| {
                info.progress = progress;
                info.detail = name.to_string();
            }) {
                shared.emit(&Event::Changed(info));
            }
        });
        if let Some(info) = shared.update(id, |info| {
            info.state = result.state.into();
            if result.state == State::Done {
                info.progress = Some(1.0);
            }
            info.result = Some(result);
        }) {
            shared.emit(&Event::Finished(info));
        }
    }
}

/// Keeps the newest finished jobs; never drops a waiting or running one.
fn prune(inner: &mut Inner) {
    let finished: Vec<JobId> = inner
        .jobs
        .iter()
        .filter(|(_, s)| s.info.state.is_finished())
        .map(|(id, _)| *id)
        .collect();
    if finished.len() > KEEP_FINISHED {
        for id in &finished[..finished.len() - KEEP_FINISHED] {
            inner.jobs.remove(id);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panicking listener must not stop every later job.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{self, EngineInfo, Output, Paths, Plan, PlanError, Step};
    use crate::format::Format;
    use crate::place::LocalPlacer;
    use crate::registry::{OperationId, Registry};
    use crate::sandbox::Sandbox;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;

    /// An engine that takes a while: SRT to plain text, slowly.
    struct Slow;

    fn slow_step(input: &Path, out: &Path) -> std::io::Result<()> {
        // Stands in for an engine that is busy for a moment.
        std::thread::sleep(Duration::from_millis(400));
        std::fs::copy(input, out.join("out.txt")).map(|_| ())
    }

    impl engine::Engine for Slow {
        fn id(&self) -> &'static str {
            "slow"
        }
        fn probe(&self) -> Option<EngineInfo> {
            None
        }
        fn conversions(&self, _: &EngineInfo) -> Vec<(Format, Format)> {
            vec![(Format::Srt, Format::Txt)]
        }
        fn plan(&self, _: &EngineInfo, _: Format, _: Format, _: &Paths) -> Result<Plan, PlanError> {
            Ok(Plan {
                steps: vec![Step::Native(Box::new(slow_step))],
                output: Output::File("out.txt".into()),
            })
        }
    }

    fn runner() -> Runner {
        let info = EngineInfo {
            id: "slow",
            program: PathBuf::new(),
            version: "1".into(),
            features: BTreeSet::new(),
        };
        Runner {
            registry: Registry::with_probed(vec![(Box::new(Slow), info)]),
            sandbox: Sandbox::None,
            placer: Box::new(LocalPlacer),
            timeout: Duration::from_secs(60),
        }
    }

    fn srt(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, "1\n00:00:01,000 --> 00:00:02,000\nHi\n").unwrap();
        p
    }

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pivot-queue-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn request(input: PathBuf) -> Request {
        Request {
            operation: OperationId::convert(Format::Txt),
            inputs: vec![input],
            output_folder: None,
            replace_original: false,
            options: Default::default(),
        }
    }

    fn finished(rx: &mpsc::Receiver<Event>, id: JobId) -> JobInfo {
        let deadline = Instant::now() + Duration::from_secs(20);
        while let Ok(event) = rx.recv_timeout(deadline - Instant::now()) {
            if let Event::Finished(info) = event
                && info.id == id
            {
                return info;
            }
        }
        panic!("job {id} did not finish");
    }

    fn watched(queue: &Queue) -> mpsc::Receiver<Event> {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        queue.subscribe(move |e| {
            let _ = lock(&tx).send(e.clone());
        });
        rx
    }

    #[test]
    fn a_job_runs_and_says_so_in_order() {
        let d = temp("run");
        let queue = Queue::new(runner(), 1);
        let rx = watched(&queue);
        let id = queue.start(request(srt(&d, "a.srt")));
        let mut seen = vec![];
        let info = loop {
            match rx.recv_timeout(Duration::from_secs(20)).expect("an event") {
                Event::Finished(info) => break info,
                Event::Added(i) | Event::Changed(i) => seen.push(i.state),
            }
        };
        assert_eq!(seen.first(), Some(&JobState::Queued));
        assert!(seen.contains(&JobState::Running));
        assert_eq!(info.id, id);
        assert_eq!(info.state, JobState::Done);
        assert_eq!(info.progress, Some(1.0));
        assert!(d.join("a.txt").exists());
        assert_eq!(queue.job(id).unwrap().state, JobState::Done);
    }

    #[test]
    fn a_waiting_job_is_cancelled_at_once_and_never_runs() {
        let d = temp("cancel");
        let queue = Queue::new(runner(), 1);
        let rx = watched(&queue);
        let first = queue.start(request(srt(&d, "a.srt")));
        let second = queue.start(request(srt(&d, "b.srt")));
        assert!(queue.cancel(second));
        let info = finished(&rx, second);
        assert_eq!(info.state, JobState::Cancelled);
        assert_eq!(info.result.unwrap().state, State::Cancelled);
        assert_eq!(finished(&rx, first).state, JobState::Done);
        assert!(!d.join("b.txt").exists(), "the cancelled job never ran");
        assert!(!queue.cancel(second), "a finished job cannot be cancelled");
        assert!(!queue.cancel(999));
    }

    #[test]
    fn two_workers_run_two_jobs_at_once() {
        let d = temp("two");
        let queue = Queue::new(runner(), 2);
        let rx = watched(&queue);
        let started = Instant::now();
        let a = queue.start(request(srt(&d, "a.srt")));
        let b = queue.start(request(srt(&d, "b.srt")));
        // Either may finish first: wait for both from one stream of events.
        let mut waiting = BTreeSet::from([a, b]);
        let deadline = Instant::now() + Duration::from_secs(20);
        while !waiting.is_empty() {
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Event::Finished(info)) => {
                    waiting.remove(&info.id);
                }
                Ok(_) => {}
                Err(_) => panic!("jobs {waiting:?} did not finish"),
            }
        }
        // Each takes 400 ms; one after the other would take 800.
        assert!(started.elapsed() < Duration::from_millis(750));
    }

    #[test]
    fn old_finished_jobs_are_forgotten_but_never_waiting_ones() {
        let mut inner = Inner {
            next: 1,
            pending: VecDeque::new(),
            jobs: BTreeMap::new(),
            closing: false,
        };
        for id in 1..=(KEEP_FINISHED as u64 + 5) {
            inner.jobs.insert(
                id,
                Slot {
                    info: JobInfo {
                        id,
                        operation: String::new(),
                        inputs: vec![],
                        state: if id == 1 {
                            JobState::Queued
                        } else {
                            JobState::Done
                        },
                        progress: None,
                        detail: String::new(),
                        result: None,
                    },
                    request: None,
                    cancel: Cancel::default(),
                },
            );
        }
        prune(&mut inner);
        assert!(inner.jobs.contains_key(&1), "a waiting job stays");
        let done = inner
            .jobs
            .values()
            .filter(|s| s.info.state.is_finished())
            .count();
        assert_eq!(done, KEEP_FINISHED);
        assert!(
            !inner.jobs.contains_key(&2),
            "the oldest finished goes first"
        );
    }
}
