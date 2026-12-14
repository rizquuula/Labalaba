pub mod domain;
pub mod application;
pub mod infrastructure;
pub mod interface;
pub mod cleanup;

pub use cleanup::{
    cleanup, daemon_health, purge_user_data, stop_running_daemon,
};

use std::sync::Arc;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;
use labalaba_shared::api::{AppSettings, LogEntry, UpdateInfo};
use labalaba_shared::task::TaskId;
use infrastructure::{
    persistence::yaml_repository::YamlTaskRepository,
    process::spawner::OsProcessSpawner,
    process::liveness::{expected_process_stem, is_task_process_alive, task_process_state, ProcessState},
    scheduler::cron_scheduler::CronScheduler,
    updater::github_updater::GithubUpdater,
    state::AppState,
    log::file_writer::LogFileWriter,
};
use application::task::start_task::StartTask;
use application::update::check_update::CheckUpdate;
use domain::scheduler::service::SchedulerService;

/// Marker file that opts an installation into portable mode. Its presence next
/// to the executable — not its contents — is what activates the mode.
pub const PORTABLE_MARKER: &str = "labalaba.portable";

/// Subdirectory of the executable's directory used as the data dir in portable mode.
pub const PORTABLE_DATA_SUBDIR: &str = "data";

/// Directory the portable marker is looked for in: the directory holding the
/// running executable. `labalaba-gui` and `labalaba-daemon` are installed side
/// by side, so both processes resolve the same directory and therefore agree.
///
/// `None` on platforms where writing next to the executable is unsafe, which
/// disables portable mode entirely there:
/// - **macOS**: the executable lives inside `Labalaba.app/Contents/MacOS/`.
///   Writing there breaks the code signature and is wiped on update.
/// - **Linux**: an AppImage mounts read-only at a fresh `/tmp/.mount_*` path on
///   every launch (so the marker could neither be written nor resolve to a
///   stable location), and a `.deb` installs to root-owned `/usr/bin`.
///
/// The gate lives here, in resolution, rather than only in the UI: a marker
/// carried over by a backup or a file sync must not silently activate a mode
/// that breaks the bundle.
#[cfg(target_os = "windows")]
pub fn portable_marker_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(Path::to_path_buf)
}

#[cfg(not(target_os = "windows"))]
pub fn portable_marker_dir() -> Option<PathBuf> {
    None
}

/// Whether portable mode is currently active for this installation.
pub fn is_portable_active() -> bool {
    portable_marker_dir()
        .map(|d| d.join(PORTABLE_MARKER).exists())
        .unwrap_or(false)
}

/// The data dir portable mode would use, or `None` where it is unsupported.
pub fn portable_data_dir() -> Option<PathBuf> {
    portable_marker_dir().map(|d| d.join(PORTABLE_DATA_SUBDIR))
}

/// The platform per-user data dir, i.e. where data lives when portable mode is off.
pub fn platform_data_dir() -> PathBuf {
    dirs::data_dir()
        .map(|d| d.join("labalaba"))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The resolution rule behind [`data_dir`], as a pure function of its inputs.
///
/// Split out so it can be tested without touching process-global state:
/// `data_dir` reads an env var and `current_exe`, and cargo runs tests as
/// threads in a single process, so a test that set the env var would race every
/// other test.
pub(crate) fn resolve_data_dir(
    env: Option<&str>,
    exe_dir: Option<&Path>,
    platform: Option<PathBuf>,
) -> PathBuf {
    if let Some(val) = env {
        if !val.is_empty() {
            return PathBuf::from(val);
        }
    }
    if let Some(dir) = exe_dir {
        if dir.join(PORTABLE_MARKER).exists() {
            return dir.join(PORTABLE_DATA_SUBDIR);
        }
    }
    platform
        .map(|d| d.join("labalaba"))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Base directory for all data files (`tasks.yaml`, `settings.yaml`, `logs/`).
///
/// Resolution order:
/// 1. `LABALABA_DATA_DIR` env var — when set and non-empty, use it as-is.
///    The Makefile sets this to the repo root for `make dev`; dev behaviour is unchanged.
/// 2. Portable mode: `{exe_dir}/data`, when `{exe_dir}/labalaba.portable` exists.
///    Opt-in, because the default install dir (`C:\Program Files\Labalaba`) is not
///    writable without elevation while the daemon runs unelevated. See
///    [`portable_marker_dir`] for the platforms this is available on.
/// 3. Platform per-user data directory joined with `"labalaba"`:
///    - Linux:   `~/.local/share/labalaba`
///    - macOS:   `~/Library/Application Support/labalaba`
///    - Windows: `%APPDATA%\labalaba`
/// 4. `.` (current working directory) — only if `dirs::data_dir()` returns `None`
///    (unusual; should not happen on a normal installation).
///
/// **Deliberately not cached.** Toggling portable mode writes the marker and
/// then expects the very next `data_dir()` call in the same process to observe
/// the new location — a `OnceLock` here would pin the pre-toggle value and
/// silently strand the switch half-applied.
pub fn data_dir() -> PathBuf {
    let env_val = std::env::var("LABALABA_DATA_DIR").ok();
    resolve_data_dir(
        env_val.as_deref(),
        portable_marker_dir().as_deref(),
        dirs::data_dir(),
    )
}

/// Copy a file from `src` to `dst`, creating parent directories as needed.
/// Returns `false` (but does not abort) if `dst` already exists — never overwrites.
fn copy_file_best_effort(src: &Path, dst: &Path) -> bool {
    if dst.exists() {
        return false;
    }
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::copy(src, dst) {
        Ok(_) => true,
        Err(e) => {
            tracing::warn!("migrate: failed to copy {} → {}: {}", src.display(), dst.display(), e);
            false
        }
    }
}

/// Recursively copy all files from `src_dir` into `dst_dir`, preserving relative
/// paths. Skips any entry that already exists at the destination (never overwrites).
fn copy_dir_recursive_best_effort(src_dir: &Path, dst_dir: &Path) {
    let entries = match std::fs::read_dir(src_dir) {
        Ok(e) => e,
        Err(e) => {
            tracing::warn!("migrate: cannot read dir {}: {}", src_dir.display(), e);
            return;
        }
    };
    for entry in entries.flatten() {
        let src_path = entry.path();
        let rel = match src_path.strip_prefix(src_dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let dst_path = dst_dir.join(rel);
        if src_path.is_dir() {
            copy_dir_recursive_best_effort(&src_path, &dst_path);
        } else {
            copy_file_best_effort(&src_path, &dst_path);
        }
    }
}

/// Migrate data files from a legacy directory to the new platform-standard location.
///
/// Conditions required for migration to run:
/// - `legacy_dir` ≠ `target` (different directories).
/// - `target/tasks.yaml` does NOT exist (target is fresh).
/// - `legacy_dir/tasks.yaml` DOES exist (there is something to migrate).
///
/// What gets copied (best-effort; failures are logged as warnings, never fatal):
/// - `tasks.yaml`
/// - `settings.yaml` (if present)
/// - `logs/` directory (recursively, if present)
///
/// Files are **copied**, not moved.  Existing files in `target` are never overwritten.
pub fn migrate_legacy_data_dir(legacy_dir: &Path, target: &Path) {
    // No-op: same directory.
    if legacy_dir == target {
        return;
    }

    let legacy_tasks = legacy_dir.join("tasks.yaml");
    let target_tasks = target.join("tasks.yaml");

    // Only migrate when there is something in the legacy location and the target is clean.
    if !legacy_tasks.exists() || target_tasks.exists() {
        return;
    }

    tracing::info!(
        "Migrating data from legacy location {} → {}",
        legacy_dir.display(),
        target.display()
    );

    if let Err(e) = std::fs::create_dir_all(target) {
        tracing::warn!("migrate: could not create target dir {}: {}", target.display(), e);
        return;
    }

    // tasks.yaml
    if copy_file_best_effort(&legacy_tasks, &target_tasks) {
        tracing::info!("migrate: copied tasks.yaml");
    }

    // settings.yaml (optional)
    let legacy_settings = legacy_dir.join("settings.yaml");
    if legacy_settings.exists() {
        if copy_file_best_effort(&legacy_settings, &target.join("settings.yaml")) {
            tracing::info!("migrate: copied settings.yaml");
        }
    }

    // logs/ directory (optional)
    let legacy_logs = legacy_dir.join("logs");
    if legacy_logs.is_dir() {
        let target_logs = target.join("logs");
        copy_dir_recursive_best_effort(&legacy_logs, &target_logs);
        tracing::info!("migrate: copied logs/");
    }
}

/// Resolve a path that may be relative (e.g. "./tasks.yaml") against a base dir.
///
/// `config_path` and `log_dir` in settings are relative to the **data dir**, not
/// to the CWD — the daemon is spawned with no `current_dir()`, so it inherits
/// the GUI's. Always come through here (or read the already-resolved path off
/// the component that owns it) rather than using the raw setting.
pub fn resolve(base: &Path, p: &str) -> PathBuf {
    let path = Path::new(p);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(p.trim_start_matches("./"))
    }
}

/// What [`copy_data_dir_for_switch`] actually did, so the UI can tell the user
/// rather than leaving them to guess which data set the daemon came up on.
#[derive(Debug, Default, Clone)]
pub struct SwitchReport {
    pub copied_tasks: bool,
    pub copied_settings: bool,
    /// The destination already held a `tasks.yaml`, so nothing was overwritten
    /// and *that* file — not the source's — is what the daemon will load.
    pub target_had_data: bool,
    /// `config_path` is absolute, so the task file lives outside the data dir
    /// and was deliberately left where it is.
    pub skipped_absolute_config: Option<PathBuf>,
    /// `log_dir` is absolute; same reasoning.
    pub skipped_absolute_logs: Option<PathBuf>,
}

/// Copy a data set between two bases when switching portable mode on or off.
///
/// Semantics match [`migrate_legacy_data_dir`]: files are **copied**, never
/// moved, and an existing file at the destination is never overwritten. The
/// source is left fully intact as a fallback.
///
/// It is a separate function rather than a call to `migrate_legacy_data_dir`
/// because that one gates the *entire* migration on `src/tasks.yaml` existing.
/// With an absolute `config_path` the task file is not at `src/tasks.yaml`, so
/// that gate would skip everything — `settings.yaml` included — and the daemon
/// would restart on `AppSettings::default()`, silently reverting the user's
/// port and pointing at an empty task file.
///
/// `daemon.token` is never copied: `load_or_create_token` reuses an existing
/// token file, so a stale one at the destination would win over the live one.
/// Letting each base mint its own token is both simpler and safer.
pub fn copy_data_dir_for_switch(src: &Path, dst: &Path, settings: &AppSettings) -> SwitchReport {
    let mut report = SwitchReport::default();
    if src == dst {
        return report;
    }

    if let Err(e) = std::fs::create_dir_all(dst) {
        tracing::warn!("switch: could not create target dir {}: {}", dst.display(), e);
        return report;
    }

    report.target_had_data = resolve(dst, &settings.config_path).exists();

    // settings.yaml — unconditional, so a custom daemon_port survives the switch
    // even when config_path points somewhere else entirely.
    let src_settings = src.join("settings.yaml");
    if src_settings.exists() {
        report.copied_settings = copy_file_best_effort(&src_settings, &dst.join("settings.yaml"));
    }

    // tasks.yaml — only when config_path is relative to the data dir. An
    // absolute path is a location the user pinned on purpose; relocating it
    // would move data out from under them.
    if Path::new(&settings.config_path).is_absolute() {
        report.skipped_absolute_config = Some(PathBuf::from(&settings.config_path));
    } else {
        let src_tasks = resolve(src, &settings.config_path);
        if src_tasks.exists() {
            report.copied_tasks =
                copy_file_best_effort(&src_tasks, &resolve(dst, &settings.config_path));
        }
    }

    // logs/ — same rule.
    if Path::new(&settings.log_dir).is_absolute() {
        report.skipped_absolute_logs = Some(PathBuf::from(&settings.log_dir));
    } else {
        let src_logs = resolve(src, &settings.log_dir);
        if src_logs.is_dir() {
            copy_dir_recursive_best_effort(&src_logs, &resolve(dst, &settings.log_dir));
        }
    }

    // autostart.pending is *moved*, not copied. It is a one-shot instruction to
    // the next launch, and the next launch reads the new base. Leaving a copy
    // behind would let it fire again at an arbitrary later time if the user ever
    // switches back.
    let src_pending = src.join("autostart.pending");
    if src_pending.exists() {
        copy_file_best_effort(&src_pending, &dst.join("autostart.pending"));
        if let Err(e) = std::fs::remove_file(&src_pending) {
            tracing::warn!("switch: could not remove {}: {}", src_pending.display(), e);
        }
    }

    tracing::info!(
        "switch: copied data {} → {} (tasks: {}, settings: {}, target had data: {})",
        src.display(),
        dst.display(),
        report.copied_tasks,
        report.copied_settings,
        report.target_had_data
    );

    report
}

/// Check if a process with the given PID is still alive AND (best effort)
/// belongs to a task whose process image stem is `expected_stem`.
///
/// `expected_stem` should come from
/// [`infrastructure::process::liveness::expected_process_stem`]. When it is
/// `None` (no usable executable name) this degrades to a plain liveness check.
/// The identity check is conservative: on platforms where identity can be
/// determined, a recycled PID running a *different* process is reported as not
/// running, so recovery marks the task Crashed rather than later killing a
/// stranger.
pub fn is_process_running(pid: u32, expected_stem: Option<&str>) -> bool {
    is_task_process_alive(pid, expected_stem)
}

/// Load settings from `{data_dir}/settings.yaml`, falling back to defaults.
pub async fn load_settings() -> (AppSettings, String) {
    let base = data_dir();
    let settings_path = base.join("settings.yaml");
    let settings_path_str = settings_path.to_string_lossy().to_string();
    
    if settings_path.exists() {
        if let Ok(contents) = tokio::fs::read_to_string(&settings_path).await {
            if let Ok(s) = serde_yaml::from_str::<AppSettings>(&contents) {
                return (s, settings_path_str);
            }
        }
    }
    (AppSettings::default(), settings_path_str)
}

/// Prefer the active listener when a new port has been saved but the daemon
/// has not restarted yet. A file left behind after a crash is only a hint.
pub async fn connection_port() -> u16 {
    let configured = load_settings().await.0.daemon_port;
    let recorded = tokio::fs::read_to_string(data_dir().join("daemon.port"))
        .await
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok());
    if let Some(port) = recorded.filter(|p| *p != configured) {
        if daemon_health(port).await.is_some() {
            return port;
        }
    }
    configured
}

/// Initialize the full daemon AppState, recover task states, and spawn the restart loop.
///
/// `log_event_callback` — when `Some`, called for every log line produced by managed tasks.
/// Pass `None` for the standalone daemon (which streams via WebSocket instead).
/// `update_event_callback` — when `Some`, called when an update is available.
pub async fn init_app_state(
    log_event_callback: Option<Arc<dyn Fn(LogEntry) + Send + Sync + 'static>>,
    update_event_callback: Option<Arc<dyn Fn(UpdateInfo) + Send + Sync + 'static>>,
) -> anyhow::Result<Arc<AppState>> {
    let base = data_dir();

    // Ensure the data directory exists before anything tries to read from it.
    if let Err(e) = std::fs::create_dir_all(&base) {
        tracing::warn!("Could not create data directory {}: {}", base.display(), e);
    }

    // One-time migration: only when not in dev/override mode (env var unset).
    let env_val = std::env::var("LABALABA_DATA_DIR").unwrap_or_default();
    if env_val.is_empty() {
        if let Ok(cwd) = std::env::current_dir() {
            migrate_legacy_data_dir(&cwd, &base);
        }
    }

    let (settings, settings_path) = load_settings().await;

    let (restart_tx, restart_rx) = mpsc::channel::<TaskId>(64);

    let log_writer = LogFileWriter::new(
        resolve(&base, &settings.log_dir),
        settings.log_max_file_size_mb,
        settings.log_max_rotated_files,
    );
    log_writer.init_dir().await?;
    // Bound how long a buffered line can sit unwritten. Without this, a task that
    // logs at startup and then goes quiet never triggers another `write`, so the
    // flush policy's time check never runs and its log file stays empty.
    log_writer.spawn_flusher();

    let auth_token = infrastructure::auth::token::load_or_create_token(&base)?;

    let config_path = resolve(&base, &settings.config_path);
    let repo = Arc::new(YamlTaskRepository::new(config_path));
    let spawner = Arc::new(OsProcessSpawner);
    let updater = Arc::new(GithubUpdater::new());
    let state = AppState::new(repo, spawner, updater, settings.clone(), settings_path.clone(), restart_tx, log_writer, log_event_callback, update_event_callback, auth_token);

    let scheduler = Arc::new(
        CronScheduler::new(Arc::downgrade(&state))
    );
    let _ = state.scheduler.set(scheduler);

    // Save settings to file if it doesn't exist
    if !std::path::Path::new(&settings_path).exists() {
        if let Err(e) = state.save_settings().await {
            tracing::warn!("Failed to save initial settings: {}", e);
        }
    }

    recover_task_states(Arc::clone(&state)).await;
    schedule_existing_tasks(&state).await;
    tokio::spawn(restart_loop(restart_rx, Arc::clone(&state)));

    // Always spawn the update checker; it re-reads `auto_check_updates` each
    // cycle and skips (but stays alive) while disabled, so toggling the setting
    // at runtime takes effect without a restart.
    let callback = state.update_event_callback.clone();
    spawn_update_checker(Arc::clone(&state), callback);

    Ok(state)
}

/// Schedule all tasks that have a cron expression defined.
/// Called once after `recover_task_states` so tasks whose cron fires while the
/// daemon was down are not retroactively triggered — they simply wait for the
/// next scheduled instant. A single invalid expression is logged and skipped so
/// it never prevents other tasks from being scheduled.
async fn schedule_existing_tasks(state: &Arc<AppState>) {
    let tasks = match state.task_repo.find_all().await {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!("schedule_existing_tasks: failed to load tasks: {}", e);
            return;
        }
    };
    let Some(scheduler) = state.scheduler.get() else { return };
    for task in tasks {
        if let Some(sched) = task.schedule {
            if let Err(e) = scheduler.schedule(task.id.clone(), &sched.cron).await {
                tracing::warn!(
                    "schedule_existing_tasks: invalid cron for task {}: {}",
                    task.id,
                    e
                );
            }
        }
    }
}

/// Receives restart requests from crashed tasks and re-executes them.
pub async fn restart_loop(mut rx: mpsc::Receiver<TaskId>, state: Arc<AppState>) {
    while let Some(id) = rx.recv().await {
        tracing::info!("Auto-restarting task {}", id);
        let uc = StartTask { state: Arc::clone(&state) };
        if let Err(e) = uc.execute(id.clone()).await {
            tracing::warn!("Auto-restart of {} failed: {}", id, e);
        }
    }
}

/// Interval at which a recovered task's liveness watcher polls the OS.
const RECOVERY_POLL_INTERVAL_SECS: u64 = 2;

/// Recover runtime states for tasks with persisted PIDs on daemon startup.
///
/// For each task with persisted PIDs we re-check liveness *with identity*
/// (guarding against recycled PIDs), prune dead/foreign PIDs from the persisted
/// list, then mark the task Running (with a polling exit watcher attached) or
/// Crashed. Recovered processes' stdout/stderr cannot be re-attached — those
/// pipes died with the previous parent — so logs are not re-streamed.
pub async fn recover_task_states(state: Arc<AppState>) {
    let tasks = match state.task_repo.find_all().await {
        Ok(tasks) => tasks,
        Err(e) => {
            tracing::warn!("Failed to load tasks for recovery: {}", e);
            return;
        }
    };

    for task in tasks {
        if task.pids.is_empty() {
            continue;
        }

        if !try_recover_task(&state, &task).await {
            // A lookup failure is not evidence of an exit. Reserve the task
            // before scheduling cron jobs so nothing starts a second copy.
            state.runtime_states.write().await.entry(task.id.clone()).or_default().mark_starting();
            tracing::warn!("Deferring recovery of {} until its saved PIDs can be verified", task.id);
            let state = Arc::clone(&state);
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(RECOVERY_POLL_INTERVAL_SECS)).await;
                    match state.task_repo.find_by_id(&task.id).await {
                        Ok(Some(current)) => {
                            if try_recover_task(&state, &current).await {
                                return;
                            }
                        }
                        Ok(None) => return,
                        Err(e) => tracing::warn!("Cannot reload {} for recovery: {e}", task.id),
                    }
                }
            });
        }
    }
}

/// False means at least one PID could not be inspected. In that case the
/// entire saved list stays intact until a later retry resolves its ownership.
async fn try_recover_task(state: &Arc<AppState>, task: &domain::task::entity::Task) -> bool {
    let expected_stem = expected_process_stem(task);
    let original_pids = &task.pids;
    let Some(alive_pids) = prune_pids(original_pids, |pid| {
        task_process_state(pid, expected_stem.as_deref())
    }) else {
        return false;
    };

    // Prune the persisted PID list down to verified-alive PIDs so a later
    // Stop never targets a dead or recycled (foreign) PID. Tasks with no
    // survivors get pids = [] persisted.
    if &alive_pids != original_pids {
        let pruned = alive_pids.clone();
        if let Err(e) = state
            .task_repo
            .update_pids(&task.id, Box::new(move |_| pruned))
            .await
        {
            tracing::warn!("Failed to prune stale PIDs for task {}: {}", task.id, e);
            return false;
        }
    }

    {
        let mut states = state.runtime_states.write().await;
        let rt = states.entry(task.id.clone()).or_default();
        if let Some(&pid) = alive_pids.first() {
            rt.mark_running(pid);
        } else {
            rt.mark_crashed(None);
        }
    }

    if let Some(&pid) = alive_pids.first() {
        state.resource_monitor.register_task(task.id.clone(), pid).await;
        tracing::info!(
            "Recovered task {} as Running (pid {}, {} alive PID(s))",
            task.id,
            pid,
            alive_pids.len()
        );
        tokio::spawn(recovery_exit_watcher(
            Arc::clone(state),
            task.id.clone(),
            pid,
            expected_stem,
            task.auto_restart,
        ));
    } else {
        tracing::info!(
            "Recovered task {} as Crashed (no alive PIDs from: {:?})",
            task.id,
            original_pids
        );
    }
    true
}

/// Poll a recovered process until it disappears, then mirror the StartTask exit
/// watcher's crash/restart semantics. Unlike StartTask (which `child.wait()`s a
/// pipe it owns) this can only poll the OS, since the recovered child is not our
/// direct descendant.
///
/// Termination conditions (the watcher stops polling when any holds):
///   * the process is no longer alive/ours — handle exit, then return;
///   * the task's persisted PIDs no longer contain `pid` — another path
///     (Stop/Restart) took over; leave its state alone and return;
///   * the in-memory status moved away from Running and the recorded pid no
///     longer matches `pid` — same reasoning.
async fn recovery_exit_watcher(
    state: Arc<AppState>,
    id: TaskId,
    pid: u32,
    expected_stem: Option<String>,
    auto_restart: bool,
) {
    let interval = std::time::Duration::from_secs(RECOVERY_POLL_INTERVAL_SECS);
    loop {
        tokio::time::sleep(interval).await;

        // Liveness first: the common case is the process is still running, and a
        // plain OS check is far cheaper than re-reading and parsing tasks.yaml.
        // The repo is only consulted once the process is found gone (below).
        match task_process_state(pid, expected_stem.as_deref()) {
            ProcessState::Alive | ProcessState::Unknown => continue,
            ProcessState::Gone => {}
        }

        // The process is gone. Before acting, confirm we still own this PID in
        // the persisted list — if another code path (Stop/Restart) replaced it,
        // this watcher is stale and must stop without touching any state.
        match state.task_repo.find_by_id(&id).await {
            Ok(Some(t)) if t.pids.contains(&pid) => {}
            _ => return,
        }

        // Clear its PID, then apply the same intentional-vs-crash decision
        // StartTask uses.
        let _ = state
            .task_repo
            .update_pids(&id, Box::new(move |pids| {
                pids.into_iter().filter(|&p| p != pid).collect()
            }))
            .await;

        enum Action {
            Intentional,
            Restart(u64),
            CrashedNoRestart,
        }

        let action = {
            let mut states = state.runtime_states.write().await;
            let rt = states.entry(id.clone()).or_default();
            if rt.pid != Some(pid) {
                return;
            }
            state.resource_monitor.unregister_task(&id).await;
            if rt.is_stopping_or_stopped() {
                rt.mark_stopped(None);
                Action::Intentional
            } else if !auto_restart {
                rt.mark_crashed(None);
                Action::CrashedNoRestart
            } else if rt.restart_cap_reached() {
                rt.mark_crashed(None);
                Action::CrashedNoRestart
            } else {
                let delay = rt.register_restart_attempt();
                rt.mark_crashed(None);
                Action::Restart(delay)
            }
        };

        let _ = state.log_writer.close(&id).await;

        match action {
            Action::Intentional => {
                tracing::info!("Recovered task {} exited intentionally", id);
            }
            Action::CrashedNoRestart => {
                tracing::warn!(
                    "Recovered task {} disappeared; auto-restart disabled or retry cap reached",
                    id
                );
            }
            Action::Restart(delay_secs) => {
                tracing::info!(
                    "Recovered task {} disappeared, queuing auto-restart in {}s",
                    id,
                    delay_secs
                );
                tokio::time::sleep(std::time::Duration::from_secs(delay_secs)).await;
                let _ = state.restart_tx.send(id).await;
            }
        }
        return;
    }
}

/// Compute the pruned PID list from an original list and a liveness predicate.
/// Extracted so the recovery pruning logic is unit-testable without spawning
/// real processes. Only PIDs the predicate reports alive are kept, order
/// preserved.
fn prune_pids(original: &[u32], inspect: impl Fn(u32) -> ProcessState) -> Option<Vec<u32>> {
    let mut verified = Vec::new();
    for &pid in original {
        match inspect(pid) {
            ProcessState::Alive => verified.push(pid),
            ProcessState::Gone => {}
            ProcessState::Unknown => return None,
        }
    }
    Some(verified)
}

/// Delay before the first update check runs, giving the frontend time to start.
const UPDATE_CHECK_INITIAL_DELAY_SECS: u64 = 5;
/// Lower bound on the configured update-check interval, so a misconfigured
/// settings value can never hammer GitHub.
const UPDATE_CHECK_MIN_INTERVAL_HOURS: u64 = 1;

/// Spawn a background loop that periodically checks for updates.
///
/// Runs an initial check shortly after startup, then sleeps for
/// `update_check_interval_hours` (re-read from settings each cycle, clamped to a
/// sane minimum) before checking again. The `auto_check_updates` flag is also
/// re-read each cycle: while disabled the loop just sleeps and skips the check,
/// so toggling it at runtime takes effect without a restart. Startup/background
/// check failures only
/// log a warning — they never nag the user. The update callback fires only when
/// the latest version differs from the one already notified this session, so the
/// user is not pestered every interval for the same release.
fn spawn_update_checker(
    state: Arc<AppState>,
    update_callback: Option<Arc<dyn Fn(UpdateInfo) + Send + Sync + 'static>>,
) {
    tokio::spawn(async move {
        let mut last_notified: Option<String> = None;
        tokio::time::sleep(std::time::Duration::from_secs(UPDATE_CHECK_INITIAL_DELAY_SECS)).await;

        loop {
            // Re-read the enable flag each cycle so toggling auto-update off at
            // runtime stops the polling (and toggling it back on resumes it)
            // without a restart. Don't hold the settings lock across the await.
            let (enabled, interval_hours) = {
                let s = state.settings.read().await;
                (
                    s.auto_check_updates,
                    s.update_check_interval_hours.max(UPDATE_CHECK_MIN_INTERVAL_HOURS),
                )
            };

            if !enabled {
                tokio::time::sleep(std::time::Duration::from_secs(interval_hours * 3600)).await;
                continue;
            }

            let uc = CheckUpdate { state: Arc::clone(&state) };
            match uc.execute().await {
                Ok(info) => {
                    if info.available {
                        tracing::info!(
                            "Update available: {} (current: {})",
                            info.latest_version.as_ref().unwrap_or(&"unknown".to_string()),
                            info.current_version
                        );
                        // Store so the frontend can pull it on mount even if it
                        // registered its listener after the event fired.
                        *state.pending_update.write().await = Some(info.clone());

                        let is_new = info.latest_version != last_notified;
                        if is_new {
                            last_notified = info.latest_version.clone();
                            if let Some(cb) = &update_callback {
                                cb(info);
                            }
                        }
                    } else {
                        tracing::debug!("No update available (current: {})", info.current_version);
                    }
                }
                Err(e) => {
                    // Background check: log only, never surface to the user.
                    tracing::warn!("Failed to check for updates: {}", e);
                }
            }

            tokio::time::sleep(std::time::Duration::from_secs(interval_hours * 3600)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::task::repository::TaskRepository;

    use ProcessState::{Alive, Gone, Unknown};

    #[test]
    fn recovery_defers_the_whole_task_on_inconclusive_lookups() {
        assert_eq!(prune_pids(&[10, 20, 30], |pid| match pid {
            10 => Gone,
            20 => Alive,
            _ => Unknown,
        }), None);
        assert_eq!(prune_pids(&[10], |_| Unknown), None);
    }

    #[test]
    fn prune_keeps_only_alive_pids_in_order() {
        let original = vec![10, 20, 30, 40];
        // Treat even PIDs as alive.
        let pruned = prune_pids(&original, |pid| if pid % 20 == 0 { Alive } else { Gone }).unwrap();
        assert_eq!(pruned, vec![20, 40]);
    }

    #[test]
    fn prune_all_dead_yields_empty() {
        let original = vec![1, 2, 3];
        let pruned = prune_pids(&original, |_| Gone).unwrap();
        assert!(pruned.is_empty());
    }

    #[test]
    fn prune_all_alive_is_identity() {
        let original = vec![5, 6, 7];
        let pruned = prune_pids(&original, |_| Alive).unwrap();
        assert_eq!(pruned, original);
    }

    fn task_with_pids(pids: Vec<u32>) -> labalaba_shared::task::TaskConfig {
        labalaba_shared::task::TaskConfig {
            id: TaskId::new(),
            description: "t".to_string(),
            executable: "/bin/true".to_string(),
            arguments: vec![],
            working_directory: None,
            environment: std::collections::HashMap::new(),
            run_as_admin: false,
            auto_restart: false,
            schedule: None,
            startup_delay_ms: 0,
            depends_on: vec![],
            runner_prefix: None,
            pids,
        }
    }

    #[tokio::test]
    async fn pruned_pids_are_persisted_via_update_pids() {
        use crate::application::dto::config_to_task;

        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_path_buf();
        drop(file);
        let repo = YamlTaskRepository::new(path);

        let config = task_with_pids(vec![100, 200, 300]);
        let id = config.id.clone();
        repo.save(&config_to_task(config)).await.unwrap();

        // Simulate recovery deciding only 200 is alive+ours.
        let pruned = prune_pids(&[100, 200, 300], |pid| if pid == 200 { Alive } else { Gone }).unwrap();
        let to_persist = pruned.clone();
        repo.update_pids(&id, Box::new(move |_| to_persist)).await.unwrap();

        let reloaded = repo.find_by_id(&id).await.unwrap().unwrap();
        assert_eq!(reloaded.pids, vec![200]);
    }

    #[tokio::test]
    async fn no_survivors_persists_empty_pids() {
        use crate::application::dto::config_to_task;

        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_path_buf();
        drop(file);
        let repo = YamlTaskRepository::new(path);

        let config = task_with_pids(vec![1, 2]);
        let id = config.id.clone();
        repo.save(&config_to_task(config)).await.unwrap();

        let pruned = prune_pids(&[1, 2], |_| Gone).unwrap();
        let to_persist = pruned.clone();
        repo.update_pids(&id, Box::new(move |_| to_persist)).await.unwrap();

        let reloaded = repo.find_by_id(&id).await.unwrap().unwrap();
        assert!(reloaded.pids.is_empty());
    }

    // --- migration tests ---

    #[test]
    fn migration_copies_files_and_logs_dir() {
        let legacy = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();

        // Populate legacy dir.
        std::fs::write(legacy.path().join("tasks.yaml"), "tasks: []").unwrap();
        std::fs::write(legacy.path().join("settings.yaml"), "version: 1").unwrap();
        let logs_dir = legacy.path().join("logs");
        std::fs::create_dir_all(&logs_dir).unwrap();
        std::fs::write(logs_dir.join("task1.log"), "log line").unwrap();

        // Target starts empty — tasks.yaml must not pre-exist.
        migrate_legacy_data_dir(legacy.path(), target.path());

        assert!(target.path().join("tasks.yaml").exists(), "tasks.yaml should be copied");
        assert!(target.path().join("settings.yaml").exists(), "settings.yaml should be copied");
        assert!(target.path().join("logs").join("task1.log").exists(), "log file should be copied");

        // Content is preserved.
        let tasks_content = std::fs::read_to_string(target.path().join("tasks.yaml")).unwrap();
        assert_eq!(tasks_content, "tasks: []");
    }

    #[test]
    fn migration_does_not_overwrite_existing_target_tasks_yaml() {
        let legacy = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();

        std::fs::write(legacy.path().join("tasks.yaml"), "tasks: [legacy]").unwrap();
        // Pre-populate target — migration must be a no-op.
        std::fs::write(target.path().join("tasks.yaml"), "tasks: [existing]").unwrap();

        migrate_legacy_data_dir(legacy.path(), target.path());

        let content = std::fs::read_to_string(target.path().join("tasks.yaml")).unwrap();
        assert_eq!(content, "tasks: [existing]", "target must not be overwritten");
    }

    #[test]
    fn migration_is_noop_when_legacy_has_no_tasks_yaml() {
        let legacy = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();

        // Legacy dir exists but has no tasks.yaml.
        std::fs::write(legacy.path().join("settings.yaml"), "version: 1").unwrap();

        migrate_legacy_data_dir(legacy.path(), target.path());

        // Target must remain empty (tasks.yaml should NOT appear).
        assert!(!target.path().join("tasks.yaml").exists());
        assert!(!target.path().join("settings.yaml").exists());
    }

    #[test]
    fn migration_is_noop_when_legacy_and_target_are_same_dir() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("tasks.yaml"), "tasks: []").unwrap();

        // Must not panic; nothing should change.
        migrate_legacy_data_dir(dir.path(), dir.path());

        // File untouched.
        let content = std::fs::read_to_string(dir.path().join("tasks.yaml")).unwrap();
        assert_eq!(content, "tasks: []");
    }

    // --- data dir resolution ---
    //
    // These exercise `resolve_data_dir`, not `data_dir`. `data_dir` reads a
    // process-global env var and `current_exe`; cargo runs tests as threads in
    // one process, so a test that set the env var would race every other test.

    fn touch(path: &std::path::Path) {
        std::fs::write(path, "").unwrap();
    }

    #[test]
    fn env_var_wins_over_marker_and_platform() {
        let exe = tempfile::tempdir().unwrap();
        let platform = tempfile::tempdir().unwrap();
        touch(&exe.path().join(PORTABLE_MARKER));

        let got = resolve_data_dir(
            Some("/explicit/override"),
            Some(exe.path()),
            Some(platform.path().to_path_buf()),
        );

        assert_eq!(got, PathBuf::from("/explicit/override"));
    }

    #[test]
    fn empty_env_var_falls_through() {
        // Mirrors the real caller: an env var set to "" must not win, or a
        // stray `LABALABA_DATA_DIR=` would silently root the data dir at "".
        let platform = tempfile::tempdir().unwrap();

        let got = resolve_data_dir(Some(""), None, Some(platform.path().to_path_buf()));

        assert_eq!(got, platform.path().join("labalaba"));
    }

    #[test]
    fn marker_present_resolves_to_exe_data_subdir() {
        let exe = tempfile::tempdir().unwrap();
        let platform = tempfile::tempdir().unwrap();
        touch(&exe.path().join(PORTABLE_MARKER));

        let got = resolve_data_dir(None, Some(exe.path()), Some(platform.path().to_path_buf()));

        assert_eq!(got, exe.path().join("data"));
    }

    #[test]
    fn marker_absent_resolves_to_platform_dir() {
        let exe = tempfile::tempdir().unwrap();
        let platform = tempfile::tempdir().unwrap();

        let got = resolve_data_dir(None, Some(exe.path()), Some(platform.path().to_path_buf()));

        assert_eq!(got, platform.path().join("labalaba"));
    }

    #[test]
    fn marker_is_ignored_when_platform_does_not_support_portable() {
        // `portable_marker_dir()` returns None on macOS/Linux. A marker file
        // physically present there — carried over by a backup or a file sync —
        // must not activate a mode that breaks the app bundle.
        let exe = tempfile::tempdir().unwrap();
        let platform = tempfile::tempdir().unwrap();
        touch(&exe.path().join(PORTABLE_MARKER));

        let got = resolve_data_dir(None, None, Some(platform.path().to_path_buf()));

        assert_eq!(got, platform.path().join("labalaba"));
    }

    #[test]
    fn no_platform_dir_falls_back_to_cwd() {
        let got = resolve_data_dir(None, None, None);
        assert_eq!(got, PathBuf::from("."));
    }

    #[test]
    fn marker_resolves_even_before_the_data_subdir_exists() {
        // Resolution must not depend on the directory already existing —
        // `init_app_state` is what creates it, and it runs after this.
        let exe = tempfile::tempdir().unwrap();
        touch(&exe.path().join(PORTABLE_MARKER));

        let got = resolve_data_dir(None, Some(exe.path()), None);

        assert_eq!(got, exe.path().join("data"));
        assert!(!got.exists());
    }

    // --- portable switch copy ---

    fn settings_with(config_path: &str, log_dir: &str) -> AppSettings {
        AppSettings {
            config_path: config_path.to_string(),
            log_dir: log_dir.to_string(),
            ..AppSettings::default()
        }
    }

    #[test]
    fn switch_copies_tasks_settings_and_logs_when_paths_are_relative() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("tasks.yaml"), "tasks: [a]").unwrap();
        std::fs::write(src.path().join("settings.yaml"), "daemon_port: 30000").unwrap();
        std::fs::create_dir_all(src.path().join("logs")).unwrap();
        std::fs::write(src.path().join("logs").join("t.log"), "line").unwrap();

        let report =
            copy_data_dir_for_switch(src.path(), dst.path(), &settings_with("./tasks.yaml", "./logs"));

        assert!(report.copied_tasks);
        assert!(report.copied_settings);
        assert!(!report.target_had_data);
        assert_eq!(
            std::fs::read_to_string(dst.path().join("tasks.yaml")).unwrap(),
            "tasks: [a]"
        );
        assert!(dst.path().join("settings.yaml").exists());
        assert!(dst.path().join("logs").join("t.log").exists());
        // Source is left intact as the fallback.
        assert!(src.path().join("tasks.yaml").exists());
    }

    #[test]
    fn switch_copies_settings_even_when_config_path_is_absolute() {
        // The regression this function exists for: `migrate_legacy_data_dir`
        // gates everything on `src/tasks.yaml`, so an absolute config_path made
        // it skip settings.yaml too and the daemon restarted on defaults —
        // silently reverting the user's daemon_port.
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        let pinned = tempfile::tempdir().unwrap();
        let pinned_tasks = pinned.path().join("my-tasks.yaml");
        std::fs::write(&pinned_tasks, "tasks: [pinned]").unwrap();
        std::fs::write(src.path().join("settings.yaml"), "daemon_port: 30000").unwrap();

        let settings = settings_with(pinned_tasks.to_str().unwrap(), "./logs");
        let report = copy_data_dir_for_switch(src.path(), dst.path(), &settings);

        assert!(report.copied_settings, "settings.yaml must move regardless");
        assert!(!report.copied_tasks);
        assert_eq!(report.skipped_absolute_config, Some(pinned_tasks.clone()));
        // The pinned file stays exactly where the user put it.
        assert!(pinned_tasks.exists());
        assert!(!dst.path().join("my-tasks.yaml").exists());
    }

    #[test]
    fn switch_copies_settings_when_source_has_no_tasks_yaml_at_all() {
        // Exactly the case where migrate_legacy_data_dir copies nothing.
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("settings.yaml"), "daemon_port: 30000").unwrap();

        let settings = settings_with("/pinned/elsewhere/tasks.yaml", "./logs");
        let report = copy_data_dir_for_switch(src.path(), dst.path(), &settings);

        assert!(report.copied_settings);
        assert!(dst.path().join("settings.yaml").exists());
    }

    #[test]
    fn switch_never_overwrites_and_reports_target_had_data() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("tasks.yaml"), "tasks: [src]").unwrap();
        std::fs::write(dst.path().join("tasks.yaml"), "tasks: [dst]").unwrap();

        let report =
            copy_data_dir_for_switch(src.path(), dst.path(), &settings_with("./tasks.yaml", "./logs"));

        assert!(report.target_had_data, "the UI must be able to warn about this");
        assert!(!report.copied_tasks);
        assert_eq!(
            std::fs::read_to_string(dst.path().join("tasks.yaml")).unwrap(),
            "tasks: [dst]",
            "the destination's data must win, untouched"
        );
    }

    #[test]
    fn switch_never_copies_the_daemon_token() {
        // load_or_create_token reuses an existing file, so a copied token would
        // outrank the live one at the destination.
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("tasks.yaml"), "tasks: []").unwrap();
        std::fs::write(src.path().join("daemon.token"), "deadbeef").unwrap();

        copy_data_dir_for_switch(src.path(), dst.path(), &settings_with("./tasks.yaml", "./logs"));

        assert!(!dst.path().join("daemon.token").exists());
    }

    #[test]
    fn switch_skips_absolute_log_dir() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        let pinned_logs = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("tasks.yaml"), "tasks: []").unwrap();

        let settings = settings_with("./tasks.yaml", pinned_logs.path().to_str().unwrap());
        let report = copy_data_dir_for_switch(src.path(), dst.path(), &settings);

        assert_eq!(
            report.skipped_absolute_logs,
            Some(pinned_logs.path().to_path_buf())
        );
        assert!(!dst.path().join("logs").exists());
    }

    #[test]
    fn switch_moves_the_autostart_pending_marker() {
        // It is a one-shot instruction to the next launch, and the next launch
        // reads the new base. A leftover copy would fire again later.
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        std::fs::write(src.path().join("tasks.yaml"), "tasks: []").unwrap();
        std::fs::write(src.path().join("autostart.pending"), "1").unwrap();

        copy_data_dir_for_switch(src.path(), dst.path(), &settings_with("./tasks.yaml", "./logs"));

        assert!(dst.path().join("autostart.pending").exists());
        assert!(!src.path().join("autostart.pending").exists());
    }

    #[test]
    fn switch_is_noop_when_src_and_dst_are_same_dir() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("tasks.yaml"), "tasks: []").unwrap();

        let report =
            copy_data_dir_for_switch(dir.path(), dir.path(), &settings_with("./tasks.yaml", "./logs"));

        assert!(!report.copied_tasks);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("tasks.yaml")).unwrap(),
            "tasks: []"
        );
    }
}
