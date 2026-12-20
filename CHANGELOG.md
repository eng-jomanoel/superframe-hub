# Changelog

Todas as mudanças notáveis deste projeto são documentadas neste arquivo.

O formato segue o [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e este projeto adota [Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [1.1.0] - 2026-12-20

### Adicionado
- Novo ícone customizado (**S-Prism/Bolt**) multi-resolução (`assets/app.ico`), embutido nos executáveis (`superframe-hub.exe` e `SuperFrame-Hub-Setup`) via `build.rs` + `assets/app.rc` e sincronizado com o ícone da janela e da bandeja (`src/tray.rs`).
- Barra de título customizada (*frameless*) no aplicativo e no instalador, com cantos arredondados nativos no Windows 11, arrastar e duplo clique para maximizar/restaurar, redimensionamento pelas 8 bordas, pílula de bateria do mouse ao vivo e badge dinâmico de versão.
- Pipeline de CI e publicação automática no GitHub Actions (`.github/workflows/ci.yml`) em `windows-latest`: validação `node --check`, testes unitários do aplicativo e do instalador, build do instalador, geração de `SHA256SUMS.txt`, verificação de correspondência entre tag `v*` e `Cargo.toml`, e criação automática de GitHub Release.

### Melhorado
- Polimento visual nos temas Escuro e Claro (indicador ativo na barra lateral, brilho ambiente sutil e consistência tipográfica).
- Fonte única de versão: `Cargo.toml` alimenta automaticamente o aplicativo, o instalador (`DisplayVersion` no Registro e interface), o script `build-installer.ps1` e o workflow de CI.
- Documentação em PT-BR atualizada com notas sobre o comportamento do Perfil 2, aviso do Windows SmartScreen e verificação de integridade via `SHA256SUMS.txt`.

### Corrigido / Segurança e Robustez
- Envio garantido do pacote `FA 46 01` (`End`) em caso de falha intermediária na transação HID do mouse (`hid_protocol.rs`), evitando deixar o mouse com transação aberta.
- Correção da condição de corrida entre `CancelIo` e `GetOverlappedResult` em `read_report_timeout`, evitando descarte de pacotes que completam no limite do timeout.
- Tratamento amigável de falhas ao criar a janela WebView2 (`MessageBoxW` mantendo o monitor da bandeja ativo) e gravação de `panic.log` na pasta de configuração.
- Salvamento atômico do `config.json` (`.tmp` + `File::sync_all()` + `MoveFileExW` com `MOVEFILE_WRITE_THROUGH`), backup automático em `config.json.bak` quando corrompido e aviso visível no painel de logs.
- Proteção `with_navigation_handler` no WebView2, validação estrita de cores hexadecimais (`safeHexColor`), fallback para `0` em `side_mode`/`side_color` fora da faixa e fallback conservador de `sensor_rev = 0x08` (teto de 20.000 DPI) antes da primeira telemetria.
- Bloqueio / modo somente leitura do seletor de taxa de polling no **Perfil 2** tanto na interface quanto no menu da bandeja (refletindo a limitação do protocolo oficial do Flick Pro).
- `is_autostart_enabled()` agora confirma se a entrada do Registro aponta para o executável atual, e guards `#[cfg(windows)]` foram adicionados onde necessário.

## [1.0.0] - 2026-12-19

### Adicionado
- Lançamento inicial do **SuperFrame Hub** (rebrand unificado para mouse e teclado).
- Controle completo do mouse **SuperFrame Flick Pro** (`VID 248A` · `PID FA02` / `FB01`): bateria na bandeja do sistema, 5 perfis com importação do software oficial, 8 estágios de DPI (PAW3395 até 26.000 DPI), taxa de polling, remapeamento de botões, LOD, debounce, modo do sensor, Motion Wake, Angle Snapping e flags avançadas.
- Controle completo do teclado **SuperFrame Ribbon RGB** (`VID 5566` · `PID 0008` · `MI_02`): 20 efeitos de iluminação principal, cor personalizada/presets, brilho/velocidade/direção, Side RGB completo (4 modos, 8 cores estáticas e brilho independente), modo da rodinha de volume, travas de jogo e restauração automática ao iniciar/reconectar.
- Temas **Escuro**, **Claro** e **Sistema**, sincronizados com a barra de título do Windows via DWM.
- Migração automática de configuração de `%APPDATA%\SuperFrameFlickPro` para `%APPDATA%\SuperFrameHub`.
- Instalador e desinstalador nativo do Windows sem necessidade de privilégios de administrador.
