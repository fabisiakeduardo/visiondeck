import React, { useEffect, useState, useRef } from 'react'
import {
  Puzzle, Network, Sun, Play, Upload, Plus, Trash2, Check, Layers,
  Image as ImageIcon, Copy, Folder, FolderOpen, ArrowLeft, ArrowRight, Monitor, ChevronDown,
  ChevronRight, Search, GripVertical, Bell, ExternalLink, Send,
  Settings, Download, Gauge, Cpu, Moon, Activity,
  SquareTerminal, Clock, Zap, Home, AppWindow,
  Music, Globe, Code, Terminal, Gamepad2, Video, MessageCircle,
  SkipForward, SkipBack, Volume2, Volume1, VolumeX, Thermometer, Box, Lock, X
} from 'lucide-react'

/* Palette item icon names (backend / lucide kebab-case) → components */
const PALETTE_ICONS = {
  folder: Folder, 'arrow-left': ArrowLeft, 'arrow-right': ArrowRight,
  sun: Sun, moon: Moon, 'volume-2': Volume2, 'volume-1': Volume1, 'volume-x': VolumeX,
  play: Play, 'skip-forward': SkipForward, 'skip-back': SkipBack,
  cpu: Cpu, layers: Layers, zap: Zap, box: Box, network: Network,
  thermometer: Thermometer, clock: Clock, x: X, globe: Globe,
  terminal: Terminal, lock: Lock, video: Video,
}

/* running_apps icon names → components (defensive fallback: AppWindow) */
const RUNAPP_ICONS = {
  music: Music, globe: Globe, code: Code, terminal: Terminal,
  'gamepad-2': Gamepad2, video: Video, 'message-circle': MessageCircle,
  browser: Globe, chat: MessageCircle, media: Music,
}

const BUILTIN_PALETTE = [
  {
    id: 'nav',
    name: 'Navigation & Folders',
    items: [
      { name: 'New Folder', icon: 'folder', bg: '#241B0F', accent: '#F59E0B', label: 'FOLDER', action: { type: 'open_folder', folder_id: '__NEW__' }, widget: { type: 'none' } },
      { name: 'Back from Folder', icon: 'arrow-left', bg: '#1B1630', accent: '#A855F7', label: 'BACK', action: { type: 'folder_back' }, widget: { type: 'none' } },
      { name: 'Next Page', icon: 'arrow-right', bg: '#181C2F', accent: '#A855F7', label: 'PAGE >', action: { type: 'next_page' }, widget: { type: 'none' } },
      { name: 'Previous Page', icon: 'arrow-left', bg: '#181C2F', accent: '#A855F7', label: '< PAGE', action: { type: 'prev_page' }, widget: { type: 'none' } },
      { name: 'Brightness +', icon: 'sun', bg: '#1E1E28', accent: '#FACC15', label: 'BRIGHT +', action: { type: 'brightness', delta: 20 }, widget: { type: 'none' } },
      { name: 'Brightness -', icon: 'moon', bg: '#1E1E28', accent: '#94A3B8', label: 'BRIGHT -', action: { type: 'brightness', delta: -20 }, widget: { type: 'none' } },
    ],
  },
  {
    id: 'audio',
    name: 'Audio & Media',
    items: [
      { name: 'Volume +5%', icon: 'volume-2', bg: '#161B2E', accent: '#38BDF8', label: 'VOL +', action: { type: 'audio', op: 'vol_up' }, widget: { type: 'none' } },
      { name: 'Volume -5%', icon: 'volume-1', bg: '#161B2E', accent: '#38BDF8', label: 'VOL -', action: { type: 'audio', op: 'vol_down' }, widget: { type: 'none' } },
      { name: 'Mute + Volume %', icon: 'volume-x', bg: '#221528', accent: '#F43F5E', label: 'AUDIO', action: { type: 'audio', op: 'mute' }, widget: { type: 'audio_volume' } },
      { name: 'Play / Pause', icon: 'play', bg: '#11241E', accent: '#10B981', label: 'PLAY', action: { type: 'audio', op: 'media_play' }, widget: { type: 'media_now_playing' } },
      { name: 'Next Track', icon: 'skip-forward', bg: '#11241E', accent: '#10B981', label: 'NEXT', action: { type: 'audio', op: 'media_next' }, widget: { type: 'none' } },
      { name: 'Previous Track', icon: 'skip-back', bg: '#11241E', accent: '#10B981', label: 'PREV', action: { type: 'audio', op: 'media_prev' }, widget: { type: 'none' } },
    ],
  },
  {
    id: 'widgets',
    name: 'Live Widgets',
    items: [
      { name: 'CPU % + Temp', icon: 'cpu', bg: '#0C1020', accent: '#10B981', label: 'CPU', action: { type: 'none' }, widget: { type: 'cpu' } },
      { name: 'RAM % + GB', icon: 'layers', bg: '#0C1020', accent: '#A855F7', label: 'RAM', action: { type: 'none' }, widget: { type: 'ram' } },
      { name: 'GPU %', icon: 'zap', bg: '#0C1020', accent: '#10B981', label: 'GPU', action: { type: 'none' }, widget: { type: 'gpu' } },
      { name: 'Disk % + Free', icon: 'box', bg: '#0C1020', accent: '#38BDF8', label: 'DISK', action: { type: 'none' }, widget: { type: 'disk' } },
      { name: 'Network MB/s', icon: 'network', bg: '#0C1020', accent: '#06B6D4', label: 'NET', action: { type: 'none' }, widget: { type: 'network' } },
      { name: 'CPU Temperature', icon: 'thermometer', bg: '#241914', accent: '#F59E0B', label: 'TEMP', action: { type: 'none' }, widget: { type: 'temp' } },
      { name: 'Clock & Date', icon: 'clock', bg: '#0C1020', accent: '#38BDF8', label: 'TIME', action: { type: 'none' }, widget: { type: 'clock' } },
      { name: 'Timer 5 min', icon: 'clock', bg: '#0C1020', accent: '#F43F5E', label: 'TIMER', action: { type: 'timer', seconds: 300 }, widget: { type: 'timer' } },
      { name: 'Docker Containers', icon: 'box', bg: '#0F2233', accent: '#0EA5E9', label: 'DOCKER', action: { type: 'shell', command: 'docker ps' }, widget: { type: 'docker_status' } },
      { name: 'Multi-PC Status', icon: 'network', bg: '#14242B', accent: '#06B6D4', label: 'MULTI-PC', action: { type: 'none' }, widget: { type: 'multi_pc_status' } },
    ],
  },
  {
    id: 'agents',
    name: 'Agents (Orca / OpenBot)',
    items: [
      { name: 'Status Orca', icon: 'cpu', bg: '#000000', accent: '#10B981', label: 'ORCA', action: { type: 'agent_action', op: 'open_orca', agent: 'orca' }, widget: { type: 'agent_status', agent: 'orca' } },
      { name: 'Status OpenBot', icon: 'zap', bg: '#000000', accent: '#06B6D4', label: 'OPENBOT', action: { type: 'agent_action', op: 'ping', agent: 'openbot' }, widget: { type: 'agent_status', agent: 'openbot' } },
      { name: 'Clear Side Feed', icon: 'x', bg: '#000000', accent: '#F43F5E', label: 'CLEAR', action: { type: 'agent_action', op: 'clear_tray', agent: '' }, widget: { type: 'none' } },
      { name: 'Ping Agents', icon: 'globe', bg: '#000000', accent: '#6366F1', label: 'PING', action: { type: 'agent_action', op: 'ping', agent: 'ORCA' }, widget: { type: 'none' } },
    ],
  },
  {
    id: 'sys',
    name: 'System & Automations',
    items: [
      { name: 'Open Website (URL)', icon: 'globe', bg: '#132230', accent: '#38BDF8', label: 'SITE', action: { type: 'open_url', url: 'https://github.com' }, widget: { type: 'none' } },
      { name: 'Type Text', icon: 'terminal', bg: '#1B1630', accent: '#A855F7', label: 'TEXT', action: { type: 'type_text', text: 'Hello!' }, widget: { type: 'none' } },
      { name: 'Lock PC', icon: 'lock', bg: '#26121A', accent: '#F43F5E', label: 'LOCK', action: { type: 'lock_screen' }, widget: { type: 'none' } },
      { name: 'Shell Command / Script', icon: 'terminal', bg: '#1B1630', accent: '#8B5CF6', label: 'SHELL', action: { type: 'shell', command: 'notify-send "VisionDeck" "Executed!"' }, widget: { type: 'none' } },
      { name: 'Hotkey', icon: 'zap', bg: '#1E1B2E', accent: '#FACC15', label: 'HOTKEY', action: { type: 'hotkey', keys: 'ctrl+shift+m' }, widget: { type: 'none' } },
      { name: 'Webhook / HTTP', icon: 'globe', bg: '#132230', accent: '#38BDF8', label: 'HTTP', action: { type: 'http', url: 'http://localhost:8123/api/webhook/test', method: 'POST', body: '', headers: {} }, widget: { type: 'none' } },
      { name: 'OBS Studio', icon: 'video', bg: '#26121A', accent: '#F43F5E', label: 'OBS', action: { type: 'obs', host: '127.0.0.1:4455', request: 'ToggleRecord', scene: '' }, widget: { type: 'none' } },
    ],
  },
]

const ACTION_TYPES = [
  { value: 'none', label: 'None' },
  { value: 'open_folder', label: 'Open Folder' },
  { value: 'folder_back', label: 'Back from Folder' },
  { value: 'next_page', label: 'Next Page' },
  { value: 'prev_page', label: 'Previous Page' },
  { value: 'switch_page', label: 'Go to Page' },
  { value: 'switch_profile', label: 'Switch Profile' },
  { value: 'shell', label: 'Shell Command / Script' },
  { value: 'open_url', label: 'Open Website (URL)' },
  { value: 'type_text', label: 'Type Text' },
  { value: 'lock_screen', label: 'Lock PC' },
  { value: 'timer', label: 'Timer' },
  { value: 'agent_action', label: 'Agent Action (Orca/OpenBot)' },
  { value: 'audio', label: 'Audio / Media' },
  { value: 'hotkey', label: 'Keyboard Shortcut' },
  { value: 'http', label: 'Webhook / HTTP' },
  { value: 'docker', label: 'Docker Container' },
  { value: 'obs', label: 'OBS Studio' },
  { value: 'brightness', label: 'Deck Brightness' },
  { value: 'stream_deck_plugin', label: 'Stream Deck Plugin' },
]

const DEFAULT_SIDE_CONFIG = {
  version: 1,
  show_clock: true,
  show_agents: true,
  show_notifications: true,
  show_stats: true,
  agents: [
    { id: 'orca', name: 'Orca', shape: 'square', color: '#F59E0B', active: false, badge_count: 0 },
    { id: 'openbot', name: 'OpenBot', shape: 'triangle', color: '#EF4444', active: false, badge_count: 0 },
    { id: 't3code', name: 'T3 Code', shape: 'diamond', color: '#A78BFA', active: false, badge_count: 0 },
    { id: 'tasks', name: 'Tasks', shape: 'circle', color: '#2DD4BF', active: false, badge_count: 0 },
  ],
}

const SOURCE_META = {
  orca: { label: 'Orca', accent: '#F59E0B', shape: 'square', agentsLabel: 'sessions', hint: 'agent sessions in worktrees' },
  openbot: { label: 'OpenBot', accent: '#EF4444', shape: 'triangle', agentsLabel: 'agents', hint: 'personas, threads and delivery queue' },
  t3code: { label: 'T3 Code', accent: '#A78BFA', shape: 'diamond', agentsLabel: 'threads', hint: 'threads and runs per project' },
}

const STATE_LABELS = {
  working: 'Working',
  running: 'Running',
  executing: 'Running',
  in_progress: 'Running',
  'in-progress': 'Running',
  streaming: 'Running',
  queued: 'Queued',
  pending: 'Pending',
  starting: 'Starting',
  preparing: 'Preparing',
  idle: 'Idle',
  done: 'Done',
  completed: 'Done',
  failed: 'Failed',
  interrupted: 'Interrupted',
  cancelled: 'Cancelled',
  canceled: 'Cancelled',
  live: 'Live',
  offline: 'Offline',
  error: 'Error',
  loading: 'Checking',
}

const stateLabel = (s) => STATE_LABELS[(s || '').toLowerCase()] || s || '—'

const stateTone = (s) => {
  const k = (s || '').toLowerCase()
  if (['working', 'running', 'executing', 'in_progress', 'in-progress', 'streaming', 'live'].includes(k)) return 'live'
  if (['queued', 'pending', 'starting', 'preparing'].includes(k)) return 'queued'
  if (['failed', 'error'].includes(k)) return 'failed'
  if (['interrupted', 'cancelled', 'canceled'].includes(k)) return 'muted'
  if (['done', 'completed'].includes(k)) return 'done'
  return 'idle'
}

const statePriority = (s) => {
  const k = (s || '').toLowerCase()
  if (['working', 'running', 'executing', 'in_progress', 'in-progress', 'streaming'].includes(k)) return 3
  if (['queued', 'pending', 'starting', 'preparing'].includes(k)) return 2
  if (k === 'idle') return 1
  return 0
}

const timeAgo = (ms, now = Date.now()) => {
  if (!ms) return ''
  const diff = Math.max(0, now - ms)
  if (diff < 10000) return 'now'
  const s = Math.floor(diff / 1000)
  if (s < 60) return `${s}s ago`
  const m = Math.floor(s / 60)
  if (m < 60) return `${m}m ago`
  const h = Math.floor(m / 60)
  if (h < 24) return `${h}h ago`
  const d = Math.floor(h / 24)
  return `${d}d ago`
}

function SourceMark({ shape = 'square', size = 28 }) {
  return (
    <svg width={size} height={size} viewBox="0 0 44 44" fill="none" aria-hidden="true">
      {shape === 'triangle' && (
        <>
          <path d="M22 5.5c2.2 0 4 1.2 5 3.1l11.6 22.2c1.6 3.1-.7 6.7-4.2 6.7H9.6c-3.5 0-5.8-3.6-4.2-6.7L17 8.6c1-1.9 2.8-3.1 5-3.1Z" fill="currentColor" />
          <rect x="16" y="21" width="4" height="9" rx="2" fill="#fff" />
          <rect x="24" y="23" width="4" height="5" rx="2" fill="#fff" />
        </>
      )}
      {shape === 'circle' && (
        <>
          <circle cx="22" cy="22" r="18" fill="currentColor" />
          <circle cx="16" cy="20" r="2.4" fill="#fff" />
          <circle cx="28" cy="20" r="2.4" fill="#fff" />
        </>
      )}
      {shape === 'diamond' && (
        <>
          <rect x="10" y="10" width="24" height="24" rx="6.5" transform="rotate(45 22 22)" fill="currentColor" />
          <circle cx="17.5" cy="21" r="2.2" fill="#fff" />
          <circle cx="26.5" cy="21" r="2.2" fill="#fff" />
        </>
      )}
      {(!shape || shape === 'square') && (
        <>
          <rect x="5" y="5" width="34" height="34" rx="10" fill="currentColor" />
          <line x1="13" y1="17" x2="19" y2="19.5" stroke="#fff" strokeWidth="2.8" strokeLinecap="round" />
          <line x1="31" y1="17" x2="25" y2="19.5" stroke="#fff" strokeWidth="2.8" strokeLinecap="round" />
        </>
      )}
    </svg>
  )
}

function StateChip({ state, pulse = false }) {
  const tone = stateTone(state)
  return (
    <span className={`state-chip tone-${tone}`}>
      <span className={`state-chip-dot ${pulse ? 'is-pulse' : ''}`} />
      {stateLabel(state)}
    </span>
  )
}

const STORE_FILTERS = [
  { id: '', label: 'All' },
  { id: 'obs', label: 'OBS / Stream' },
  { id: 'media', label: 'Media & Spotify' },
  { id: 'discord', label: 'Discord' },
  { id: 'home', label: 'Smart Home' },
  { id: 'system', label: 'System / Linux' },
]

export default function App() {
  const [state, setState] = useState(null)
  const [icons, setIcons] = useState([])
  const [tab, setTab] = useState('deck')
  const [selectedSlot, setSelectedSlot] = useState(0)
  const [pressedSlot, setPressedSlot] = useState(null)
  const [dragOverSlot, setDragOverSlot] = useState(null)
  const [toast, setToast] = useState(null)
  const [editingKey, setEditingKey] = useState(null)
  const [busyBg, setBusyBg] = useState(false)
  const [copiedCmd, setCopiedCmd] = useState(false)
  const [storePlugins, setStorePlugins] = useState([])
  const [storeLoaded, setStoreLoaded] = useState(false)
  const [storeSearch, setStoreSearch] = useState('')
  const [paletteSearch, setPaletteSearch] = useState('')
  const [openCats, setOpenCats] = useState({ nav: true, audio: true, widgets: true, agents: true, sys: true })
  const [installingRepo, setInstallingRepo] = useState(null)
  const [benchRes, setBenchRes] = useState(null)
  const [benchBusy, setBenchBusy] = useState(false)
  const [theme, setTheme] = useState(() => localStorage.getItem('vd_theme') || 'dark')
  const [copiedKey, setCopiedKey] = useState(null)
  const [ctxMenu, setCtxMenu] = useState(null)
  const [gridAnimKey, setGridAnimKey] = useState(0)
  const [nowMs, setNowMs] = useState(() => Date.now())
  const [agentSourceFilter, setAgentSourceFilter] = useState('all')
  const [showAllAgents, setShowAllAgents] = useState(false)

  useEffect(() => {
    const t = setInterval(() => setNowMs(Date.now()), 15000)
    return () => clearInterval(t)
  }, [])

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', theme)
    localStorage.setItem('vd_theme', theme)
  }, [theme])

  useEffect(() => {
    const close = () => setCtxMenu(null)
    window.addEventListener('click', close)
    return () => window.removeEventListener('click', close)
  }, [])
  const [trayForm, setTrayForm] = useState({ source: 'ORCA', title: 'Agent Ready', body: 'Everything running at 100%', color: '#10B981' })
  const toastTimer = useRef(null)

  const showToast = (msg) => {
    setToast(msg)
    clearTimeout(toastTimer.current)
    toastTimer.current = setTimeout(() => setToast(null), 3500)
  }

  const fetchState = async () => {
    try {
      const r = await fetch('/api/state')
      setState(await r.json())
    } catch (e) {
      console.error(e)
    }
  }

  useEffect(() => {
    fetchState()
    fetch('/api/icons').then((r) => r.json()).then((d) => setIcons(d.icons || [])).catch(() => {})
    fetch('/api/store/catalog')
      .then((r) => r.json())
      .then((d) => { setStorePlugins(d.plugins || []); setStoreLoaded(true) })
      .catch(() => setStoreLoaded(true))
    const proto = location.protocol === 'https:' ? 'wss' : 'ws'
    const ws = new WebSocket(`${proto}://${location.host}/ws/ui`)
    ws.onmessage = (ev) => {
      try {
        const msg = JSON.parse(ev.data)
        if (msg.type === 'previews') {
          setState((s) =>
            s
              ? {
                  ...s,
                  previews: msg.previews,
                  side_preview: msg.side_preview || s.side_preview,
                }
              : s
          )
        } else if (msg.type === 'peers_updated') {
          setState((s) => (s ? { ...s, peers: msg.peers } : s))
        } else if (msg.type === 'integrations_updated') {
          setNowMs(Date.now())
          setState((s) => (s ? { ...s, integrations: msg.integrations } : s))
        } else if (msg.type === 'state_changed') {
          fetchState()
        } else if (msg.type === 'key_down') {
          setPressedSlot(msg.slot)
        } else if (msg.type === 'key_up') {
          setPressedSlot((cur) => (cur === msg.slot ? null : cur))
        } else if (msg.type === 'key_press') {
          setPressedSlot(msg.slot)
          setTimeout(() => setPressedSlot(null), 260)
        } else if (msg.type === 'toast') {
          showToast(msg.message)
        }
      } catch {}
    }
    return () => ws.close()
  }, [])

  const activeProfile =
    state?.config?.profiles?.find((p) => p.name === state.config.active_profile) ||
    state?.config?.profiles?.[0]

  const folderStack = state?.folder_stack || []
  const openFolderId = folderStack.length > 0 ? folderStack[folderStack.length - 1] : null
  const activePage = openFolderId
    ? activeProfile?.folders?.[openFolderId]
    : activeProfile?.pages?.[state?.config?.active_page] || activeProfile?.pages?.[0]

  useEffect(() => {
    if (activePage) {
      const k = activePage.keys.find((x) => x.slot === selectedSlot)
      if (k) setEditingKey(JSON.parse(JSON.stringify(k)))
    }
  }, [selectedSlot, state?.config?.active_page, state?.config?.active_profile, openFolderId, !!activePage])

  const saveKey = async (keyToSave = editingKey) => {
    if (!keyToSave) return
    await fetch(`/api/key/${keyToSave.slot}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(keyToSave),
    })
    showToast(`Key #${keyToSave.slot} updated!`)
    fetchState()
  }

  const clearSlot = async (slot) => {
    const empty = {
      slot,
      label: '',
      sublabel: '',
      bg_color: '#141824',
      fg_color: '#F8FAFC',
      accent_color: '#6366F1',
      icon_name: null,
      icon_data_url: null,
      target: 'local',
      action: { type: 'none' },
      widget: { type: 'none' },
    }
    setEditingKey(empty)
    await saveKey(empty)
  }

  const triggerSlot = async (slot) => {
    await fetch(`/api/trigger/${slot}`, { method: 'POST' })
  }

  const updateAnimations = async (patch) => {
    setState((s) => (s ? { ...s, config: { ...s.config, ...patch } } : s))
    await fetch('/api/animations', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(patch),
    })
  }

  const setBrightness = async (val) => {
    setState((s) => ({ ...s, brightness: val }))
    await fetch('/api/brightness', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ brightness: Number(val) }),
    })
  }

  const switchPage = async (page) => {
    setGridAnimKey((k) => k + 1)
    await fetch('/api/page', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ page }),
    })
  }

  const addPage = async () => {
    const name = prompt('New page name:', `Page ${(activeProfile?.pages?.length || 1) + 1}`)
    if (name === null) return
    await fetch('/api/pages/add', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name }),
    })
  }

  const deletePage = async (pageIdx) => {
    if ((activeProfile?.pages?.length || 1) <= 1) return
    await fetch('/api/pages/delete', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ page: pageIdx }),
    })
  }

  const createFolder = async (nameOpt = null) => {
    const name = nameOpt || prompt('New folder name:', 'New Folder')
    if (!name) return null
    const r = await fetch('/api/folders/create', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name }),
    })
    const d = await r.json()
    return d.ok ? { id: d.folder_id, name } : null
  }

  const folderNav = async (action, folder_id = null) => {
    await fetch('/api/folders/nav', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action, folder_id }),
    })
  }

  // Breadcrumb jump: pop back to a given depth of the folder stack (1 = first folder).
  const folderNavToDepth = async (depth) => {
    const pops = folderStack.length - depth
    for (let i = 0; i < pops; i++) await folderNav('back')
  }

  const addProfile = async () => {
    const name = prompt('New profile name (e.g. OBS, VS Code, Spotify):')
    if (!name) return
    const match_window = prompt('Window keyword for automatic switching (optional):', '') || ''
    await fetch('/api/profiles/add', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name, match_window }),
    })
  }

  const switchProfile = async (profile) => {
    await fetch('/api/profile', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ profile }),
    })
  }

  const toggleAutoSwitch = async (enabled) => {
    await fetch('/api/profiles/auto_switch', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ enabled }),
    })
  }

  const setHardwareBackground = async (payload) => {
    setBusyBg(true)
    try {
      const r = await fetch('/api/background', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      })
      const d = await r.json()
      showToast(d.ok ? '854×480 background saved!' : `Error: ${d.error}`)
    } finally {
      setBusyBg(false)
    }
  }

  const setSideScreen = async (payload) => {
    setBusyBg(true)
    try {
      const r = await fetch('/api/side_screen', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      })
      const d = await r.json()
      showToast(d.ok ? 'Side screen updated!' : `Error: ${d.error}`)
    } finally {
      setBusyBg(false)
    }
  }

  const sideCfg = state?.config?.side_config || DEFAULT_SIDE_CONFIG

  const updateSideConfig = async (patch) => {
    const next = { ...sideCfg, ...patch }
    setState((s) => (s ? { ...s, config: { ...s.config, side_config: next } } : s))
    try {
      const r = await fetch('/api/side_config', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(next),
      })
      const d = await r.json()
      if (!d.ok) showToast(`Error saving side screen: ${d.error || 'unknown'}`)
    } catch (e) {
      showToast('Failed to save side screen settings')
    }
  }

  const updateSideAgent = (idx, patch) => {
    const agents = (sideCfg.agents || []).map((ag, i) => (i === idx ? { ...ag, ...patch } : ag))
    updateSideConfig({ agents })
  }

  const addSideAgent = () => {
    const agents = [
      ...(sideCfg.agents || []),
      {
        id: `agent${(sideCfg.agents || []).length + 1}`,
        name: 'New Agent',
        shape: 'circle',
        color: '#38BDF8',
        active: false,
        badge_count: 0,
      },
    ]
    updateSideConfig({ agents })
  }

  const removeSideAgent = (idx) => {
    updateSideConfig({ agents: (sideCfg.agents || []).filter((_, i) => i !== idx) })
  }

  // Desktop-notification capture flag. The daemon may keep it at the top level of
  // config or inside side_config; write both optimistically and persist through the
  // same endpoints the other dock toggles use (/api/side_config) plus the generic
  // config save (/api/config) so either backend layout round-trips. Brightness is
  // pinned to the live UI value so a full-config save can never roll it back.
  const captureDesktopOn =
    (state?.config?.capture_desktop_notifications ?? sideCfg.capture_desktop_notifications) !== false

  const setCaptureDesktopNotifications = async (enabled) => {
    const nextSide = { ...sideCfg, capture_desktop_notifications: enabled }
    setState((s) =>
      s
        ? { ...s, config: { ...s.config, capture_desktop_notifications: enabled, side_config: nextSide } }
        : s
    )
    try {
      await fetch('/api/side_config', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(nextSide),
      })
      const r = await fetch('/api/config', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          ...state.config,
          brightness: state.brightness,
          capture_desktop_notifications: enabled,
          side_config: nextSide,
        }),
      })
      const d = await r.json()
      if (!d.ok) showToast(`Error saving notification capture: ${d.error || 'unknown'}`)
    } catch (e) {
      showToast('Failed to save notification capture')
    }
  }

  const clearTray = async () => {
    await fetch('/api/tray/clear', { method: 'POST' })
    fetchState()
  }

  const sendTrayNotification = async (e) => {
    e.preventDefault()
    setBusyBg(true)
    try {
      await fetch('/api/tray/notify', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(trayForm),
      })
      showToast('Notification sent to the side screen!')
      fetchState()
    } finally {
      setBusyBg(false)
    }
  }

  const installFromStore = async (pl) => {
    setInstallingRepo(pl.repository)
    try {
      const r = await fetch('/api/store/install', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ repository: pl.repository, download_url: pl.download_url || undefined }),
      })
      const d = await r.json()
      if (d.ok) {
        showToast(`Plugin "${d.plugin.name}" installed! Drag its actions into Deck Studio.`)
        setOpenCats((c) => ({ ...c, [d.plugin.uuid]: true }))
        fetchState()
      } else {
        showToast(d.error || 'Failed to install')
      }
    } finally {
      setInstallingRepo(null)
    }
  }

  const uninstallPlugin = async (uuid) => {
    await fetch(`/api/plugins/${uuid}`, { method: 'DELETE' })
    showToast('Plugin removed')
    fetchState()
  }

  const uploadPlugin = async (file) => {
    const fd = new FormData()
    fd.append('file', file)
    const r = await fetch('/api/plugins/install', { method: 'POST', body: fd })
    const d = await r.json()
    if (d.ok) {
      showToast(`Plugin "${d.plugin.name}" installed!`)
      fetchState()
    } else {
      showToast(d.error || 'Failed to install plugin')
    }
  }

  const readFileAsDataUrl = (file, cb) => {
    const reader = new FileReader()
    reader.onload = () => cb(reader.result)
    reader.readAsDataURL(file)
  }

  const handleDropOnSlot = async (e, slot) => {
    e.preventDefault()
    setDragOverSlot(null)
    const raw = e.dataTransfer.getData('application/json')
    if (!raw) return
    try {
      const payload = JSON.parse(raw)
      if (payload.kind === 'swap_slot') {
        if (payload.from !== slot) {
          await fetch('/api/keys/swap', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ from: payload.from, to: slot }),
          })
          setSelectedSlot(slot)
          showToast(`Keys #${payload.from} and #${slot} swapped!`)
        }
        return
      }
      if (payload.kind === 'palette_item') {
        const it = payload.item
        let action = JSON.parse(JSON.stringify(it.action))
        let label = it.label
        if (action.type === 'open_folder' && action.folder_id === '__NEW__') {
          const created = await createFolder()
          if (!created) return
          action.folder_id = created.id
          label = created.name.toUpperCase().slice(0, 8)
        }
        const newKey = {
          slot,
          label,
          sublabel: '',
          bg_color: it.bg || '#141824',
          fg_color: '#F8FAFC',
          accent_color: it.accent || '#6366F1',
          icon_name: it.icon || null,
          icon_data_url: null,
          target: 'local',
          action,
          widget: it.widget || { type: 'none' },
        }
        setSelectedSlot(slot)
        setEditingKey(newKey)
        await saveKey(newKey)
      }
      if (payload.kind === 'plugin_action') {
        const { plugin, action } = payload
        const newKey = {
          slot,
          label: action.name.toUpperCase().slice(0, 9),
          sublabel: '',
          bg_color: '#161B2E',
          fg_color: '#F8FAFC',
          accent_color: '#6366F1',
          icon_name: null,
          icon_data_url: null,
          target: 'local',
          action: {
            type: 'stream_deck_plugin',
            plugin_uuid: plugin.uuid,
            action_uuid: action.uuid,
            context: `ctx-${slot}-${Date.now()}`,
            settings: {},
          },
          widget: { type: 'none' },
        }
        setSelectedSlot(slot)
        setEditingKey(newKey)
        await saveKey(newKey)
      }
    } catch {}
  }

  if (!state) {
    return (
      <div
        className="min-h-screen flex flex-col items-center justify-center gap-7 px-4"
        style={{ background: 'var(--bg)', color: 'var(--text-secondary)' }}
      >
        <div className="osd-deck">
          <div className="flex gap-4 items-stretch">
            <div className="grid grid-cols-5 gap-3.5">
              {Array.from({ length: 15 }, (_, i) => (
                <div key={i} className="vd-skeleton" style={{ width: 78, height: 78, borderRadius: 15 }} />
              ))}
            </div>
            <div className="vd-skeleton" style={{ width: 76, borderRadius: 16 }} />
          </div>
        </div>
        <div className="flex items-center gap-2.5 text-[13px] font-medium">
          <span className="live-dot is-on" /> Connecting to VisionDeck daemon…
        </div>
      </div>
    )
  }

  const bridgeCmd = `visiondeckd --agent ws://${state.local_ip}:57111/ws/bridge --name "PC-2" --token ${state.config.bridge_token}`
  const folderList = Object.entries(activeProfile?.folders || {})
  const installedIds = new Set(state.plugins.map((p) => p.uuid))
  const storeQuery = storeSearch.trim().toLowerCase()
  const filteredStore = storePlugins.filter(
    (p) =>
      !storeQuery ||
      (p.name || '').toLowerCase().includes(storeQuery) ||
      (p.description || '').toLowerCase().includes(storeQuery) ||
      (p.author || '').toLowerCase().includes(storeQuery)
  )
  const q = paletteSearch.trim().toLowerCase()
  const integrations = state.integrations || null
  // Real running desktop programs. null = daemon doesn't expose the field yet
  // (section hidden); [] = exposed but nothing tracked is running (empty state).
  const runningApps = Array.isArray(state.running_apps) ? state.running_apps : null

  // Stable content keys for the notification feed (newest first, as the daemon
  // inserts them) so only genuinely new items remount and play the enter animation.
  const trayItems = (() => {
    const seen = {}
    return (state.tray_items || []).map((it) => {
      const base = `${it.source}|${it.title}|${it.time}`
      seen[base] = (seen[base] || 0) + 1
      return { ...it, _key: `${base}#${seen[base]}` }
    })
  })()
  const integrationCards = ['orca', 'openbot', 't3code'].map((key) => {
    const meta = SOURCE_META[key]
    const data = integrations?.[key] || {
      id: key, name: meta.label, accent: meta.accent, app_running: false, online: false,
      status: 'loading', status_detail: 'Loading sessions…', active_agents: 0, active_tasks: 0,
      active_count: 0, total_agents: 0, total_tasks: 0, agents: [], tasks: [], error: null,
    }
    const activeAgents = (data.agents || []).filter((i) => i.active)
    const activeTasks = (data.tasks || []).filter((i) => i.active)
    const topItem = activeAgents[0] || activeTasks[0] || null
    const threadCount = (data.tasks || []).filter((t) => t.kind === 'thread').length
    return { key, meta, data, topItem, pendingTasks: activeTasks.length, threadCount }
  })

  const allActivity = integrationCards.flatMap(({ key, meta, data }) =>
    [...(data.agents || []), ...(data.tasks || [])].map((it) => ({
      ...it,
      sourceKey: key,
      sourceName: data.name || meta.label,
      accent: data.accent || meta.accent,
      shape: meta.shape,
    }))
  ).sort((a, b) =>
    Number(b.active) - Number(a.active) ||
    statePriority(b.state) - statePriority(a.state) ||
    (b.updated_ms || 0) - (a.updated_ms || 0)
  )

  const filteredActivity = allActivity.filter((it) => agentSourceFilter === 'all' || it.sourceKey === agentSourceFilter)
  const visibleActivity = showAllAgents ? filteredActivity : filteredActivity.slice(0, 7)
  const activeTotal = integrations?.active_total ?? 0
  const onlineSources = integrationCards.filter((c) => c.data.online).length

  const itemHead = (it) => {
    if (it.kind === 'thread' || it.kind === 'delivery') return it.title || it.name || 'Untitled'
    return it.name || it.title || 'Session'
  }
  const itemSub = (it) => {
    if (it.kind === 'thread') return it.name || ''
    if (it.kind === 'delivery') return `${it.name || 'Agent'} · delivery queued`
    return it.title || ''
  }
  const itemMetaBits = (it) => {
    const bits = []
    if (it.provider && it.model) bits.push(`${it.provider} / ${it.model}`)
    else if (it.provider) bits.push(it.provider)
    if (it.project) bits.push(it.project)
    if (it.branch) bits.push(it.branch)
    return bits.filter(Boolean)
  }

  return (
    <div className="min-h-screen flex flex-col" style={{ background: 'var(--bg)', color: 'var(--text)' }}>
      {/* Open-Stream-Deck Minimal Obsidian Header */}
      <header
        className="px-5 py-2.5 flex flex-wrap items-center justify-between gap-3"
        style={{ background: 'var(--surface)', borderBottom: '1px solid var(--border)' }}
      >
        <div className="flex items-center gap-3">
          <div
            className="w-8 h-8 rounded-[10px] flex items-center justify-center font-black text-xs tracking-tight"
            style={{ background: 'var(--accent)', color: 'var(--accent-contrast)' }}
          >
            VD
          </div>
          <div>
            <h1 className="font-semibold text-[13px] leading-none tracking-tight">VisionDeck</h1>
            <div className="flex items-center gap-1.5 mt-1 text-[11px]" style={{ color: 'var(--text-secondary)' }}>
              <span
                className="w-2 h-2 rounded-full"
                style={{ background: state.connected ? 'var(--success)' : 'var(--danger)' }}
              />
              {state.connected
                ? `Vision 01 · OSD1 v1 60FPS`
                : 'Disconnected'}
            </div>
          </div>
        </div>

        <nav
          className="flex items-center gap-1 p-1 rounded-xl"
          style={{ background: 'var(--bg)', border: '1px solid var(--border)' }}
        >
          {[
            { id: 'deck', label: 'Deck Studio', icon: Layers },
            { id: 'side', label: 'Agents', icon: Activity },
            { id: 'plugins', label: `Marketplace (${state.plugins.length})`, icon: Puzzle },
            { id: 'multipc', label: `Multi-PC (${state.peers.length + 1})`, icon: Network },
            { id: 'settings', label: 'Settings', icon: Settings },
          ].map(({ id, label, icon: Icon }) => (
            <button
              key={id}
              onClick={() => setTab(id)}
              className="px-3 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition cursor-pointer"
              style={
                tab === id
                  ? { background: 'var(--accent)', color: 'var(--accent-contrast)' }
                  : { color: 'var(--text-secondary)' }
              }
            >
              <Icon className="w-3.5 h-3.5" />
              {label}
            </button>
          ))}
        </nav>

        <div className="flex items-center gap-2">
          <div
            className="flex items-center gap-2 px-3 py-1.5 rounded-xl"
            style={{ background: 'var(--bg)', border: '1px solid var(--border)' }}
          >
            <Sun className="w-3.5 h-3.5" style={{ color: 'var(--text-secondary)' }} />
            <input
              type="range"
              min="5"
              max="100"
              value={state.brightness}
              onChange={(e) => setBrightness(e.target.value)}
              className="w-20 cursor-pointer"
              style={{ accentColor: 'var(--accent)' }}
            />
            <span className="text-[11px] font-mono w-8 text-right" style={{ color: 'var(--text-secondary)' }}>
              {state.brightness}%
            </span>
          </div>
          <button
            onClick={() => setTheme((t) => (t === 'dark' ? 'light' : 'dark'))}
            title="Toggle Light / Dark theme"
            className="p-2 rounded-xl transition cursor-pointer"
            style={{ background: 'var(--bg)', border: '1px solid var(--border)', color: 'var(--text-secondary)' }}
          >
            {theme === 'dark' ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />}
          </button>
        </div>
      </header>

      {/* Main Content */}
      <main className="flex-1 flex flex-col">
        {tab === 'deck' && (
          <div className="flex-1 grid grid-cols-1 lg:grid-cols-12 min-h-[calc(100vh-62px)]">
            {/* LEFT + CENTER: Deck + Bottom Property Inspector */}
            <div className="lg:col-span-8 xl:col-span-9 p-5 flex flex-col gap-4 overflow-y-auto">
              {/* Profile + Page Bar */}
              <div className="flex flex-wrap items-center justify-between gap-2 vd-soft px-3.5 py-2 rounded-xl border vd-border">
                <div className="flex flex-wrap items-center gap-2">
                  <select
                    value={state.config.active_profile}
                    onChange={(e) => switchProfile(e.target.value)}
                    title="Switch profile"
                    className="border vd-border rounded-lg px-2.5 py-1 text-xs font-semibold max-w-[220px]"
                  >
                    {state.config.profiles.map((pr) => (
                      <option key={pr.name} value={pr.name}>
                        Profile: {pr.name}{pr.match_window ? ` (${pr.match_window})` : ''}
                      </option>
                    ))}
                  </select>
                  <button onClick={addProfile} title="Create a new profile" className="px-2 py-1 rounded-lg vd-soft-2 vd-hover text-[11px] font-semibold cursor-pointer">
                    + Profile
                  </button>
                  <span className="t3 opacity-40">|</span>
                  {openFolderId ? (
                    <div className="flex items-center gap-1 min-w-0 flex-wrap">
                      <button onClick={() => folderNav('root')} title="Back to pages" className="crumb">
                        <Home className="w-3.5 h-3.5 shrink-0" /> Pages
                      </button>
                      {folderStack.map((fid, i) => {
                        const fname = activeProfile?.folders?.[fid]?.name || fid
                        const isLast = i === folderStack.length - 1
                        return (
                          <React.Fragment key={`${fid}-${i}`}>
                            <ChevronRight className="w-3 h-3 t3 shrink-0" />
                            {isLast ? (
                              <span className="crumb is-current" title={fname}>
                                <FolderOpen className="w-3.5 h-3.5 shrink-0" /> <span className="truncate">{fname}</span>
                              </span>
                            ) : (
                              <button onClick={() => folderNavToDepth(i + 1)} className="crumb" title={`Back to ${fname}`}>
                                <Folder className="w-3.5 h-3.5 shrink-0" /> <span className="truncate">{fname}</span>
                              </button>
                            )}
                          </React.Fragment>
                        )
                      })}
                      <button
                        onClick={() => folderNav('back')}
                        title="Up one folder"
                        className="ml-1 px-2.5 py-1 rounded-lg text-xs font-semibold bg-amber-500/20 text-amber-300 border border-amber-500/40 flex items-center gap-1 cursor-pointer"
                      >
                        <ArrowLeft className="w-3.5 h-3.5" /> Back
                      </button>
                    </div>
                  ) : (
                    <div className="flex flex-wrap items-center gap-1">
                      {activeProfile?.pages?.map((pg, idx) => (
                        <div key={idx} className="flex items-center">
                          <button
                            onClick={() => switchPage(idx)}
                            title={`Go to page ${idx + 1}: ${pg.name}`}
                            className={`px-2.5 py-1 rounded-l-lg text-xs font-semibold cursor-pointer max-w-[140px] truncate ${
                              state.config.active_page === idx
                                ? 'bg-indigo-500/25 text-indigo-300 border border-indigo-500/50'
                                : 'vd-soft t2 border vd-border vd-hover'
                            } ${(activeProfile?.pages?.length || 1) <= 1 ? 'rounded-r-lg' : ''}`}
                          >
                            {idx + 1}. {pg.name}
                          </button>
                          {(activeProfile?.pages?.length || 1) > 1 && (
                            <button
                              onClick={() => deletePage(idx)}
                              title={`Delete page ${pg.name}`}
                              className="px-1.5 py-1 rounded-r-lg vd-soft border border-l-0 vd-border t3 hover:text-rose-400 cursor-pointer"
                            >
                              <Trash2 className="w-3 h-3" />
                            </button>
                          )}
                        </div>
                      ))}
                      <button onClick={addPage} title="Add a new page" className="px-2 py-1 rounded-lg text-xs vd-soft vd-hover text-indigo-300 border vd-border cursor-pointer">
                        + Page
                      </button>
                    </div>
                  )}
                </div>

                <div className="flex flex-wrap items-center gap-3 text-[11px] t2">
                  <label className="flex items-center gap-1.5 cursor-pointer" title="Hardware 60 FPS Wave transition (OSD1 BTE)">
                    <input
                      type="checkbox"
                      checked={(state.config.transition_effect || 'wave') === 'wave'}
                      onChange={(e) => updateAnimations({ transition_effect: e.target.checked ? 'wave' : 'instant' })}
                      className="accent-indigo-500 cursor-pointer"
                    />
                    Wave 60 FPS
                  </label>
                  <label className="flex items-center gap-1.5 cursor-pointer" title="Tactile brightness animation on each key press">
                    <input
                      type="checkbox"
                      checked={state.config.press_glow !== false}
                      onChange={(e) => updateAnimations({ press_glow: e.target.checked })}
                      className="accent-cyan-400 cursor-pointer"
                    />
                    Glow on press
                  </label>
                  <label className="flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={!!state.config.auto_switch_window}
                      onChange={(e) => toggleAutoSwitch(e.target.checked)}
                      className="accent-indigo-500 cursor-pointer"
                    />
                    Auto-profile (GNOME)
                  </label>
                </div>
              </div>

              {/* Physical Vision 01 3D Layered Matte Chassis (Open-Stream-Deck Style!) */}
              <div className="flex flex-col items-center py-4">
                <div className="osd-deck">
                  {/* Subtle USB-C Cable rising out of top */}
                  <div
                    className="absolute -top-6 left-1/2 -translate-x-1/2 w-5 h-6 rounded-t-md pointer-events-none"
                    style={{ background: '#1c1d20', border: '1px solid #34363c', borderBottom: 0 }}
                  />
                  <div className="flex gap-4 items-stretch">
                    <div key={gridAnimKey} className="grid grid-cols-5 gap-3.5 osd-grid-swap">
                      {Array.from({ length: 15 }, (_, slot) => {
                        const isSelected = selectedSlot === slot
                        const isPressed = pressedSlot === slot
                        const isOver = dragOverSlot === slot
                        const preview = state.previews?.[slot]
                        const keyCfg = activePage?.keys?.find((k) => k.slot === slot)
                        const isEmpty = !keyCfg || (keyCfg.action?.type === 'none' && keyCfg.widget?.type === 'none' && !keyCfg.label && !keyCfg.icon_name && !keyCfg.icon_data_url)
                        return (
                          <div
                            key={slot}
                            style={{ '--col': slot % 5, '--row': Math.floor(slot / 5) }}
                            draggable
                            onDragStart={(e) =>
                              e.dataTransfer.setData('application/json', JSON.stringify({ kind: 'swap_slot', from: slot }))
                            }
                            onDragOver={(e) => {
                              e.preventDefault()
                              setDragOverSlot(slot)
                            }}
                            onDragLeave={() => setDragOverSlot(null)}
                            onDrop={(e) => handleDropOnSlot(e, slot)}
                            onClick={() => setSelectedSlot(slot)}
                            onDoubleClick={() => triggerSlot(slot)}
                            onContextMenu={(e) => {
                              e.preventDefault()
                              setSelectedSlot(slot)
                              setCtxMenu({ x: e.clientX, y: e.clientY, slot })
                            }}
                            title="Drag actions or plugins • Right-click to Copy/Paste/Clear • Double-click to trigger"
                            className={`osd-key cursor-pointer select-none ${isEmpty ? 'osd-key--empty' : ''} ${
                              isOver ? 'osd-key--drop' : ''
                            } ${isSelected ? 'osd-key--selected' : ''} ${isPressed ? 'osd-key--pressed' : ''}`}
                          >
                            {preview && !isEmpty ? (
                              <img src={preview} alt={`Key ${slot}`} className="w-full h-full object-cover pointer-events-none" />
                            ) : (
                              <span
                                className="text-[10px] font-mono flex items-center justify-center h-full opacity-25"
                                style={{ color: 'var(--text-muted)' }}
                              >
                                {slot + 1}
                              </span>
                            )}
                            {keyCfg?.action?.type === 'open_folder' && (
                              <span className="absolute top-1 right-1 px-1 py-0.5 rounded bg-amber-400/90 text-[8px] font-bold text-black">
                                DIR
                              </span>
                            )}
                            {keyCfg?.target && keyCfg.target !== 'local' && (
                              <span className="absolute top-1 left-1 px-1 py-0.5 rounded bg-cyan-400/90 text-[8px] font-bold text-black">
                                {keyCfg.target}
                              </span>
                            )}
                          </div>
                        )
                      })}
                    </div>

                    {/* Seamless Pure-Black OLED Right-Hand Agent Screen Preview */}
                    <div
                      className="px-1.5 py-1.5 rounded-[16px] flex flex-col justify-between gap-2"
                      style={{ background: '#000000', border: '2px solid var(--key-border)' }}
                    >
                      {state.config.side_screen_mode === 'tray' || state.config.side_screen_mode === 'full_image' ? (
                        <div
                          onClick={() => setTab('side')}
                          title="Continuous 85×406 side screen (click to configure Agents & Feed)"
                          className="osd-side-preview w-[64px] h-[250px] rounded-[11px] overflow-hidden bg-black flex items-center justify-center cursor-pointer transition hover:opacity-90"
                        >
                          {state.side_preview ? (
                            <img src={state.side_preview} alt="Side Screen Preview" className="w-full h-full object-cover" />
                          ) : (
                            <Monitor className="w-5 h-5 text-neutral-500" />
                          )}
                        </div>
                      ) : (
                        [15, 16, 17].map((slot) => (
                          <div
                            key={slot}
                            onDragOver={(e) => {
                              e.preventDefault()
                              setDragOverSlot(slot)
                            }}
                            onDragLeave={() => setDragOverSlot(null)}
                            onDrop={(e) => handleDropOnSlot(e, slot)}
                            onClick={() => setSelectedSlot(slot)}
                            className={`osd-side-key relative w-[64px] h-[74px] rounded-[11px] overflow-hidden bg-black border-2 cursor-pointer ${
                              dragOverSlot === slot
                                ? 'border-white scale-105'
                                : selectedSlot === slot
                                ? 'border-white'
                                : 'border-neutral-800'
                            }`}
                          >
                            {state.previews?.[slot] && (
                              <img src={state.previews[slot]} alt={`Side ${slot}`} className="w-full h-full object-cover pointer-events-none" />
                            )}
                          </div>
                        ))
                      )}
                    </div>
                  </div>
                  <div className="osd-chin">
                    <span className="osd-chin-led" /> RISE MODE · VISION 01
                  </div>
                </div>
                <div className="mt-5 text-[11px]" style={{ color: 'var(--text-muted)' }}>
                  Drag actions or plugins from the right • Drag between keys to swap • Right-click to Copy/Paste/Clear
                </div>
              </div>

              {/* Right-Click Context Menu */}
              {ctxMenu && (
                <div
                  className="fixed z-50 w-44 rounded-xl py-1.5 shadow-2xl osd-pop text-xs"
                  style={{
                    left: ctxMenu.x,
                    top: ctxMenu.y,
                    background: 'var(--surface-raised)',
                    border: '1px solid var(--border)',
                  }}
                >
                  <button
                    onClick={() => {
                      const k = activePage?.keys?.find((x) => x.slot === ctxMenu.slot)
                      if (k) {
                        setCopiedKey(JSON.parse(JSON.stringify(k)))
                        showToast(`Key #${ctxMenu.slot + 1} copied`)
                      }
                    }}
                    className="w-full text-left px-3 py-1.5 vd-hover flex items-center justify-between cursor-pointer"
                  >
                    <span>Copy key</span>
                    <Copy className="w-3.5 h-3.5 opacity-60" />
                  </button>
                  <button
                    disabled={!copiedKey}
                    onClick={async () => {
                      if (!copiedKey) return
                      const pasted = { ...JSON.parse(JSON.stringify(copiedKey)), slot: ctxMenu.slot }
                      setEditingKey(pasted)
                      await saveKey(pasted)
                    }}
                    className="w-full text-left px-3 py-1.5 vd-hover disabled:opacity-35 flex items-center justify-between cursor-pointer"
                  >
                    <span>Paste here</span>
                  </button>
                  <button
                    onClick={() => triggerSlot(ctxMenu.slot)}
                    className="w-full text-left px-3 py-1.5 vd-hover flex items-center justify-between cursor-pointer"
                  >
                    <span>Test action</span>
                    <Play className="w-3.5 h-3.5 opacity-60" />
                  </button>
                  <div className="my-1" style={{ borderTop: '1px solid var(--border)' }} />
                  <button
                    onClick={() => clearSlot(ctxMenu.slot)}
                    className="w-full text-left px-3 py-1.5 vd-hover flex items-center justify-between cursor-pointer"
                    style={{ color: 'var(--danger)' }}
                  >
                    <span>Clear key</span>
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              )}

              {/* BOTTOM PROPERTY INSPECTOR */}
              {editingKey && (
                <div
                  className="rounded-2xl p-4 space-y-3"
                  style={{ background: 'var(--surface)', border: '1px solid var(--border)' }}
                >
                  <div className="flex flex-wrap items-center justify-between gap-2 border-b vd-border pb-2.5">
                    <div className="flex items-center gap-2">
                      <span className="font-bold text-sm">
                        {editingKey.slot >= 15 ? `Side Display #${editingKey.slot - 14}` : `Key #${editingKey.slot}`}
                      </span>
                      <span className="text-xs t2">({editingKey.action?.type || 'none'})</span>
                    </div>
                    <div className="flex gap-2">
                      {editingKey.action?.type === 'open_folder' && (
                        <button
                          onClick={() => folderNav('enter', editingKey.action.folder_id)}
                          className="px-2.5 py-1 rounded-lg bg-amber-500/20 text-amber-200 border border-amber-500/40 text-xs font-semibold flex items-center gap-1 cursor-pointer"
                        >
                          <Folder className="w-3.5 h-3.5" /> Enter Folder
                        </button>
                      )}
                      {editingKey.slot < 15 && (
                        <button
                          onClick={() => triggerSlot(editingKey.slot)}
                          className="px-2.5 py-1 rounded-lg vd-soft vd-hover border vd-border text-xs flex items-center gap-1 cursor-pointer"
                        >
                          <Play className="w-3 h-3 text-emerald-400" /> Test
                        </button>
                      )}
                      <button
                        onClick={() => clearSlot(editingKey.slot)}
                        className="px-2.5 py-1 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 text-rose-300 border border-rose-500/20 text-xs cursor-pointer"
                      >
                        Clear
                      </button>
                      <button
                        onClick={() => saveKey()}
                        className="px-3 py-1 rounded-lg bg-indigo-500 hover:bg-indigo-400 text-white text-xs font-semibold flex items-center gap-1 cursor-pointer"
                      >
                        <Check className="w-3.5 h-3.5" /> Apply
                      </button>
                    </div>
                  </div>

                  <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                    {/* Col 1: Title, Colors, Target */}
                    <div className="space-y-2">
                      <input
                        value={editingKey.label}
                        onChange={(e) => setEditingKey({ ...editingKey, label: e.target.value })}
                        placeholder="Key title"
                        aria-label="Key title"
                        className="vd-input w-full rounded-lg px-2.5 py-1.5 text-xs"
                      />
                      <div className="grid grid-cols-3 gap-1.5">
                        {[
                          { k: 'bg_color', l: 'Background' },
                          { k: 'fg_color', l: 'Text' },
                          { k: 'accent_color', l: 'Color' },
                        ].map(({ k, l }) => (
                          <label key={k} className="flex items-center gap-1 vd-inset rounded-lg px-1.5 py-1 text-[10px] t2 cursor-pointer">
                            <input
                              type="color"
                              value={editingKey[k]}
                              onChange={(e) => setEditingKey({ ...editingKey, [k]: e.target.value })}
                              className="w-4 h-4 bg-transparent border-0 cursor-pointer"
                            />
                            {l}
                          </label>
                        ))}
                      </div>
                      <select
                        value={editingKey.target || 'local'}
                        onChange={(e) => setEditingKey({ ...editingKey, target: e.target.value })}
                        className="w-full border vd-border rounded-lg px-2 py-1.5 text-xs"
                      >
                        <option value="local">PC: Local</option>
                        {state.peers.map((p) => (
                          <option key={p.name} value={p.name}>Remote PC: {p.name}</option>
                        ))}
                      </select>
                    </div>

                    {/* Col 2: Action Params */}
                    <div className="space-y-2">
                      <select
                        value={editingKey.action?.type || 'none'}
                        onChange={(e) => {
                          const t = e.target.value
                          let a = { type: t }
                          if (t === 'open_folder') a = { type: 'open_folder', folder_id: folderList[0]?.[0] || 'apps' }
                          if (t === 'switch_page') a = { type: 'switch_page', page: 0 }
                          if (t === 'switch_profile') a = { type: 'switch_profile', profile: state.config.active_profile || state.config.profiles?.[0]?.name || 'Default' }
                          if (t === 'shell') a = { type: 'shell', command: 'notify-send "VisionDeck" "OK"' }
                          if (t === 'open_url') a = { type: 'open_url', url: 'https://github.com' }
                          if (t === 'type_text') a = { type: 'type_text', text: '' }
                          if (t === 'timer') a = { type: 'timer', seconds: 300 }
                          if (t === 'agent_action') a = { type: 'agent_action', op: 'ping', agent: 'ORCA' }
                          if (t === 'audio') a = { type: 'audio', op: 'mute' }
                          if (t === 'hotkey') a = { type: 'hotkey', keys: 'ctrl+shift+m' }
                          if (t === 'http') a = { type: 'http', url: 'http://localhost:8123/api/webhook/test', method: 'POST', body: '', headers: {} }
                          if (t === 'obs') a = { type: 'obs', host: '127.0.0.1:4455', request: 'ToggleRecord', scene: '' }
                          if (t === 'docker') a = { type: 'docker', op: 'restart', container: '' }
                          if (t === 'brightness') a = { type: 'brightness', delta: 20 }
                          if (t === 'stream_deck_plugin') a = { type: 'stream_deck_plugin', plugin_uuid: '', action_uuid: '', context: `ctx-${editingKey.slot}-${Date.now()}`, settings: {} }
                          setEditingKey({ ...editingKey, action: a })
                        }}
                        className="w-full border vd-border rounded-lg px-2 py-1.5 text-xs"
                      >
                        {ACTION_TYPES.map((a) => (
                          <option key={a.value} value={a.value}>{a.label}</option>
                        ))}
                        {editingKey.action?.type && !ACTION_TYPES.some((a) => a.value === editingKey.action.type) && (
                          <option value={editingKey.action.type}>{editingKey.action.type} (custom)</option>
                        )}
                      </select>

                      {editingKey.action?.type === 'shell' && (
                        <input
                          value={editingKey.action.command || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, command: e.target.value } })}
                          placeholder="Bash command..."
                          className="w-full vd-input rounded-lg px-2 py-1.5 text-xs font-mono"
                        />
                      )}
                      {editingKey.action?.type === 'open_url' && (
                        <input
                          value={editingKey.action.url || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, url: e.target.value } })}
                          placeholder="https://..."
                          className="w-full vd-input rounded-lg px-2 py-1.5 text-xs font-mono"
                        />
                      )}
                      {editingKey.action?.type === 'type_text' && (
                        <input
                          value={editingKey.action.text || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, text: e.target.value } })}
                          placeholder="Text to type..."
                          className="w-full vd-input rounded-lg px-2 py-1.5 text-xs"
                        />
                      )}
                      {editingKey.action?.type === 'timer' && (
                        <label className="flex items-center gap-2 text-[11px] t2">
                          Seconds
                          <input
                            type="number"
                            min="1"
                            max="86400"
                            value={editingKey.action.seconds || 300}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, seconds: Math.max(1, Number(e.target.value) || 1) } })}
                            className="flex-1 vd-input rounded-lg px-2 py-1.5 text-xs"
                          />
                        </label>
                      )}
                      {editingKey.action?.type === 'agent_action' && (
                        <div className="grid grid-cols-2 gap-1.5">
                          <select
                            value={editingKey.action.op || 'ping'}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, op: e.target.value } })}
                            className="border vd-border rounded-lg px-2 py-1.5 text-xs"
                          >
                            <option value="ping">Ping / Notify</option>
                            <option value="open_orca">Open Orca</option>
                            <option value="clear_tray">Clear Feed</option>
                          </select>
                          <input
                            value={editingKey.action.agent || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, agent: e.target.value } })}
                            placeholder="Agent (ORCA)"
                            className="vd-input rounded-lg px-2 py-1.5 text-xs font-mono"
                          />
                        </div>
                      )}
                      {editingKey.action?.type === 'hotkey' && (
                        <input
                          value={editingKey.action.keys || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, keys: e.target.value } })}
                          placeholder="e.g. ctrl+shift+m"
                          className="w-full vd-input rounded-lg px-2 py-1.5 text-xs font-mono"
                        />
                      )}
                      {editingKey.action?.type === 'http' && (
                        <div className="space-y-1.5">
                          <input
                            value={editingKey.action.url || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, url: e.target.value } })}
                            placeholder="https://..."
                            className="w-full vd-input rounded-lg px-2 py-1.5 text-xs font-mono"
                          />
                          <select
                            value={editingKey.action.method || 'GET'}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, method: e.target.value } })}
                            className="w-full border vd-border rounded-lg px-2 py-1.5 text-xs"
                          >
                            <option value="GET">GET</option>
                            <option value="POST">POST</option>
                            <option value="PUT">PUT</option>
                          </select>
                        </div>
                      )}
                      {editingKey.action?.type === 'audio' && (
                        <select
                          value={editingKey.action.op || 'mute'}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, op: e.target.value } })}
                          className="w-full border vd-border rounded-lg px-2 py-1.5 text-xs"
                        >
                          <option value="vol_up">Volume +5%</option>
                          <option value="vol_down">Volume -5%</option>
                          <option value="mute">Mute / Unmute</option>
                          <option value="media_play">Play / Pause</option>
                          <option value="media_next">Next Track</option>
                          <option value="media_prev">Previous Track</option>
                        </select>
                      )}
                      {editingKey.action?.type === 'docker' && (
                        <div className="grid grid-cols-2 gap-1.5">
                          <input
                            value={editingKey.action.container || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, container: e.target.value } })}
                            placeholder="Container"
                            className="vd-input rounded-lg px-2 py-1.5 text-xs font-mono"
                          />
                          <select
                            value={editingKey.action.op || 'restart'}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, op: e.target.value } })}
                            className="border vd-border rounded-lg px-2 py-1.5 text-xs"
                          >
                            <option value="restart">Restart</option>
                            <option value="start">Start</option>
                            <option value="stop">Stop</option>
                            <option value="toggle">Toggle</option>
                          </select>
                        </div>
                      )}
                      {editingKey.action?.type === 'obs' && (
                        <div className="space-y-1.5">
                          <input
                            value={editingKey.action.host || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, host: e.target.value } })}
                            placeholder="127.0.0.1:4455"
                            className="w-full vd-input rounded-lg px-2 py-1.5 text-xs font-mono"
                          />
                          <select
                            value={editingKey.action.request || 'ToggleRecord'}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, request: e.target.value } })}
                            className="w-full border vd-border rounded-lg px-2 py-1.5 text-xs"
                          >
                            <option value="ToggleRecord">Record (Toggle)</option>
                            <option value="StartRecord">Start Recording</option>
                            <option value="StopRecord">Stop Recording</option>
                            <option value="ToggleStream">Stream (Toggle)</option>
                            <option value="ToggleMute">Mute Microphone</option>
                            <option value="SetCurrentProgramScene">Switch Scene</option>
                          </select>
                          <input
                            value={editingKey.action.scene || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, scene: e.target.value } })}
                            placeholder="Scene (optional)"
                            className="w-full vd-input rounded-lg px-2 py-1.5 text-xs"
                          />
                        </div>
                      )}
                      {editingKey.action?.type === 'brightness' && (
                        <label className="flex items-center gap-2 text-[11px] t2">
                          Delta %
                          <input
                            type="number"
                            value={editingKey.action.delta ?? 20}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, delta: Number(e.target.value) || 0 } })}
                            className="flex-1 vd-input rounded-lg px-2 py-1.5 text-xs"
                          />
                        </label>
                      )}
                      {editingKey.action?.type === 'switch_page' && (
                        <label className="flex items-center gap-2 text-[11px] t2">
                          Page
                          <input
                            type="number"
                            min="0"
                            value={editingKey.action.page ?? 0}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, page: Math.max(0, Number(e.target.value) || 0) } })}
                            className="flex-1 vd-input rounded-lg px-2 py-1.5 text-xs"
                          />
                        </label>
                      )}
                      {editingKey.action?.type === 'switch_profile' && (
                        <select
                          value={editingKey.action.profile || state.config.active_profile || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, profile: e.target.value } })}
                          className="w-full border vd-border rounded-lg px-2 py-1.5 text-xs"
                        >
                          {state.config.profiles.map((pr) => (
                            <option key={pr.name} value={pr.name}>{pr.name}</option>
                          ))}
                        </select>
                      )}
                      {editingKey.action?.type === 'open_folder' && (
                        <select
                          value={editingKey.action.folder_id || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { type: 'open_folder', folder_id: e.target.value } })}
                          className="w-full border vd-border rounded-lg px-2 py-1.5 text-xs"
                        >
                          {folderList.map(([id, f]) => (
                            <option key={id} value={id}>{f.name}</option>
                          ))}
                        </select>
                      )}
                      {editingKey.action?.type === 'stream_deck_plugin' && (
                        <div className="text-[11px] text-indigo-300 bg-indigo-500/10 border border-indigo-500/20 rounded-lg p-2 font-mono break-all">
                          {editingKey.action.action_uuid || 'Drag a plugin action from the right sidebar to configure'}
                        </div>
                      )}
                    </div>

                    {/* Col 3: Compact Vector Icon Picker */}
                    <div>
                      <div className="flex items-center justify-between mb-1">
                        <span className="text-[10px] t2">Icon</span>
                        <label className="text-[10px] text-indigo-300 hover:underline cursor-pointer">
                          + PNG/SVG
                          <input
                            type="file"
                            accept="image/*,.svg"
                            className="hidden"
                            onChange={(e) => {
                              const f = e.target.files?.[0]
                              if (f) readFileAsDataUrl(f, (url) => setEditingKey({ ...editingKey, icon_data_url: url, icon_name: null }))
                            }}
                          />
                        </label>
                      </div>
                      <div className="grid grid-cols-7 gap-1 max-h-20 overflow-y-auto p-1 vd-icon-well rounded-lg">
                        {icons.map((ic) => (
                          <button
                            key={ic.name}
                            title={ic.name}
                            onClick={() => setEditingKey({ ...editingKey, icon_name: ic.name, icon_data_url: null })}
                            className={`p-1.5 rounded flex items-center justify-center cursor-pointer ${
                              editingKey.icon_name === ic.name ? 'bg-indigo-500/35 border border-indigo-400' : 'vd-hover'
                            }`}
                            dangerouslySetInnerHTML={{ __html: ic.svg.replace('width="64" height="64"', 'width="15" height="15"') }}
                          />
                        ))}
                      </div>
                    </div>
                  </div>

                  {/* LIVE EMBEDDED ELGATO STREAM DECK PROPERTY INSPECTOR IFRAME! */}
                  {editingKey.action?.type === 'stream_deck_plugin' && editingKey.action.plugin_uuid && (
                    <div className="border-t vd-border pt-3">
                      <div className="text-[11px] font-semibold text-indigo-300 mb-2">
                        Plugin Configuration (Property Inspector SDK)
                      </div>
                      <iframe
                        key={editingKey.action.context}
                        src={`/pi/${encodeURIComponent(editingKey.action.plugin_uuid)}/${encodeURIComponent(editingKey.action.action_uuid)}/${encodeURIComponent(editingKey.action.context)}`}
                        className="w-full h-56 rounded-xl border vd-border bg-[#1B1F2E]"
                        title="Stream Deck Property Inspector"
                      />
                    </div>
                  )}
                </div>
              )}
            </div>

            {/* RIGHT SIDEBAR: ELGATO-STYLE DRAGGABLE ACTION & PLUGIN PALETTE */}
            <aside
              className="lg:col-span-4 xl:col-span-3 border-l vd-border p-4 flex flex-col gap-3 overflow-y-auto max-h-[calc(100vh-62px)]"
              style={{ background: 'var(--surface)' }}
            >
              <div className="relative">
                <Search className="w-3.5 h-3.5 t3 absolute left-3 top-2.5" />
                <input
                  value={paletteSearch}
                  onChange={(e) => setPaletteSearch(e.target.value)}
                  placeholder="Search actions and plugins..."
                  aria-label="Search actions and plugins"
                  className="vd-input w-full rounded-xl pl-8 pr-3 py-2 text-xs"
                />
              </div>

              {BUILTIN_PALETTE.map((cat) => {
                const items = cat.items.filter((i) => !q || i.name.toLowerCase().includes(q))
                if (items.length === 0) return null
                const isOpen = openCats[cat.id] !== false
                return (
                  <div key={cat.id} className="space-y-1">
                    <button
                      onClick={() => setOpenCats((c) => ({ ...c, [cat.id]: !isOpen }))}
                      className="w-full flex items-center justify-between text-xs font-bold t2 py-1 px-1 hover:text-[var(--text)] cursor-pointer"
                    >
                      <span className="flex items-center gap-1.5">
                        {isOpen ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
                        {cat.name}
                      </span>
                      <span className="text-[10px] t3">{items.length}</span>
                    </button>
                    {isOpen && (
                      <div className="space-y-1 pl-1">
                        {items.map((it) => {
                          const PalIcon = PALETTE_ICONS[it.icon] || Zap
                          return (
                            <div
                              key={it.name}
                              draggable
                              onDragStart={(e) =>
                                e.dataTransfer.setData('application/json', JSON.stringify({ kind: 'palette_item', item: it }))
                              }
                              title={`Drag onto a key: ${it.name}`}
                              className="flex items-center gap-2.5 px-2.5 py-2 rounded-xl vd-soft vd-hover border vd-border hover:border-indigo-400/40 cursor-grab active:cursor-grabbing transition"
                            >
                              <GripVertical className="w-3.5 h-3.5 t3 shrink-0" />
                              <span
                                className="w-6 h-6 rounded-md grid place-items-center shrink-0"
                                style={{
                                  background: it.bg || '#141824',
                                  color: it.accent,
                                  border: `1px solid color-mix(in srgb, ${it.accent || '#6366F1'} 35%, transparent)`,
                                }}
                              >
                                <PalIcon className="w-3.5 h-3.5" />
                              </span>
                              <span className="text-xs font-medium t1 truncate">{it.name}</span>
                            </div>
                          )
                        })}
                      </div>
                    )}
                  </div>
                )
              })}

              {/* Installed Stream Deck Plugins */}
              {state.plugins.map((pl) => {
                const acts = (pl.actions || []).filter((a) => !q || a.name.toLowerCase().includes(q) || pl.name.toLowerCase().includes(q))
                if (acts.length === 0) return null
                const isOpen = openCats[pl.uuid] !== false
                return (
                  <div key={pl.uuid} className="space-y-1 border-t vd-border pt-2">
                    <button
                      onClick={() => setOpenCats((c) => ({ ...c, [pl.uuid]: !isOpen }))}
                      className="w-full flex items-center justify-between text-xs font-bold text-indigo-300 py-1 px-1 cursor-pointer"
                    >
                      <span className="flex items-center gap-1.5 truncate">
                        {isOpen ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
                        <Puzzle className="w-3.5 h-3.5 shrink-0" />
                        <span className="truncate">{pl.name}</span>
                      </span>
                      <span className="text-[10px] t3">{acts.length}</span>
                    </button>
                    {isOpen && (
                      <div className="space-y-1 pl-1">
                        {acts.map((act) => (
                          <div
                            key={act.uuid}
                            draggable
                            onDragStart={(e) =>
                              e.dataTransfer.setData(
                                'application/json',
                                JSON.stringify({ kind: 'plugin_action', plugin: pl, action: act })
                              )
                            }
                            title={act.tooltip || act.uuid}
                            className="flex items-center gap-2.5 px-2.5 py-2 rounded-xl bg-indigo-500/10 hover:bg-indigo-500/20 border border-indigo-500/20 cursor-grab active:cursor-grabbing transition"
                          >
                            <GripVertical className="w-3.5 h-3.5 text-indigo-400/60 shrink-0" />
                            {act.icon && (
                              <img
                                src={`/plugins/${pl.uuid}.sdPlugin/${act.icon}.svg`}
                                onError={(e) => {
                                  e.currentTarget.src = `/plugins/${pl.uuid}.sdPlugin/${act.icon}.png`
                                  e.currentTarget.onerror = () => (e.currentTarget.style.display = 'none')
                                }}
                                alt=""
                                className="w-4 h-4 rounded object-contain shrink-0"
                              />
                            )}
                            <span className="text-xs font-medium text-indigo-100 truncate">{act.name}</span>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                )
              })}

              {q &&
                !BUILTIN_PALETTE.some((c) => c.items.some((i) => i.name.toLowerCase().includes(q))) &&
                !state.plugins.some((pl) =>
                  (pl.actions || []).some((a) => a.name.toLowerCase().includes(q) || pl.name.toLowerCase().includes(q))
                ) && (
                  <div className="vd-empty">
                    <Search className="w-4 h-4 mx-auto mb-2 opacity-60" />
                    No actions or plugins match “{paletteSearch}”.
                  </div>
                )}

              <button
                onClick={() => setTab('plugins')}
                className="mt-2 w-full py-2 rounded-xl bg-indigo-500/15 hover:bg-indigo-500/25 border border-indigo-500/30 text-indigo-300 text-xs font-semibold flex items-center justify-center gap-1.5 cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" /> Install more Plugins (Marketplace)
              </button>
            </aside>
          </div>
        )}

        {/* Live agents — Orca / OpenBot / T3 Code integration console */}
        {tab === 'side' && (
          <div className="p-5 sm:p-6 max-w-[1440px] w-full mx-auto space-y-5">
            {/* Hero */}
            <div className="flex flex-wrap items-end justify-between gap-4">
              <div className="min-w-0">
                <div className="flex items-center gap-2 text-xs font-medium" style={{ color: 'var(--text-secondary)' }}>
                  <span className={`live-dot ${activeTotal > 0 || (runningApps && runningApps.length > 0) ? 'is-on' : ''}`} />
                  {activeTotal > 0
                    ? `${activeTotal} active right now`
                    : runningApps && runningApps.length > 0
                      ? `${runningApps.length} ${runningApps.length === 1 ? 'program' : 'programs'} running`
                      : 'Nothing running right now'}
                </div>
                <h2 className="mt-2 text-[26px] sm:text-[30px] leading-none font-semibold tracking-tight">Live Agents</h2>
                <p className="mt-2.5 text-[13px] leading-relaxed max-w-[64ch]" style={{ color: 'var(--text-secondary)' }}>
                  Everything happening on this PC right now: running programs, Orca / OpenBot / T3 Code sessions, the task queue and desktop notifications.
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <span className="info-pill"><Activity className="w-3.5 h-3.5" /> {onlineSources}/3 sources online</span>
                <span className="info-pill"><Clock className="w-3.5 h-3.5" /> polled every 2.5s</span>
              </div>
            </div>

            {/* Running now — real desktop programs reported by the daemon */}
            {runningApps !== null && (
              <section className="agents-panel p-5 sm:p-6">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <h3 className="font-semibold text-[15px] flex items-center gap-2">
                    <AppWindow className="w-4 h-4" style={{ color: 'var(--text-secondary)' }} /> Running now
                    <span className="text-[10.5px] font-semibold px-2 py-0.5 rounded-full vd-soft-2 t2 tabular-nums">
                      {runningApps.length} {runningApps.length === 1 ? 'app' : 'apps'}
                    </span>
                  </h3>
                  <span className="inline-flex items-center gap-1.5 text-[11px]" style={{ color: 'var(--text-muted)' }}>
                    <span className={`live-dot ${runningApps.length > 0 ? 'is-on' : ''}`} /> live from the desktop
                  </span>
                </div>
                {runningApps.length === 0 ? (
                  <div className="vd-empty mt-4">
                    <AppWindow className="w-4 h-4 mx-auto mb-2 opacity-60" />
                    No tracked programs running right now.
                  </div>
                ) : (
                  <div className="runapp-grid mt-4">
                    {runningApps.map((app, idx) => {
                      const AppIcon = RUNAPP_ICONS[(app.icon || '').toLowerCase()] || AppWindow
                      const color = /^#[0-9a-fA-F]{6}$/.test(app.color || '') ? app.color : '#38BDF8'
                      return (
                        <div
                          key={app.id ?? app.pid ?? app.name ?? idx}
                          className="runapp-chip"
                          style={{ '--app': color }}
                          title={`${app.name || 'Unknown app'}${app.pid ? ` · PID ${app.pid}` : ''}`}
                        >
                          <span className="runapp-mark"><AppIcon className="w-4 h-4" /></span>
                          <span className="min-w-0 flex-1">
                            <span className="block text-[12.5px] font-semibold truncate">{app.name || 'Unknown app'}</span>
                            {app.pid ? <span className="block text-[10px] font-mono t3">PID {app.pid}</span> : null}
                          </span>
                          <span className="runapp-dot" title="Running" />
                        </div>
                      )
                    })}
                  </div>
                )}
              </section>
            )}

            {/* Integration source cards */}
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              {integrationCards.map(({ key, meta, data, topItem, pendingTasks, threadCount }) => {
                const accent = data.accent || meta.accent
                const isLive = data.active_count > 0
                const isOnline = data.online
                const pending = data.active_tasks || 0
                const extraLive = (data.active_count || 0) > 1 ? ` · +${data.active_count - 1} active` : ''
                let mainLine = ''
                let subLine = ''
                if (!isOnline) {
                  mainLine = data.status === 'loading' ? 'Checking source…' : 'Source unavailable'
                  subLine = data.error || data.status_detail || ''
                } else if (isLive && topItem) {
                  mainLine = itemHead(topItem)
                  const kindBits = topItem.kind === 'delivery'
                    ? `${topItem.name || 'Agent'} queued`
                    : [
                        stateLabel(topItem.state),
                        topItem.provider || '',
                        topItem.tool ? topItem.tool.split('·')[0].trim() : '',
                      ].filter(Boolean).join(' · ')
                  subLine = `${kindBits}${extraLive}`
                } else {
                  mainLine = 'No agents active right now'
                  subLine = data.status_detail || ''
                }
                const counts = []
                if (key === 'openbot') {
                  counts.push(`${(data.agents || []).length} agents`)
                  counts.push(pending > 0 ? `${pending} queued` : `${threadCount} threads`)
                } else {
                  counts.push(`${(data.agents || []).length} ${meta.agentsLabel}`)
                }
                return (
                  <article key={key} className={`src-card ${isLive ? 'is-live' : ''} ${!isOnline ? 'is-offline' : ''}`} style={{ '--src': accent }}>
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex items-center gap-3 min-w-0">
                        <span className="src-mark"><SourceMark shape={meta.shape} size={25} /></span>
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <h3 className="font-semibold text-[15px] leading-none truncate">{data.name || meta.label}</h3>
                            {data.app_running && <span className="status-dot is-live" title="App open" />}
                          </div>
                          <div className="mt-1 text-[11px] truncate" style={{ color: 'var(--text-secondary)' }}>{meta.hint}</div>
                        </div>
                      </div>
                      <StateChip state={data.status} pulse={isLive} />
                    </div>
                    <div className="mt-4 min-h-[54px]">
                      <div className="text-[13px] font-medium leading-snug truncate" title={mainLine}>{mainLine}</div>
                      <div className="mt-1 text-[11.5px] leading-snug truncate" style={{ color: 'var(--text-secondary)' }} title={subLine}>
                        {subLine}
                      </div>
                    </div>
                    <div className="mt-3 pt-3 stat-divider flex items-center justify-between gap-2 text-[11px]" style={{ color: 'var(--text-muted)' }}>
                      <span className="truncate">{counts.join(' · ')}</span>
                      <span className="flex items-center gap-1.5 shrink-0">
                        <span className="status-dot" style={{ background: isOnline ? accent : 'var(--text-muted)', opacity: isOnline ? 1 : 0.5 }} />
                        {data.app_running ? 'app open' : isOnline ? 'via CLI/database' : 'offline'}
                      </span>
                    </div>
                  </article>
                )
              })}
            </div>

            <div className="grid grid-cols-1 xl:grid-cols-12 gap-5 items-start">
              {/* Left: live activity + customization */}
              <div className="xl:col-span-8 space-y-5 min-w-0">
                {/* Activity console */}
                <section className="agents-panel overflow-hidden">
                  <div className="p-5 pb-3 flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <h3 className="font-semibold text-[15px] flex items-center gap-2">
                        <Activity className="w-4 h-4" style={{ color: 'var(--text-secondary)' }} /> Integration activity
                      </h3>
                      <p className="mt-1 text-[11.5px]" style={{ color: 'var(--text-secondary)' }}>
                        Active first, then most recent sessions and threads.
                      </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-1">
                      {[
                        ['all', 'All'],
                        ['orca', 'Orca'],
                        ['openbot', 'OpenBot'],
                        ['t3code', 'T3 Code'],
                      ].map(([val, label]) => (
                        <button
                          key={val}
                          type="button"
                          aria-pressed={agentSourceFilter === val}
                          onClick={() => { setAgentSourceFilter(val); setShowAllAgents(false) }}
                          className={`filter-pill ${agentSourceFilter === val ? 'is-on' : ''}`}
                        >
                          {label}
                          <span className="ml-1.5 opacity-60 tabular-nums">
                            {val === 'all' ? allActivity.length : allActivity.filter((i) => i.sourceKey === val).length}
                          </span>
                        </button>
                      ))}
                    </div>
                  </div>

                  {visibleActivity.length === 0 ? (
                    <div className="px-5 py-10 text-center border-t" style={{ borderColor: 'var(--divider)' }}>
                      <div className="text-[13px] font-medium">No sessions found</div>
                      <div className="mt-1 text-[11.5px]" style={{ color: 'var(--text-secondary)' }}>
                        Open a session in Orca, OpenBot or T3 Code to see activity here.
                      </div>
                    </div>
                  ) : (
                    <div className="border-t" style={{ borderColor: 'var(--divider)' }}>
                      {visibleActivity.map((it) => {
                        const main = itemHead(it)
                        const sub = itemSub(it)
                        const detail = it.detail && it.detail !== main && it.detail !== sub ? it.detail : ''
                        const bits = itemMetaBits(it)
                        const toolName = it.tool ? it.tool.split('·')[0].trim() : ''
                        return (
                          <div key={`${it.sourceKey}-${it.kind}-${it.id}`} className={`activity-row ${it.active ? 'is-active' : ''}`} style={{ '--src': it.accent }}>
                            <span className="activity-mark">
                              <SourceMark shape={it.shape} size={22} />
                            </span>
                            <div className="min-w-0 flex-1">
                              <div className="activity-title" title={main}>{main}</div>
                              {sub && <div className="activity-sub" title={sub}>{sub}</div>}
                              {detail && <div className="activity-detail" title={detail}>{detail}</div>}
                              <div className="activity-meta">
                                <span className="activity-source font-semibold">{it.sourceName}</span>
                                {bits.map((b, i) => (
                                  <span key={i} className="inline-flex items-center gap-1.5 min-w-0">
                                    <span className="meta-sep">/</span>
                                    <span className="truncate max-w-[190px]" title={b}>{b}</span>
                                  </span>
                                ))}
                                {toolName && (
                                  <span className="tool-chip" title={it.tool}>
                                    <SquareTerminal className="w-3 h-3 shrink-0" /> {toolName}
                                  </span>
                                )}
                              </div>
                            </div>
                            <div className="flex flex-col items-end gap-1.5 shrink-0 pt-0.5">
                              <StateChip state={it.state} pulse={it.active} />
                              <span className="text-[10.5px] tabular-nums whitespace-nowrap" style={{ color: 'var(--text-muted)' }}>
                                {timeAgo(it.updated_ms, nowMs)}
                              </span>
                            </div>
                          </div>
                        )
                      })}
                      {filteredActivity.length > 7 && (
                        <div className="px-4 py-2.5 border-t flex justify-center" style={{ borderColor: 'var(--divider)' }}>
                          <button onClick={() => setShowAllAgents((v) => !v)} className="btn-ghost">
                            {showAllAgents ? 'Show less' : `View all ${filteredActivity.length} activities`}
                          </button>
                        </div>
                      )}
                    </div>
                  )}
                </section>

                {/* Dock customization */}
                <section className="agents-panel p-5 sm:p-6 space-y-5">
                  <div>
                    <h3 className="font-semibold text-[15px] flex items-center gap-2">
                      <Gauge className="w-4 h-4" style={{ color: 'var(--text-secondary)' }} /> Customize dock
                    </h3>
                    <p className="mt-1 text-[11.5px] max-w-[62ch]" style={{ color: 'var(--text-secondary)' }}>
                      Everything is saved instantly and redrawn on the side screen. The clock and CPU/RAM footer update on their own.
                    </p>
                  </div>

                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                    {[
                      ['show_clock', 'Clock'],
                      ['show_agents', 'Agents & tasks'],
                      ['show_notifications', 'Notifications'],
                      ['show_stats', 'CPU & RAM'],
                    ].map(([key, label]) => {
                      const on = sideCfg[key] !== false
                      return (
                        <button
                          key={key}
                          type="button"
                          role="switch"
                          aria-checked={on}
                          onClick={() => updateSideConfig({ [key]: !on })}
                          className={`toggle-tile ${on ? 'is-on' : ''}`}
                        >
                          <span className="toggle-box">{on && <Check className="w-3 h-3" strokeWidth={3} />}</span>
                          {label}
                        </button>
                      )
                    })}
                  </div>

                  <div
                    className="flex items-center justify-between gap-3 p-3 rounded-[12px] border vd-border"
                    style={{ background: 'color-mix(in srgb, var(--text) 2%, transparent)' }}
                  >
                    <div className="min-w-0">
                      <div className="text-[12.5px] font-semibold flex items-center gap-1.5">
                        <Bell className="w-3.5 h-3.5 t2" /> Capture desktop notifications
                      </div>
                      <p className="text-[11px] mt-0.5 t2">
                        Mirror real notifications from this PC into the dock feed and the Notifications panel.
                      </p>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={captureDesktopOn}
                      onClick={() => setCaptureDesktopNotifications(!captureDesktopOn)}
                      className={`mini-toggle shrink-0 ${captureDesktopOn ? 'is-on' : ''}`}
                    >
                      <span className="toggle-box">{captureDesktopOn && <Check className="w-3 h-3" strokeWidth={3} />}</span>
                      {captureDesktopOn ? 'On' : 'Off'}
                    </button>
                  </div>

                  <div className="space-y-3">
                    <div className="flex items-center justify-between gap-3">
                      <div>
                        <h4 className="text-[12.5px] font-semibold">Dock avatars</h4>
                        <p className="text-[11px] mt-0.5 max-w-[68ch]" style={{ color: 'var(--text-secondary)' }}>
                          Each avatar only appears when the integration has something active (working or queued), when a notification arrives from the source, or when you pin the avatar. Click <strong>Pin</strong> to keep it always visible.
                        </p>
                      </div>
                      <button onClick={addSideAgent} className="btn-soft shrink-0">
                        <Plus className="w-3.5 h-3.5" /> Add
                      </button>
                    </div>

                    <div className="space-y-2.5">
                      {(sideCfg.agents || []).map((ag, idx) => {
                        const probe = `${ag.id || ''} ${ag.name || ''}`.toLowerCase()
                        const srcKey = probe.includes('openbot') ? 'openbot' : probe.includes('orca') ? 'orca' : probe.includes('t3') ? 't3code' : null
                        const srcData = srcKey ? integrations?.[srcKey] : null
                        const srcMeta = srcKey ? SOURCE_META[srcKey] : null
                        const colorSafe = /^#[0-9a-fA-F]{6}$/.test(ag.color || '') ? ag.color : '#38BDF8'
                        return (
                          <div key={idx} className="agent-edit-row" style={{ '--mark': colorSafe }}>
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="agent-mini-mark"><SourceMark shape={ag.shape || 'square'} size={20} /></span>
                              <input
                                value={ag.name || ''}
                                onChange={(e) => updateSideAgent(idx, { name: e.target.value })}
                                placeholder="Agent name"
                                aria-label="Agent name"
                                className="agents-input flex-1 min-w-[130px] font-semibold"
                              />
                              <input
                                value={ag.id || ''}
                                onChange={(e) => updateSideAgent(idx, { id: e.target.value })}
                                placeholder="Source ID (orca, openbot, t3code, tasks)"
                                aria-label="Source ID"
                                className="agents-input flex-1 min-w-[170px] font-mono !text-[11px]"
                              />
                              <button
                                onClick={() => removeSideAgent(idx)}
                                title="Remove avatar"
                                className="p-2 rounded-[10px] border cursor-pointer"
                                style={{ color: 'var(--danger)', borderColor: 'color-mix(in srgb, var(--danger) 25%, var(--border))', background: 'color-mix(in srgb, var(--danger) 6%, transparent)' }}
                              >
                                <Trash2 className="w-3.5 h-3.5" />
                              </button>
                            </div>
                            <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-[11.5px]" style={{ color: 'var(--text-secondary)' }}>
                              <label className="flex items-center gap-1.5">
                                Shape
                                <select
                                  value={ag.shape || 'square'}
                                  onChange={(e) => updateSideAgent(idx, { shape: e.target.value })}
                                  className="agents-input !w-auto !py-1 !px-2 !text-[11px]"
                                >
                                  <option value="square">Square</option>
                                  <option value="triangle">Triangle</option>
                                  <option value="circle">Circle</option>
                                  <option value="diamond">Diamond</option>
                                </select>
                              </label>
                              <label className="flex items-center gap-1.5 cursor-pointer">
                                <input
                                  type="color"
                                  value={colorSafe}
                                  onChange={(e) => updateSideAgent(idx, { color: e.target.value })}
                                  className="w-6 h-6 rounded-md bg-transparent border-0 cursor-pointer p-0"
                                />
                                Color
                              </label>
                              <button
                                type="button"
                                role="switch"
                                aria-checked={!!ag.active}
                                onClick={() => updateSideAgent(idx, { active: !ag.active })}
                                className={`mini-toggle ${ag.active ? 'is-on' : ''}`}
                              >
                                <span className="toggle-box !w-3.5 !h-3.5 !rounded-[4px]">{ag.active && <Check className="w-2.5 h-2.5" strokeWidth={3} />}</span>
                                Pin always visible
                              </button>
                              <label className="flex items-center gap-1.5">
                                Badge
                                <input
                                  type="number"
                                  min="0"
                                  max="99"
                                  value={ag.badge_count || 0}
                                  onChange={(e) => updateSideAgent(idx, { badge_count: Math.max(0, Math.min(99, Number(e.target.value) || 0)) })}
                                  aria-label={`Badge for ${ag.name || 'avatar'}`}
                                  className="agents-input !w-16 !py-1 !px-2 !text-[11px] tabular-nums"
                                />
                              </label>
                              <span className="ml-auto inline-flex items-center gap-1.5 text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                                {srcData && srcMeta ? (
                                  <>
                                    <span className="status-dot" style={{ background: srcMeta.accent, boxShadow: srcData.active_count > 0 ? `0 0 0 3px color-mix(in srgb, ${srcMeta.accent} 18%, transparent)` : 'none' }} />
                                    {srcMeta.label} · {srcData.active_count || 0} active
                                  </>
                                ) : (
                                  'Manual source / notifications'
                                )}
                              </span>
                            </div>
                          </div>
                        )
                      })}
                    </div>
                  </div>
                </section>

                {/* LCD background */}
                <section className="agents-panel p-5 sm:p-6 space-y-4">
                  <div>
                    <h3 className="font-semibold text-[15px] flex items-center gap-2">
                      <ImageIcon className="w-4 h-4" style={{ color: 'var(--text-secondary)' }} /> 854×480 LCD screen background
                    </h3>
                    <p className="mt-1 text-[11.5px]" style={{ color: 'var(--text-secondary)' }}>
                      Removes the factory “RISE MODE” logo and the white borders behind the keys.
                    </p>
                  </div>
                  <div className="flex flex-wrap gap-2.5">
                    <button disabled={busyBg} onClick={() => setHardwareBackground({ solid_color: '#090C14' })} className="btn-soft flex-1 min-w-[170px]">
                      Clear to matte black
                    </button>
                    <label className="btn-primary flex-1 min-w-[170px] !cursor-pointer">
                      Send 854×480 wallpaper
                      <input
                        type="file"
                        accept="image/*"
                        className="hidden"
                        disabled={busyBg}
                        onChange={(e) => {
                          const f = e.target.files?.[0]
                          if (f) readFileAsDataUrl(f, (url) => setHardwareBackground({ image_data_url: url }))
                        }}
                      />
                    </label>
                  </div>
                </section>
              </div>

              {/* Right: dock preview + notifications */}
              <div className="xl:col-span-4 space-y-5 min-w-0">
                <section className="agents-panel p-5 sm:p-6 space-y-5">
                  <div className="flex items-start justify-between gap-3">
                    <div>
                      <h3 className="font-semibold text-[15px] flex items-center gap-2">
                        <Monitor className="w-4 h-4" style={{ color: 'var(--text-secondary)' }} /> Side screen
                      </h3>
                      <p className="mt-1 text-[11.5px]" style={{ color: 'var(--text-secondary)' }}>
                        85 × 406 px dock rendered in real time.
                      </p>
                    </div>
                    <span className="inline-flex items-center gap-1.5 text-[10.5px] font-semibold whitespace-nowrap" style={{ color: state.config.side_screen_mode === 'tray' ? 'var(--success)' : 'var(--text-muted)' }}>
                      <span className={`live-dot ${state.config.side_screen_mode === 'tray' ? 'is-on' : ''}`} />
                      {state.config.side_screen_mode === 'tray' ? 'live' : state.config.side_screen_mode === 'widgets' ? '3 widgets' : 'image'}
                    </span>
                  </div>

                  <div className="dock-stage">
                    <div className="dock-hardware">
                      <div className="dock-screen">
                        {state.config.side_screen_mode === 'tray' && state.side_preview ? (
                          <img src={state.side_preview} alt="Live side screen preview" />
                        ) : (
                          <div className="w-full h-full flex items-center justify-center text-center text-[10px] px-3" style={{ color: '#6b7280' }}>
                            {state.config.side_screen_mode === 'tray' ? 'Waiting for preview…' : state.config.side_screen_mode === 'widgets' ? '3-widget mode (Time / CPU / RAM)' : 'Custom image'}
                          </div>
                        )}
                      </div>
                      <div className="dock-chin"><span className="dock-led" /> VISION 01</div>
                    </div>
                  </div>

                  <div className="grid grid-cols-3 gap-2">
                    <button
                      disabled={busyBg}
                      onClick={() => setSideScreen({ mode: 'tray' })}
                      className={`mode-btn ${state.config.side_screen_mode === 'tray' ? 'is-on' : ''}`}
                    >
                      <Zap className="w-4 h-4" /> Live dock
                    </button>
                    <button
                      disabled={busyBg}
                      onClick={() => setSideScreen({ mode: 'widgets' })}
                      className={`mode-btn ${state.config.side_screen_mode === 'widgets' ? 'is-on' : ''}`}
                    >
                      <Gauge className="w-4 h-4" /> 3 Widgets
                    </button>
                    <label className={`mode-btn ${state.config.side_screen_mode === 'full_image' ? 'is-on' : ''} ${busyBg ? 'opacity-50' : ''} cursor-pointer`}>
                      <ImageIcon className="w-4 h-4" /> Image
                      <input
                        type="file"
                        accept="image/*"
                        className="hidden"
                        disabled={busyBg}
                        onChange={(e) => {
                          const f = e.target.files?.[0]
                          if (f) readFileAsDataUrl(f, (url) => setSideScreen({ mode: 'full_image', image_data_url: url, solid_color: '#090C14' }))
                        }}
                      />
                    </label>
                  </div>
                </section>

                {/* Notifications */}
                <section className="agents-panel p-5 sm:p-6 space-y-4">
                  <div className="flex items-center justify-between gap-2">
                    <div>
                      <h3 className="font-semibold text-[15px] flex items-center gap-2">
                        <Bell className="w-4 h-4" style={{ color: 'var(--text-secondary)' }} /> Notifications
                      </h3>
                      <p className="mt-1 text-[11.5px]" style={{ color: 'var(--text-secondary)' }}>
                        They appear in the dock and activate the source's avatar (e.g. <code>ORCA</code>, <code>OPENBOT</code>, <code>TASKS</code>).
                      </p>
                    </div>
                    {(state.tray_items || []).length > 0 && (
                      <button onClick={clearTray} className="btn-ghost btn-danger-ghost shrink-0">Clear</button>
                    )}
                  </div>

                  <form onSubmit={sendTrayNotification} className="space-y-2.5 p-3.5 rounded-[14px]" style={{ background: 'color-mix(in srgb, var(--text) 2.5%, transparent)', border: '1px solid var(--border)' }}>
                    <div className="grid grid-cols-3 gap-2">
                      <input
                        value={trayForm.source}
                        onChange={(e) => setTrayForm({ ...trayForm, source: e.target.value })}
                        placeholder="Source (ORCA)"
                        aria-label="Notification source"
                        className="agents-input !text-[11px] font-mono"
                      />
                      <input
                        value={trayForm.title}
                        onChange={(e) => setTrayForm({ ...trayForm, title: e.target.value })}
                        placeholder="Title"
                        aria-label="Notification title"
                        className="agents-input col-span-2 font-semibold"
                      />
                    </div>
                    <div className="flex gap-2">
                      <input
                        value={trayForm.body}
                        onChange={(e) => setTrayForm({ ...trayForm, body: e.target.value })}
                        placeholder="Message…"
                        aria-label="Notification message"
                        className="agents-input flex-1"
                      />
                      <input
                        type="color"
                        value={trayForm.color}
                        onChange={(e) => setTrayForm({ ...trayForm, color: e.target.value })}
                        aria-label="Notification color"
                        className="w-9 h-8 rounded-lg bg-transparent border-0 cursor-pointer p-0 shrink-0 self-center"
                      />
                      <button disabled={busyBg} type="submit" className="btn-primary shrink-0">
                        <Send className="w-3.5 h-3.5" /> Send
                      </button>
                    </div>
                  </form>

                  {(state.tray_items || []).length === 0 ? (
                    <div className="text-center py-5 text-[11.5px] rounded-[14px]" style={{ color: 'var(--text-muted)', border: '1px dashed var(--border)' }}>
                      <Bell className="w-4 h-4 mx-auto mb-2 opacity-60" />
                      No notifications yet
                    </div>
                  ) : (
                    <div className="space-y-2">
                      {trayItems.map((it) => (
                        <div key={it._key} className="notif-item" style={{ '--nc': it.color }}>
                          <div className="notif-source flex items-center justify-between gap-2 text-[10px] font-semibold">
                            <span className="truncate">{it.source}</span>
                            <span className="tabular-nums shrink-0" style={{ color: 'var(--text-muted)' }}>{it.time}</span>
                          </div>
                          <div className="mt-0.5 text-[12.5px] font-semibold break-words">{it.title}</div>
                          {it.body && <div className="mt-0.5 text-[11.5px] break-words" style={{ color: 'var(--text-secondary)' }}>{it.body}</div>}
                        </div>
                      ))}
                    </div>
                  )}
                </section>
              </div>
            </div>
          </div>
        )}

        {/* Marketplace & Installed Plugins Tab */}
        {tab === 'plugins' && (
          <div className="p-6 max-w-6xl w-full mx-auto space-y-6">
            <div className="vd-panel p-6 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-4">
                <div>
                  <h2 className="font-bold text-base flex items-center gap-2">
                    <Puzzle className="w-5 h-5 text-indigo-400" /> Installed Plugins ({state.plugins.length})
                  </h2>
                  <p className="text-xs t2">
                    Elgato SDK WebSocket at <code className="text-indigo-300">ws://127.0.0.1:{state.sd_sdk_port}</code>. Actions appear in the right sidebar of <strong>Deck Studio</strong> and support an embedded Property Inspector!
                  </p>
                </div>
                <label className="px-4 py-2 rounded-xl vd-soft-2 vd-hover t1 text-xs font-semibold flex items-center gap-2 cursor-pointer border vd-border">
                  <Upload className="w-4 h-4" /> Upload local .streamDeckPlugin
                  <input type="file" accept=".streamDeckPlugin,.zip" className="hidden" onChange={(e) => e.target.files?.[0] && uploadPlugin(e.target.files[0])} />
                </label>
              </div>
              {state.plugins.length === 0 && (
                <div className="vd-empty">
                  <Puzzle className="w-4 h-4 mx-auto mb-2 opacity-60" />
                  No plugins installed yet — grab one from the marketplace below or upload a .streamDeckPlugin file.
                </div>
              )}
              {state.plugins.length > 0 && (
                <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                  {state.plugins.map((pl) => (
                    <div key={pl.uuid} className="vd-inset rounded-xl p-4 space-y-2">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-bold text-sm truncate" title={pl.name}>{pl.name}</span>
                        <span className={`text-[10px] px-2 py-0.5 rounded-full font-semibold ${pl.running ? 'bg-emerald-500/20 text-emerald-300' : 'vd-soft-2 t2'}`}>
                          {pl.running ? 'ONLINE' : 'STOPPED'}
                        </span>
                      </div>
                      <div className="text-[11px] t2">v{pl.version} • {pl.actions.length} actions</div>
                      <div className="flex gap-2 pt-1">
                        {!pl.running && (
                          <button
                            onClick={async () => {
                              await fetch(`/api/plugins/${pl.uuid}/launch`, { method: 'POST' })
                              setTimeout(fetchState, 600)
                            }}
                            className="flex-1 py-1.5 rounded-lg bg-indigo-500/20 hover:bg-indigo-500/30 text-indigo-200 text-xs font-semibold cursor-pointer"
                          >
                            Start
                          </button>
                        )}
                        <button
                          onClick={() => uninstallPlugin(pl.uuid)}
                          className="px-3 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 text-xs font-semibold cursor-pointer"
                        >
                          Remove
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="vd-panel p-6 space-y-4" style={{ borderColor: 'color-mix(in srgb, #6366F1 30%, var(--border))' }}>
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h2 className="font-bold text-base text-indigo-300">OpenAction / OpenDeck Marketplace (No DRM • Linux)</h2>
                  <p className="text-xs t2">{storePlugins.length} open integrations ready to install with 1 click.</p>
                </div>
                <input
                  value={storeSearch}
                  onChange={(e) => setStoreSearch(e.target.value)}
                  placeholder="Search plugins..."
                  aria-label="Search marketplace plugins"
                  className="vd-input rounded-xl px-3 py-1.5 text-xs w-64 max-w-full"
                />
              </div>

              {/* Category Filter Pills */}
              <div className="flex flex-wrap gap-1.5">
                {STORE_FILTERS.map((f) => (
                  <button
                    key={f.id}
                    onClick={() => setStoreSearch(f.id)}
                    aria-pressed={storeSearch.toLowerCase() === f.id}
                    className={`px-3 py-1 rounded-full text-xs font-medium cursor-pointer border ${
                      storeSearch.toLowerCase() === f.id
                        ? 'bg-indigo-500 text-white border-indigo-400'
                        : 'vd-soft t2 vd-border vd-hover'
                    }`}
                  >
                    {f.label}
                  </button>
                ))}
              </div>

              <div className="grid grid-cols-1 md:grid-cols-3 gap-3 max-h-[440px] overflow-y-auto pr-1">
                {!storeLoaded &&
                  Array.from({ length: 6 }, (_, i) => (
                    <div key={`sk-${i}`} className="vd-skeleton" style={{ height: 150 }} />
                  ))}
                {storeLoaded && filteredStore.length === 0 && (
                  <div className="vd-empty col-span-full">
                    <Search className="w-4 h-4 mx-auto mb-2 opacity-60" />
                    {storePlugins.length === 0 ? 'The marketplace catalog is empty or unreachable.' : `No plugins match “${storeSearch}”.`}
                  </div>
                )}
                {filteredStore.map((pl) => {
                    const isInstalled = installedIds.has(pl.id)
                    return (
                      <div key={pl.id} className="store-card">
                        <div className="flex items-start gap-3">
                          <img
                            src={pl.icon_url}
                            alt={pl.name}
                            loading="lazy"
                            onError={(e) => { e.currentTarget.style.display = 'none' }}
                            className="w-11 h-11 rounded-xl object-cover bg-black/50 border vd-border shrink-0"
                          />
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center justify-between gap-2">
                              <span className="font-bold text-sm truncate" title={pl.name}>{pl.name}</span>
                              <a href={pl.repository} target="_blank" rel="noreferrer" title="Open repository" aria-label={`Open repository for ${pl.name}`} className="t3 hover:text-[var(--text)] shrink-0">
                                <ExternalLink className="w-3.5 h-3.5" />
                              </a>
                            </div>
                            <div className="flex items-center gap-1.5 mt-0.5 mb-1">
                              <span className="text-[11px] t3 truncate">by {pl.author}</span>
                              {pl.featured && (
                                <span className="px-1.5 py-0.5 rounded bg-emerald-500/20 text-emerald-300 text-[9px] font-bold shrink-0">
                                  ★ FEATURED
                                </span>
                              )}
                            </div>
                            <p className="text-xs t2 line-clamp-2">{pl.description}</p>
                          </div>
                        </div>
                        <button
                          disabled={installingRepo === pl.repository || isInstalled}
                          onClick={() => installFromStore(pl)}
                          className={`w-full py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
                            isInstalled
                              ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/30 cursor-default'
                              : 'bg-white text-black hover:bg-neutral-200 border vd-border disabled:opacity-50'
                          }`}
                        >
                          {isInstalled ? 'Installed ✓' : installingRepo === pl.repository ? 'Downloading...' : 'Install (1 Click)'}
                        </button>
                      </div>
                    )
                  })}
              </div>
            </div>
          </div>
        )}

        {/* Multi-PC Tab */}
        {tab === 'multipc' && (
          <div className="p-6 max-w-6xl w-full mx-auto grid grid-cols-1 lg:grid-cols-2 gap-6">
            <div className="vd-panel p-6 space-y-4">
              <h2 className="font-bold text-base flex items-center gap-2">
                <Network className="w-5 h-5 text-cyan-400" /> Control 2+ PCs at the Same Time
              </h2>
              <p className="text-xs t2">
                Run the same binary in agent mode on the other PC on your local network and mix keys and telemetry from multiple PCs on the same page!
              </p>
              <div className="vd-inset border vd-border rounded-xl p-3.5 space-y-2">
                <div className="text-[11px] t2">Command to run on PC #2:</div>
                <div className="font-mono text-xs text-cyan-300 break-all">{bridgeCmd}</div>
                <button
                  onClick={() => {
                    navigator.clipboard.writeText(bridgeCmd)
                    setCopiedCmd(true)
                    setTimeout(() => setCopiedCmd(false), 2000)
                  }}
                  className="px-3 py-1.5 rounded-lg bg-cyan-500/20 text-cyan-200 text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                >
                  <Copy className="w-3.5 h-3.5" /> {copiedCmd ? 'Copied!' : 'Copy Command'}
                </button>
              </div>
            </div>
            <div className="vd-panel p-6 space-y-4">
              <h2 className="font-bold text-base">Connected PCs ({state.peers.length})</h2>
              {state.peers.length === 0 ? (
                <div className="vd-empty">
                  <Network className="w-4 h-4 mx-auto mb-2 opacity-60" />
                  No remote PCs connected yet. Run the command on the left on another PC to pair it.
                </div>
              ) : (
                state.peers.map((p) => (
                  <div key={p.name} className="vd-inset border border-cyan-500/25 rounded-xl p-4 flex items-center justify-between">
                    <div>
                      <div className="font-bold text-sm text-cyan-300">{p.name}</div>
                      <div className="text-xs t2">{p.os} • Online</div>
                    </div>
                    <div className="text-right font-mono text-xs">
                      <div>CPU {p.cpu_pct.toFixed(0)}%</div>
                      <div className="t2">RAM {p.ram_pct.toFixed(0)}%</div>
                    </div>
                  </div>
                ))
              )}
            </div>
          </div>
        )}

        {/* Settings, Firmware & Channel Benchmark Tab (Open Stream Deck Parity!) */}
        {tab === 'settings' && (
          <div className="p-6 max-w-5xl w-full mx-auto grid grid-cols-1 md:grid-cols-2 gap-5">
            <div className="vd-panel p-5 space-y-4">
              <h2 className="font-bold text-sm flex items-center gap-2">
                <Gauge className="w-4 h-4 text-cyan-400" /> USB / DMA Channel (OSD1 v1)
              </h2>
              <p className="text-xs t2">
                Measures the real RGB565 transfer speed to the Vision 01's SDRAM (offscreen canvas, without erasing your keys).
              </p>
              <button
                disabled={benchBusy || !state.connected}
                onClick={async () => {
                  setBenchBusy(true)
                  try {
                    const r = await fetch('/api/device/bench', { method: 'POST' })
                    const d = await r.json()
                    if (d.ok) setBenchRes(d)
                    else showToast(d.error || 'Benchmark failed')
                  } finally {
                    setBenchBusy(false)
                  }
                }}
                className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 font-bold text-xs cursor-pointer"
              >
                {benchBusy ? 'Measuring channel...' : 'Run Channel Benchmark'}
              </button>
              {benchRes && (
                <div className="grid grid-cols-2 gap-3 pt-1">
                  <div className="vd-inset border border-cyan-500/30 rounded-xl p-3">
                    <div className="text-[11px] t2">Throughput DMA</div>
                    <div className="text-xl font-black text-cyan-300 font-mono">{benchRes.mb_per_sec} MB/s</div>
                  </div>
                  <div className="vd-inset border border-indigo-500/30 rounded-xl p-3">
                    <div className="text-[11px] t2">Speed per Key</div>
                    <div className="text-xl font-black text-indigo-300 font-mono">{benchRes.key_fps} FPS</div>
                  </div>
                </div>
              )}
            </div>

            <div className="vd-panel p-5 space-y-4">
              <h2 className="font-bold text-sm flex items-center gap-2">
                <Settings className="w-4 h-4 text-indigo-400" /> Animations & Tactile Feedback
              </h2>
              <div className="space-y-3 text-xs">
                <label className="flex items-center justify-between">
                  <span>Wave 60 FPS Transition (OP_TRANSITION)</span>
                  <input
                    type="checkbox"
                    checked={(state.config.transition_effect || 'wave') === 'wave'}
                    onChange={(e) => updateAnimations({ transition_effect: e.target.checked ? 'wave' : 'instant' })}
                    className="accent-indigo-500 cursor-pointer"
                  />
                </label>
                <div>
                  <div className="flex justify-between t2 mb-1">
                    <span>Wave Duration</span>
                    <span className="font-mono t1">{state.config.transition_ms || 260} ms</span>
                  </div>
                  <input
                    type="range"
                    min="100"
                    max="600"
                    step="20"
                    value={state.config.transition_ms || 260}
                    onChange={(e) => updateAnimations({ transition_ms: Number(e.target.value) })}
                    className="w-full accent-indigo-500 cursor-pointer"
                  />
                </div>
                <label className="flex items-center justify-between">
                  <span>Glow Animation on Key Press</span>
                  <input
                    type="checkbox"
                    checked={state.config.press_glow !== false}
                    onChange={(e) => updateAnimations({ press_glow: e.target.checked })}
                    className="accent-cyan-400 cursor-pointer"
                  />
                </label>
              </div>
            </div>

            <div className="vd-panel p-5 space-y-4">
              <h2 className="font-bold text-sm flex items-center gap-2">
                <Download className="w-4 h-4 text-emerald-400" /> Backup & Restore
              </h2>
              <p className="text-xs t2">
                Export all your profiles, pages, folders and plugin settings into a single JSON file.
              </p>
              <div className="flex gap-2">
                <a
                  href="/api/backup/export"
                  download="visiondeck-backup.json"
                  className="px-3.5 py-2 rounded-xl bg-emerald-500/20 border border-emerald-500/40 text-emerald-200 text-xs font-semibold flex items-center gap-1.5"
                >
                  <Download className="w-3.5 h-3.5" /> Export JSON
                </a>
                <label className="px-3.5 py-2 rounded-xl vd-soft-2 vd-hover text-xs font-semibold flex items-center gap-1.5 cursor-pointer">
                  <Upload className="w-3.5 h-3.5" /> Import JSON
                  <input
                    type="file"
                    accept=".json"
                    className="hidden"
                    onChange={async (e) => {
                      const f = e.target.files?.[0]
                      if (!f) return
                      const txt = await f.text()
                      const r = await fetch('/api/backup/import', {
                        method: 'POST',
                        headers: { 'Content-Type': 'application/json' },
                        body: txt,
                      })
                      if (r.ok) showToast('Backup restored successfully!')
                      else showToast('Invalid backup file')
                    }}
                  />
                </label>
              </div>
            </div>

            <div className="vd-panel p-5 space-y-4">
              <h2 className="font-bold text-sm flex items-center gap-2">
                <Cpu className="w-4 h-4 text-amber-400" /> Custom Firmware (ARX2902)
              </h2>
              <p className="text-xs t2">
                Running the <b>OSD1 v1</b> protocol with a protected bootloader (<code>EEEF:2929</code>). To flash a new <code>.bin</code> version, use <code>tools/flash_osd.py</code> or enter the bootloader below:
              </p>
              <button
                disabled={!state.connected}
                onClick={async () => {
                  if (!confirm('Restart the Vision 01 in Bootloader mode (EEEF:2929) for flashing?')) return
                  const r = await fetch('/api/device/bootloader', { method: 'POST' })
                  if (r.ok) showToast('Vision 01 entered bootloader EEEF:2929!')
                  else showToast('Failed to enter bootloader')
                }}
                className="px-4 py-2 rounded-xl bg-amber-500/20 hover:bg-amber-500/30 border border-amber-500/40 text-amber-200 font-semibold text-xs cursor-pointer disabled:opacity-40"
              >
                Restart in Bootloader Mode (EEEF:2929)
              </button>
            </div>
          </div>
        )}
      </main>

      {toast && (
        <div className="osd-pop fixed bottom-5 right-5 max-w-md bg-indigo-600 text-white px-4 py-2.5 rounded-xl shadow-xl text-xs font-semibold border border-white/20">
          {toast}
        </div>
      )}
    </div>
  )
}
