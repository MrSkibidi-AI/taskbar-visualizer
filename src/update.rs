//! Velopack-backed update checks.
//!
//! The feed is a public GitHub repository (or any Velopack release folder).
//! Checks and downloads run on a background thread so the tray/UI never block.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use anyhow::Result;
use velopack::sources::AutoSource;
use velopack::{UpdateCheck, UpdateManager};

#[derive(Clone, Debug)]
pub enum UpdateStatus {
    Disabled,
    Idle,
    Checking,
    UpToDate,
    Downloaded(String),
    Failed(String),
}

static STATUS: Mutex<UpdateStatus> = Mutex::new(UpdateStatus::Idle);
static CHECKING: AtomicBool = AtomicBool::new(false);
static NOTIFY: AtomicBool = AtomicBool::new(false);

pub fn configure(update_url: &str) {
    let mut status = lock_status();
    if update_url.trim().is_empty() {
        if !matches!(
            *status,
            UpdateStatus::Downloaded(_) | UpdateStatus::Checking
        ) {
            *status = UpdateStatus::Disabled;
        }
    } else if matches!(*status, UpdateStatus::Disabled) {
        *status = UpdateStatus::Idle;
    }
}

pub fn status() -> UpdateStatus {
    lock_status().clone()
}

/// Returns true once after a background check finishes and the user should be
/// notified (a download completed, or a manual check produced a result).
pub fn take_notification() -> bool {
    NOTIFY.swap(false, Ordering::Relaxed)
}

pub fn is_checking() -> bool {
    CHECKING.load(Ordering::Relaxed)
}

pub fn downloaded_version() -> Option<String> {
    match &*lock_status() {
        UpdateStatus::Downloaded(version) => Some(version.clone()),
        _ => None,
    }
}

pub fn spawn_check(update_url: String, manual: bool) {
    if update_url.trim().is_empty() {
        if manual {
            set_status(UpdateStatus::Failed(
                "Set update_url in config.toml first".to_string(),
            ));
            NOTIFY.store(true, Ordering::Relaxed);
        }
        return;
    }

    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    set_status(UpdateStatus::Checking);

    std::thread::spawn(move || {
        let result = check_and_download(&update_url);
        match result {
            Ok(Some(version)) => {
                crate::log(&format!("update {version} downloaded"));
                set_status(UpdateStatus::Downloaded(version));
                NOTIFY.store(true, Ordering::Relaxed);
            }
            Ok(None) => {
                set_status(UpdateStatus::UpToDate);
                if manual {
                    NOTIFY.store(true, Ordering::Relaxed);
                }
            }
            Err(error) => {
                crate::log(&format!("update check failed: {error:#}"));
                set_status(UpdateStatus::Failed(format!("{error:#}")));
                if manual {
                    NOTIFY.store(true, Ordering::Relaxed);
                }
            }
        }
        CHECKING.store(false, Ordering::Relaxed);
    });
}

fn manager(update_url: &str) -> Result<UpdateManager> {
    let source = AutoSource::new(update_url);
    UpdateManager::new(source, None, None).map_err(|error| {
        anyhow::anyhow!("updates are only available from the installed build ({error:?})")
    })
}

fn check_and_download(update_url: &str) -> Result<Option<String>> {
    let manager = manager(update_url)?;
    match manager.check_for_updates() {
        Ok(UpdateCheck::UpdateAvailable(updates)) => {
            let version = updates.TargetFullRelease.Version.clone();
            manager
                .download_updates(&updates, None)
                .map_err(|error| anyhow::anyhow!("download failed: {error:?}"))?;
            Ok(Some(version))
        }
        Ok(_) => Ok(None),
        Err(error) => Err(anyhow::anyhow!("check failed: {error:?}")),
    }
}

/// Applies a downloaded update when the user quits normally.
pub fn apply_on_exit(update_url: &str) {
    if update_url.trim().is_empty() {
        return;
    }
    let Ok(manager) = manager(update_url) else {
        return;
    };
    let Some(pending) = manager.get_update_pending_restart() else {
        return;
    };
    if let Err(error) = manager.wait_exit_then_apply_updates(
        pending,
        true,
        false,
        std::iter::empty::<std::ffi::OsString>(),
    ) {
        crate::log(&format!("could not apply update on exit: {error:?}"));
    }
}

/// Applies a downloaded update and restarts the app. This exits the process.
pub fn apply_and_restart(update_url: &str) {
    if update_url.trim().is_empty() {
        return;
    }
    let Ok(manager) = manager(update_url) else {
        return;
    };
    let Some(pending) = manager.get_update_pending_restart() else {
        return;
    };
    if let Err(error) = manager.apply_updates_and_restart(pending) {
        crate::log(&format!("could not restart for update: {error:?}"));
    }
}

fn lock_status() -> MutexGuard<'static, UpdateStatus> {
    STATUS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn set_status(status: UpdateStatus) {
    *lock_status() = status;
}
