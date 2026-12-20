import React, { useEffect, useState, useRef } from 'react'
import {
  Puzzle, Network, Sun, Play, Upload, Plus, Trash2, Check, Layers,
  Image as ImageIcon, Copy, Folder, ArrowLeft, Monitor, ChevronDown,
  ChevronRight, Search, GripVertical, Bell, ExternalLink, Send,
  Settings, Download, Gauge, Cpu, Moon
} from 'lucide-react'

const BUILTIN_PALETTE = [
  {
    id: 'nav',
    name: 'Navegação & Pastas',
    items: [
      { name: 'Nova Pasta', icon: 'folder', bg: '#241B0F', accent: '#F59E0B', label: 'PASTA', action: { type: 'open_folder', folder_id: '__NEW__' }, widget: { type: 'none' } },
      { name: 'Voltar da Pasta', icon: 'arrow-left', bg: '#1B1630', accent: '#A855F7', label: 'VOLTAR', action: { type: 'folder_back' }, widget: { type: 'none' } },
      { name: 'Próxima Página', icon: 'arrow-right', bg: '#181C2F', accent: '#A855F7', label: 'PAG >', action: { type: 'next_page' }, widget: { type: 'none' } },
      { name: 'Página Anterior', icon: 'arrow-left', bg: '#181C2F', accent: '#A855F7', label: '< PAG', action: { type: 'prev_page' }, widget: { type: 'none' } },
      { name: 'Brilho +', icon: 'sun', bg: '#1E1E28', accent: '#FACC15', label: 'BRILHO +', action: { type: 'brightness', delta: 20 }, widget: { type: 'none' } },
      { name: 'Brilho -', icon: 'moon', bg: '#1E1E28', accent: '#94A3B8', label: 'BRILHO -', action: { type: 'brightness', delta: -20 }, widget: { type: 'none' } },
    ],
  },
  {
    id: 'audio',
    name: 'Áudio & Mídia',
    items: [
      { name: 'Volume +5%', icon: 'volume-2', bg: '#161B2E', accent: '#38BDF8', label: 'VOL +', action: { type: 'audio', op: 'vol_up' }, widget: { type: 'none' } },
      { name: 'Volume -5%', icon: 'volume-1', bg: '#161B2E', accent: '#38BDF8', label: 'VOL -', action: { type: 'audio', op: 'vol_down' }, widget: { type: 'none' } },
      { name: 'Mutar + Volume %', icon: 'volume-x', bg: '#221528', accent: '#F43F5E', label: 'AUDIO', action: { type: 'audio', op: 'mute' }, widget: { type: 'audio_volume' } },
      { name: 'Play / Pause', icon: 'play', bg: '#11241E', accent: '#10B981', label: 'PLAY', action: { type: 'audio', op: 'media_play' }, widget: { type: 'media_now_playing' } },
      { name: 'Próxima Faixa', icon: 'skip-forward', bg: '#11241E', accent: '#10B981', label: 'NEXT', action: { type: 'audio', op: 'media_next' }, widget: { type: 'none' } },
      { name: 'Faixa Anterior', icon: 'skip-back', bg: '#11241E', accent: '#10B981', label: 'PREV', action: { type: 'audio', op: 'media_prev' }, widget: { type: 'none' } },
    ],
  },
  {
    id: 'widgets',
    name: 'Widgets ao Vivo',
    items: [
      { name: 'CPU % + Temp', icon: 'cpu', bg: '#0C1020', accent: '#10B981', label: 'CPU', action: { type: 'none' }, widget: { type: 'cpu' } },
      { name: 'RAM % + GB', icon: 'layers', bg: '#0C1020', accent: '#A855F7', label: 'RAM', action: { type: 'none' }, widget: { type: 'ram' } },
      { name: 'GPU %', icon: 'zap', bg: '#0C1020', accent: '#10B981', label: 'GPU', action: { type: 'none' }, widget: { type: 'gpu' } },
      { name: 'Disco % + Livre', icon: 'box', bg: '#0C1020', accent: '#38BDF8', label: 'DISCO', action: { type: 'none' }, widget: { type: 'disk' } },
      { name: 'Rede MB/s', icon: 'network', bg: '#0C1020', accent: '#06B6D4', label: 'REDE', action: { type: 'none' }, widget: { type: 'network' } },
      { name: 'Temperatura CPU', icon: 'thermometer', bg: '#241914', accent: '#F59E0B', label: 'TEMP', action: { type: 'none' }, widget: { type: 'temp' } },
      { name: 'Relógio & Data', icon: 'clock', bg: '#0C1020', accent: '#38BDF8', label: 'HORA', action: { type: 'none' }, widget: { type: 'clock' } },
      { name: 'Timer 5 min', icon: 'clock', bg: '#0C1020', accent: '#F43F5E', label: 'TIMER', action: { type: 'timer', seconds: 300 }, widget: { type: 'timer' } },
      { name: 'Docker Containers', icon: 'box', bg: '#0F2233', accent: '#0EA5E9', label: 'DOCKER', action: { type: 'shell', command: 'docker ps' }, widget: { type: 'docker_status' } },
      { name: 'Status Multi-PC', icon: 'network', bg: '#14242B', accent: '#06B6D4', label: 'MULTI-PC', action: { type: 'none' }, widget: { type: 'multi_pc_status' } },
    ],
  },
  {
    id: 'agents',
    name: 'Agentes (Orca / OpenBot)',
    items: [
      { name: 'Status Orca', icon: 'cpu', bg: '#000000', accent: '#10B981', label: 'ORCA', action: { type: 'agent_action', op: 'open_orca', agent: 'orca' }, widget: { type: 'agent_status', agent: 'orca' } },
      { name: 'Status OpenBot', icon: 'zap', bg: '#000000', accent: '#06B6D4', label: 'OPENBOT', action: { type: 'agent_action', op: 'ping', agent: 'openbot' }, widget: { type: 'agent_status', agent: 'openbot' } },
      { name: 'Limpar Feed Lateral', icon: 'x', bg: '#000000', accent: '#F43F5E', label: 'LIMPAR', action: { type: 'agent_action', op: 'clear_tray', agent: '' }, widget: { type: 'none' } },
      { name: 'Ping Agentes', icon: 'globe', bg: '#000000', accent: '#6366F1', label: 'PING', action: { type: 'agent_action', op: 'ping', agent: 'ORCA' }, widget: { type: 'none' } },
    ],
  },
  {
    id: 'sys',
    name: 'Sistema & Automações',
    items: [
      { name: 'Abrir Site (URL)', icon: 'globe', bg: '#132230', accent: '#38BDF8', label: 'SITE', action: { type: 'open_url', url: 'https://github.com' }, widget: { type: 'none' } },
      { name: 'Digitar Texto', icon: 'terminal', bg: '#1B1630', accent: '#A855F7', label: 'TEXTO', action: { type: 'type_text', text: 'Olá!' }, widget: { type: 'none' } },
      { name: 'Bloquear PC', icon: 'lock', bg: '#26121A', accent: '#F43F5E', label: 'LOCK', action: { type: 'lock_screen' }, widget: { type: 'none' } },
      { name: 'Comando Shell / Script', icon: 'terminal', bg: '#1B1630', accent: '#8B5CF6', label: 'SHELL', action: { type: 'shell', command: 'notify-send "VisionDeck" "Executado!"' }, widget: { type: 'none' } },
      { name: 'Atalho (Hotkey)', icon: 'zap', bg: '#1E1B2E', accent: '#FACC15', label: 'HOTKEY', action: { type: 'hotkey', keys: 'ctrl+shift+m' }, widget: { type: 'none' } },
      { name: 'Webhook / HTTP', icon: 'globe', bg: '#132230', accent: '#38BDF8', label: 'HTTP', action: { type: 'http', url: 'http://localhost:8123/api/webhook/test', method: 'POST', body: '', headers: {} }, widget: { type: 'none' } },
      { name: 'OBS Studio', icon: 'video', bg: '#26121A', accent: '#F43F5E', label: 'OBS', action: { type: 'obs', host: '127.0.0.1:4455', request: 'ToggleRecord', scene: '' }, widget: { type: 'none' } },
    ],
  },
]

const ACTION_TYPES = [
  { value: 'none', label: 'Nenhuma' },
  { value: 'open_folder', label: 'Abrir Pasta (Folder)' },
  { value: 'folder_back', label: 'Voltar da Pasta' },
  { value: 'next_page', label: 'Próxima Página' },
  { value: 'prev_page', label: 'Página Anterior' },
  { value: 'switch_page', label: 'Ir para Página' },
  { value: 'switch_profile', label: 'Trocar Perfil' },
  { value: 'shell', label: 'Comando Shell / Script' },
  { value: 'open_url', label: 'Abrir Site (URL)' },
  { value: 'type_text', label: 'Digitar Texto' },
  { value: 'lock_screen', label: 'Bloquear PC' },
  { value: 'timer', label: 'Timer' },
  { value: 'agent_action', label: 'Ação de Agente (Orca/OpenBot)' },
  { value: 'audio', label: 'Áudio / Mídia' },
  { value: 'hotkey', label: 'Atalho de Teclado' },
  { value: 'http', label: 'Webhook / HTTP' },
  { value: 'docker', label: 'Docker Container' },
  { value: 'obs', label: 'OBS Studio' },
  { value: 'brightness', label: 'Brilho do Deck' },
  { value: 'stream_deck_plugin', label: 'Plugin Stream Deck' },
]

const DEFAULT_SIDE_CONFIG = {
  show_clock: true,
  show_agents: true,
  show_notifications: true,
  show_stats: true,
  agents: [
    { id: 'orca', name: 'Orca', shape: 'square', color: '#F59E0B', active: false, badge_count: 0 },
    { id: 'openbot', name: 'OpenBot', shape: 'triangle', color: '#EF4444', active: false, badge_count: 0 },
    { id: 'tasks', name: 'Tasks', shape: 'circle', color: '#2DD4BF', active: false, badge_count: 0 },
  ],
}

const STORE_FILTERS = [
  { id: '', label: 'Todos' },
  { id: 'obs', label: 'OBS / Stream' },
  { id: 'media', label: 'Mídia & Spotify' },
  { id: 'discord', label: 'Discord' },
  { id: 'home', label: 'Smart Home' },
  { id: 'system', label: 'Sistema / Linux' },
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

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', theme)
    localStorage.setItem('vd_theme', theme)
  }, [theme])

  useEffect(() => {
    const close = () => setCtxMenu(null)
    window.addEventListener('click', close)
    return () => window.removeEventListener('click', close)
  }, [])
  const [trayForm, setTrayForm] = useState({ source: 'ORCA', title: 'Agente Pronto', body: 'Tudo operando 100%', color: '#10B981' })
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
    fetch('/api/store/catalog').then((r) => r.json()).then((d) => setStorePlugins(d.plugins || [])).catch(() => {})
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
    showToast(`Tecla #${keyToSave.slot} atualizada!`)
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
    const name = prompt('Nome da nova página:', `Página ${(activeProfile?.pages?.length || 1) + 1}`)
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
    const name = nameOpt || prompt('Nome da nova pasta:', 'Nova Pasta')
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

  const addProfile = async () => {
    const name = prompt('Nome do novo perfil (ex: OBS, VS Code, Spotify):')
    if (!name) return
    const match_window = prompt('Palavra-chave da janela para trocar automaticamente (opcional):', '') || ''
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
      showToast(d.ok ? 'Fundo 854×480 gravado!' : `Erro: ${d.error}`)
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
      showToast(d.ok ? 'Tela lateral atualizada!' : `Erro: ${d.error}`)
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
      if (!d.ok) showToast(`Erro ao salvar tela lateral: ${d.error || 'desconhecido'}`)
    } catch (e) {
      showToast('Falha ao salvar configuração da tela lateral')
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
        id: `agente${(sideCfg.agents || []).length + 1}`,
        name: 'Novo Agente',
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
      showToast('Notificação enviada para a tela lateral!')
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
        body: JSON.stringify({ repository: pl.repository }),
      })
      const d = await r.json()
      if (d.ok) {
        showToast(`Plugin "${d.plugin.name}" instalado! Arraste suas ações no Deck Studio.`)
        setOpenCats((c) => ({ ...c, [d.plugin.uuid]: true }))
        fetchState()
      } else {
        showToast(d.error || 'Erro ao instalar')
      }
    } finally {
      setInstallingRepo(null)
    }
  }

  const uninstallPlugin = async (uuid) => {
    await fetch(`/api/plugins/${uuid}`, { method: 'DELETE' })
    showToast('Plugin removido')
    fetchState()
  }

  const uploadPlugin = async (file) => {
    const fd = new FormData()
    fd.append('file', file)
    const r = await fetch('/api/plugins/install', { method: 'POST', body: fd })
    const d = await r.json()
    if (d.ok) {
      showToast(`Plugin "${d.plugin.name}" instalado!`)
      fetchState()
    } else {
      showToast(d.error || 'Erro ao instalar plugin')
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
          showToast(`Teclas #${payload.from} e #${slot} trocadas!`)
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
      <div className="min-h-screen flex items-center justify-center text-slate-400">
        Conectando ao VisionDeck daemon...
      </div>
    )
  }

  const bridgeCmd = `visiondeckd --agent ws://${state.local_ip}:57111/ws/bridge --name "PC-2" --token ${state.config.bridge_token}`
  const folderList = Object.entries(activeProfile?.folders || {})
  const installedIds = new Set(state.plugins.map((p) => p.uuid))
  const q = paletteSearch.trim().toLowerCase()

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
                : 'Desconectado'}
            </div>
          </div>
        </div>

        <nav
          className="flex items-center gap-1 p-1 rounded-xl"
          style={{ background: 'var(--bg)', border: '1px solid var(--border)' }}
        >
          {[
            { id: 'deck', label: 'Deck', icon: Layers },
            { id: 'side', label: 'Agentes', icon: Bell },
            { id: 'plugins', label: `Marketplace (${state.plugins.length})`, icon: Puzzle },
            { id: 'multipc', label: `Multi-PC (${state.peers.length + 1})`, icon: Network },
            { id: 'settings', label: 'Ajustes', icon: Settings },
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
              className="w-20 cursor-pointer accent-white"
            />
            <span className="text-[11px] font-mono w-8 text-right" style={{ color: 'var(--text-secondary)' }}>
              {state.brightness}%
            </span>
          </div>
          <button
            onClick={() => setTheme((t) => (t === 'dark' ? 'light' : 'dark'))}
            title="Alternar tema Claro / Escuro"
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
              <div className="flex flex-wrap items-center justify-between gap-2 bg-white/5 px-3.5 py-2 rounded-xl border border-white/10">
                <div className="flex flex-wrap items-center gap-2">
                  <select
                    value={state.config.active_profile}
                    onChange={(e) => switchProfile(e.target.value)}
                    className="bg-[#141414] border border-white/15 rounded-lg px-2.5 py-1 text-xs font-semibold"
                  >
                    {state.config.profiles.map((pr) => (
                      <option key={pr.name} value={pr.name}>
                        Perfil: {pr.name}{pr.match_window ? ` (${pr.match_window})` : ''}
                      </option>
                    ))}
                  </select>
                  <button onClick={addProfile} className="px-2 py-1 rounded-lg bg-white/10 hover:bg-white/15 text-[11px] font-semibold cursor-pointer">
                    + Perfil
                  </button>
                  <span className="text-white/15">|</span>
                  {openFolderId ? (
                    <div className="flex items-center gap-2">
                      <button
                        onClick={() => folderNav('back')}
                        className="px-2.5 py-1 rounded-lg text-xs font-semibold bg-amber-500/20 text-amber-300 border border-amber-500/40 flex items-center gap-1 cursor-pointer"
                      >
                        <ArrowLeft className="w-3.5 h-3.5" /> Voltar
                      </button>
                      <span className="text-xs font-semibold text-amber-200 flex items-center gap-1">
                        <Folder className="w-3.5 h-3.5" /> {activePage?.name}
                      </span>
                    </div>
                  ) : (
                    <div className="flex flex-wrap items-center gap-1">
                      {activeProfile?.pages?.map((pg, idx) => (
                        <div key={idx} className="flex items-center">
                          <button
                            onClick={() => switchPage(idx)}
                            className={`px-2.5 py-1 rounded-l-lg text-xs font-semibold cursor-pointer ${
                              state.config.active_page === idx
                                ? 'bg-indigo-500/25 text-indigo-300 border border-indigo-500/50'
                                : 'bg-white/5 text-slate-400 border border-white/10 hover:text-white'
                            } ${(activeProfile?.pages?.length || 1) <= 1 ? 'rounded-r-lg' : ''}`}
                          >
                            {idx + 1}. {pg.name}
                          </button>
                          {(activeProfile?.pages?.length || 1) > 1 && (
                            <button
                              onClick={() => deletePage(idx)}
                              className="px-1.5 py-1 rounded-r-lg bg-white/5 border border-l-0 border-white/10 text-slate-500 hover:text-rose-400 cursor-pointer"
                            >
                              <Trash2 className="w-3 h-3" />
                            </button>
                          )}
                        </div>
                      ))}
                      <button onClick={addPage} className="px-2 py-1 rounded-lg text-xs bg-white/5 hover:bg-white/10 text-indigo-300 border border-white/10 cursor-pointer">
                        + Pág
                      </button>
                    </div>
                  )}
                </div>

                <div className="flex flex-wrap items-center gap-3 text-[11px] text-slate-300">
                  <label className="flex items-center gap-1.5 cursor-pointer" title="Transição Wave 60 FPS por hardware (OSD1 BTE)">
                    <input
                      type="checkbox"
                      checked={(state.config.transition_effect || 'wave') === 'wave'}
                      onChange={(e) => updateAnimations({ transition_effect: e.target.checked ? 'wave' : 'instant' })}
                      className="accent-indigo-500 cursor-pointer"
                    />
                    Wave 60 FPS
                  </label>
                  <label className="flex items-center gap-1.5 cursor-pointer" title="Animação tátil de brilho ao pressionar cada tecla">
                    <input
                      type="checkbox"
                      checked={state.config.press_glow !== false}
                      onChange={(e) => updateAnimations({ press_glow: e.target.checked })}
                      className="accent-cyan-400 cursor-pointer"
                    />
                    Glow no clique
                  </label>
                  <label className="flex items-center gap-1.5 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={!!state.config.auto_switch_window}
                      onChange={(e) => toggleAutoSwitch(e.target.checked)}
                      className="accent-indigo-500 cursor-pointer"
                    />
                    Auto-perfil (GNOME)
                  </label>
                </div>
              </div>

              {/* Physical Vision 01 3D Layered Matte Chassis (Open-Stream-Deck Style!) */}
              <div className="flex flex-col items-center py-4">
                <div className="osd-deck">
                  {/* Subtle USB-C Cable rising out of top */}
                  <div
                    className="absolute -top-6 left-1/2 -translate-x-1/2 w-5 h-6 rounded-t-md pointer-events-none"
                    style={{ background: 'var(--cable)', border: '1px solid var(--border)', borderBottom: 0 }}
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
                            title="Arraste ações ou plugins • Clique direito para Copiar/Colar/Limpar • Duplo-clique para acionar"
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
                          title="Tela lateral contínua 85×406 (Clique para configurar Agentes & Feed)"
                          className="w-[64px] h-[250px] rounded-[11px] overflow-hidden bg-black flex items-center justify-center cursor-pointer transition hover:opacity-90"
                        >
                          {state.side_preview ? (
                            <img src={state.side_preview} alt="Preview Tela Lateral" className="w-full h-full object-cover" />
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
                            className={`relative w-[64px] h-[74px] rounded-[11px] overflow-hidden bg-black border-2 cursor-pointer ${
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
                </div>
                <div className="mt-5 text-[11px]" style={{ color: 'var(--text-muted)' }}>
                  Arraste ações ou plugins da direita • Arraste entre teclas para trocar • Clique direito para Copiar/Colar/Limpar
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
                        showToast(`Tecla #${ctxMenu.slot + 1} copiada`)
                      }
                    }}
                    className="w-full text-left px-3 py-1.5 hover:bg-white/10 flex items-center justify-between cursor-pointer"
                  >
                    <span>Copiar tecla</span>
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
                    className="w-full text-left px-3 py-1.5 hover:bg-white/10 disabled:opacity-35 flex items-center justify-between cursor-pointer"
                  >
                    <span>Colar aqui</span>
                  </button>
                  <button
                    onClick={() => triggerSlot(ctxMenu.slot)}
                    className="w-full text-left px-3 py-1.5 hover:bg-white/10 flex items-center justify-between cursor-pointer"
                  >
                    <span>Testar ação</span>
                    <Play className="w-3.5 h-3.5 opacity-60" />
                  </button>
                  <div className="my-1" style={{ borderTop: '1px solid var(--border)' }} />
                  <button
                    onClick={() => clearSlot(ctxMenu.slot)}
                    className="w-full text-left px-3 py-1.5 hover:bg-white/10 flex items-center justify-between cursor-pointer"
                    style={{ color: 'var(--danger)' }}
                  >
                    <span>Limpar tecla</span>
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
                  <div className="flex flex-wrap items-center justify-between gap-2 border-b border-white/10 pb-2.5">
                    <div className="flex items-center gap-2">
                      <span className="font-bold text-sm">
                        {editingKey.slot >= 15 ? `Display Lateral #${editingKey.slot - 14}` : `Tecla #${editingKey.slot}`}
                      </span>
                      <span className="text-xs text-slate-400">({editingKey.action?.type || 'none'})</span>
                    </div>
                    <div className="flex gap-2">
                      {editingKey.action?.type === 'open_folder' && (
                        <button
                          onClick={() => folderNav('enter', editingKey.action.folder_id)}
                          className="px-2.5 py-1 rounded-lg bg-amber-500/20 text-amber-200 border border-amber-500/40 text-xs font-semibold flex items-center gap-1 cursor-pointer"
                        >
                          <Folder className="w-3.5 h-3.5" /> Entrar na Pasta
                        </button>
                      )}
                      {editingKey.slot < 15 && (
                        <button
                          onClick={() => triggerSlot(editingKey.slot)}
                          className="px-2.5 py-1 rounded-lg bg-white/5 hover:bg-white/10 border border-white/10 text-xs flex items-center gap-1 cursor-pointer"
                        >
                          <Play className="w-3 h-3 text-emerald-400" /> Testar
                        </button>
                      )}
                      <button
                        onClick={() => clearSlot(editingKey.slot)}
                        className="px-2.5 py-1 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 text-rose-300 border border-rose-500/20 text-xs cursor-pointer"
                      >
                        Limpar
                      </button>
                      <button
                        onClick={() => saveKey()}
                        className="px-3 py-1 rounded-lg bg-indigo-500 hover:bg-indigo-400 text-white text-xs font-semibold flex items-center gap-1 cursor-pointer"
                      >
                        <Check className="w-3.5 h-3.5" /> Aplicar
                      </button>
                    </div>
                  </div>

                  <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                    {/* Col 1: Title, Colors, Target */}
                    <div className="space-y-2">
                      <input
                        value={editingKey.label}
                        onChange={(e) => setEditingKey({ ...editingKey, label: e.target.value })}
                        placeholder="Título da tecla"
                        className="w-full bg-black/30 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs"
                      />
                      <div className="grid grid-cols-3 gap-1.5">
                        {[
                          { k: 'bg_color', l: 'Fundo' },
                          { k: 'fg_color', l: 'Texto' },
                          { k: 'accent_color', l: 'Cor' },
                        ].map(({ k, l }) => (
                          <label key={k} className="flex items-center gap-1 bg-black/30 border border-white/10 rounded-lg px-1.5 py-1 text-[10px] text-slate-400 cursor-pointer">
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
                        className="w-full bg-[#141414] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                      >
                        <option value="local">PC: Local</option>
                        {state.peers.map((p) => (
                          <option key={p.name} value={p.name}>PC Remoto: {p.name}</option>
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
                        className="w-full bg-[#141414] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                      >
                        {ACTION_TYPES.map((a) => (
                          <option key={a.value} value={a.value}>{a.label}</option>
                        ))}
                        {editingKey.action?.type && !ACTION_TYPES.some((a) => a.value === editingKey.action.type) && (
                          <option value={editingKey.action.type}>{editingKey.action.type} (personalizado)</option>
                        )}
                      </select>

                      {editingKey.action?.type === 'shell' && (
                        <input
                          value={editingKey.action.command || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, command: e.target.value } })}
                          placeholder="Comando bash..."
                          className="w-full bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs font-mono"
                        />
                      )}
                      {editingKey.action?.type === 'open_url' && (
                        <input
                          value={editingKey.action.url || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, url: e.target.value } })}
                          placeholder="https://..."
                          className="w-full bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs font-mono"
                        />
                      )}
                      {editingKey.action?.type === 'type_text' && (
                        <input
                          value={editingKey.action.text || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, text: e.target.value } })}
                          placeholder="Texto a digitar..."
                          className="w-full bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                        />
                      )}
                      {editingKey.action?.type === 'timer' && (
                        <label className="flex items-center gap-2 text-[11px] text-slate-300">
                          Segundos
                          <input
                            type="number"
                            min="1"
                            max="86400"
                            value={editingKey.action.seconds || 300}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, seconds: Math.max(1, Number(e.target.value) || 1) } })}
                            className="flex-1 bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                          />
                        </label>
                      )}
                      {editingKey.action?.type === 'agent_action' && (
                        <div className="grid grid-cols-2 gap-1.5">
                          <select
                            value={editingKey.action.op || 'ping'}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, op: e.target.value } })}
                            className="bg-[#141414] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                          >
                            <option value="ping">Ping / Notificar</option>
                            <option value="open_orca">Abrir Orca</option>
                            <option value="clear_tray">Limpar Feed</option>
                          </select>
                          <input
                            value={editingKey.action.agent || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, agent: e.target.value } })}
                            placeholder="Agente (ORCA)"
                            className="bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs font-mono"
                          />
                        </div>
                      )}
                      {editingKey.action?.type === 'hotkey' && (
                        <input
                          value={editingKey.action.keys || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, keys: e.target.value } })}
                          placeholder="Ex: ctrl+shift+m"
                          className="w-full bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs font-mono"
                        />
                      )}
                      {editingKey.action?.type === 'http' && (
                        <div className="space-y-1.5">
                          <input
                            value={editingKey.action.url || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, url: e.target.value } })}
                            placeholder="https://..."
                            className="w-full bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs font-mono"
                          />
                          <select
                            value={editingKey.action.method || 'GET'}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, method: e.target.value } })}
                            className="w-full bg-[#141414] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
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
                          className="w-full bg-[#141414] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                        >
                          <option value="vol_up">Volume +5%</option>
                          <option value="vol_down">Volume -5%</option>
                          <option value="mute">Mutar / Desmutar</option>
                          <option value="media_play">Play / Pause</option>
                          <option value="media_next">Próxima Faixa</option>
                          <option value="media_prev">Faixa Anterior</option>
                        </select>
                      )}
                      {editingKey.action?.type === 'docker' && (
                        <div className="grid grid-cols-2 gap-1.5">
                          <input
                            value={editingKey.action.container || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, container: e.target.value } })}
                            placeholder="Container"
                            className="bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs font-mono"
                          />
                          <select
                            value={editingKey.action.op || 'restart'}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, op: e.target.value } })}
                            className="bg-[#141414] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                          >
                            <option value="restart">Reiniciar</option>
                            <option value="start">Iniciar</option>
                            <option value="stop">Parar</option>
                            <option value="toggle">Alternar</option>
                          </select>
                        </div>
                      )}
                      {editingKey.action?.type === 'obs' && (
                        <div className="space-y-1.5">
                          <input
                            value={editingKey.action.host || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, host: e.target.value } })}
                            placeholder="127.0.0.1:4455"
                            className="w-full bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs font-mono"
                          />
                          <select
                            value={editingKey.action.request || 'ToggleRecord'}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, request: e.target.value } })}
                            className="w-full bg-[#141414] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                          >
                            <option value="ToggleRecord">Gravar (Toggle)</option>
                            <option value="StartRecord">Iniciar Gravação</option>
                            <option value="StopRecord">Parar Gravação</option>
                            <option value="ToggleStream">Transmitir (Toggle)</option>
                            <option value="ToggleMute">Mutar Microfone</option>
                            <option value="SetCurrentProgramScene">Trocar Cena</option>
                          </select>
                          <input
                            value={editingKey.action.scene || ''}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, scene: e.target.value } })}
                            placeholder="Cena (opcional)"
                            className="w-full bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                          />
                        </div>
                      )}
                      {editingKey.action?.type === 'brightness' && (
                        <label className="flex items-center gap-2 text-[11px] text-slate-300">
                          Delta %
                          <input
                            type="number"
                            value={editingKey.action.delta ?? 20}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, delta: Number(e.target.value) || 0 } })}
                            className="flex-1 bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                          />
                        </label>
                      )}
                      {editingKey.action?.type === 'switch_page' && (
                        <label className="flex items-center gap-2 text-[11px] text-slate-300">
                          Página
                          <input
                            type="number"
                            min="0"
                            value={editingKey.action.page ?? 0}
                            onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, page: Math.max(0, Number(e.target.value) || 0) } })}
                            className="flex-1 bg-black/40 border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                          />
                        </label>
                      )}
                      {editingKey.action?.type === 'switch_profile' && (
                        <select
                          value={editingKey.action.profile || state.config.active_profile || ''}
                          onChange={(e) => setEditingKey({ ...editingKey, action: { ...editingKey.action, profile: e.target.value } })}
                          className="w-full bg-[#141414] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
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
                          className="w-full bg-[#141414] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                        >
                          {folderList.map(([id, f]) => (
                            <option key={id} value={id}>{f.name}</option>
                          ))}
                        </select>
                      )}
                      {editingKey.action?.type === 'stream_deck_plugin' && (
                        <div className="text-[11px] text-indigo-300 bg-indigo-500/10 border border-indigo-500/20 rounded-lg p-2 font-mono break-all">
                          {editingKey.action.action_uuid || 'Arraste uma ação de plugin da barra direita para configurar'}
                        </div>
                      )}
                    </div>

                    {/* Col 3: Compact Vector Icon Picker */}
                    <div>
                      <div className="flex items-center justify-between mb-1">
                        <span className="text-[10px] text-slate-400">Ícone</span>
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
                      <div className="grid grid-cols-7 gap-1 max-h-20 overflow-y-auto p-1 bg-black/30 rounded-lg border border-white/10">
                        {icons.map((ic) => (
                          <button
                            key={ic.name}
                            title={ic.name}
                            onClick={() => setEditingKey({ ...editingKey, icon_name: ic.name, icon_data_url: null })}
                            className={`p-1.5 rounded flex items-center justify-center cursor-pointer ${
                              editingKey.icon_name === ic.name ? 'bg-indigo-500/35 border border-indigo-400' : 'hover:bg-white/10'
                            }`}
                            dangerouslySetInnerHTML={{ __html: ic.svg.replace('width="64" height="64"', 'width="15" height="15"') }}
                          />
                        ))}
                      </div>
                    </div>
                  </div>

                  {/* LIVE EMBEDDED ELGATO STREAM DECK PROPERTY INSPECTOR IFRAME! */}
                  {editingKey.action?.type === 'stream_deck_plugin' && editingKey.action.plugin_uuid && (
                    <div className="border-t border-white/10 pt-3">
                      <div className="text-[11px] font-semibold text-indigo-300 mb-2">
                        Configuração do Plugin (Property Inspector SDK)
                      </div>
                      <iframe
                        key={editingKey.action.context}
                        src={`/pi/${encodeURIComponent(editingKey.action.plugin_uuid)}/${encodeURIComponent(editingKey.action.action_uuid)}/${encodeURIComponent(editingKey.action.context)}`}
                        className="w-full h-56 rounded-xl border border-white/10 bg-[#1B1F2E]"
                        title="Stream Deck Property Inspector"
                      />
                    </div>
                  )}
                </div>
              )}
            </div>

            {/* RIGHT SIDEBAR: ELGATO-STYLE DRAGGABLE ACTION & PLUGIN PALETTE */}
            <aside className="lg:col-span-4 xl:col-span-3 border-l border-white/10 bg-[#181818] p-4 flex flex-col gap-3 overflow-y-auto max-h-[calc(100vh-62px)]">
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-2.5" />
                <input
                  value={paletteSearch}
                  onChange={(e) => setPaletteSearch(e.target.value)}
                  placeholder="Buscar ações e plugins..."
                  className="w-full bg-black/40 border border-white/10 rounded-xl pl-8 pr-3 py-2 text-xs"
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
                      className="w-full flex items-center justify-between text-xs font-bold text-slate-300 py-1 px-1 hover:text-white cursor-pointer"
                    >
                      <span className="flex items-center gap-1.5">
                        {isOpen ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
                        {cat.name}
                      </span>
                      <span className="text-[10px] text-slate-500">{items.length}</span>
                    </button>
                    {isOpen && (
                      <div className="space-y-1 pl-1">
                        {items.map((it) => (
                          <div
                            key={it.name}
                            draggable
                            onDragStart={(e) =>
                              e.dataTransfer.setData('application/json', JSON.stringify({ kind: 'palette_item', item: it }))
                            }
                            className="flex items-center gap-2.5 px-2.5 py-2 rounded-xl bg-white/[0.04] hover:bg-white/[0.09] border border-white/5 hover:border-indigo-400/40 cursor-grab active:cursor-grabbing transition"
                          >
                            <GripVertical className="w-3.5 h-3.5 text-slate-600 shrink-0" />
                            <span className="w-2.5 h-2.5 rounded-full shrink-0" style={{ backgroundColor: it.accent }} />
                            <span className="text-xs font-medium text-slate-200 truncate">{it.name}</span>
                          </div>
                        ))}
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
                  <div key={pl.uuid} className="space-y-1 border-t border-white/10 pt-2">
                    <button
                      onClick={() => setOpenCats((c) => ({ ...c, [pl.uuid]: !isOpen }))}
                      className="w-full flex items-center justify-between text-xs font-bold text-indigo-300 py-1 px-1 cursor-pointer"
                    >
                      <span className="flex items-center gap-1.5 truncate">
                        {isOpen ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
                        <Puzzle className="w-3.5 h-3.5 shrink-0" />
                        <span className="truncate">{pl.name}</span>
                      </span>
                      <span className="text-[10px] text-slate-500">{acts.length}</span>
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

              <button
                onClick={() => setTab('plugins')}
                className="mt-2 w-full py-2 rounded-xl bg-indigo-500/15 hover:bg-indigo-500/25 border border-indigo-500/30 text-indigo-300 text-xs font-semibold flex items-center justify-center gap-1.5 cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" /> Instalar mais Plugins (Marketplace)
              </button>
            </aside>
          </div>
        )}

        {/* Side Screen & Agent Tray Tab (live, customizable 85x406 dock) */}
        {tab === 'side' && (
          <div className="p-6 max-w-6xl w-full mx-auto grid grid-cols-1 lg:grid-cols-12 gap-6">
            <div className="lg:col-span-7 space-y-6">
              <div className="bg-[#181818] rounded-2xl border border-cyan-500/25 p-6">
                <div className="flex flex-wrap items-start justify-between gap-5">
                  <div className="flex-1 min-w-[230px] space-y-4">
                    <h2 className="font-bold text-base flex items-center gap-2">
                      <Monitor className="w-5 h-5 text-cyan-400" /> Modo da Tela Lateral (85×406)
                    </h2>
                    <p className="text-xs text-slate-400">
                      Escolha entre o <strong>Dock de Agentes &amp; Notificações</strong> ao vivo (só mostra agentes/tasks ativos de verdade), <strong>3 Widgets</strong> (Hora/CPU/RAM) ou uma <strong>imagem vertical personalizada</strong>.
                    </p>
                    <div className="grid grid-cols-2 gap-2.5">
                      <button
                        disabled={busyBg}
                        onClick={() => setSideScreen({ mode: 'tray' })}
                        className={`py-3 px-3 rounded-xl border text-xs font-bold cursor-pointer ${
                          state.config.side_screen_mode === 'tray'
                            ? 'bg-cyan-500 text-slate-950 border-cyan-300'
                            : 'bg-cyan-500/15 border-cyan-400/40 text-cyan-200 hover:bg-cyan-500/25'
                        }`}
                      >
                        Dock de Agentes (85×406)
                      </button>
                      <button
                        disabled={busyBg}
                        onClick={() => setSideScreen({ mode: 'widgets' })}
                        className={`py-3 px-3 rounded-xl border text-xs font-semibold cursor-pointer ${
                          state.config.side_screen_mode === 'widgets'
                            ? 'bg-indigo-500/25 border-indigo-400 text-indigo-200'
                            : 'bg-white/5 border-white/10 text-slate-300 hover:bg-white/10'
                        }`}
                      >
                        3 Widgets (Hora/CPU/RAM)
                      </button>
                    </div>
                    <label className="block w-full py-2.5 px-3 rounded-xl bg-white/5 hover:bg-white/10 text-slate-200 text-xs font-semibold text-center cursor-pointer border border-dashed border-white/20">
                      Subir Imagem Inteira 85×406 p/ Lateral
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
                  <div className="shrink-0 flex flex-col items-center gap-2 self-center">
                    <div className="w-[107px] h-[510px] rounded-[20px] p-2 bg-black border border-white/15 shadow-2xl">
                      {state.config.side_screen_mode === 'tray' && state.side_preview ? (
                        <img src={state.side_preview} alt="Prévia ao vivo da tela lateral" className="w-full h-full object-cover rounded-[12px]" />
                      ) : (
                        <div className="w-full h-full rounded-[12px] bg-black flex items-center justify-center text-center text-[10px] text-slate-500 px-2">
                          {state.config.side_screen_mode === 'tray' ? 'Aguardando prévia...' : 'Neste modo a tela lateral não usa o Dock'}
                        </div>
                      )}
                    </div>
                    <span className="text-[10px] font-bold uppercase tracking-wider text-emerald-400">● Prévia ao vivo</span>
                  </div>
                </div>
              </div>

              <div className="bg-[#181818] rounded-2xl border border-white/10 p-6 space-y-4">
                <h2 className="font-bold text-base flex items-center gap-2">
                  <Gauge className="w-5 h-5 text-cyan-400" /> Personalizar Dock (atualiza ao vivo)
                </h2>
                <p className="text-xs text-slate-400">
                  Tudo é salvo automaticamente na config e redesenhado na hora. Relógio e CPU/RAM atualizam sozinhos a cada segundo.
                </p>
                <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                  {[
                    ['show_clock', 'Relógio'],
                    ['show_agents', 'Agentes & Tasks'],
                    ['show_notifications', 'Notificações'],
                    ['show_stats', 'CPU & RAM'],
                  ].map(([key, label]) => (
                    <label
                      key={key}
                      className={`flex items-center gap-2 px-3 py-2 rounded-xl border text-xs font-semibold cursor-pointer ${
                        sideCfg[key] !== false ? 'bg-cyan-500/15 border-cyan-400/40 text-cyan-200' : 'bg-white/5 border-white/10 text-slate-400'
                      }`}
                    >
                      <input
                        type="checkbox"
                        checked={sideCfg[key] !== false}
                        onChange={(e) => updateSideConfig({ [key]: e.target.checked })}
                        className="accent-cyan-400 cursor-pointer"
                      />
                      {label}
                    </label>
                  ))}
                </div>

                <div className="space-y-3 pt-1">
                  <div className="flex items-center justify-between gap-3">
                    <div>
                      <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">Avatares de Agentes & Tasks</h3>
                      <p className="text-[11px] text-slate-400 mt-0.5">
                        Só aparece avatar quando o agente/task está ativo: processo rodando (Orca/OpenBot), notificação vinda da fonte correspondente, ou <strong>Fixar ativo</strong> ligado.
                      </p>
                    </div>
                    <button
                      onClick={addSideAgent}
                      className="shrink-0 px-3 py-1.5 rounded-lg bg-cyan-500/20 hover:bg-cyan-500/30 border border-cyan-400/40 text-cyan-200 text-xs font-semibold flex items-center gap-1 cursor-pointer"
                    >
                      <Plus className="w-3.5 h-3.5" /> Adicionar
                    </button>
                  </div>
                  {(sideCfg.agents || []).map((ag, idx) => (
                    <div key={idx} className="bg-black/30 border border-white/10 rounded-xl p-3 space-y-2.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <input
                          value={ag.name || ''}
                          onChange={(e) => updateSideAgent(idx, { name: e.target.value })}
                          placeholder="Nome do agente"
                          className="flex-1 min-w-[120px] bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs font-semibold"
                        />
                        <input
                          value={ag.id || ''}
                          onChange={(e) => updateSideAgent(idx, { id: e.target.value })}
                          placeholder="ID/fonte (orca, openbot, tasks...)"
                          className="flex-1 min-w-[150px] bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs font-mono"
                        />
                        <button
                          onClick={() => removeSideAgent(idx)}
                          title="Remover agente"
                          className="p-1.5 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/20 text-rose-300 cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                      <div className="flex flex-wrap items-center gap-3 text-[11px] text-slate-300">
                        <label className="flex items-center gap-1.5">
                          Forma
                          <select
                            value={ag.shape || 'square'}
                            onChange={(e) => updateSideAgent(idx, { shape: e.target.value })}
                            className="bg-[#141414] border border-white/10 rounded-lg px-2 py-1 text-xs"
                          >
                            <option value="square">Quadrado</option>
                            <option value="triangle">Triângulo</option>
                            <option value="circle">Círculo</option>
                          </select>
                        </label>
                        <label className="flex items-center gap-1.5 cursor-pointer">
                          <input
                            type="color"
                            value={/^#[0-9a-fA-F]{6}$/.test(ag.color || '') ? ag.color : '#38BDF8'}
                            onChange={(e) => updateSideAgent(idx, { color: e.target.value })}
                            className="w-6 h-6 bg-transparent border-0 cursor-pointer"
                          />
                          Cor
                        </label>
                        <label className="flex items-center gap-1.5 cursor-pointer">
                          <input
                            type="checkbox"
                            checked={!!ag.active}
                            onChange={(e) => updateSideAgent(idx, { active: e.target.checked })}
                            className="accent-cyan-400 cursor-pointer"
                          />
                          Fixar ativo (pin)
                        </label>
                        <label className="flex items-center gap-1.5">
                          Badge
                          <input
                            type="number"
                            min="0"
                            max="99"
                            value={ag.badge_count || 0}
                            onChange={(e) => updateSideAgent(idx, { badge_count: Math.max(0, Math.min(99, Number(e.target.value) || 0)) })}
                            className="w-14 bg-black/40 border border-white/10 rounded-lg px-2 py-1 text-xs"
                          />
                        </label>
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="bg-[#181818] rounded-2xl border border-white/10 p-6 space-y-4">
                <h2 className="font-bold text-base flex items-center gap-2">
                  <ImageIcon className="w-5 h-5 text-indigo-400" /> Fundo da Tela LCD 854×480
                </h2>
                <p className="text-xs text-slate-400">
                  Remove permanentemente o logo de fábrica "RISE MODE" e as bordas brancas atrás das teclas.
                </p>
                <div className="flex gap-3">
                  <button
                    disabled={busyBg}
                    onClick={() => setHardwareBackground({ solid_color: '#090C14' })}
                    className="flex-1 py-2.5 px-4 rounded-xl bg-slate-900 hover:bg-slate-800 border border-white/15 text-xs font-semibold cursor-pointer"
                  >
                    Limpar p/ Preto Fosco
                  </button>
                  <label className="flex-1 py-2.5 px-4 rounded-xl bg-indigo-500 hover:bg-indigo-400 text-white text-xs font-semibold text-center cursor-pointer">
                    Wallpaper 854×480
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
              </div>
            </div>

            {/* Live Agent / Notification Tray Sender & Feed */}
            <div className="lg:col-span-5 bg-[#181818] rounded-2xl border border-white/10 p-6 space-y-4 self-start">
              <div className="flex items-center justify-between gap-2">
                <h2 className="font-bold text-base flex items-center gap-2">
                  <Bell className="w-5 h-5 text-emerald-400" /> Feed de Agentes (ao vivo)
                </h2>
                {(state.tray_items || []).length > 0 && (
                  <button
                    onClick={clearTray}
                    className="px-2.5 py-1 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 border border-rose-500/20 text-rose-300 text-[11px] font-semibold cursor-pointer"
                  >
                    Limpar
                  </button>
                )}
              </div>
              <p className="text-[11px] text-slate-400">
                Notificações enviadas aqui (ou via <code className="text-emerald-300">POST /api/tray/notify</code> por qualquer agente/script) aparecem na hora no Dock e ativam o avatar da fonte correspondente. Ex.: source <code>ORCA</code>, <code>OPENBOT</code> ou <code>TASKS</code>.
              </p>
              <form onSubmit={sendTrayNotification} className="space-y-2.5 bg-black/30 p-4 rounded-xl border border-white/10">
                <div className="grid grid-cols-3 gap-2">
                  <input
                    value={trayForm.source}
                    onChange={(e) => setTrayForm({ ...trayForm, source: e.target.value })}
                    placeholder="Origem (ORCA)"
                    className="bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs"
                  />
                  <input
                    value={trayForm.title}
                    onChange={(e) => setTrayForm({ ...trayForm, title: e.target.value })}
                    placeholder="Título"
                    className="col-span-2 bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs"
                  />
                </div>
                <div className="flex gap-2">
                  <input
                    value={trayForm.body}
                    onChange={(e) => setTrayForm({ ...trayForm, body: e.target.value })}
                    placeholder="Mensagem..."
                    className="flex-1 bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs"
                  />
                  <input
                    type="color"
                    value={trayForm.color}
                    onChange={(e) => setTrayForm({ ...trayForm, color: e.target.value })}
                    className="w-9 h-8 bg-transparent border-0 cursor-pointer"
                  />
                  <button
                    disabled={busyBg}
                    type="submit"
                    className="px-3.5 py-1.5 rounded-lg bg-emerald-500 hover:bg-emerald-400 text-slate-950 font-bold text-xs flex items-center gap-1 cursor-pointer"
                  >
                    <Send className="w-3.5 h-3.5" /> Enviar
                  </button>
                </div>
              </form>

              <div className="space-y-2">
                {(state.tray_items || []).map((it, idx) => (
                  <div key={idx} className="bg-black/30 border border-white/10 rounded-xl p-3 flex items-center justify-between" style={{ borderLeftWidth: 4, borderLeftColor: it.color }}>
                    <div>
                      <div className="text-[10px] font-bold uppercase" style={{ color: it.color }}>
                        {it.source} • {it.time}
                      </div>
                      <div className="text-xs font-semibold">{it.title}</div>
                      <div className="text-[11px] text-slate-400">{it.body}</div>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </div>
        )}

        {/* Marketplace & Installed Plugins Tab */}
        {tab === 'plugins' && (
          <div className="p-6 max-w-6xl w-full mx-auto space-y-6">
            <div className="bg-[#181818] rounded-2xl border border-white/10 p-6 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-4">
                <div>
                  <h2 className="font-bold text-base flex items-center gap-2">
                    <Puzzle className="w-5 h-5 text-indigo-400" /> Plugins Instalados ({state.plugins.length})
                  </h2>
                  <p className="text-xs text-slate-400">
                    WebSocket Elgato SDK em <code className="text-indigo-300">ws://127.0.0.1:{state.sd_sdk_port}</code>. As ações aparecem na barra direita do <strong>Deck Studio</strong> e suportam Property Inspector embutido!
                  </p>
                </div>
                <label className="px-4 py-2 rounded-xl bg-white/10 hover:bg-white/15 text-white text-xs font-semibold flex items-center gap-2 cursor-pointer border border-white/15">
                  <Upload className="w-4 h-4" /> Subir .streamDeckPlugin local
                  <input type="file" accept=".streamDeckPlugin,.zip" className="hidden" onChange={(e) => e.target.files?.[0] && uploadPlugin(e.target.files[0])} />
                </label>
              </div>
              {state.plugins.length > 0 && (
                <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                  {state.plugins.map((pl) => (
                    <div key={pl.uuid} className="bg-black/30 border border-white/10 rounded-xl p-4 space-y-2">
                      <div className="flex items-center justify-between">
                        <span className="font-bold text-sm">{pl.name}</span>
                        <span className={`text-[10px] px-2 py-0.5 rounded-full font-semibold ${pl.running ? 'bg-emerald-500/20 text-emerald-300' : 'bg-slate-700 text-slate-300'}`}>
                          {pl.running ? 'ONLINE' : 'PARADO'}
                        </span>
                      </div>
                      <div className="text-[11px] text-slate-400">v{pl.version} • {pl.actions.length} ações</div>
                      <div className="flex gap-2 pt-1">
                        {!pl.running && (
                          <button
                            onClick={async () => {
                              await fetch(`/api/plugins/${pl.uuid}/launch`, { method: 'POST' })
                              setTimeout(fetchState, 600)
                            }}
                            className="flex-1 py-1.5 rounded-lg bg-indigo-500/20 hover:bg-indigo-500/30 text-indigo-200 text-xs font-semibold cursor-pointer"
                          >
                            Iniciar
                          </button>
                        )}
                        <button
                          onClick={() => uninstallPlugin(pl.uuid)}
                          className="px-3 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 text-xs font-semibold cursor-pointer"
                        >
                          Remover
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="bg-[#181818] rounded-2xl border border-indigo-500/25 p-6 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h2 className="font-bold text-base text-indigo-300">Marketplace OpenAction / OpenDeck (Sem DRM • Linux)</h2>
                  <p className="text-xs text-slate-400">{storePlugins.length} integrações abertas prontas para instalar com 1 clique.</p>
                </div>
                <input
                  value={storeSearch}
                  onChange={(e) => setStoreSearch(e.target.value)}
                  placeholder="Buscar plugin..."
                  className="bg-black/40 border border-white/15 rounded-xl px-3 py-1.5 text-xs w-64"
                />
              </div>

              {/* Category Filter Pills */}
              <div className="flex flex-wrap gap-1.5">
                {STORE_FILTERS.map((f) => (
                  <button
                    key={f.id}
                    onClick={() => setStoreSearch(f.id)}
                    className={`px-3 py-1 rounded-full text-xs font-medium cursor-pointer border ${
                      storeSearch.toLowerCase() === f.id
                        ? 'bg-indigo-500 text-white border-indigo-400'
                        : 'bg-white/5 text-slate-300 border-white/10 hover:bg-white/10'
                    }`}
                  >
                    {f.label}
                  </button>
                ))}
              </div>

              <div className="grid grid-cols-1 md:grid-cols-3 gap-3 max-h-[440px] overflow-y-auto pr-1">
                {storePlugins
                  .filter((p) => {
                    const sq = storeSearch.trim().toLowerCase()
                    return !sq || p.name.toLowerCase().includes(sq) || p.description.toLowerCase().includes(sq) || p.author.toLowerCase().includes(sq)
                  })
                  .map((pl) => {
                    const isInstalled = installedIds.has(pl.id)
                    return (
                      <div key={pl.id} className="bg-black/30 border border-white/10 rounded-xl p-4 flex flex-col justify-between gap-3 hover:border-white/25 transition">
                        <div className="flex items-start gap-3">
                          <img
                            src={pl.icon_url}
                            alt={pl.name}
                            loading="lazy"
                            onError={(e) => { e.currentTarget.style.display = 'none' }}
                            className="w-11 h-11 rounded-xl object-cover bg-black/50 border border-white/10 shrink-0"
                          />
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center justify-between gap-2">
                              <span className="font-bold text-sm truncate">{pl.name}</span>
                              <a href={pl.repository} target="_blank" rel="noreferrer" className="text-slate-500 hover:text-white shrink-0">
                                <ExternalLink className="w-3.5 h-3.5" />
                              </a>
                            </div>
                            <div className="flex items-center gap-1.5 mt-0.5 mb-1">
                              <span className="text-[11px] text-slate-500 truncate">por {pl.author}</span>
                              {pl.featured && (
                                <span className="px-1.5 py-0.5 rounded bg-emerald-500/20 text-emerald-300 text-[9px] font-bold shrink-0">
                                  ★ DESTAQUE
                                </span>
                              )}
                            </div>
                            <p className="text-xs text-slate-400 line-clamp-2">{pl.description}</p>
                          </div>
                        </div>
                        <button
                          disabled={installingRepo === pl.repository || isInstalled}
                          onClick={() => installFromStore(pl)}
                          className={`w-full py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
                            isInstalled
                              ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/30 cursor-default'
                              : 'bg-white text-black hover:bg-neutral-200 disabled:opacity-50'
                          }`}
                        >
                          {isInstalled ? 'Instalado ✓' : installingRepo === pl.repository ? 'Baixando...' : 'Instalar (1 Clique)'}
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
            <div className="bg-[#181818] rounded-2xl border border-white/10 p-6 space-y-4">
              <h2 className="font-bold text-base flex items-center gap-2">
                <Network className="w-5 h-5 text-cyan-400" /> Controlar 2+ PCs ao Mesmo Tempo
              </h2>
              <p className="text-xs text-slate-400">
                Rode o mesmo binário em modo agente no outro PC da rede local e misture teclas e telemetria de vários PCs na mesma página!
              </p>
              <div className="bg-black/40 border border-white/10 rounded-xl p-3.5 space-y-2">
                <div className="text-[11px] text-slate-400">Comando para rodar no PC #2:</div>
                <div className="font-mono text-xs text-cyan-300 break-all">{bridgeCmd}</div>
                <button
                  onClick={() => {
                    navigator.clipboard.writeText(bridgeCmd)
                    setCopiedCmd(true)
                    setTimeout(() => setCopiedCmd(false), 2000)
                  }}
                  className="px-3 py-1.5 rounded-lg bg-cyan-500/20 text-cyan-200 text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                >
                  <Copy className="w-3.5 h-3.5" /> {copiedCmd ? 'Copiado!' : 'Copiar Comando'}
                </button>
              </div>
            </div>
            <div className="bg-[#181818] rounded-2xl border border-white/10 p-6 space-y-4">
              <h2 className="font-bold text-base">PCs Conectados ({state.peers.length})</h2>
              {state.peers.length === 0 ? (
                <div className="py-10 text-center border border-dashed border-white/10 rounded-xl text-slate-400 text-xs">
                  Nenhum PC remoto conectado ainda.
                </div>
              ) : (
                state.peers.map((p) => (
                  <div key={p.name} className="bg-black/30 border border-cyan-500/25 rounded-xl p-4 flex items-center justify-between">
                    <div>
                      <div className="font-bold text-sm text-cyan-300">{p.name}</div>
                      <div className="text-xs text-slate-400">{p.os} • Online</div>
                    </div>
                    <div className="text-right font-mono text-xs">
                      <div>CPU {p.cpu_pct.toFixed(0)}%</div>
                      <div className="text-slate-400">RAM {p.ram_pct.toFixed(0)}%</div>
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
            <div className="bg-[#181818] rounded-2xl border border-white/10 p-5 space-y-4">
              <h2 className="font-bold text-sm flex items-center gap-2">
                <Gauge className="w-4 h-4 text-cyan-400" /> Canal USB / DMA (OSD1 v1)
              </h2>
              <p className="text-xs text-slate-400">
                Mede a velocidade real de envio RGB565 para a SDRAM do Vision 01 (canvas offscreen, sem apagar suas teclas).
              </p>
              <button
                disabled={benchBusy || !state.connected}
                onClick={async () => {
                  setBenchBusy(true)
                  try {
                    const r = await fetch('/api/device/bench', { method: 'POST' })
                    const d = await r.json()
                    if (d.ok) setBenchRes(d)
                    else showToast(d.error || 'Erro no benchmark')
                  } finally {
                    setBenchBusy(false)
                  }
                }}
                className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 font-bold text-xs cursor-pointer"
              >
                {benchBusy ? 'Medindo canal...' : 'Rodar Benchmark do Canal'}
              </button>
              {benchRes && (
                <div className="grid grid-cols-2 gap-3 pt-1">
                  <div className="bg-black/40 border border-cyan-500/30 rounded-xl p-3">
                    <div className="text-[11px] text-slate-400">Throughput DMA</div>
                    <div className="text-xl font-black text-cyan-300 font-mono">{benchRes.mb_per_sec} MB/s</div>
                  </div>
                  <div className="bg-black/40 border border-indigo-500/30 rounded-xl p-3">
                    <div className="text-[11px] text-slate-400">Velocidade por Tecla</div>
                    <div className="text-xl font-black text-indigo-300 font-mono">{benchRes.key_fps} FPS</div>
                  </div>
                </div>
              )}
            </div>

            <div className="bg-[#181818] rounded-2xl border border-white/10 p-5 space-y-4">
              <h2 className="font-bold text-sm flex items-center gap-2">
                <Settings className="w-4 h-4 text-indigo-400" /> Animações & Feedback Tátil
              </h2>
              <div className="space-y-3 text-xs">
                <label className="flex items-center justify-between">
                  <span>Transição Wave 60 FPS (OP_TRANSITION)</span>
                  <input
                    type="checkbox"
                    checked={(state.config.transition_effect || 'wave') === 'wave'}
                    onChange={(e) => updateAnimations({ transition_effect: e.target.checked ? 'wave' : 'instant' })}
                    className="accent-indigo-500 cursor-pointer"
                  />
                </label>
                <div>
                  <div className="flex justify-between text-slate-400 mb-1">
                    <span>Duração da Onda</span>
                    <span className="font-mono text-slate-200">{state.config.transition_ms || 260} ms</span>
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
                  <span>Animação de Glow ao Pressionar Tecla</span>
                  <input
                    type="checkbox"
                    checked={state.config.press_glow !== false}
                    onChange={(e) => updateAnimations({ press_glow: e.target.checked })}
                    className="accent-cyan-400 cursor-pointer"
                  />
                </label>
              </div>
            </div>

            <div className="bg-[#181818] rounded-2xl border border-white/10 p-5 space-y-4">
              <h2 className="font-bold text-sm flex items-center gap-2">
                <Download className="w-4 h-4 text-emerald-400" /> Backup & Restauração
              </h2>
              <p className="text-xs text-slate-400">
                Exporte todos os seus perfis, páginas, pastas e configurações de plugins em um único arquivo JSON.
              </p>
              <div className="flex gap-2">
                <a
                  href="/api/backup/export"
                  download="visiondeck-backup.json"
                  className="px-3.5 py-2 rounded-xl bg-emerald-500/20 border border-emerald-500/40 text-emerald-200 text-xs font-semibold flex items-center gap-1.5"
                >
                  <Download className="w-3.5 h-3.5" /> Exportar JSON
                </a>
                <label className="px-3.5 py-2 rounded-xl bg-white/10 hover:bg-white/15 text-xs font-semibold flex items-center gap-1.5 cursor-pointer">
                  <Upload className="w-3.5 h-3.5" /> Importar JSON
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
                      if (r.ok) showToast('Backup restaurado com sucesso!')
                      else showToast('Arquivo de backup inválido')
                    }}
                  />
                </label>
              </div>
            </div>

            <div className="bg-[#181818] rounded-2xl border border-white/10 p-5 space-y-4">
              <h2 className="font-bold text-sm flex items-center gap-2">
                <Cpu className="w-4 h-4 text-amber-400" /> Firmware Customizado (ARX2902)
              </h2>
              <p className="text-xs text-slate-400">
                Rodando protocolo <b>OSD1 v1</b> com bootloader protegido (<code>EEEF:2929</code>). Para gravar uma nova versão <code>.bin</code>, use <code>tools/flash_osd.py</code> ou entre no bootloader abaixo:
              </p>
              <button
                disabled={!state.connected}
                onClick={async () => {
                  if (!confirm('Reiniciar o Vision 01 em modo Bootloader (EEEF:2929) para flash?')) return
                  const r = await fetch('/api/device/bootloader', { method: 'POST' })
                  if (r.ok) showToast('Vision 01 entrou no bootloader EEEF:2929!')
                  else showToast('Falha ao entrar no bootloader')
                }}
                className="px-4 py-2 rounded-xl bg-amber-500/20 hover:bg-amber-500/30 border border-amber-500/40 text-amber-200 font-semibold text-xs cursor-pointer disabled:opacity-40"
              >
                Reiniciar em Modo Bootloader (EEEF:2929)
              </button>
            </div>
          </div>
        )}
      </main>

      {toast && (
        <div className="fixed bottom-5 right-5 max-w-md bg-indigo-600 text-white px-4 py-2.5 rounded-xl shadow-xl text-xs font-semibold border border-white/20">
          {toast}
        </div>
      )}
    </div>
  )
}
