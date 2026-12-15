//! Launch-at-login (autostart) handling.
//!
//! All platforms apply the setting through tauri-plugin-autostart, except
//! macOS 13+ where the app registers itself as a login item via
//! `SMAppService`. The plugin's launch agent plist carries no app
//! association, so the System Settings Login Items pane attributes it to the
//! code-signing certificate's developer name instead of the app (#337).
//! `SMAppService` login items are attributed to the app bundle itself and
//! appear under "Open at Login" with the app's name and icon.

use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

/// Apply the user's autostart preference using the best mechanism for the
/// current platform.
///
/// Errors are logged rather than returned: the preference is re-applied on
/// every launch, so a transient failure self-heals and must not block
/// startup. This mirrors the pre-existing behavior of ignoring
/// enable()/disable() results.
pub fn apply_autostart(app: &AppHandle, enabled: bool) {
    #[cfg(target_os = "macos")]
    let enabled = {
        let modern = macos::login_item_api_available();
        // Reconcile the old name even when the user is turning startup off.
        let action = macos::prepare_login_items(app, modern, enabled);
        if modern {
            macos::set_login_item(enabled);
            return;
        }
        let Some(preference) = action else {
            log::warn!("Skipping startup change for an unrecognized login item");
            return;
        };
        preference
    };

    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    if let Err(e) = result {
        log::warn!(
            "Failed to apply autostart setting (enabled={}): {}",
            enabled,
            e
        );
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::path::{Path, PathBuf};

    use objc2::runtime::AnyClass;
    use objc2_service_management::{SMAppService, SMAppServiceStatus};
    use tauri::{AppHandle, Manager};

    /// `SMAppService` requires macOS 13. The ServiceManagement framework is
    /// linked unconditionally (it has existed since 10.6), so looking up the
    /// class doubles as the OS version check: present exactly when the API is
    /// usable.
    pub fn login_item_api_available() -> bool {
        AnyClass::get(c"SMAppService").is_some()
    }

    /// Register or unregister the app as a login item, skipping the call when
    /// the service is already in the requested state (unregistering a
    /// never-registered service returns an error on every launch otherwise).
    pub fn set_login_item(enabled: bool) {
        let service = unsafe { SMAppService::mainAppService() };
        let status = unsafe { service.status() };

        if enabled {
            if status == SMAppServiceStatus::Enabled {
                return;
            }
            match unsafe { service.registerAndReturnError() } {
                Ok(()) => log::info!("Registered login item via SMAppService"),
                // Fails in dev (no signed app bundle) and when the user has
                // switched the item off in System Settings, which apps are
                // not allowed to override.
                Err(e) => log::warn!("Failed to register login item: {}", e),
            }
        } else {
            if status == SMAppServiceStatus::NotRegistered || status == SMAppServiceStatus::NotFound
            {
                return;
            }
            match unsafe { service.unregisterAndReturnError() } {
                Ok(()) => log::info!("Unregistered login item via SMAppService"),
                Err(e) => log::warn!("Failed to unregister login item: {}", e),
            }
        }
    }

    pub fn prepare_login_items(app: &AppHandle, modern: bool, enabled: bool) -> Option<bool> {
        let home = app.path().home_dir().ok()?;
        let name = &app.package_info().name;
        prepare_launch_agents(&home, name, modern);
        if modern {
            return None;
        }
        legacy_plugin_action(&home, name, enabled)
    }

    fn prepare_launch_agents(home: &Path, name: &str, modern: bool) {
        // Older macOS still uses the current plugin entry. SMAppService replaces both.
        retire_plugin_agent(home, "Heman Whisper", "heman-whisper");
        if modern {
            retire_plugin_agent(home, name, "whisperpace");
        }
    }

    // The plugin creates or truncates on enable and unlinks on disable.
    // Only pass it an absent path or a recognized entry, never a symlink.
    fn legacy_plugin_action(home: &Path, name: &str, enabled: bool) -> Option<bool> {
        let path = plugin_launch_agent_path(home, name);
        match inspect_agent(&path, name, "whisperpace") {
            Agent::Missing | Agent::Owned => Some(enabled),
            Agent::Unknown => None,
        }
    }

    fn retire_plugin_agent(home: &Path, label: &str, binary: &str) {
        let path = plugin_launch_agent_path(home, label);
        if matches!(inspect_agent(&path, label, binary), Agent::Owned) {
            remove_launch_agent_file(&path);
        }
    }

    enum Agent {
        Missing,
        Owned,
        Unknown,
    }

    fn inspect_agent(path: &Path, label: &str, binary: &str) -> Agent {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        use std::process::Command;

        let open = || {
            std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
                .open(path)
        };
        let file = match open() {
            Ok(file) => file,
            Err(e)
                if e.kind() == std::io::ErrorKind::NotFound
                    && path
                        .symlink_metadata()
                        .is_err_and(|err| err.kind() == std::io::ErrorKind::NotFound) =>
            {
                return Agent::Missing
            }
            Err(_) => return Agent::Unknown,
        };
        let Ok(meta) = file.metadata() else {
            return Agent::Unknown;
        };
        // SAFETY: geteuid has no preconditions.
        if !meta.is_file()
            || meta.len() > 16384
            || meta.nlink() != 1
            || meta.uid() != unsafe { libc::geteuid() }
        {
            return Agent::Unknown;
        }

        // Parse the opened file, never execute the command stored in it. The
        // auto-launch plugin writes exactly these three keys with no extra args.
        let Ok(input) = file.try_clone() else {
            return Agent::Unknown;
        };
        let Ok(output) = Command::new("/usr/bin/plutil")
            .args(["-convert", "json", "-o", "-", "--", "-"])
            .stdin(input)
            .output()
        else {
            return Agent::Unknown;
        };
        if !output.status.success() {
            return Agent::Unknown;
        }
        let Ok(agent) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
            return Agent::Unknown;
        };
        let Some(program) = agent["ProgramArguments"][0].as_str() else {
            return Agent::Unknown;
        };
        let executable = Path::new(program);
        let bundle = format!("{label}.app/Contents/MacOS/{binary}");
        let plugin_target = executable.ends_with(&bundle)
            || ["debug", "release"]
                .iter()
                .any(|profile| executable.ends_with(Path::new(profile).join(binary)));
        if !executable.is_absolute()
            || !plugin_target
            || agent
                != serde_json::json!({"Label":label, "ProgramArguments":[program], "RunAtLoad":true})
        {
            return Agent::Unknown;
        }
        // Skip a file replaced while the plist was being inspected.
        let Ok(now) = open().and_then(|f| f.metadata()) else {
            return Agent::Unknown;
        };
        if (now.dev(), now.ino(), now.ctime(), now.ctime_nsec())
            == (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
        {
            Agent::Owned
        } else {
            Agent::Unknown
        }
    }

    /// Path of the plist the auto-launch crate writes:
    /// `~/Library/LaunchAgents/{app name}.plist`.
    fn plugin_launch_agent_path(home: &Path, app_name: &str) -> PathBuf {
        home.join("Library")
            .join("LaunchAgents")
            .join(format!("{}.plist", app_name))
    }

    fn remove_launch_agent_file(path: &Path) {
        match std::fs::remove_file(path) {
            Ok(()) => log::info!("Removed legacy autostart launch agent {:?}", path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log::warn!("Failed to remove legacy launch agent {:?}: {}", path, e),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Validates the assumption `login_item_api_available` rests on: the
        /// ServiceManagement framework is linked into the binary, so the
        /// class lookup finds `SMAppService` whenever the host is macOS 13+
        /// (which anything able to build this crate is).
        #[test]
        fn sm_app_service_class_resolves() {
            assert!(login_item_api_available());
        }

        #[test]
        fn launch_agent_path_matches_auto_launch_crate() {
            let path = plugin_launch_agent_path(Path::new("/Users/someone"), "WhisperPace");
            assert_eq!(
                path,
                Path::new("/Users/someone/Library/LaunchAgents/WhisperPace.plist")
            );
        }

        fn agent(label: &str, program: &str) -> String {
            format!(
                r#"<plist version="1.0"><dict>
                <key>Label</key><string>{label}</string>
                <key>ProgramArguments</key><array><string>{program}</string></array>
                <key>RunAtLoad</key><true/>
            </dict></plist>"#
            )
        }

        #[test]
        fn retires_previous_login_item_on_both_startup_paths() {
            for modern in [false, true] {
                let dir = tempfile::tempdir().unwrap();
                let home = dir.path().canonicalize().unwrap();
                let previous = plugin_launch_agent_path(&home, "Heman Whisper");
                let current = plugin_launch_agent_path(&home, "WhisperPace");
                std::fs::create_dir_all(previous.parent().unwrap()).unwrap();
                std::fs::write(
                    &previous,
                    agent(
                        "Heman Whisper",
                        "/Applications/Heman Whisper.app/Contents/MacOS/heman-whisper",
                    ),
                )
                .unwrap();
                std::fs::write(
                    &current,
                    agent(
                        "WhisperPace",
                        "/Applications/WhisperPace.app/Contents/MacOS/whisperpace",
                    ),
                )
                .unwrap();
                prepare_launch_agents(&home, "WhisperPace", modern);
                prepare_launch_agents(&home, "WhisperPace", modern);
                assert!(!previous.exists());
                assert_eq!(current.exists(), !modern);
            }
        }

        #[test]
        fn disabling_login_after_a_source_build_leaves_no_old_agent() {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path().canonicalize().unwrap();
            let previous = plugin_launch_agent_path(&home, "Heman Whisper");
            std::fs::create_dir_all(previous.parent().unwrap()).unwrap();
            std::fs::write(
                &previous,
                agent("Heman Whisper", "/tmp/target/debug/heman-whisper"),
            )
            .unwrap();
            // No current agent exists. Disabling the current name alone would do nothing.
            prepare_launch_agents(&home, "WhisperPace", false);
            assert!(!previous.exists());
        }

        #[test]
        fn leaves_unknown_or_linked_login_items_alone() {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path().canonicalize().unwrap();
            let previous = plugin_launch_agent_path(&home, "Heman Whisper");
            std::fs::create_dir_all(previous.parent().unwrap()).unwrap();
            for text in [
                String::from("invalid"),
                agent("Other", "/tmp/target/debug/heman-whisper"),
                agent("Heman Whisper", "/tmp/target/debug/heman-whisper")
                    .replace("</array>", "<string>--custom</string></array>"),
                agent("Heman Whisper", "/usr/bin/true"),
                agent("Heman Whisper", "/other/heman-whisper"),
            ] {
                std::fs::write(&previous, &text).unwrap();
                prepare_launch_agents(&home, "WhisperPace", true);
                assert_eq!(std::fs::read_to_string(&previous).unwrap(), text);
            }
            let target = home.join("other.plist");
            std::fs::rename(&previous, &target).unwrap();
            std::fs::write(
                &target,
                agent("Heman Whisper", "/tmp/target/debug/heman-whisper"),
            )
            .unwrap();
            std::os::unix::fs::symlink(&target, &previous).unwrap();
            prepare_launch_agents(&home, "WhisperPace", false);
            assert!(previous.is_symlink() && target.exists());
        }

        #[test]
        fn legacy_plugin_only_manages_its_own_current_entry() {
            use std::os::unix::fs::symlink;
            for enabled in [false, true] {
                let dir = tempfile::tempdir().unwrap();
                let home = dir.path().canonicalize().unwrap();
                let current = plugin_launch_agent_path(&home, "WhisperPace");
                std::fs::create_dir_all(current.parent().unwrap()).unwrap();
                let decision = || legacy_plugin_action(&home, "WhisperPace", enabled);
                assert_eq!(decision(), Some(enabled));
                std::fs::write(
                    &current,
                    agent(
                        "WhisperPace",
                        "/Applications/WhisperPace.app/Contents/MacOS/whisperpace",
                    ),
                )
                .unwrap();
                assert_eq!(decision(), Some(enabled));
                std::fs::write(&current, "unrelated").unwrap();
                assert_eq!(decision(), None);
                assert_eq!(std::fs::read_to_string(&current).unwrap(), "unrelated");
                let target = home.join("target");
                std::fs::rename(&current, &target).unwrap();
                symlink(&target, &current).unwrap();
                assert_eq!(decision(), None);
                std::fs::remove_file(&target).unwrap();
                assert_eq!(decision(), None);
                assert!(current.is_symlink());
            }
        }

        #[test]
        fn removes_existing_launch_agent() {
            let dir = tempfile::tempdir().unwrap();
            let plist = dir.path().join("WhisperPace.plist");
            std::fs::write(&plist, "<plist/>").unwrap();

            remove_launch_agent_file(&plist);
            assert!(!plist.exists());
        }

        #[test]
        fn missing_launch_agent_is_a_no_op() {
            let dir = tempfile::tempdir().unwrap();
            remove_launch_agent_file(&dir.path().join("WhisperPace.plist"));
        }
    }
}
