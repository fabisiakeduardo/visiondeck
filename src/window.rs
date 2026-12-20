use serde_json::Value;
use std::process::Command;

/// Queries the currently focused window (wm_class + title) on GNOME Wayland via
/// org.gnome.Shell.Extensions.Windows (or xdotool fallback on X11).
pub fn get_active_window() -> Option<String> {
    if let Ok(out) = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.gnome.Shell",
            "--object-path",
            "/org/gnome/Shell/Extensions/Windows",
            "--method",
            "org.gnome.Shell.Extensions.Windows.List",
        ])
        .output()
    {
        if out.status.success() {
            let raw = String::from_utf8_lossy(&out.stdout);
            // Output format: ('[{"id":...,"wm_class":"...","focus":true,...}]',)
            if let (Some(start), Some(end)) = (raw.find('['), raw.rfind(']')) {
                let json_str = raw[start..=end].replace("\\'", "'");
                if let Ok(arr) = serde_json::from_str::<Vec<Value>>(&json_str) {
                    if let Some(focused) = arr
                        .iter()
                        .find(|w| w.get("focus").and_then(|f| f.as_bool()) == Some(true))
                    {
                        let cls = focused
                            .get("wm_class")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let title = focused
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let combined = format!("{cls} {title}").trim().to_string();
                        if !combined.is_empty() {
                            return Some(combined);
                        }
                    }
                }
            }
        }
    }

    // Fallback: xdotool (X11 / XWayland)
    if let Ok(out) = Command::new("xdotool")
        .args(["getactivewindow", "getwindowname"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }

    None
}
