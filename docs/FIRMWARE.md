# Engenharia Reversa: Rise Mode Vision 01 (`0a00:1001`)

## Identificação de Hardware
- **USB VID:PID:** `0a00:1001` (`355` / `35549`, serial fixo `355499441494`, USB 2.0 High-Speed 480 Mbps)
- **Plataforma:** Família **Mirabox / HotSpotek 293s (protocolo v1)**
- **Display físico:** Painel LCD único **854×480** atrás das 15 teclas físicas + janela lateral direita.
- **HID Interface:** Usage Page `0xFFA0`, Usage `0x01`, relatórios Interrupt IN (`ep_82`) e OUT (`ep_01`) de **512 bytes**, sem Report ID.

## Protocolo Completo (`CRT\x00\x00...`, pacotes de 512 bytes)
Todos os comandos são enviados como pacotes HID OUT de 512 bytes (zero-padded):

| Comando | Bytes do Header | Função |
|---|---|---|
| Wake | `CRT\0\0DIS` | Acorda a tela |
| Brilho | `CRT\0\0LIG\0\0<0..100>` | Ajusta brilho do backlight |
| Limpar | `CRT\0\0CLE\0\0\0<hw+1 \| 0xFF>` | Limpa tecla ou tela toda |
| Commit | `CRT\0\0STP` | Aplica buffer no display (**obrigatório após cada `BAT` na v1!**) |
| Sleep | `CRT\0\0HAN` | Coloca o LCD em modo espera |
| Keepalive | `CRT\0\0CONNECT` | Mantém conexão ativa |
| Imagem de Tecla | `CRT\0\0BAT\0\0<len_hi><len_lo><hw+1>` | Envia JPEG (`85×85` nas teclas 0..14; `80×80` nos slots laterais 15..17; rotação 90° + espelho H/V) em blocos de 512B + `STP` |
| Fundo Tela Cheia / Logo | `CRT\0\0LOG<u32_be_len>\x01` | Envia bitmap cru **854×480 BGR888** rotacionado 90° em blocos de 512B + `STP` — substitui o fundo "RISE MODE" inteiro, inclusive nos vãos da tela lateral! |

## Mapeamento Visual → Hardware
- **Linha 0 (esq→dir):** slots `0..4` → `hw = 12, 9, 6, 3, 0`
- **Linha 1 (esq→dir):** slots `5..9` → `hw = 13, 10, 7, 4, 1`
- **Linha 2 (esq→dir):** slots `10..14` → `hw = 14, 11, 8, 5, 2`
- **Tela Lateral (cima→baixo, somente display):** slots `15, 16, 17` → `hw = 15, 16, 17`
- **Eventos de Tecla (HID IN 512B):** prefixo `ACK`, `byte[9]` = `hw + 1` (1..15). Protocolo v1 reporta apenas press (sem release).

## Sobre Modificação de Firmware vs Multi-PC
1. O feed oficial da Mirabox (`cdn1.key123.vip`) **não publica** binário de firmware para o Vision 01 (`293s v1`), apenas para modelos novos (`MBox-N1`, `VSDK1Pro`).
2. Sem um dump físico da flash (via SWD/UART/programador SPI) ou imagem de fábrica de recuperação, gravar firmware customizado carrega alto risco de **brick irreversível**.
3. O objetivo de **controlar 2+ PCs ao mesmo tempo** foi resolvido de forma superior e sem risco via **VisionDeck Multi-PC Bridge** (`visiondeckd --agent ws://<ip>:57111/ws/bridge`): um único Vision 01 controla PC 1, PC 2, etc. simultaneamente pela rede local, misturando teclas e telemetria ao vivo de múltiplos PCs na mesma página!
