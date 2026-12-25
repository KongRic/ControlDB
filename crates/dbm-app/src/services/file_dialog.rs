use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static DIALOG_OPEN: AtomicBool = AtomicBool::new(false);

struct DialogGuard;

impl DialogGuard {
    fn try_acquire() -> Option<Self> {
        DIALOG_OPEN
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| Self)
    }
}

impl Drop for DialogGuard {
    fn drop(&mut self) {
        DIALOG_OPEN.store(false, Ordering::SeqCst);
    }
}

/// Open a native file-selection dialog across macOS, Linux, and Windows.
/// Returns `None` if the user cancels, if another dialog is already open, or if no backend is available.
pub async fn pick_file(prompt: &str, extensions: &[&str]) -> Option<PathBuf> {
    let _guard = DialogGuard::try_acquire()?;
    #[cfg(target_os = "macos")]
    {
        let escaped_prompt = prompt.replace('\\', "\\\\").replace('"', "\\\"");
        let type_clause = if extensions.is_empty() {
            String::new()
        } else {
            let quoted = extensions
                .iter()
                .map(|e| format!("\"{}\"", e.trim_start_matches('.')))
                .collect::<Vec<_>>()
                .join(", ");
            format!(" of type {{{quoted}}}")
        };
        let script = format!(
            "POSIX path of (choose file{type_clause} with prompt \"{escaped_prompt}\")"
        );
        let output = tokio::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }

    #[cfg(target_os = "linux")]
    {
        let mut zenity_args = vec![
            "--file-selection".to_string(),
            format!("--title={prompt}"),
        ];
        if !extensions.is_empty() {
            let patterns = extensions
                .iter()
                .map(|e| format!("*.{}", e.trim_start_matches('.')))
                .collect::<Vec<_>>()
                .join(" ");
            zenity_args.push(format!("--file-filter={patterns}"));
        }
        if let Ok(output) = tokio::process::Command::new("zenity")
            .args(&zenity_args)
            .output()
            .await
            && output.status.success()
        {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        // Fallback to KDE kdialog
        let filter = if extensions.is_empty() {
            "*".to_string()
        } else {
            extensions
                .iter()
                .map(|e| format!("*.{}", e.trim_start_matches('.')))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let output = tokio::process::Command::new("kdialog")
            .args(["--getopenfilename", ".", &filter, "--title", prompt])
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }

    #[cfg(target_os = "windows")]
    {
        let escaped_prompt = prompt.replace('\'', "''");
        let filter = if extensions.is_empty() {
            "All files (*.*)|*.*".to_string()
        } else {
            let patterns = extensions
                .iter()
                .map(|e| format!("*.{}", e.trim_start_matches('.')))
                .collect::<Vec<_>>()
                .join(";");
            format!("Supported files ({patterns})|{patterns}|All files (*.*)|*.*")
        };
        let ps_script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.OpenFileDialog; \
             $d.Title = '{escaped_prompt}'; \
             $d.Filter = '{filter}'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
        );
        let output = tokio::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps_script])
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = (prompt, extensions);
        None
    }
}

/// Return the user's Downloads directory, falling back to `$HOME` or temp dir.
pub fn default_downloads_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    if let Some(h) = home {
        let dl = h.join("Downloads");
        if dl.is_dir() {
            return dl;
        }
        return h;
    }
    std::env::temp_dir()
}

/// Open a native Save File dialog across macOS, Linux, and Windows.
pub async fn pick_save_file(prompt: &str, default_name: &str) -> Option<PathBuf> {
    let _guard = DialogGuard::try_acquire()?;
    #[cfg(target_os = "macos")]
    {
        let escaped_prompt = prompt.replace('\\', "\\\\").replace('"', "\\\"");
        let escaped_name = default_name.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "POSIX path of (choose file name with prompt \"{escaped_prompt}\" default name \"{escaped_name}\")"
        );
        let output = tokio::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }

    #[cfg(target_os = "linux")]
    {
        let default_path = default_downloads_dir().join(default_name);
        let default_str = default_path.to_string_lossy().to_string();
        if let Ok(output) = tokio::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--save",
                "--confirm-overwrite",
                &format!("--title={prompt}"),
                &format!("--filename={default_str}"),
            ])
            .output()
            .await
            && output.status.success()
        {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        let output = tokio::process::Command::new("kdialog")
            .args(["--getsavefilename", &default_str, "*.sql", "--title", prompt])
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }

    #[cfg(target_os = "windows")]
    {
        let escaped_prompt = prompt.replace('\'', "''");
        let escaped_name = default_name.replace('\'', "''");
        let ps_script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.SaveFileDialog; \
             $d.Title = '{escaped_prompt}'; \
             $d.FileName = '{escaped_name}'; \
             $d.Filter = 'SQL files (*.sql)|*.sql|All files (*.*)|*.*'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
        );
        let output = tokio::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps_script])
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = (prompt, default_name);
        None
    }
}

/// Open a native Folder Selection dialog across macOS, Linux, and Windows.
pub async fn pick_folder(prompt: &str) -> Option<PathBuf> {
    let _guard = DialogGuard::try_acquire()?;
    #[cfg(target_os = "macos")]
    {
        let escaped_prompt = prompt.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "POSIX path of (choose folder with prompt \"{escaped_prompt}\")"
        );
        let output = tokio::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let trimmed = path_str.trim_end_matches('/');
        if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(output) = tokio::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--directory",
                &format!("--title={prompt}"),
            ])
            .output()
            .await
            && output.status.success()
        {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                return Some(PathBuf::from(path_str));
            }
        }
        let output = tokio::process::Command::new("kdialog")
            .args(["--getexistingdirectory", ".", "--title", prompt])
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }

    #[cfg(target_os = "windows")]
    {
        let escaped_prompt = prompt.replace('\'', "''");
        let ps_script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = '{escaped_prompt}'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}"
        );
        let output = tokio::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps_script])
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if path_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_str))
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = prompt;
        None
    }
}
