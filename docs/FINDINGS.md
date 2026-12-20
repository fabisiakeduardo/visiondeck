# Achados (2026-12-20)

## Hardware
- USB 0a00:1001, mfr "355", product "35549", USB2 HS. 1 interface HID (class 03), vendor usage page 0xFFA0.
- Report 512B in (EP 0x82) e 512B out (EP 0x01), sem Report ID. Sem endpoint de teclado: eventos so via report vendor.
- hidraw acessível via udev (70-risemode-vision01.rules, GROUP=wheel + uaccess).

## Teste ao vivo
- Pacotes `CRT\0\0<cmd>` (512B) são aceitos: as telas reagem (apagaram). Qual comando causa o quê: AINDA NAO CONFIRMADO.
- Nenhuma resposta/evento de tecla lido ate agora (nem com tela ativa). Provável handshake/init faltando ou formato de input diferente.

## Software oficial (Downloads, Windows .exe + macOS .pkg v4.0)
- Base "StreamDock" (Mirabox/HotSpotek) com marca Rise Mode: Qt5 + QCefView, perfis .streamDockProfile.
- Windows: Advanced Installer 15.2 (payload nao aberto pelo 7-Zip; usar o .pkg do mac, mesmos binarios).
- Transporte HID = `libSDLibrary.1.0.25.dylib` (Win: SDLibrary1.dll). Classes: SDDevice (openHidDevice, feature/input reports, le versao de firmware, "HOTSPOTEK"), SDGeneralDevice, SDGeneralWriteThread. Rise = RiseProvider / RiseCustomSupportDevices no binario principal.
- Windows traz `FirmwareUpgradeTool.exe`. Feed de firmware: cdn1.key123.vip/StreamDock/firmware/firmware-version-check.json (so MBox-N1 e VSDK1Pro; NADA para Vision 01 la). Formato .img.
- Ferramentas: re/tools/7z/7zz (7-Zip 25.01), strings em re/strings-*.txt (ignorados no git).

## Proximos passos
1. Desmontar libSDLibrary (slice x86_64) com Ghidra: SDDevice::openHidDevice, writeData, thread de leitura -> init, formato de input, envio de imagem.
2. Achar o fluxo de upgrade no FirmwareUpgradeTool.exe e no mac (formato .img, transporte).
3. Ler/dump de firmware so se o protocolo de upgrade permitir; nunca flashar sem backup/recuperacao.

## VALIDADO no aparelho (2026-12-20, 17:16)
- Referencia: 4ndv/mirajazz + opendeck-akp153 listam RMV01 (0a00:1001) como protocolo v1, pacotes 512B. Serial fixo 355499441494 confere.
- Escrita: 512B crus no hidraw (sem prefixo de report id). Pausa de ~2ms entre pacotes (sem ela, teclas 9 e 14 ficaram pretas).
- Init: `CRT\0\0DIS` + `CRT\0\0LIG\0\0\0\0`. Brilho: `LIG\0\0<0-100>`. Limpar: `CLE\0\0\0<key+1|0xFF>`. Commit: `STP`. Sleep: `HAN`. Keepalive: `CONNECT`.
- Imagem: `BAT\0\0<len_hi><len_lo><key+1>` + JPEG 85x85 (rot 90 horario + espelho H+V) em blocos de 512B, depois `STP`. FUNCIONA.
- Layout visual (indice da tecla): linha0: 12 9 6 3 0 | linha1: 13 10 7 4 1 | linha2: 14 11 8 5 2 (col-major, direita->esquerda).
- Entrada: pacote 512B iniciando por `ACK`; byte[9]=codigo da tecla (1-based), byte[10] sempre 0 (so evento de press, sem release).
- IMPORTANTE: enviar `STP` apos CADA imagem (BAT). Com 15 imagens + 1 STP no fim, as teclas 9 e 14 ficavam pretas (buffer). Validado: com STP por tecla, as 15 funcionam.
- Enumeracao USB intermitente: kernel loga `error -71` (cabo/porta). Resolveu trocando de porta/cabo.
