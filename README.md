# VisionDeck

Controlador open-source de alta performance em **Rust + React** para o **Rise Mode Vision 01** (`0a00:1001`, plataforma Mirabox `293s v1`), construído via engenharia reversa do protocolo USB HID — com experiência inspirada no Elgato Stream Deck e recursos extras nativos para Linux.

## Recursos

- **Driver HID Nativo em Rust (`src/hid.rs`)**
  - Comunicação direta via `/dev/hidraw*` (USB 2.0 High-Speed, relatórios de 512 bytes) com auto-reconexão hotplug, cache de hash por tecla e **Input Priority Guard** (`850ms`) para cliques responsivos sem disputa com redraws de widgets.
  - Suporte completo às **15 teclas principais (`85×85` JPEG)**, aos **3 slots laterais (`80×80`)** e ao comando de **fundo em tela cheia `854×480` BGR888 (`CRT\0\0LOG`)** que remove permanentemente o logo de fábrica "RISE MODE" e as bordas brancas atrás das teclas.
- **Deck Studio estilo Elgato Stream Deck (`ui/`)**
  - **Drag-and-Drop total:** arraste ações nativas, widgets e ações de plugins da barra lateral direita direto para os quadradinhos do deck; arraste teclas entre si para trocar de lugar.
  - **Pastas (Folders) aninhadas** com botão `← VOLTAR` automático, **Paginação completa** e **Perfis** com troca automática por janela ativa no GNOME Wayland (`/org/gnome/Shell/Extensions/Windows`).
  - **Biblioteca com 28 ícones vetoriais SVG** embutida + suporte a PNG/JPG/SVG customizados.
- **Compatibilidade com Elgato Stream Deck SDK (`src/sd_sdk.rs`)**
  - Servidor WebSocket oficial do Stream Deck SDK em `ws://127.0.0.1:57112`.
  - **Property Inspector HTML embutido em `<iframe>`** com bootstrap automático (`connectElgatoStreamDeckSocket`) e persistência de configurações em `~/.config/visiondeck/plugin_settings.json`.
  - **Marketplace OpenAction / OpenDeck integrado** (`src/store.rs`) com mais de 200 plugins `.streamDeckPlugin` abertos e sem DRM instaláveis com 1 clique.
- **Tela Lateral Inteira — Tray de Agentes & Notificações (`164×480`)**
  - Transforma a tela direita em uma faixa contínua sem vãos exibindo relógio, CPU/RAM e cards de agentes (**Orca**, **OpenBot**, scripts, webhooks) via API HTTP:
    ```bash
    curl -X POST http://127.0.0.1:57111/api/tray/notify \
      -H 'Content-Type: application/json' \
      -d '{"source":"ORCA","title":"Build OK","body":"Deploy concluído","color":"#10B981"}'
    ```
- **Multi-PC Bridge em LAN (`src/bridge.rs`)**
  - Controle **2 ou mais PCs simultaneamente** a partir de um único Vision 01 rodando o mesmo binário em modo agente no outro PC:
    ```bash
    visiondeckd --agent ws://<IP-DO-HOST>:57111/ws/bridge --name "PC-2" --token <TOKEN>
    ```

## Instalação (Linux)

```bash
# 1. Instalar regra udev para acesso sem root ao 0a00:1001
./install-udev.sh

# 2. Compilar a interface web
cd ui && npm install && npm run build && cd ..

# 3. Compilar o daemon Rust
cargo build --release

# 4. Rodar (ou instalar como serviço systemd --user)
./target/release/visiondeckd
```

Acesse o painel em **`http://127.0.0.1:57111`**.

## Engenharia Reversa & Firmware

A documentação completa do protocolo HID (`CRT\0\0DIS`, `LIG`, `CLE`, `BAT`, `STP`, `LOG`, `HAN`, `CONNECT`), mapeamento visual↔hardware e a análise técnica sobre firmware customizado estão em [`docs/FIRMWARE.md`](docs/FIRMWARE.md) e [`docs/FINDINGS.md`](docs/FINDINGS.md).
