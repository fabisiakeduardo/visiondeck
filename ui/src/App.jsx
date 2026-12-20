import React, { useEffect, useState, useRef } from 'react'
import {
  Cpu, Sparkles, Puzzle, Network, Sun, Play, Upload, Plus,
  Check, Terminal, Radio, Layers, Image as ImageIcon, RefreshCw, Copy
} from 'lucide-react'

const ACTION_TYPES = [
  { value: 'none', label: 'Nenhuma' },
  { value: 'shell', label: 'Comando Shell / Script' },
  { value: 'audio', label: 'Áudio / Mídia (PipeWire & MPRIS)' },
  { value: 'hotkey', label: 'Atalho de Teclado (Hotkey)' },
  { value: 'http', label: 'Webhook / HTTP / Home Assistant' },
  { value: 'docker', label: 'Docker Container' },
  { value: 'obs', label: 'OBS Studio (WebSocket)' },
  { value: 'brightness', label: 'Ajustar Brilho do Deck' },
  { value: 'switch_page', label: 'Trocar Página' },
  { value: 'canvas_toggle', label: 'Alternar Canvas FX' },
  { value: 'stream_deck_plugin', label: 'Plugin Stream Deck (.sdPlugin)' },
]

const WIDGET_TYPES = [
  { value: 'none', label: 'Nenhum (Ícone/Texto Estático)' },
  { value: 'clock', label: 'Relógio & Data ao Vivo' },
  { value: 'cpu', label: 'CPU % + Temperatura' },
  { value: 'ram', label: 'RAM % + GB Usados' },
  { value: 'temp', label: 'Temperatura CPU' },
  { value: 'audio_volume', label: 'Volume PipeWire / Mute' },
  { value: 'media_now_playing', label: 'Música Tocando (MPRIS)' },
  { value: 'docker_status', label: 'Containers Docker Rodando' },
  { value: 'multi_pc_status', label: 'Status Multi-PC Online' },
  { value: 'remote_metric', label: 'Telemetria de PC Remoto' },
]

export default function App() {
  const [state, setState] = useState(null)
  const [tab, setTab] = useState('deck')
  const [selectedSlot, setSelectedSlot] = useState(0)
  const [pressedSlot, setPressedSlot] = useState(null)
  const [toast, setToast] = useState(null)
  const [editingKey, setEditingKey] = useState(null)
  const [busyBg, setBusyBg] = useState(false)
  const [copiedCmd, setCopiedCmd] = useState(false)
  const toastTimer = useRef(null)

  const showToast = (msg) => {
    setToast(msg)
    clearTimeout(toastTimer.current)
    toastTimer.current = setTimeout(() => setToast(null), 3200)
  }

  const fetchState = async () => {
    try {
      const r = await fetch('/api/state')
      const data = await r.json()
      setState(data)
    } catch (e) {
      console.error(e)
    }
  }

  useEffect(() => {
    fetchState()
    const proto = location.protocol === 'https:' ? 'wss' : 'ws'
    const ws = new WebSocket(`${proto}://${location.host}/ws/ui`)
    ws.onmessage = (ev) => {
      try {
        const msg = JSON.parse(ev.data)
        if (msg.type === 'previews') {
          setState((s) => (s ? { ...s, previews: msg.previews } : s))
        } else if (msg.type === 'peers_updated') {
          setState((s) => (s ? { ...s, peers: msg.peers } : s))
        } else if (msg.type === 'state_changed') {
          fetchState()
        } else if (msg.type === 'key_press') {
          setPressedSlot(msg.slot)
          setTimeout(() => setPressedSlot(null), 380)
        } else if (msg.type === 'toast') {
          showToast(msg.message)
        }
      } catch {}
    }
    return () => ws.close()
  }, [])

  const activeProfile = state?.config?.profiles?.find(
    (p) => p.name === state.config.active_profile
  ) || state?.config?.profiles?.[0]

  const activePage = activeProfile?.pages?.[state?.config?.active_page] || activeProfile?.pages?.[0]

  useEffect(() => {
    if (activePage) {
      const k = activePage.keys.find((x) => x.slot === selectedSlot)
      if (k) setEditingKey(JSON.parse(JSON.stringify(k)))
    }
  }, [selectedSlot, state?.config?.active_page, state?.config?.active_profile, !!activePage])

  const saveKey = async (keyToSave = editingKey) => {
    if (!keyToSave) return
    await fetch(`/api/key/${keyToSave.slot}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(keyToSave),
    })
    showToast(`Slot ${keyToSave.slot} salvo e enviado ao Vision 01!`)
    fetchState()
  }

  const triggerSlot = async (slot) => {
    await fetch(`/api/trigger/${slot}`, { method: 'POST' })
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
    await fetch('/api/page', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ page }),
    })
  }

  const setCanvas = async (preset, image_data_url = null) => {
    await fetch('/api/canvas', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ preset, image_data_url }),
    })
    showToast(preset === 'off' ? 'Canvas desligado' : `Canvas '${preset}' ativado!`)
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
      if (d.ok) showToast('Fundo 854x480 gravado no Vision 01!')
      else showToast(`Erro: ${d.error}`)
    } finally {
      setBusyBg(false)
    }
  }

  const uploadPlugin = async (file) => {
    const fd = new FormData()
    fd.append('file', file)
    const r = await fetch('/api/plugins/install', { method: 'POST', body: fd })
    const d = await r.json()
    if (d.ok) {
      showToast(`Plugin "${d.plugin.name}" instalado e iniciado!`)
      fetchState()
    } else {
      showToast(`Erro ao instalar plugin: ${d.error}`)
    }
  }

  const readFileAsDataUrl = (file, cb) => {
    const reader = new FileReader()
    reader.onload = () => cb(reader.result)
    reader.readAsDataURL(file)
  }

  if (!state) {
    return (
      <div className="min-h-screen flex items-center justify-center text-slate-400">
        Conectando ao VisionDeck daemon...
      </div>
    )
  }

  const bridgeCmd = `visiondeckd --agent ws://${state.local_ip}:57111/ws/bridge --name "PC-2" --token ${state.config.bridge_token}`

  return (
    <div className="min-h-screen flex flex-col bg-[#090B12] text-slate-100">
      {/* Header */}
      <header className="border-b border-white/10 bg-[#0D101B]/90 backdrop-blur px-6 py-3.5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-indigo-500 to-cyan-400 flex items-center justify-center font-black text-slate-950 shadow-lg shadow-indigo-500/20">
            V1
          </div>
          <div>
            <h1 className="font-bold text-base tracking-tight leading-none">VisionDeck</h1>
            <div className="flex items-center gap-2 mt-1 text-xs text-slate-400">
              <span
                className={`w-2 h-2 rounded-full ${
                  state.connected ? 'bg-emerald-400 animate-pulse' : 'bg-rose-500'
                }`}
              />
              {state.connected
                ? `Rise Mode Vision 01 (${state.device_path})`
                : 'Vision 01 desconectado — plugue na USB'}
            </div>
          </div>
        </div>

        {/* Navigation Tabs */}
        <nav className="flex items-center gap-1 bg-white/5 p-1 rounded-xl border border-white/10">
          {[
            { id: 'deck', label: 'Deck Studio', icon: Layers },
            { id: 'canvas', label: 'Canvas & Fundo', icon: Sparkles },
            { id: 'plugins', label: 'Plugins Stream Deck', icon: Puzzle },
            { id: 'multipc', label: `Multi-PC (${state.peers.length + 1})`, icon: Network },
          ].map(({ id, label, icon: Icon }) => (
            <button
              key={id}
              onClick={() => setTab(id)}
              className={`px-3.5 py-1.5 rounded-lg text-xs font-medium flex items-center gap-1.5 transition cursor-pointer ${
                tab === id
                  ? 'bg-indigo-500 text-white shadow'
                  : 'text-slate-300 hover:bg-white/5 hover:text-white'
              }`}
            >
              <Icon className="w-3.5 h-3.5" />
              {label}
            </button>
          ))}
        </nav>

        {/* Brightness */}
        <div className="flex items-center gap-2.5 bg-white/5 px-3 py-1.5 rounded-xl border border-white/10">
          <Sun className="w-4 h-4 text-amber-400" />
          <input
            type="range"
            min="5"
            max="100"
            value={state.brightness}
            onChange={(e) => setBrightness(e.target.value)}
            className="w-24 accent-indigo-500 cursor-pointer"
          />
          <span className="text-xs font-mono w-8 text-right text-slate-300">{state.brightness}%</span>
        </div>
      </header>

      {/* Main Content */}
      <main className="flex-1 p-6 max-w-[1440px] w-full mx-auto">
        {tab === 'deck' && (
          <div className="grid grid-cols-1 xl:grid-cols-12 gap-6 items-start">
            {/* Left: Physical Hardware Mirror */}
            <div className="xl:col-span-7 flex flex-col gap-4">
              {/* Page Tabs */}
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  {activeProfile?.pages?.map((pg, idx) => (
                    <button
                      key={idx}
                      onClick={() => switchPage(idx)}
                      className={`px-3.5 py-1.5 rounded-lg text-xs font-semibold transition cursor-pointer ${
                        state.config.active_page === idx
                          ? 'bg-indigo-500/20 text-indigo-300 border border-indigo-500/50'
                          : 'bg-white/5 text-slate-400 border border-white/10 hover:text-white'
                      }`}
                    >
                      {idx + 1}. {pg.name}
                    </button>
                  ))}
                </div>
                {state.config.canvas_preset !== 'off' && (
                  <button
                    onClick={() => setCanvas('off')}
                    className="px-3 py-1.5 rounded-lg text-xs font-semibold bg-rose-500/20 text-rose-300 border border-rose-500/40 cursor-pointer"
                  >
                    Parar Canvas ({state.config.canvas_preset})
                  </button>
                )}
              </div>

              {/* Realistic Rise Mode Vision 01 Chassis */}
              <div className="bg-gradient-to-b from-[#1A1F2E] to-[#111522] p-7 rounded-3xl border border-white/15 shadow-2xl">
                <div className="flex gap-5 items-stretch justify-center">
                  {/* Main 5x3 Keys */}
                  <div className="grid grid-cols-5 gap-3.5">
                    {Array.from({ length: 15 }, (_, slot) => {
                      const isSelected = selectedSlot === slot
                      const isPressed = pressedSlot === slot
                      const preview = state.previews?.[slot]
                      const keyCfg = activePage?.keys?.find((k) => k.slot === slot)
                      return (
                        <button
                          key={slot}
                          onClick={() => setSelectedSlot(slot)}
                          onDoubleClick={() => triggerSlot(slot)}
                          title={`Slot ${slot} — Clique para editar, duplo-clique para acionar`}
                          className={`relative w-[88px] h-[88px] rounded-2xl overflow-hidden bg-[#0B0E17] border-2 transition cursor-pointer group ${
                            isSelected
                              ? 'border-indigo-400 ring-4 ring-indigo-500/25 scale-[1.03]'
                              : 'border-white/10 hover:border-white/30'
                          } ${isPressed ? 'key-pulse' : ''}`}
                        >
                          {preview ? (
                            <img src={preview} alt={`Key ${slot}`} className="w-full h-full object-cover" />
                          ) : (
                            <span className="text-xs text-slate-600 font-mono">#{slot}</span>
                          )}
                          <span className="absolute bottom-1 right-1.5 text-[9px] font-mono text-white/40 group-hover:text-white/80">
                            {slot}
                          </span>
                          {keyCfg?.target && keyCfg.target !== 'local' && (
                            <span className="absolute top-1 left-1 px-1 py-0.5 rounded bg-cyan-500/90 text-[8px] font-bold text-slate-950">
                              {keyCfg.target}
                            </span>
                          )}
                        </button>
                      )
                    })}
                  </div>

                  {/* Side Display Strip (Slots 15, 16, 17) */}
                  <div className="bg-[#070910] px-2.5 py-2 rounded-2xl border border-white/15 flex flex-col justify-between gap-2.5">
                    {[15, 16, 17].map((slot) => {
                      const isSelected = selectedSlot === slot
                      const preview = state.previews?.[slot]
                      return (
                        <button
                          key={slot}
                          onClick={() => setSelectedSlot(slot)}
                          title={`Display Lateral ${slot - 14} (Slot ${slot})`}
                          className={`relative w-[78px] h-[78px] rounded-xl overflow-hidden bg-[#0B0E17] border-2 transition cursor-pointer ${
                            isSelected
                              ? 'border-cyan-400 ring-4 ring-cyan-500/25'
                              : 'border-white/10 hover:border-white/30'
                          }`}
                        >
                          {preview ? (
                            <img src={preview} alt={`Side ${slot}`} className="w-full h-full object-cover" />
                          ) : (
                            <span className="text-[10px] text-slate-600 font-mono">SIDE {slot - 14}</span>
                          )}
                        </button>
                      )
                    })}
                  </div>
                </div>

                <div className="mt-5 flex items-center justify-between text-[11px] text-slate-400 px-1">
                  <span>Clique em qualquer tecla ou display lateral para editar • Duplo-clique para acionar</span>
                  <span className="font-mono text-slate-500">0a00:1001 • 5×3 + Side Display</span>
                </div>
              </div>
            </div>

            {/* Right: Key Inspector */}
            <div className="xl:col-span-5 bg-[#101422] rounded-2xl border border-white/10 p-5 flex flex-col gap-4">
              {editingKey && (
                <>
                  <div className="flex items-center justify-between border-b border-white/10 pb-3">
                    <div>
                      <h2 className="font-bold text-sm">
                        {editingKey.slot >= 15
                          ? `Display Lateral #${editingKey.slot - 14} (Slot ${editingKey.slot})`
                          : `Tecla #${editingKey.slot}`}
                      </h2>
                      <p className="text-xs text-slate-400">
                        {editingKey.slot >= 15
                          ? 'Display somente leitura — ideal para widgets ao vivo'
                          : 'Configure visual, widget ao vivo, ação e PC de destino'}
                      </p>
                    </div>
                    <div className="flex gap-2">
                      {editingKey.slot < 15 && (
                        <button
                          onClick={() => triggerSlot(editingKey.slot)}
                          className="px-3 py-1.5 rounded-lg bg-white/5 hover:bg-white/10 border border-white/10 text-xs font-medium flex items-center gap-1 cursor-pointer"
                        >
                          <Play className="w-3.5 h-3.5 text-emerald-400" /> Testar
                        </button>
                      )}
                      <button
                        onClick={() => saveKey()}
                        className="px-3.5 py-1.5 rounded-lg bg-indigo-500 hover:bg-indigo-400 text-white text-xs font-semibold flex items-center gap-1 cursor-pointer"
                      >
                        <Check className="w-3.5 h-3.5" /> Aplicar
                      </button>
                    </div>
                  </div>

                  {/* Labels & Colors */}
                  <div className="grid grid-cols-2 gap-3">
                    <div>
                      <label className="text-[11px] text-slate-400 block mb-1">Título</label>
                      <input
                        value={editingKey.label}
                        onChange={(e) => setEditingKey({ ...editingKey, label: e.target.value })}
                        className="w-full bg-black/30 border border-white/10 rounded-lg px-2.5 py-1.5 text-sm"
                        placeholder="Ex: MUTE"
                      />
                    </div>
                    <div>
                      <label className="text-[11px] text-slate-400 block mb-1">Subtítulo</label>
                      <input
                        value={editingKey.sublabel}
                        onChange={(e) => setEditingKey({ ...editingKey, sublabel: e.target.value })}
                        className="w-full bg-black/30 border border-white/10 rounded-lg px-2.5 py-1.5 text-sm"
                        placeholder="Ex: AUDIO"
                      />
                    </div>
                  </div>

                  <div className="grid grid-cols-3 gap-3">
                    {[
                      { k: 'bg_color', label: 'Fundo' },
                      { k: 'fg_color', label: 'Texto' },
                      { k: 'accent_color', label: 'Destaque' },
                    ].map(({ k, label }) => (
                      <div key={k}>
                        <label className="text-[11px] text-slate-400 block mb-1">{label}</label>
                        <div className="flex items-center gap-2 bg-black/30 border border-white/10 rounded-lg px-2 py-1">
                          <input
                            type="color"
                            value={editingKey[k]}
                            onChange={(e) => setEditingKey({ ...editingKey, [k]: e.target.value })}
                            className="w-6 h-6 rounded bg-transparent border-0 cursor-pointer"
                          />
                          <span className="text-[11px] font-mono text-slate-300">{editingKey[k]}</span>
                        </div>
                      </div>
                    ))}
                  </div>

                  {/* Custom Icon */}
                  <div className="flex items-center justify-between bg-black/20 border border-white/10 rounded-xl px-3 py-2">
                    <div className="text-xs text-slate-300 flex items-center gap-2">
                      <ImageIcon className="w-4 h-4 text-indigo-400" />
                      {editingKey.icon_data_url ? 'Ícone personalizado ativo' : 'Ícone PNG / SVG / JPG'}
                    </div>
                    <div className="flex gap-2">
                      {editingKey.icon_data_url && (
                        <button
                          onClick={() => setEditingKey({ ...editingKey, icon_data_url: null })}
                          className="text-xs text-rose-400 hover:underline cursor-pointer"
                        >
                          Remover
                        </button>
                      )}
                      <label className="px-2.5 py-1 rounded-lg bg-white/10 hover:bg-white/15 text-xs cursor-pointer">
                        Escolher
                        <input
                          type="file"
                          accept="image/*,.svg"
                          className="hidden"
                          onChange={(e) => {
                            const f = e.target.files?.[0]
                            if (f) readFileAsDataUrl(f, (url) => setEditingKey({ ...editingKey, icon_data_url: url }))
                          }}
                        />
                      </label>
                    </div>
                  </div>

                  {/* Widget Selector */}
                  <div>
                    <label className="text-[11px] text-slate-400 block mb-1">Widget ao Vivo</label>
                    <select
                      value={editingKey.widget?.type || 'none'}
                      onChange={(e) => {
                        const t = e.target.value
                        const w =
                          t === 'remote_metric'
                            ? { type: 'remote_metric', peer: state.peers[0]?.name || 'PC-2', metric: 'cpu' }
                            : { type: t }
                        setEditingKey({ ...editingKey, widget: w })
                      }}
                      className="w-full bg-[#0A0D16] border border-white/10 rounded-lg px-2.5 py-2 text-sm"
                    >
                      {WIDGET_TYPES.map((w) => (
                        <option key={w.value} value={w.value}>{w.label}</option>
                      ))}
                    </select>
                  </div>

                  {editingKey.widget?.type === 'remote_metric' && (
                    <div className="grid grid-cols-2 gap-3 bg-cyan-500/5 border border-cyan-500/20 rounded-xl p-3">
                      <div>
                        <label className="text-[11px] text-cyan-300 block mb-1">PC Remoto</label>
                        <input
                          value={editingKey.widget.peer || ''}
                          onChange={(e) =>
                            setEditingKey({
                              ...editingKey,
                              widget: { ...editingKey.widget, peer: e.target.value },
                            })
                          }
                          className="w-full bg-black/40 border border-white/10 rounded-lg px-2 py-1 text-xs"
                        />
                      </div>
                      <div>
                        <label className="text-[11px] text-cyan-300 block mb-1">Métrica</label>
                        <select
                          value={editingKey.widget.metric || 'cpu'}
                          onChange={(e) =>
                            setEditingKey({
                              ...editingKey,
                              widget: { ...editingKey.widget, metric: e.target.value },
                            })
                          }
                          className="w-full bg-black/40 border border-white/10 rounded-lg px-2 py-1 text-xs"
                        >
                          <option value="cpu">CPU %</option>
                          <option value="ram">RAM %</option>
                          <option value="temp">Temp °C</option>
                        </select>
                      </div>
                    </div>
                  )}

                  {/* Action & Multi-PC Target (only for keys 0..14) */}
                  {editingKey.slot < 15 && (
                    <>
                      <div className="grid grid-cols-2 gap-3">
                        <div>
                          <label className="text-[11px] text-slate-400 block mb-1">PC de Destino (Multi-PC)</label>
                          <select
                            value={editingKey.target || 'local'}
                            onChange={(e) => setEditingKey({ ...editingKey, target: e.target.value })}
                            className="w-full bg-[#0A0D16] border border-white/10 rounded-lg px-2.5 py-2 text-sm"
                          >
                            <option value="local">Este PC (Local)</option>
                            {state.peers.map((p) => (
                              <option key={p.name} value={p.name}>{p.name} ({p.os})</option>
                            ))}
                          </select>
                        </div>

                        <div>
                          <label className="text-[11px] text-slate-400 block mb-1">Tipo de Ação</label>
                          <select
                            value={editingKey.action?.type || 'none'}
                            onChange={(e) => {
                              const t = e.target.value
                              let a = { type: t }
                              if (t === 'shell') a = { type: 'shell', command: 'notify-send "VisionDeck" "Olá!"' }
                              if (t === 'audio') a = { type: 'audio', op: 'mute' }
                              if (t === 'hotkey') a = { type: 'hotkey', keys: 'ctrl+shift+m' }
                              if (t === 'http') a = { type: 'http', url: 'http://localhost:8123/api/webhook/test', method: 'POST', body: '', headers: {} }
                              if (t === 'docker') a = { type: 'docker', op: 'restart', container: 'my-app' }
                              if (t === 'obs') a = { type: 'obs', host: '127.0.0.1:4455', request: 'ToggleRecord', scene: '' }
                              if (t === 'brightness') a = { type: 'brightness', delta: 20 }
                              if (t === 'switch_page') a = { type: 'switch_page', page: 0 }
                              if (t === 'canvas_toggle') a = { type: 'canvas_toggle', preset: 'aurora' }
                              if (t === 'stream_deck_plugin') {
                                const first = state.plugins[0]
                                a = {
                                  type: 'stream_deck_plugin',
                                  plugin_uuid: first?.uuid || '',
                                  action_uuid: first?.actions?.[0]?.uuid || '',
                                  context: `ctx-${editingKey.slot}-${Date.now()}`,
                                  settings: {},
                                }
                              }
                              setEditingKey({ ...editingKey, action: a })
                            }}
                            className="w-full bg-[#0A0D16] border border-white/10 rounded-lg px-2.5 py-2 text-sm"
                          >
                            {ACTION_TYPES.map((a) => (
                              <option key={a.value} value={a.value}>{a.label}</option>
                            ))}
                          </select>
                        </div>
                      </div>

                      {/* Dynamic Action Params */}
                      {editingKey.action?.type === 'shell' && (
                        <div>
                          <label className="text-[11px] text-slate-400 block mb-1">Comando Bash</label>
                          <input
                            value={editingKey.action.command || ''}
                            onChange={(e) =>
                              setEditingKey({ ...editingKey, action: { ...editingKey.action, command: e.target.value } })
                            }
                            className="w-full bg-black/40 border border-white/10 rounded-lg px-2.5 py-2 text-xs font-mono"
                          />
                        </div>
                      )}

                      {editingKey.action?.type === 'audio' && (
                        <select
                          value={editingKey.action.op}
                          onChange={(e) =>
                            setEditingKey({ ...editingKey, action: { ...editingKey.action, op: e.target.value } })
                          }
                          className="w-full bg-[#0A0D16] border border-white/10 rounded-lg px-2.5 py-2 text-sm"
                        >
                          <option value="vol_up">Volume +5%</option>
                          <option value="vol_down">Volume -5%</option>
                          <option value="mute">Mutar / Desmutar</option>
                          <option value="media_play">Play / Pause</option>
                          <option value="media_next">Próxima Faixa</option>
                          <option value="media_prev">Faixa Anterior</option>
                        </select>
                      )}

                      {editingKey.action?.type === 'hotkey' && (
                        <input
                          value={editingKey.action.keys || ''}
                          onChange={(e) =>
                            setEditingKey({ ...editingKey, action: { ...editingKey.action, keys: e.target.value } })
                          }
                          placeholder="Ex: ctrl+shift+m"
                          className="w-full bg-black/40 border border-white/10 rounded-lg px-2.5 py-2 text-xs font-mono"
                        />
                      )}

                      {editingKey.action?.type === 'http' && (
                        <div className="space-y-2">
                          <div className="flex gap-2">
                            <select
                              value={editingKey.action.method || 'GET'}
                              onChange={(e) =>
                                setEditingKey({ ...editingKey, action: { ...editingKey.action, method: e.target.value } })
                              }
                              className="bg-[#0A0D16] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                            >
                              <option>GET</option>
                              <option>POST</option>
                              <option>PUT</option>
                            </select>
                            <input
                              value={editingKey.action.url || ''}
                              onChange={(e) =>
                                setEditingKey({ ...editingKey, action: { ...editingKey.action, url: e.target.value } })
                              }
                              placeholder="https://..."
                              className="flex-1 bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs font-mono"
                            />
                          </div>
                          <textarea
                            rows={2}
                            value={editingKey.action.body || ''}
                            onChange={(e) =>
                              setEditingKey({ ...editingKey, action: { ...editingKey.action, body: e.target.value } })
                            }
                            placeholder='JSON body (opcional)'
                            className="w-full bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs font-mono"
                          />
                        </div>
                      )}

                      {editingKey.action?.type === 'docker' && (
                        <div className="grid grid-cols-2 gap-2">
                          <select
                            value={editingKey.action.op || 'restart'}
                            onChange={(e) =>
                              setEditingKey({ ...editingKey, action: { ...editingKey.action, op: e.target.value } })
                            }
                            className="bg-[#0A0D16] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                          >
                            <option value="restart">Restart</option>
                            <option value="start">Start</option>
                            <option value="stop">Stop</option>
                          </select>
                          <input
                            value={editingKey.action.container || ''}
                            onChange={(e) =>
                              setEditingKey({ ...editingKey, action: { ...editingKey.action, container: e.target.value } })
                            }
                            placeholder="Nome do container"
                            className="bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs font-mono"
                          />
                        </div>
                      )}

                      {editingKey.action?.type === 'obs' && (
                        <div className="grid grid-cols-2 gap-2">
                          <input
                            value={editingKey.action.host || '127.0.0.1:4455'}
                            onChange={(e) =>
                              setEditingKey({ ...editingKey, action: { ...editingKey.action, host: e.target.value } })
                            }
                            placeholder="127.0.0.1:4455"
                            className="bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 text-xs font-mono"
                          />
                          <select
                            value={editingKey.action.request || 'ToggleRecord'}
                            onChange={(e) =>
                              setEditingKey({ ...editingKey, action: { ...editingKey.action, request: e.target.value } })
                            }
                            className="bg-[#0A0D16] border border-white/10 rounded-lg px-2 py-1.5 text-xs"
                          >
                            <option value="ToggleRecord">Toggle Record</option>
                            <option value="ToggleStream">Toggle Stream</option>
                            <option value="SetCurrentProgramScene">Trocar Cena</option>
                          </select>
                        </div>
                      )}
                    </>
                  )}
                </>
              )}
            </div>
          </div>
        )}

        {/* Canvas & Full-Screen Background Tab */}
        {tab === 'canvas' && (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
            <div className="bg-[#101422] rounded-2xl border border-white/10 p-6 space-y-4">
              <div className="flex items-center gap-2">
                <Sparkles className="w-5 h-5 text-pink-400" />
                <h2 className="font-bold text-base">Canvas Unificado (15 Teclas + Lateral)</h2>
              </div>
              <p className="text-xs text-slate-400">
                Renderiza shaders animados em tempo real ou uma imagem panorâmica atravessando todos os 18 displays com compensação de bordas. Aperte qualquer tecla física para sair do modo canvas.
              </p>
              <div className="grid grid-cols-2 gap-3">
                {[
                  { id: 'off', name: 'Desligado (Botões)', grad: 'from-slate-800 to-slate-900' },
                  { id: 'aurora', name: 'Aurora Boreal', grad: 'from-emerald-500/40 via-cyan-500/40 to-indigo-600/40' },
                  { id: 'plasma', name: 'Plasma Neon', grad: 'from-fuchsia-500/40 via-purple-500/40 to-amber-500/40' },
                  { id: 'matrix', name: 'Chuva Matrix', grad: 'from-emerald-900/70 to-green-500/30' },
                ].map((p) => (
                  <button
                    key={p.id}
                    onClick={() => setCanvas(p.id)}
                    className={`p-4 rounded-xl border text-left bg-gradient-to-br ${p.grad} transition cursor-pointer ${
                      state.config.canvas_preset === p.id
                        ? 'border-white ring-2 ring-indigo-500/40'
                        : 'border-white/10 hover:border-white/30'
                    }`}
                  >
                    <div className="font-semibold text-sm">{p.name}</div>
                  </button>
                ))}
              </div>
              <label className="flex items-center justify-center gap-2 w-full py-3 rounded-xl border border-dashed border-white/20 hover:border-indigo-400 text-xs font-medium cursor-pointer bg-white/5">
                <Upload className="w-4 h-4 text-indigo-400" />
                Subir Imagem Panorâmica para Canvas Unificado
                <input
                  type="file"
                  accept="image/*"
                  className="hidden"
                  onChange={(e) => {
                    const f = e.target.files?.[0]
                    if (f) readFileAsDataUrl(f, (url) => setCanvas('custom', url))
                  }}
                />
              </label>
            </div>

            <div className="bg-[#101422] rounded-2xl border border-white/10 p-6 space-y-4">
              <div className="flex items-center gap-2">
                <ImageIcon className="w-5 h-5 text-cyan-400" />
                <h2 className="font-bold text-base">Substituir Fundo "RISE MODE" (854×480 LOG)</h2>
              </div>
              <p className="text-xs text-slate-400">
                Usa o comando nativo <code className="text-cyan-300">CRT\0\0LOG</code> descoberto na engenharia reversa para substituir o papel de parede de fundo de toda a tela LCD (incluindo os vãos da tela lateral!).
              </p>
              <div className="flex gap-3">
                <button
                  disabled={busyBg}
                  onClick={() => setHardwareBackground({ solid_color: '#090C14' })}
                  className="flex-1 py-3 px-4 rounded-xl bg-slate-900 hover:bg-slate-800 border border-white/15 text-xs font-semibold cursor-pointer disabled:opacity-50"
                >
                  {busyBg ? 'Gravando no LCD...' : 'Limpar p/ Preto Fosco (#090C14)'}
                </button>
                <label className="flex-1 py-3 px-4 rounded-xl bg-indigo-500 hover:bg-indigo-400 text-white text-xs font-semibold text-center cursor-pointer">
                  {busyBg ? 'Gravando...' : 'Subir Wallpaper 854×480'}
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
        )}

        {/* Stream Deck Plugins Tab */}
        {tab === 'plugins' && (
          <div className="bg-[#101422] rounded-2xl border border-white/10 p-6 space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div>
                <h2 className="font-bold text-base flex items-center gap-2">
                  <Puzzle className="w-5 h-5 text-indigo-400" />
                  Host Compatível com Elgato Stream Deck SDK
                </h2>
                <p className="text-xs text-slate-400 mt-1">
                  Servidor WebSocket SDK ativo em <code className="text-indigo-300">ws://127.0.0.1:{state.sd_sdk_port}</code>. Instale qualquer pacote <code>.streamDeckPlugin</code> compatível com Linux/Node/Python.
                </p>
              </div>
              <label className="px-4 py-2 rounded-xl bg-indigo-500 hover:bg-indigo-400 text-white text-xs font-semibold flex items-center gap-2 cursor-pointer">
                <Upload className="w-4 h-4" />
                Instalar .streamDeckPlugin
                <input
                  type="file"
                  accept=".streamDeckPlugin,.zip"
                  className="hidden"
                  onChange={(e) => e.target.files?.[0] && uploadPlugin(e.target.files[0])}
                />
              </label>
            </div>

            {state.plugins.length === 0 ? (
              <div className="py-12 text-center border border-dashed border-white/10 rounded-xl text-slate-400 text-sm">
                Nenhum plugin instalado ainda. Suba um arquivo <code>.streamDeckPlugin</code> acima ou coloque pastas <code>.sdPlugin</code> em <code>~/.local/share/visiondeck/plugins/</code>.
              </div>
            ) : (
              <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
                {state.plugins.map((pl) => (
                  <div key={pl.uuid} className="bg-black/30 border border-white/10 rounded-xl p-4 flex flex-col gap-2">
                    <div className="flex items-center justify-between">
                      <span className="font-bold text-sm">{pl.name}</span>
                      <span
                        className={`text-[10px] px-2 py-0.5 rounded-full font-semibold ${
                          pl.running
                            ? 'bg-emerald-500/20 text-emerald-300'
                            : 'bg-slate-700 text-slate-300'
                        }`}
                      >
                        {pl.running ? 'ONLINE' : 'PARADO'}
                      </span>
                    </div>
                    <p className="text-xs text-slate-400">{pl.description || pl.uuid}</p>
                    <div className="text-[11px] text-slate-500">v{pl.version} • {pl.actions.length} ações</div>
                    {!pl.running && (
                      <button
                        onClick={async () => {
                          await fetch(`/api/plugins/${pl.uuid}/launch`, { method: 'POST' })
                          setTimeout(fetchState, 600)
                        }}
                        className="mt-2 py-1.5 rounded-lg bg-white/10 hover:bg-white/15 text-xs font-medium cursor-pointer"
                      >
                        Iniciar Plugin
                      </button>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {/* Multi-PC Bridge Tab */}
        {tab === 'multipc' && (
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
            <div className="bg-[#101422] rounded-2xl border border-white/10 p-6 space-y-4">
              <h2 className="font-bold text-base flex items-center gap-2">
                <Network className="w-5 h-5 text-cyan-400" />
                Controlar 2+ PCs ao Mesmo Tempo
              </h2>
              <p className="text-xs text-slate-400 leading-relaxed">
                O seu Vision 01 fica plugado neste PC e pode disparar ações e mostrar telemetria (CPU/RAM/Temp) de quantos outros PCs você quiser na rede local, misturando teclas de PCs diferentes na mesma página!
              </p>
              <div className="bg-black/40 border border-white/10 rounded-xl p-3.5 space-y-2">
                <div className="text-[11px] text-slate-400">Rode este comando no PC #2:</div>
                <div className="font-mono text-xs text-cyan-300 break-all">{bridgeCmd}</div>
                <button
                  onClick={() => {
                    navigator.clipboard.writeText(bridgeCmd)
                    setCopiedCmd(true)
                    setTimeout(() => setCopiedCmd(false), 2000)
                  }}
                  className="px-3 py-1.5 rounded-lg bg-cyan-500/20 hover:bg-cyan-500/30 text-cyan-200 text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                >
                  <Copy className="w-3.5 h-3.5" />
                  {copiedCmd ? 'Copiado!' : 'Copiar Comando'}
                </button>
              </div>
            </div>

            <div className="bg-[#101422] rounded-2xl border border-white/10 p-6 space-y-4">
              <h2 className="font-bold text-base">PCs Conectados ({state.peers.length})</h2>
              {state.peers.length === 0 ? (
                <div className="py-10 text-center border border-dashed border-white/10 rounded-xl text-slate-400 text-xs">
                  Nenhum PC remoto conectado ainda. Assim que o PC #2 rodar o agente, ele aparece aqui e fica disponível no seletor "PC de Destino" de qualquer tecla.
                </div>
              ) : (
                <div className="space-y-3">
                  {state.peers.map((p) => (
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
                  ))}
                </div>
              )}
            </div>
          </div>
        )}
      </main>

      {/* Toast */}
      {toast && (
        <div className="fixed bottom-5 right-5 bg-indigo-600 text-white px-4 py-2.5 rounded-xl shadow-xl text-xs font-semibold border border-white/20">
          {toast}
        </div>
      )}
    </div>
  )
}
