//! Live integrations with the local coding-agent runtimes:
//! - Orca (`orca worktree ps --json` through the Linux CLI shim)
//! - OpenBot (read-only SQLite projection DB)
//! - T3 Code (read-only SQLite projection DB)
//!
//! Everything here is best-effort: missing apps, DBs or CLIs never panic and
//! simply surface an offline/error state in the snapshot.

use chrono::{DateTime, SecondsFormat, Utc};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct IntegrationItem {
    pub id: String,
    pub name: String,
    /// "agent" (live agent session/persona) | "thread" | "delivery"
    pub kind: String,
    pub state: String,
    pub active: bool,
    pub provider: String,
    pub model: String,
    pub project: String,
    pub branch: String,
    pub title: String,
    pub detail: String,
    pub tool: String,
    pub updated_at: String,
    pub updated_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct SourceSnapshot {
    pub id: String,
    pub name: String,
    pub accent: String,
    pub app_running: bool,
    pub online: bool,
    /// "live" | "idle" | "offline" | "error" | "loading"
    pub status: String,
    pub status_detail: String,
    pub active_agents: usize,
    pub active_tasks: usize,
    pub active_count: usize,
    pub total_agents: usize,
    pub total_tasks: usize,
    pub agents: Vec<IntegrationItem>,
    pub tasks: Vec<IntegrationItem>,
    pub error: Option<String>,
}

impl SourceSnapshot {
    pub fn new(id: &str, name: &str, accent: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            accent: accent.into(),
            status: "loading".into(),
            status_detail: "Checking…".into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct IntegrationSnapshot {
    pub updated_at: String,
    pub updated_ms: i64,
    pub orca: SourceSnapshot,
    pub openbot: SourceSnapshot,
    pub t3code: SourceSnapshot,
    pub active_total: usize,
}

impl Default for IntegrationSnapshot {
    fn default() -> Self {
        Self::empty()
    }
}

impl IntegrationSnapshot {
    pub fn empty() -> Self {
        Self {
            updated_at: String::new(),
            updated_ms: 0,
            orca: SourceSnapshot::new("orca", "Orca", "#F59E0B"),
            openbot: SourceSnapshot::new("openbot", "OpenBot", "#EF4444"),
            t3code: SourceSnapshot::new("t3code", "T3 Code", "#A78BFA"),
            active_total: 0,
        }
    }

    pub fn same_sources(&self, other: &Self) -> bool {
        self.orca == other.orca && self.openbot == other.openbot && self.t3code == other.t3code
    }

    /// Resolve a user-configured dock agent (id + display name) to a live source.
    pub fn source_for(&self, id: &str, name: &str) -> Option<&SourceSnapshot> {
        let norm: String = format!("{id} {name}")
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if norm.contains("openbot") {
            Some(&self.openbot)
        } else if norm.contains("orca") {
            Some(&self.orca)
        } else if norm.contains("t3") {
            Some(&self.t3code)
        } else {
            None
        }
    }

    /// Top live item for the 85x406 dock: prefers a working/running agent,
    /// then falls back to the most recent pending task (queued delivery/run).
    pub fn top_activity(&self) -> Option<(&SourceSnapshot, &IntegrationItem)> {
        let sources = [&self.orca, &self.openbot, &self.t3code];
        let mut best_agent: Option<(&SourceSnapshot, &IntegrationItem, (u8, i64))> = None;
        let mut best_task: Option<(&SourceSnapshot, &IntegrationItem, (u8, i64))> = None;
        for src in sources {
            for it in src.agents.iter().filter(|i| i.active) {
                let score = (state_priority(&it.state), it.updated_ms);
                if best_agent.as_ref().map(|b| score > b.2).unwrap_or(true) {
                    best_agent = Some((src, it, score));
                }
            }
            for it in src.tasks.iter().filter(|i| i.active) {
                let score = (state_priority(&it.state), it.updated_ms);
                if best_task.as_ref().map(|b| score > b.2).unwrap_or(true) {
                    best_task = Some((src, it, score));
                }
            }
        }
        best_agent
            .map(|(s, i, _)| (s, i))
            .or_else(|| best_task.map(|(s, i, _)| (s, i)))
    }
}

#[derive(Clone)]
pub struct IntegrationsCollector {
    snapshot: Arc<RwLock<IntegrationSnapshot>>,
}

impl IntegrationsCollector {
    pub fn new() -> Self {
        Self {
            snapshot: Arc::new(RwLock::new(IntegrationSnapshot::empty())),
        }
    }

    pub fn snapshot(&self) -> IntegrationSnapshot {
        self.snapshot.read().clone()
    }

    /// Polls Orca/OpenBot/T3 Code periodically in a blocking worker thread.
    /// `on_change` is invoked only when the collected data actually changes.
    pub fn start_loop<F>(&self, on_change: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        let snap = self.snapshot.clone();
        tokio::spawn(async move {
            loop {
                let collected = tokio::task::spawn_blocking(|| {
                    (collect_orca(), collect_openbot(), collect_t3code())
                })
                .await;
                if let Ok((orca, openbot, t3code)) = collected {
                    let now = Utc::now();
                    let active_total = orca.active_count + openbot.active_count + t3code.active_count;
                    let next = IntegrationSnapshot {
                        updated_at: now.to_rfc3339_opts(SecondsFormat::Millis, true),
                        updated_ms: now.timestamp_millis(),
                        orca,
                        openbot,
                        t3code,
                        active_total,
                    };
                    let changed = {
                        let mut cur = snap.write();
                        let same = cur.updated_ms != 0 && cur.same_sources(&next);
                        if same {
                            // Keep the latest poll timestamp without spamming the UI.
                            cur.updated_at = next.updated_at.clone();
                            cur.updated_ms = next.updated_ms;
                            cur.active_total = next.active_total;
                            false
                        } else {
                            *cur = next;
                            true
                        }
                    };
                    if changed {
                        on_change();
                    }
                }
                tokio::time::sleep(Duration::from_millis(2500)).await;
            }
        });
    }
}

impl Default for IntegrationsCollector {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn state_priority(state: &str) -> u8 {
    match state.trim().to_lowercase().as_str() {
        "working" | "running" | "executing" | "in_progress" | "in-progress" | "streaming" => 3,
        "queued" | "pending" | "starting" | "preparing" => 2,
        "idle" => 1,
        _ => 0,
    }
}

fn is_active_state(state: &str) -> bool {
    matches!(
        state.trim().to_lowercase().as_str(),
        "working"
            | "running"
            | "executing"
            | "in_progress"
            | "in-progress"
            | "streaming"
            | "queued"
            | "pending"
            | "starting"
            | "preparing"
    )
}

fn sort_items(items: &mut [IntegrationItem]) {
    items.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| state_priority(&b.state).cmp(&state_priority(&a.state)))
            .then_with(|| b.updated_ms.cmp(&a.updated_ms))
    });
}

fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

fn is_proc_running(pattern: &str) -> bool {
    Command::new("pgrep")
        .args(["-if", pattern])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn val_str(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn val_i64(v: &Value, key: &str) -> i64 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

/// Removes light markdown decoration (links keep their label, emphasis markers
/// and inline code ticks are dropped) so previews stay clean in the dock/UI.
fn strip_markdown(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '[' {
            // [label](url) or [label][ref] -> label
            if let Some(rel_close) = chars[i + 1..].iter().position(|&x| x == ']') {
                let close = i + 1 + rel_close;
                let followed_by_paren = close + 1 < chars.len() && chars[close + 1] == '(';
                let followed_by_bracket = close + 1 < chars.len() && chars[close + 1] == '[';
                if followed_by_paren || followed_by_bracket {
                    let label: String = chars[i + 1..close].iter().collect();
                    if followed_by_paren {
                        if let Some(rel_end) = chars[close + 2..].iter().position(|&x| x == ')') {
                            out.push_str(&strip_markdown(&label));
                            i = close + 2 + rel_end + 1;
                            continue;
                        }
                        // Truncated link (preview cut mid-URL): keep the label and drop the rest.
                        out.push_str(&strip_markdown(&label));
                        break;
                    }
                    out.push_str(&strip_markdown(&label));
                    i = close + 2;
                    continue;
                }
            }
            i += 1;
            continue;
        }
        if matches!(c, '`' | '*' | '_' | '~') {
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn clean_text(s: &str, max_chars: usize) -> String {
    let stripped = strip_markdown(s);
    let mut out = String::new();
    let mut last_space = false;
    for ch in stripped.chars() {
        if ch.is_whitespace() {
            if !last_space && !out.is_empty() {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    let trimmed = out.trim().trim_start_matches(['#', '>', '-', '*']).trim();
    truncate_chars(trimmed, max_chars)
}

fn truncate_chars(s: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    let mut out: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        out.pop();
        out.push('…');
    }
    out
}

fn iso_from_ms(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    DateTime::<Utc>::from_timestamp_millis(ms)
        .map(|d| d.to_rfc3339_opts(SecondsFormat::Millis, true))
        .unwrap_or_default()
}

fn ms_from_iso(s: &str) -> i64 {
    let t = s.trim();
    if t.is_empty() {
        return 0;
    }
    DateTime::parse_from_rfc3339(t)
        .map(|d| d.timestamp_millis())
        .unwrap_or(0)
}

fn strip_heads(branch: &str) -> String {
    branch.trim().trim_start_matches("refs/heads/").to_string()
}

fn arr<'a>(v: &'a Value, key: &str) -> Vec<&'a Value> {
    v.get(key).and_then(|x| x.as_array()).map(|a| a.iter().collect()).unwrap_or_default()
}

fn sqlite_json(db: &Path, sql: &str) -> Result<Value, String> {
    if !db.exists() {
        return Err(format!("database not found: {}", db.display()));
    }
    let out = Command::new("sqlite3")
        .arg("-readonly")
        .arg("-noheader")
        .arg("-list")
        .arg("-cmd")
        .arg(".timeout 1500")
        .arg(db)
        .arg(sql)
        .output()
        .map_err(|e| format!("sqlite3: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "sqlite3 failed".into() } else { err });
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(line).map_err(|e| format!("invalid response from sqlite3: {e}"))
}

// ---------------------------------------------------------------------------
// Orca
// ---------------------------------------------------------------------------

fn collect_orca() -> SourceSnapshot {
    let mut src = SourceSnapshot::new("orca", "Orca", "#F59E0B");
    src.app_running = is_proc_running("orca-ide");

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("VISIONDECK_ORCA_CLI") {
        if !p.trim().is_empty() {
            candidates.push(PathBuf::from(p));
        }
    }
    candidates.push(home_dir().join(".config/orca/linux-orca-cli-shim/orca"));
    candidates.push(PathBuf::from("/usr/lib/orca-ide/bin/orca-ide"));
    let bin = candidates.into_iter().find(|p| p.exists());
    let Some(bin) = bin else {
        src.online = false;
        src.status = if src.app_running { "error".into() } else { "offline".into() };
        src.status_detail = if src.app_running { "Orca CLI not found".into() } else { "App closed".into() };
        src.error = Some("Orca CLI not found (shim at ~/.config/orca/linux-orca-cli-shim/orca)".into());
        return src;
    };

    // `timeout` protects the polling loop if the CLI/daemon hangs.
    let out = Command::new("timeout")
        .arg("5")
        .arg(&bin)
        .args(["worktree", "ps", "--json"])
        .output();
    let out = match out {
        Ok(o) => o,
        Err(e) => {
            src.online = false;
            src.status = "error".into();
            let msg = format!("failed to run Orca CLI: {e}");
            src.error = Some(msg.clone());
            src.status_detail = msg;
            return src;
        }
    };
    if !out.status.success() {
        let raw_err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let msg = if raw_err.is_empty() {
            if out.status.code() == Some(124) { "Orca CLI timed out".into() } else { "Orca CLI returned an error".into() }
        } else {
            clean_text(&raw_err, 180)
        };
        src.online = false;
        src.status = if src.app_running { "error".into() } else { "offline".into() };
        src.status_detail = if src.app_running { msg.clone() } else { "App closed".into() };
        src.error = Some(msg);
        return src;
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let json_start = stdout.find('{').unwrap_or(0);
    let parsed: Value = match serde_json::from_str(&stdout[json_start..]) {
        Ok(v) => v,
        Err(e) => {
            src.online = false;
            src.status = "error".into();
            let msg = format!("invalid response from Orca CLI: {e}");
            src.error = Some(msg.clone());
            src.status_detail = msg;
            return src;
        }
    };
    if parsed.get("ok").and_then(|v| v.as_bool()) == Some(false) {
        let msg = val_str(&parsed, "error");
        let msg = if msg.is_empty() { "Orca CLI returned ok=false".into() } else { clean_text(&msg, 180) };
        src.online = false;
        src.status = "error".into();
        src.error = Some(msg.clone());
        src.status_detail = msg;
        return src;
    }

    let worktrees = parsed
        .pointer("/result/worktrees")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut agents: Vec<IntegrationItem> = Vec::new();
    for (wi, w) in worktrees.iter().enumerate() {
        let wt_name = val_str(w, "displayName");
        let wt_name = if wt_name.trim().is_empty() { format!("worktree {}", wi + 1) } else { wt_name };
        let repo = val_str(w, "repo");
        let project = if repo.trim().is_empty() || repo.trim() == "~" { wt_name.clone() } else { repo.trim().to_string() };
        let branch = strip_heads(&val_str(w, "branch"));
        let wt_status = val_str(w, "status");
        let wt_updated = val_i64(w, "lastActivityAt");

        let Some(agent_list) = w.get("agents").and_then(|v| v.as_array()) else { continue };
        for (ai, a) in agent_list.iter().enumerate() {
            let agent_type = val_str(a, "agentType");
            let mut state = val_str(a, "state");
            if state.trim().is_empty() {
                state = wt_status.clone();
            }
            let active = state.eq_ignore_ascii_case("working");
            let conv = val_str(a, "conversationName");
            let task_title = val_str(a, "taskTitle");
            let prompt = val_str(a, "prompt");
            let last_msg = val_str(a, "lastAssistantMessage");
            let display = if !conv.trim().is_empty() {
                clean_text(&conv, 90)
            } else if !task_title.trim().is_empty() {
                clean_text(&task_title, 90)
            } else {
                format!("{} · {}", if agent_type.trim().is_empty() { "session" } else { agent_type.trim() }, wt_name)
            };

            let title = if !prompt.trim().is_empty() {
                clean_text(&prompt, 220)
            } else {
                clean_text(&task_title, 220)
            };
            let detail = if !last_msg.trim().is_empty() {
                clean_text(&last_msg, 320)
            } else if !prompt.trim().is_empty() {
                clean_text(&prompt, 320)
            } else {
                String::new()
            };

            let tool_name = val_str(a, "toolName");
            let tool_input = clean_text(&val_str(a, "toolInput"), 70);
            let tool = if tool_name.trim().is_empty() {
                String::new()
            } else if tool_input.is_empty() {
                tool_name.trim().to_string()
            } else {
                format!("{} · {}", tool_name.trim(), tool_input)
            };

            let main_started = a.get("mainAgent").map(|m| val_i64(m, "stateStartedAt")).unwrap_or(0);
            let updated_ms = [
                val_i64(a, "updatedAt"),
                val_i64(a, "stateStartedAt"),
                main_started,
                wt_updated,
            ]
            .into_iter()
            .filter(|x| *x > 0)
            .max()
            .unwrap_or(0);

            let session_id = val_str(a, "orcaSessionId");
            let pane_key = val_str(a, "paneKey");
            let id = if !session_id.trim().is_empty() {
                session_id.trim().to_string()
            } else if !pane_key.trim().is_empty() {
                pane_key.trim().to_string()
            } else {
                format!("orca-{wi}-{ai}")
            };

            agents.push(IntegrationItem {
                id,
                name: display,
                kind: "agent".into(),
                state: state.to_lowercase(),
                active,
                provider: agent_type.trim().to_string(),
                model: String::new(),
                project: project.clone(),
                branch: branch.clone(),
                title,
                detail,
                tool,
                updated_at: iso_from_ms(updated_ms),
                updated_ms,
            });
        }
    }

    sort_items(&mut agents);
    src.online = true;
    src.active_agents = agents.iter().filter(|a| a.active).count();
    src.active_count = src.active_agents;
    src.total_agents = agents.len();
    src.status = if src.active_agents > 0 { "live".into() } else { "idle".into() };
    src.status_detail = if src.active_agents > 0 {
        format!("{} active · {} sessions · {} worktrees", src.active_agents, agents.len(), worktrees.len())
    } else if agents.is_empty() {
        format!("No sessions · {} worktrees", worktrees.len())
    } else {
        format!("{} sessions · {} worktrees · no active agents", agents.len(), worktrees.len())
    };
    src.agents = agents;
    src
}

// ---------------------------------------------------------------------------
// OpenBot
// ---------------------------------------------------------------------------

fn collect_openbot() -> SourceSnapshot {
    let mut src = SourceSnapshot::new("openbot", "OpenBot", "#EF4444");
    src.app_running = is_proc_running("openbot");

    let db = home_dir().join(".config/OpenBot/openbot.db");
    let sql = r#"
SELECT json_object(
  'agents', json((SELECT json_group_array(json_object(
      'id', agent_id,
      'name', COALESCE(json_extract(agent_json,'$.name'),'Agent'),
      'title', COALESCE(json_extract(agent_json,'$.title'),''),
      'provider', COALESCE(json_extract(agent_json,'$.provider'),''),
      'model', COALESCE(json_extract(agent_json,'$.model'),''),
      'preview', COALESCE(json_extract(agent_json,'$.preview'),''),
      'updated', COALESCE(json_extract(agent_json,'$.updatedAt'),'')
  )) FROM projection_agents)),
  'active_turns', json((SELECT json_group_array(json_object(
      'turn_id', t.turn_id,
      'thread_id', t.thread_id,
      'status', t.status,
      'started', COALESCE(t.started_at,''),
      'title', COALESCE(at.title, pt.title, ''),
      'agent_id', COALESCE(at.agent_id, pt.agent_id, ''),
      'detail', COALESCE((SELECT substr(json_extract(m.message_json,'$.text'),1,360) FROM projection_thread_messages m WHERE m.thread_id = t.thread_id AND m.author='assistant' AND COALESCE(json_extract(m.message_json,'$.text'),'') <> '' ORDER BY m.created_at DESC, m.ordinal DESC LIMIT 1), '')
  )) FROM projection_turns t
     LEFT JOIN projection_agent_threads at ON at.thread_id = t.thread_id
     LEFT JOIN projection_threads pt ON pt.thread_id = t.thread_id
     WHERE t.status NOT IN ('completed','failed','interrupted','cancelled'))),
  'threads', json((SELECT json_group_array(json_object(
      'id', at.thread_id,
      'agent_id', at.agent_id,
      'title', at.title,
      'outcome', COALESCE(at.outcome,''),
      'updated', at.updated_at,
      'active_turn', COALESCE((SELECT t.status FROM projection_turns t WHERE t.turn_id = pt.active_turn_id), ''),
      'detail', COALESCE((SELECT substr(json_extract(m.message_json,'$.text'),1,360) FROM projection_thread_messages m WHERE m.thread_id = at.thread_id AND m.author='assistant' AND COALESCE(json_extract(m.message_json,'$.text'),'') <> '' ORDER BY m.created_at DESC, m.ordinal DESC LIMIT 1), '')
  )) FROM (SELECT * FROM projection_agent_threads WHERE archived_at IS NULL ORDER BY updated_at DESC LIMIT 12) at
     LEFT JOIN projection_threads pt ON pt.thread_id = at.thread_id)),
  'pending', json((SELECT json_group_array(json_object(
      'id', d.delivery_id,
      'agent_id', d.recipient_agent_id,
      'status', d.status,
      'created', d.created_at,
      'turn_status', COALESCE((SELECT t.status FROM projection_turns t WHERE t.turn_id = d.delivery_id), ''),
      'text', COALESCE((SELECT substr(m.text,1,360) FROM projection_mailbox_messages m WHERE m.message_id = d.message_id), '')
  )) FROM (SELECT * FROM projection_deliveries WHERE status NOT IN ('completed','failed','interrupted','cancelled') ORDER BY created_at DESC LIMIT 12) d))
)"#;

    let v = match sqlite_json(&db, sql) {
        Ok(v) if !v.is_null() => v,
        Ok(_) => {
            src.online = false;
            src.status = "error".into();
            src.error = Some("OpenBot has no data".into());
            src.status_detail = "OpenBot database is empty".into();
            return src;
        }
        Err(e) => {
            let msg = clean_text(&e, 180);
            src.online = false;
            src.status = if src.app_running { "error".into() } else { "offline".into() };
            src.status_detail = if src.app_running { msg.clone() } else { "App closed".into() };
            src.error = Some(msg);
            return src;
        }
    };

    let agents_raw = arr(&v, "agents");
    let turns_raw = arr(&v, "active_turns");
    let threads_raw = arr(&v, "threads");
    let pending_raw = arr(&v, "pending");

    // agent_id -> (name, provider, model)
    let mut agent_meta: HashMap<String, (String, String, String)> = HashMap::new();
    for a in &agents_raw {
        let id = val_str(a, "id");
        if id.is_empty() {
            continue;
        }
        agent_meta.insert(
            id,
            (val_str(a, "name"), val_str(a, "provider"), val_str(a, "model")),
        );
    }

    // Pick the most relevant active turn per agent (latest started).
    let mut turn_by_agent: HashMap<String, &Value> = HashMap::new();
    for t in &turns_raw {
        let aid = val_str(t, "agent_id");
        if aid.is_empty() {
            continue;
        }
        let newer = turn_by_agent
            .get(&aid)
            .map(|cur| ms_from_iso(&val_str(t, "started")) >= ms_from_iso(&val_str(cur, "started")))
            .unwrap_or(true);
        if newer {
            turn_by_agent.insert(aid, *t);
        }
    }

    // Latest thread per agent (already ordered by updated_at desc in SQL).
    let mut thread_by_agent: HashMap<String, &Value> = HashMap::new();
    for th in &threads_raw {
        let aid = val_str(th, "agent_id");
        if !aid.is_empty() {
            thread_by_agent.entry(aid).or_insert(*th);
        }
    }

    // Pending deliveries per agent (latest first in SQL).
    let mut pending_by_agent: HashMap<String, (&Value, usize)> = HashMap::new();
    for p in &pending_raw {
        let aid = val_str(p, "agent_id");
        let entry = pending_by_agent.entry(aid).or_insert((*p, 0usize));
        entry.1 += 1;
    }

    let mut agents: Vec<IntegrationItem> = Vec::new();
    for a in &agents_raw {
        let id = val_str(a, "id");
        let name = val_str(a, "name");
        let provider = val_str(a, "provider");
        let model = val_str(a, "model");
        let turn = turn_by_agent.get(&id).copied();
        let pending = pending_by_agent.get(&id).copied();
        let latest_thread = thread_by_agent.get(&id).copied();

        let state = if let Some(t) = turn {
            let raw = val_str(t, "status").to_lowercase();
            match raw.as_str() {
                "in_progress" | "in-progress" | "streaming" => "running".to_string(),
                other if !other.is_empty() => other.to_string(),
                _ => "running".to_string(),
            }
        } else if pending.map(|(_, n)| n > 0).unwrap_or(false) {
            "queued".to_string()
        } else {
            "idle".to_string()
        };
        let active = turn.is_some();

        let detail = if let Some(t) = turn {
            let d = clean_text(&val_str(t, "detail"), 320);
            if !d.is_empty() { d } else { clean_text(&val_str(a, "preview"), 320) }
        } else if let Some((p, _)) = pending {
            let txt = clean_text(&val_str(p, "text"), 320);
            if !txt.is_empty() { txt } else { clean_text(&val_str(a, "preview"), 320) }
        } else {
            clean_text(&val_str(a, "preview"), 320)
        };

        let mut updated_ms = ms_from_iso(&val_str(a, "updated"));
        if let Some(t) = turn {
            updated_ms = updated_ms.max(ms_from_iso(&val_str(t, "started")));
        }
        if let Some((p, _)) = pending {
            updated_ms = updated_ms.max(ms_from_iso(&val_str(p, "created")));
        }
        if updated_ms == 0 {
            if let Some(th) = latest_thread {
                updated_ms = ms_from_iso(&val_str(th, "updated"));
            }
        }

        // If a queued delivery exists, surface it as the task title hint on the persona.
        let title = if state == "queued" {
            if let Some((p, _)) = pending {
                let txt = clean_text(&val_str(p, "text"), 160);
                if !txt.is_empty() { txt } else { clean_text(&val_str(a, "title"), 160) }
            } else {
                clean_text(&val_str(a, "title"), 160)
            }
        } else {
            clean_text(&val_str(a, "title"), 160)
        };

        agents.push(IntegrationItem {
            id,
            name: if name.is_empty() { "Agent".into() } else { name },
            kind: "agent".into(),
            state,
            active,
            provider,
            model,
            project: String::new(),
            branch: String::new(),
            title,
            detail,
            tool: String::new(),
            updated_at: iso_from_ms(updated_ms),
            updated_ms,
        });
    }
    sort_items(&mut agents);

    let mut tasks: Vec<IntegrationItem> = Vec::new();
    for th in &threads_raw {
        let aid = val_str(th, "agent_id");
        let (aname, provider, model) = agent_meta
            .get(&aid)
            .cloned()
            .unwrap_or_else(|| ("OpenBot".into(), String::new(), String::new()));
        let active_turn = val_str(th, "active_turn").to_lowercase();
        let outcome = val_str(th, "outcome").to_lowercase();
        let active = is_active_state(&active_turn);
        let state = if !active_turn.is_empty() {
            match active_turn.as_str() {
                "in_progress" | "in-progress" | "streaming" => "running".to_string(),
                other => other.to_string(),
            }
        } else if !outcome.is_empty() {
            outcome
        } else {
            "idle".into()
        };
        let updated_ms = ms_from_iso(&val_str(th, "updated"));
        tasks.push(IntegrationItem {
            id: val_str(th, "id"),
            name: aname,
            kind: "thread".into(),
            state,
            active,
            provider: provider.clone(),
            model: model.clone(),
            project: String::new(),
            branch: String::new(),
            title: clean_text(&val_str(th, "title"), 180),
            detail: clean_text(&val_str(th, "detail"), 320),
            tool: String::new(),
            updated_at: iso_from_ms(updated_ms),
            updated_ms,
        });
    }
    for p in &pending_raw {
        let aid = val_str(p, "agent_id");
        let (aname, provider, model) = agent_meta
            .get(&aid)
            .cloned()
            .unwrap_or_else(|| ("OpenBot".into(), String::new(), String::new()));
        let status = val_str(p, "status").to_lowercase();
        let active = is_active_state(&status);
        let text = clean_text(&val_str(p, "text"), 200);
        let updated_ms = ms_from_iso(&val_str(p, "created"));
        tasks.push(IntegrationItem {
            id: val_str(p, "id"),
            name: aname,
            kind: "delivery".into(),
            state: if status.is_empty() { "queued".into() } else { status },
            active,
            provider: provider.clone(),
            model: model.clone(),
            project: String::new(),
            branch: String::new(),
            title: if text.is_empty() { "Message queued".into() } else { text },
            detail: String::new(),
            tool: String::new(),
            updated_at: iso_from_ms(updated_ms),
            updated_ms,
        });
    }
    sort_items(&mut tasks);

    src.online = true;
    src.active_agents = agents.iter().filter(|a| a.active).count();
    src.active_tasks = tasks.iter().filter(|t| t.active).count();
    src.active_count = src.active_agents + src.active_tasks;
    src.total_agents = agents.len();
    src.total_tasks = tasks.len();
    src.status = if src.active_count > 0 { "live".into() } else { "idle".into() };

    let pending_n = pending_raw.len();
    src.status_detail = if src.active_count > 0 {
        let mut parts: Vec<String> = Vec::new();
        if src.active_agents > 0 {
            parts.push(format!("{} running", src.active_agents));
        }
        if pending_n > 0 {
            parts.push(format!("{} queued", pending_n));
        }
        if parts.is_empty() {
            parts.push(format!("{} active", src.active_count));
        }
        format!("{} · {} agents · {} threads", parts.join(" · "), agents.len(), threads_raw.len())
    } else {
        format!("{} agents · {} threads · no activity", agents.len(), threads_raw.len())
    };
    src.agents = agents;
    src.tasks = tasks;
    src
}

// ---------------------------------------------------------------------------
// T3 Code
// ---------------------------------------------------------------------------

fn collect_t3code() -> SourceSnapshot {
    let mut src = SourceSnapshot::new("t3code", "T3 Code", "#A78BFA");
    src.app_running = is_proc_running("t3code");

    let db = home_dir().join(".t3/userdata/statev2.sqlite");
    let sql = r#"
SELECT json_object(
  'projects', (SELECT COUNT(*) FROM projection_projects),
  'total_runs', (SELECT COUNT(*) FROM orchestration_v2_projection_runs),
  'threads', json((
    SELECT json_group_array(json_object(
      'id', t.thread_id,
      'project', COALESCE(p.title, ''),
      'title', COALESCE(t.title, 'Untitled'),
      'provider', COALESCE(NULLIF(t.provider_instance_id,''), t.default_provider, ''),
      'model', COALESCE(json_extract(t.payload_json,'$.modelSelection.model'), ''),
      'updated', t.updated_at,
      'run_status', COALESCE((SELECT r.status FROM orchestration_v2_projection_runs r WHERE r.thread_id = t.thread_id ORDER BY r.ordinal DESC LIMIT 1), ''),
      'run_requested', COALESCE((SELECT r.requested_at FROM orchestration_v2_projection_runs r WHERE r.thread_id = t.thread_id ORDER BY r.ordinal DESC LIMIT 1), ''),
      'last_message', COALESCE((SELECT substr(json_extract(m.payload_json,'$.text'),1,400) FROM orchestration_v2_projection_messages m WHERE m.thread_id = t.thread_id AND m.role='assistant' AND COALESCE(json_extract(m.payload_json,'$.text'),'') <> '' ORDER BY m.created_at DESC, m.message_id DESC LIMIT 1), ''),
      'last_message_at', COALESCE((SELECT m.created_at FROM orchestration_v2_projection_messages m WHERE m.thread_id = t.thread_id AND m.role='assistant' AND COALESCE(json_extract(m.payload_json,'$.text'),'') <> '' ORDER BY m.created_at DESC, m.message_id DESC LIMIT 1), ''),
      'last_user', COALESCE((SELECT substr(json_extract(m.payload_json,'$.text'),1,360) FROM orchestration_v2_projection_messages m WHERE m.thread_id = t.thread_id AND m.role='user' AND COALESCE(json_extract(m.payload_json,'$.text'),'') <> '' ORDER BY m.created_at DESC, m.message_id DESC LIMIT 1), '')
    ))
    FROM (SELECT * FROM orchestration_v2_projection_threads WHERE deleted_at IS NULL AND archived_at IS NULL ORDER BY updated_at DESC LIMIT 12) t
    LEFT JOIN projection_projects p ON p.project_id = t.project_id
  ))
)"#;

    let v = match sqlite_json(&db, sql) {
        Ok(v) if !v.is_null() => v,
        Ok(_) => {
            src.online = false;
            src.status = "error".into();
            src.error = Some("T3 Code has no data".into());
            src.status_detail = "T3 Code database is empty".into();
            return src;
        }
        Err(e) => {
            let msg = clean_text(&e, 180);
            src.online = false;
            src.status = if src.app_running { "error".into() } else { "offline".into() };
            src.status_detail = if src.app_running { msg.clone() } else { "App closed".into() };
            src.error = Some(msg);
            return src;
        }
    };

    let threads_raw = arr(&v, "threads");
    let projects_count = val_i64(&v, "projects");
    let total_runs = val_i64(&v, "total_runs");

    let mut agents: Vec<IntegrationItem> = Vec::new();
    for t in &threads_raw {
        let id = val_str(t, "id");
        let title = clean_text(&val_str(t, "title"), 180);
        let project = val_str(t, "project");
        let provider = val_str(t, "provider");
        let model = val_str(t, "model");
        let run_status_raw = val_str(t, "run_status").to_lowercase();
        // A thread is active only while its LATEST run is not final.
        let state = if run_status_raw.is_empty() {
            "idle".to_string()
        } else {
            match run_status_raw.as_str() {
                "in_progress" | "in-progress" | "streaming" => "running".to_string(),
                other => other.to_string(),
            }
        };
        let active = is_active_state(&state);

        let last_user = clean_text(&val_str(t, "last_user"), 300);
        let detail = clean_text(&val_str(t, "last_message"), 360);
        let updated_ms = [
            ms_from_iso(&val_str(t, "updated")),
            ms_from_iso(&val_str(t, "run_requested")),
            ms_from_iso(&val_str(t, "last_message_at")),
        ]
        .into_iter()
        .max()
        .unwrap_or(0);

        agents.push(IntegrationItem {
            id,
            name: if title.is_empty() { "Untitled".into() } else { title },
            kind: "agent".into(),
            state,
            active,
            provider,
            model,
            project,
            branch: String::new(),
            title: last_user,
            detail,
            tool: String::new(),
            updated_at: iso_from_ms(updated_ms),
            updated_ms,
        });
    }
    sort_items(&mut agents);

    src.online = true;
    src.active_agents = agents.iter().filter(|a| a.active).count();
    src.active_count = src.active_agents;
    src.total_agents = agents.len();
    src.total_tasks = 0;
    src.status = if src.active_agents > 0 { "live".into() } else { "idle".into() };
    if src.active_agents > 0 {
        src.status_detail = format!(
            "{} running · {} threads · {} projects",
            src.active_agents,
            agents.len(),
            projects_count
        );
    } else {
        src.status_detail = format!(
            "{} threads · {} projects · {} runs",
            agents.len(),
            projects_count,
            total_runs
        );
    }
    src.agents = agents;
    src
}

// ---------------------------------------------------------------------------
// Desktop notification capture (read-only session D-Bus monitor)
// ---------------------------------------------------------------------------

/// A real desktop notification captured from org.freedesktop.Notifications.Notify.
pub struct DesktopNotification {
    pub app_name: String,
    pub summary: String,
    pub body: String,
}

const NOTIFY_MATCH_RULE: &str =
    "type='method_call',interface='org.freedesktop.Notifications',member='Notify'";

/// Spawns a background thread that watches the session bus for Notify method
/// calls via `dbus-monitor` (GNOME Shell keeps owning the notification server)
/// and forwards each parsed notification to `on_notify`. Restarts dbus-monitor
/// with backoff if it exits; degrades to a warning when it is not installed.
pub fn spawn_desktop_notification_monitor<F>(on_notify: F)
where
    F: Fn(DesktopNotification) + Send + Sync + 'static,
{
    if Command::new("dbus-monitor")
        .arg("--version")
        .output()
        .is_err()
    {
        tracing::warn!("dbus-monitor not found; desktop notification capture disabled");
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("vd-dbus-notifications".into())
        .spawn(move || {
            let mut backoff = Duration::from_secs(2);
            loop {
                let child = Command::new("dbus-monitor")
                    .arg("--session")
                    .arg(NOTIFY_MATCH_RULE)
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null())
                    .spawn();
                let mut child = match child {
                    Ok(c) => c,
                    Err(e) => {
                        tracing::warn!(
                            "failed to spawn dbus-monitor: {e}; retrying in {}s",
                            backoff.as_secs()
                        );
                        std::thread::sleep(backoff);
                        backoff = (backoff * 2).min(Duration::from_secs(30));
                        continue;
                    }
                };
                backoff = Duration::from_secs(2);
                let stdout = match child.stdout.take() {
                    Some(s) => s,
                    None => {
                        let _ = child.kill();
                        let _ = child.wait();
                        std::thread::sleep(backoff);
                        continue;
                    }
                };
                let mut lines = BufReader::new(stdout).lines().map_while(|l| l.ok()).peekable();
                // Dedupe rapid repeats: GNOME Shell re-broadcasts every Notify
                // call to the session bus, so each notification arrives twice.
                let mut recent: Vec<(String, Instant)> = Vec::new();
                while let Some(line) = lines.next() {
                    if !(line.starts_with("method call")
                        && line.contains("interface=org.freedesktop.Notifications")
                        && line.contains("member=Notify"))
                    {
                        continue;
                    }
                    let Some(n) = parse_notify_call(&mut lines) else { continue };
                    if n.summary.trim().is_empty() && n.body.trim().is_empty() {
                        continue;
                    }
                    // Ignore VisionDeck's own notifications.
                    if n.app_name.to_lowercase().contains("visiondeck") {
                        continue;
                    }
                    let key = format!("{}\u{1}{}\u{1}{}", n.app_name, n.summary, n.body);
                    let now = Instant::now();
                    recent.retain(|(_, t)| now.duration_since(*t) < Duration::from_secs(4));
                    if recent.iter().any(|(k, _)| *k == key) {
                        continue;
                    }
                    recent.push((key, now));
                    if recent.len() > 32 {
                        recent.remove(0);
                    }
                    on_notify(n);
                }
                let _ = child.wait();
                tracing::warn!("dbus-monitor exited; restarting in {}s", backoff.as_secs());
                std::thread::sleep(backoff);
                backoff = (backoff * 2).min(Duration::from_secs(30));
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("could not start desktop notification monitor thread: {e}");
    }
}

/// True when a line starts a new top-level D-Bus argument (3-space indent).
/// Deeper-indented lines (dict entries, array elements) are not arguments.
fn is_dbus_arg_line(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("   ") else { return false };
    if rest.starts_with(' ') {
        return false;
    }
    const TYPE_PREFIXES: &[&str] = &[
        "string ", "uint32 ", "int32 ", "uint16 ", "int16 ", "uint64 ", "int64 ",
        "byte ", "boolean ", "double ", "array ", "variant ", "dict entry(",
        "object path ", "signature ", "unix fd ",
    ];
    TYPE_PREFIXES.iter().any(|t| rest.starts_with(t))
}

/// A multi-line string argument ends at a line whose final quote closes the
/// string AND whose successor starts a new argument or a new bus message.
/// dbus-monitor prints inner quotes unescaped, so only the LAST quote of the
/// closing line is stripped.
fn string_arg_complete(lines: &mut std::iter::Peekable<impl Iterator<Item = String>>) -> bool {
    match lines.peek() {
        None => true,
        Some(l) => {
            is_dbus_arg_line(l)
                || l.starts_with("method call")
                || l.starts_with("signal ")
                || l.starts_with("error ")
        }
    }
}

/// Reads one `   string "..."` argument, joining continuation lines with '\n'.
fn read_dbus_string_arg(
    lines: &mut std::iter::Peekable<impl Iterator<Item = String>>,
) -> Option<String> {
    let line = lines.next()?;
    let rest = line.strip_prefix("   string \"")?;
    if rest.ends_with('"') && string_arg_complete(lines) {
        return Some(rest[..rest.len() - 1].to_string());
    }
    let mut content = rest.to_string();
    while let Some(l) = lines.next() {
        content.push('\n');
        if l.ends_with('"') && string_arg_complete(lines) {
            content.push_str(&l[..l.len() - 1]);
            return Some(content);
        }
        content.push_str(&l);
    }
    Some(content)
}

/// Parses the argument block of a Notify method call.
/// Signature: s app_name, u replaces_id, s app_icon, s summary, s body, ...
/// The remaining arguments (actions/hints/timeout) are left for the scanner.
fn parse_notify_call(
    lines: &mut std::iter::Peekable<impl Iterator<Item = String>>,
) -> Option<DesktopNotification> {
    let app_name = read_dbus_string_arg(lines)?;
    let replaces = lines.next()?;
    if !replaces.trim_start().starts_with("uint32 ") {
        return None;
    }
    let _app_icon = read_dbus_string_arg(lines)?;
    let summary = read_dbus_string_arg(lines)?;
    let body = read_dbus_string_arg(lines)?;
    Some(DesktopNotification { app_name, summary, body })
}
