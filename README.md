# SuperFrame Hub

Aplicativo nativo, leve e open-source para Windows (feito em **Rust + WebView2**) desenvolvido para substituir o software oficial do mouse **SuperFrame Flick Pro** e adicionar controle completo ao teclado **SuperFrame Ribbon RGB** — tudo em um único hub moderno, com monitoramento de bateria direto na bandeja do sistema e restauração automática das configurações do teclado ao iniciar o Windows.

Os protocolos USB HID foram mapeados via engenharia reversa para oferecer controle rápido, confiável e com consumo mínimo de memória.

> **Nota sobre o idioma:** a documentação e o repositório estão em **Português (PT-BR)**. A interface do aplicativo ainda está em inglês, com tradução para PT-BR planejada para uma versão futura.

---

## Recursos

### Mouse — SuperFrame Flick Pro (`VID 248A` · Wireless `PID FA02` / Com fio `PID FB01`)
- **Monitor de bateria em tempo real na bandeja do sistema**
  - Ícone dinâmico com duas opções de estilo: **número percentual** ou **barra de bateria**.
  - Exibição de tensão em `mV`, curva oficial vs. suave, indicador de carregamento e detecção de modo repouso.
- **5 perfis configuráveis** com importação automática dos perfis do software oficial instalado.
- **8 estágios de DPI** (sensor **PAW3395** até **26.000 DPI**), com eixos X/Y independentes ou vinculados e cores por estágio.
- **Taxa de polling** ajustável: `125`, `250`, `500` e `1000 Hz` *(no **Perfil 2**, a taxa de polling é somente leitura por uma limitação do protocolo do firmware oficial do Flick Pro — use os Perfis 1, 3, 4 ou 5 para personalizar o polling)*.
- **Remapeamento completo de botões:** cliques do mouse, scroll (com preservação de velocidade e `ScrollRev`), teclas e atalhos de teclado, controles de mídia e **Fire Key**.
- **Ajustes avançados de performance:**
  - Lift-Off Distance (**LOD**): `1 mm` ou `2 mm`.
  - **Debounce time** (Key Response): `0` a `32 ms`.
  - Modo do sensor: `Eco`, `Standard` e `Competitive`.
  - **Motion Wake**, **Angle Snapping** e flags avançadas opcionais (**Motion Sync** e **Ripple Control**).

### Teclado — SuperFrame Ribbon RGB (`VID 5566` · `PID 0008` · `MI_02`)
- **Iluminação principal (20 efeitos de hardware):** `Static`, `Breathe`, `Spectrum`, `Gradient`, `Wave`, `Ripple`, `Rain`, `Firework` e mais.
- **Cor personalizada:** seletor livre, campo hexadecimal, atalhos de cores primárias puras (ideais para LEDs RGB) e modo **Rainbow / Colorful**.
- **Brilho (0–100%)**, **velocidade (0–4)** e **direção do efeito**.
- **Controle completo do LED lateral (Side RGB):**
  - 4 modos: `Rainbow`, `Color Cycle`, `Breathing` e `Static`.
  - 8 presets de cor estática (`Red / Salmon`, `Orange`, `Yellow`, `Green`, `Cyan`, `Blue`, `Purple`, `White`).
  - Brilho independente (`0–100%`).
- **Modo da rodinha de volume:** configure o teclado para iniciar sempre em **Controle de Volume** em vez do brilho lateral (o LED indicador do knob acompanha a mudança).
- **Travas de Modo Jogo:** desative `Win`, `Alt + Tab` e `Alt + F4`.
- **Restauração automática ao iniciar o Windows ou reconectar:** reaplica automaticamente seu RGB principal, LED lateral e modo da rodinha mesmo depois de reiniciar o PC.

### Geral
- **Tema Escuro, Claro e Sistema** com ícone customizado, barra de título *frameless* e sincronização automática com o Windows via DWM.
- **Consumo mínimo em segundo plano:** a interface WebView2 é destruída ao fechar para a bandeja do sistema, mantendo apenas o ícone e o monitoramento leves em memória.
- **Instalador nativo para Windows** (`SuperFrame-Hub-Setup-<versão>.exe`):
  - Não exige permissão de administrador (instala em `%LOCALAPPDATA%\Programs\SuperFrame Hub`).
  - Cria atalhos no Menu Iniciar e na Área de Trabalho.
  - Registra entrada em **Aplicativos Instalados** no Windows com desinstalador próprio (`Uninstall.exe`).
  - Migra automaticamente as configurações de `%APPDATA%\SuperFrameFlickPro\config.json` para `%APPDATA%\SuperFrameHub\config.json`.

---

## Instalação

1. Baixe o instalador **`SuperFrame-Hub-Setup-<versão>.exe`** mais recente na aba **[Releases](../../releases)**.
2. Execute o instalador e escolha suas preferências (atalhos, iniciar com o Windows e abrir após instalar).
3. Pronto! O **SuperFrame Hub** ficará disponível no Menu Iniciar, na Área de Trabalho e na bandeja do sistema.

> **Aviso do Windows SmartScreen e verificação de integridade:** por ser um executável open-source sem certificado pago de assinatura de código, o Windows SmartScreen pode exibir um alerta na primeira execução. Se isso ocorrer, clique em **Mais informações → Executar assim mesmo**. Você também pode conferir a integridade do download comparando o hash SHA-256 com o arquivo **`SHA256SUMS.txt`** anexado em cada [Release no GitHub](../../releases).

### Flags de linha de comando

**Instalador (`SuperFrame-Hub-Setup-<versão>.exe` / `Uninstall.exe`):**
- `--silent` (ou `/S` / `/quiet`): instala silenciosamente com as opções padrão.
- `--uninstall`: abre o desinstalador (pode ser combinado com `--silent`).
- `--purge`: ao desinstalar, também remove os perfis e configurações salvas em `%APPDATA%\SuperFrameHub`.

**Aplicativo (`superframe-hub.exe`):**
- `--minimized`: inicia minimizado na bandeja do sistema (usado pela inicialização automática).
- `--probe`: executa leitura rápida de diagnóstico do mouse (somente leitura, não altera configurações).
- `--probe-kb`: executa leitura rápida de diagnóstico do teclado (somente leitura, não altera configurações).

---

## Compilando a partir do código-fonte

### Pré-requisitos
- Windows 10 ou Windows 11
- Microsoft Edge WebView2 Runtime (já incluído no Windows 11 e na maioria dos Windows 10)
- [Rust](https://rustup.rs/) (toolchain MSVC x64)

### Testes e build do instalador

```powershell
# Executar testes unitários do aplicativo
cargo test --bin superframe-hub

# Compilar o app + instalador standalone em dist\SuperFrame-Hub-Setup-<versão>.exe
powershell -ExecutionPolicy Bypass -File .\build-installer.ps1
```

Após compilar o `superframe-hub` em modo release, você também pode rodar os testes do instalador:

```powershell
cargo test --features installer-bundle --bin SuperFrame-Hub-Setup
```

---

## Estrutura do projeto

```text
assets/
  app.ico               # Ícone multi-resolução do app e do instalador
  app.rc                # Recurso Windows para embutir o ícone via rc.exe
src/
  main.rs               # Loop principal, janela WebView2, bandeja e workers de HID
  hid_protocol.rs       # Protocolo USB HID do mouse SuperFrame Flick Pro (PAW3395)
  keyboard_protocol.rs  # Protocolo USB HID do teclado SuperFrame Ribbon RGB (ZXW)
  config.rs             # Persistência JSON, importação de perfis, migração e autostart
  tray.rs               # Renderização dinâmica dos ícones da bandeja (SF / bateria)
  installer.rs          # Instalador e desinstalador nativo do Windows
ui/
  index.html            # Interface principal (Overview, Mouse, Keyboard, Settings)
  styles.css            # Estilos e temas Dark / Light com variáveis CSS
  app.js                # Lógica de interface e comunicação IPC com o backend Rust
  installer.html        # Interface do assistente de instalação / desinstalação
.github/workflows/
  ci.yml                # Testes, build do instalador e release automático em tags v*
build.rs                # Incorporação do ícone nos executáveis em tempo de build
build-installer.ps1     # Script para compilar e empacotar dist\SuperFrame-Hub-Setup-<versão>.exe
CHANGELOG.md            # Histórico de versões em PT-BR
```

---

## Histórico de versões

Consulte o [CHANGELOG.md](CHANGELOG.md) para ver todas as mudanças por versão (atual: **v1.1.0**).

## Aviso Legal

Este é um projeto independente da comunidade, desenvolvido para fins de compatibilidade e conveniência. **Não possui afiliação, patrocínio ou endosso oficial** da SuperFrame, TerabyteShop ou dos fabricantes dos controladores.

## Licença

Distribuído sob a licença **MIT**. Consulte o arquivo [LICENSE](LICENSE) para mais detalhes.
