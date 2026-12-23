use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::{env, fs, io};

use async_trait::async_trait;
use serde_json::Value;

use super::{
    CliAgentPluginManager, PluginInstallError, PluginInstructionStep, PluginInstructions,
    compare_versions, run_cli_command_logged,
};
use crate::terminal::model::session::LocalCommandExecutor;
use crate::terminal::shell::ShellType;

const PLUGIN_KEY: &str = "warp@claude-code-warp";
const PLATFORM_PLUGIN_KEY: &str = "oz-harness-support@claude-code-warp";

const MARKETPLACE_REPO: &str = "warpdotdev/claude-code-warp";
const MARKETPLACE_NAME: &str = "claude-code-warp";

// Keep in sync with the plugin version in warpdotdev/claude-code-warp.
// (See the Versioning section of that repo's README.)
const MINIMUM_PLUGIN_VERSION: &str = "2.4.0";
// Keep in sync with the oz-harness-support plugin version in warpdotdev/claude-code-warp.
const MINIMUM_PLATFORM_PLUGIN_VERSION: &str = "1.1.3";

pub(super) struct ClaudeCodePluginManager {
    executor: LocalCommandExecutor,
    path_env_var: Option<String>,
}

impl ClaudeCodePluginManager {
    pub(super) fn new(
        shell_path: Option<PathBuf>,
        shell_type: Option<ShellType>,
        path_env_var: Option<String>,
    ) -> Self {
        let shell_type = shell_type.unwrap_or(ShellType::Bash);
        Self {
            executor: LocalCommandExecutor::new(shell_path, shell_type),
            path_env_var,
        }
    }

    async fn run_logged(&self, args: &[&str], log: &mut String) -> Result<(), PluginInstallError> {
        let env_vars = self
            .path_env_var
            .as_deref()
            .map(|path| HashMap::from([("PATH".to_owned(), path.to_owned())]));
        run_cli_command_logged("claude", args, &self.executor, env_vars, log).await
    }
}

#[async_trait]
impl CliAgentPluginManager for ClaudeCodePluginManager {
    fn minimum_plugin_version(&self) -> &'static str {
        MINIMUM_PLUGIN_VERSION
    }

    // SYNTH-FORK(claude-hooks-windows): Windows uses the fork's PowerShell hooks.
    fn can_auto_install(&self) -> bool {
        // Official plugin hooks are bash scripts. On Windows a bare `.sh` path goes
        // through ShellExecute (the `.sh` file association), which opens Git Bash /
        // Warp / an editor instead of running the hook.
        !cfg!(windows)
    }

    // On Windows every caller compiles out of the `#[cfg(not(windows))]` arms below,
    // so the `return` in the Windows arm is required, not needless.
    #[cfg_attr(windows, allow(clippy::needless_return))]
    fn is_installed(&self) -> bool {
        let Ok(claude_dir) = claude_home_dir() else {
            return false;
        };
        #[cfg(windows)]
        {
            return windows_user_hooks_installed(&claude_dir);
        }
        #[cfg(not(windows))]
        check_installed(&claude_dir)
    }

    fn is_platform_plugin_installed(&self) -> bool {
        let Ok(claude_dir) = claude_home_dir() else {
            return false;
        };
        check_platform_plugin_installed(&claude_dir)
    }

    fn platform_plugin_needs_update(&self) -> bool {
        let Ok(claude_dir) = claude_home_dir() else {
            return false;
        };
        match installed_platform_plugin_version(&claude_dir) {
            Some(v) => compare_versions(&v, MINIMUM_PLATFORM_PLUGIN_VERSION).is_lt(),
            // No version field means very old plugin.
            None => check_platform_plugin_installed(&claude_dir),
        }
    }

    fn has_local_marketplace_override(&self) -> bool {
        let Ok(claude_dir) = claude_home_dir() else {
            return false;
        };
        claude_code_marketplace_has_local_override(&claude_dir)
    }

    /// Runs `claude plugin` CLI commands via the session shell.
    async fn install(&self) -> Result<(), PluginInstallError> {
        let mut log = String::new();
        self.run_logged(
            &["plugin", "marketplace", "add", MARKETPLACE_REPO],
            &mut log,
        )
        .await?;
        self.run_logged(&["plugin", "install", PLUGIN_KEY], &mut log)
            .await?;
        Ok(())
    }

    async fn update(&self) -> Result<(), PluginInstallError> {
        let mut log = String::new();
        // Remove/re-add the marketplace to ensure the local clone is fresh, then
        // reinstall the plugin.
        // We use `plugin install` (not `plugin update`) because `marketplace
        // remove` unlinks the plugin, so `plugin update` would fail with
        // "Plugin is not installed".
        let _ = self
            .run_logged(
                &["plugin", "marketplace", "remove", MARKETPLACE_NAME],
                &mut log,
            )
            .await;
        self.run_logged(
            &["plugin", "marketplace", "add", MARKETPLACE_REPO],
            &mut log,
        )
        .await?;
        self.run_logged(&["plugin", "install", PLUGIN_KEY], &mut log)
            .await?;

        // Sanity check: verify the on-disk version actually changed.
        let still_outdated = claude_home_dir()
            .ok()
            .and_then(|dir| installed_version(&dir))
            .map(|v| compare_versions(&v, MINIMUM_PLUGIN_VERSION).is_lt())
            .unwrap_or(true);
        if still_outdated {
            log.push_str("Post-update version check: plugin is still outdated\n");
            return Err(PluginInstallError {
                message: "Plugin update did not take effect".to_owned(),
                log,
            });
        }
        Ok(())
    }

    fn install_success_message(&self) -> &'static str {
        "Warp plugin installed. Please run /reload-plugins to activate."
    }

    fn update_success_message(&self) -> &'static str {
        "Warp plugin updated. Please run /reload-plugins to activate."
    }

    #[cfg_attr(windows, allow(clippy::needless_return))]
    fn install_instructions(&self) -> &'static PluginInstructions {
        #[cfg(windows)]
        {
            return &WINDOWS_INSTALL_INSTRUCTIONS;
        }
        #[cfg(not(windows))]
        {
            &INSTALL_INSTRUCTIONS
        }
    }

    #[cfg_attr(windows, allow(clippy::needless_return))]
    fn update_instructions(&self) -> &'static PluginInstructions {
        #[cfg(windows)]
        {
            return &WINDOWS_UPDATE_INSTRUCTIONS;
        }
        #[cfg(not(windows))]
        {
            &UPDATE_INSTRUCTIONS
        }
    }

    #[cfg_attr(windows, allow(clippy::needless_return))]
    fn needs_update(&self) -> bool {
        #[cfg(windows)]
        {
            return false;
        }
        #[cfg(not(windows))]
        {
            let Ok(claude_dir) = claude_home_dir() else {
                return false;
            };
            match installed_version(&claude_dir) {
                Some(v) => compare_versions(&v, MINIMUM_PLUGIN_VERSION).is_lt(),
                // No version field means very old plugin.
                None => check_installed(&claude_dir),
            }
        }
    }

    /// On Windows the fork installs its own PowerShell hooks rather than the versioned upstream
    /// plugin, so the version they report can't be compared with MINIMUM_PLUGIN_VERSION, and
    /// re-running the installer can't raise it.
    fn supports_update(&self) -> bool {
        cfg!(not(windows))
    }

    async fn install_platform_plugin(&self) -> Result<(), PluginInstallError> {
        let mut log = String::new();
        self.run_logged(
            &["plugin", "marketplace", "add", MARKETPLACE_REPO],
            &mut log,
        )
        .await?;
        self.run_logged(&["plugin", "install", PLATFORM_PLUGIN_KEY], &mut log)
            .await?;
        Ok(())
    }

    async fn update_platform_plugin(&self) -> Result<(), PluginInstallError> {
        let mut log = String::new();
        self.run_logged(
            &["plugin", "marketplace", "add", MARKETPLACE_REPO],
            &mut log,
        )
        .await?;
        self.run_logged(&["plugin", "install", PLATFORM_PLUGIN_KEY], &mut log)
            .await?;

        let still_outdated = claude_home_dir()
            .ok()
            .and_then(|dir| installed_platform_plugin_version(&dir))
            .map(|v| compare_versions(&v, MINIMUM_PLATFORM_PLUGIN_VERSION).is_lt())
            .unwrap_or(true);
        if still_outdated {
            log.push_str("Post-update version check: platform plugin is still outdated\n");
            return Err(PluginInstallError {
                message: "Platform plugin update did not take effect".to_owned(),
                log,
            });
        }
        Ok(())
    }
}

#[cfg(not(windows))]
static INSTALL_INSTRUCTIONS: LazyLock<PluginInstructions> = LazyLock::new(|| PluginInstructions {
    title: "Install Warp Plugin for Claude Code",
    subtitle: "Ensure that jq is installed on your machine. Then, run these commands.",
    steps: &[
        PluginInstructionStep {
            description: "Add the Warp plugin marketplace repository",
            command: "claude plugin marketplace add warpdotdev/claude-code-warp",
            executable: true,
            link: None,
        },
        PluginInstructionStep {
            description: "Install the Warp plugin",
            command: "claude plugin install warp@claude-code-warp",
            executable: true,
            link: None,
        },
    ],
    post_install_notes: &[
        "Restart Claude Code to activate the plugin.",
        "There are some known issues with Claude Code's plugin system. \
             If the plugin is not found after step 1, you can try manually adding an \"extraKnownMarketplaces\" entry to ~/.claude/settings.json.",
    ],
});

#[cfg(not(windows))]
static UPDATE_INSTRUCTIONS: LazyLock<PluginInstructions> = LazyLock::new(|| PluginInstructions {
    title: "Update Warp Plugin for Claude Code",
    subtitle: "Run the following commands.",
    steps: &[
        PluginInstructionStep {
            description: "Remove the existing marketplace (if present)",
            command: "claude plugin marketplace remove claude-code-warp",
            executable: true,
            link: None,
        },
        PluginInstructionStep {
            description: "Re-add the marketplace",
            command: "claude plugin marketplace add warpdotdev/claude-code-warp",
            executable: true,
            link: None,
        },
        PluginInstructionStep {
            description: "Install the latest plugin version",
            command: "claude plugin install warp@claude-code-warp",
            executable: true,
            link: None,
        },
    ],
    post_install_notes: &["Restart Claude Code to activate the update."],
});

/// Runs the installer under `pwsh` with a process-scoped `Bypass`: a bare `.ps1` path fails in
/// Windows PowerShell 5.1, whose default execution policy is `Restricted`.
#[cfg(windows)]
const WINDOWS_INSTALLER_COMMAND: &str = "pwsh -NoProfile -ExecutionPolicy Bypass -File .\\scripts\\install_claude_warp_hooks_windows.ps1";

#[cfg(windows)]
static WINDOWS_INSTALL_INSTRUCTIONS: LazyLock<PluginInstructions> = LazyLock::new(|| {
    PluginInstructions {
        title: "Install Warp notifications for Claude Code (Windows)",
        subtitle: "Do not install warp@claude-code-warp on Windows — its bash hooks ShellExecute .sh files via the file association instead of running them.",
        steps: &[PluginInstructionStep {
            description: "From your Synth Warp checkout, install the PowerShell hooks",
            command: WINDOWS_INSTALLER_COMMAND,
            executable: true,
            link: None,
        }],
        post_install_notes: &[
            "Restart Claude Code after the installer finishes.",
            "If warp@claude-code-warp is installed, run: claude plugin uninstall warp@claude-code-warp",
            "See docs/guides/claude-code-warp-windows-hooks.md for verification steps.",
        ],
    }
});

#[cfg(windows)]
static WINDOWS_UPDATE_INSTRUCTIONS: LazyLock<PluginInstructions> = LazyLock::new(|| {
    PluginInstructions {
        title: "Update Warp notifications for Claude Code (Windows)",
        subtitle: "Re-run the installer from your Synth Warp checkout to refresh the PowerShell hooks.",
        steps: &[PluginInstructionStep {
            description: "Refresh hook scripts and settings.json",
            command: WINDOWS_INSTALLER_COMMAND,
            executable: true,
            link: None,
        }],
        post_install_notes: &["Restart Claude Code to pick up the updated hooks."],
    }
});

/// PowerShell hook scripts installed by scripts/install_claude_warp_hooks_windows.ps1.
#[cfg(windows)]
const WINDOWS_HOOK_SCRIPTS: &[&str] = &[
    "WarpCommon.ps1",
    "on-session-start.ps1",
    "on-stop.ps1",
    "on-stop-failure.ps1",
    "on-notification.ps1",
    "on-permission-request.ps1",
    "on-prompt-submit.ps1",
    "on-post-tool-use.ps1",
];

/// Returns true when user-level PowerShell hooks are installed for Claude Code.
#[cfg(windows)]
pub(super) fn windows_user_hooks_installed(claude_dir: &Path) -> bool {
    let hooks_dir = claude_dir.join("hooks").join("warp");
    if !hooks_dir.join("WarpCommon.ps1").is_file() {
        return false;
    }
    for script in WINDOWS_HOOK_SCRIPTS {
        if !hooks_dir.join(script).is_file() {
            return false;
        }
    }
    let settings_path = claude_dir.join("settings.json");
    let Ok(contents) = fs::read_to_string(settings_path) else {
        return false;
    };
    contents.contains("hooks/warp/") || contents.contains(r"hooks\warp\")
}

// Only the `#[cfg(not(windows))]` install/update paths call this; on Windows they
// compile out, leaving it used solely by tests.
#[cfg_attr(windows, allow(dead_code))]
fn check_installed(claude_dir: &Path) -> bool {
    check_plugin_installed(claude_dir, PLUGIN_KEY)
}

fn check_platform_plugin_installed(claude_dir: &Path) -> bool {
    check_plugin_installed(claude_dir, PLATFORM_PLUGIN_KEY)
}

fn check_plugin_installed(claude_dir: &Path, plugin_key: &str) -> bool {
    let plugins_path = claude_dir.join("plugins").join("installed_plugins.json");
    let Ok(contents) = fs::read_to_string(plugins_path) else {
        return false;
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&contents) else {
        return false;
    };
    parsed
        .get("plugins")
        .and_then(|p| p.get(plugin_key))
        .and_then(|v| v.as_array())
        .map(|arr| !arr.is_empty())
        .unwrap_or(false)
}

/// Reads the installed version string for the Warp plugin, if present.
fn installed_version(claude_dir: &Path) -> Option<String> {
    installed_plugin_version(claude_dir, PLUGIN_KEY)
}

/// Reads the installed version string for the Oz platform plugin, if present.
fn installed_platform_plugin_version(claude_dir: &Path) -> Option<String> {
    installed_plugin_version(claude_dir, PLATFORM_PLUGIN_KEY)
}

fn installed_plugin_version(claude_dir: &Path, plugin_key: &str) -> Option<String> {
    let plugins_path = claude_dir.join("plugins").join("installed_plugins.json");
    let contents = fs::read_to_string(plugins_path).ok()?;
    let parsed: Value = serde_json::from_str(&contents).ok()?;
    parsed
        .get("plugins")?
        .get(plugin_key)?
        .as_array()?
        .first()?
        .get("version")?
        .as_str()
        .map(|s| s.to_owned())
}

fn claude_code_marketplace_has_local_override(claude_dir: &Path) -> bool {
    let settings_path = claude_dir.join("settings.json");
    let Ok(contents) = fs::read_to_string(settings_path) else {
        return false;
    };
    let Ok(settings) = serde_json::from_str::<Value>(&contents) else {
        return false;
    };

    settings
        .get("extraKnownMarketplaces")
        .and_then(|marketplaces| marketplaces.get(MARKETPLACE_NAME))
        .map(marketplace_entry_has_local_path)
        .unwrap_or(false)
}

fn marketplace_entry_has_local_path(entry: &Value) -> bool {
    let Some(source) = entry.get("source") else {
        return false;
    };
    match source {
        Value::Object(source) => {
            let source_kind = source.get("source").and_then(Value::as_str);
            let path = source.get("path").and_then(Value::as_str);
            source_kind == Some("directory") && path.map(is_local_marketplace_path).unwrap_or(false)
        }
        Value::String(source) => is_local_marketplace_path(source),
        _ => false,
    }
}

fn is_local_marketplace_path(source: &str) -> bool {
    source.starts_with('/')
        || source.starts_with("~/")
        || source.starts_with("./")
        || source.starts_with("../")
        || source.starts_with("file://")
}

/// Resolves the dir the Claude CLI reads/writes its state from.
///
/// Honors `CLAUDE_CONFIG_DIR` (respected by the Claude CLI, and set by the Oz
/// worker to a per-task dir), falling back to `~/.claude`. Must match where
/// `claude plugin install` writes, else install/verify checks read the wrong dir.
fn claude_home_dir() -> io::Result<PathBuf> {
    if let Ok(dir) = env::var("CLAUDE_CONFIG_DIR")
        && !dir.is_empty()
    {
        return Ok(PathBuf::from(dir));
    }
    dirs::home_dir()
        .map(|home| home.join(".claude"))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "could not determine home directory",
            )
        })
}

#[cfg(test)]
#[path = "claude_tests.rs"]
mod tests;
