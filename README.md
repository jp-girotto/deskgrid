<div align="center">

<img src="assets/banner.jpg" alt="DeskGrid — Native Windows Desktop Organizer built in Rust" width="100%" />

# DeskGrid

**Organizador nativo de ícones da Área de Trabalho do Windows em grupos, subpastas aninhadas e estilização estilo CSS — escrito 100% em Rust.**

[![Rust](https://img.shields.io/badge/Rust-100%25_Native-DEA584?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Windows-10_%2F_11-0078D6?style=for-the-badge&logo=windows&logoColor=white)](#)
[![Binary Size](https://img.shields.io/badge/Bin%C3%A1rio-~1.3_MB-10B981?style=for-the-badge)](#)
[![Zero Electron](https://img.shields.io/badge/Zero_Electron_%2F_WebView-6366F1?style=for-the-badge)](#)
[![License: MIT](https://img.shields.io/badge/Licen%C3%A7a-MIT-F59E0B?style=for-the-badge)](LICENSE)

</div>

---

## Sobre o Projeto

O **DeskGrid** é um utilitário nativo para Windows (inspirado no *Stardock Fences*) criado do zero em **Rust puro**, sem Electron, sem WebView e sem dependências externas. Ele transforma uma Área de Trabalho bagunçada em **painéis translúcidos independentes**, fixados diretamente sobre o papel de parede — sempre atrás das janelas normais e fora do `Alt+Tab`.

O objetivo do projeto foi explorar **engenharia de sistemas no Windows com Rust**: integração direta com Win32 API, renderização 2D por software com transparência por pixel (`UpdateLayeredWindow`), animações a 60 FPS sob demanda (0% de CPU em repouso) e um motor próprio de estilização estilo **CSS com hot-reload ao vivo**.

---

## Principais Funcionalidades

| Recurso | Descrição |
| :--- | :--- |
| **Pastas Aninhadas (*In-Place*)** | Crie subpastas dentro de grupos — e subpastas dentro de outras subpastas. Elas **expandem e recolhem em acordeão dentro da pasta pai** sem trocar de tela, com *drag-and-drop* entre níveis e grupos. |
| **Animação "Antes e Depois" com Trava** | Grave visualmente a posição/tamanho exato da janela **Fechada (Antes)** e **Aberta (Depois)** em qualquer direção e **trave a animação** para abrir e fechar sempre nesse trajeto com 1 clique. |
| **Orientação nos 4 Lados + Modo Só Ícone** | Posicione o cabeçalho **em cima, embaixo, na esquerda ou na direita** e alterne entre *Ícone + Nome*, *Só ícone (sem nome)* ou *Só nome*. |
| **Personalização Estilo CSS ao Vivo** | Retire totalmente a cor de fundo (`0%` a `100%`), ajuste bordas, `border-radius`, cabeçalho no *hover* e tamanho dos ícones pelo menu ou editando `%APPDATA%\DeskGrid\style.css` com **recarregamento instantâneo**. |
| **Troca de Ícones Personalizada** | Substitua o ícone de qualquer atalho, subpasta, grupo ou ícone da bandeja usando `.png`, `.ico`, `.jpg`, `.bmp`, `.webp` ou `.exe` via **WIC (Windows Imaging Component)**. |
| **Modo "Mostrar Todos os Ícones"** | Ative auto-altura por grupo (sem barra de rolagem) ou alterne na bandeja para o modo unificado **Todos os ícones juntos** sem perder seus grupos salvos. |
| **Sincronização em Tempo Real** | Monitora `%USERPROFILE%\Desktop` e `Public\Desktop` via `notify`, atualizando e categorizando automaticamente novos arquivos e atalhos. |
| **Controle pela Bandeja (System Tray)** | Crie grupos, auto-organize por tipo, trave posições ou **oculte/mostre os ícones nativos do Windows** com um clique. |

---

## Destaques de Engenharia & Arquitetura

- **Executável único de ~1,3 MB:** compilado com LTO (`lto = true`, `codegen-units = 1`, `strip = true`), sem runtime externo.
- **Renderização 2D própria em Rust:** usa `tiny-skia` + `fontdue` (carregando `Segoe UI` nativa do Windows) renderizando em buffer BGRA pré-multiplicado enviado diretamente à Win32 via `UpdateLayeredWindow`.
- **Animações 60 FPS com 0% de CPU ociosa:** `WM_TIMER` de 16 ms com *easing* cúbico (`ease_out_cubic`) ativado apenas durante transições e encerrado automaticamente ao finalizar.
- **Extração de ícones HiDPI:** usa `IShellItemImageFactory` (COM) com fallback para `SHGetFileInfoW` e decodificação de imagens customizadas via `IWICImagingFactory`.
- **Zero injeção no `explorer.exe`:** utiliza APIs oficiais do Windows (`Progman` owner, `HWND_BOTTOM`, `SHELLDLL_DefView` `WM_COMMAND 0x7402`).

```mermaid
flowchart LR
    A["Desktop Watcher\n(notify)"] --> B["AppController\n(Win32 Message Loop)"]
    C["style.css Watcher\n(Hot-Reload)"] --> B
    B --> D["Layout & Nesting Model\n(layout.json)"]
    B --> E["CSS Style Resolver\n(src/css.rs)"]
    D --> F["2D Glass Renderer\n(tiny-skia + fontdue)"]
    E --> F
    G["Icon Extractor\n(IShellItemImageFactory + WIC)"] --> F
    F --> H["Win32 Layered Windows\n(UpdateLayeredWindow 32-bit BGRA)"]
```

---

## Exemplo de Estilização (`style.css`)

Abra pelo menu de qualquer grupo ou da bandeja em **Editar CSS personalizado (`style.css`)...** e salve para ver o resultado ao vivo:

```css
/* Aplica em todos os grupos */
.group {
  background: rgba(16, 20, 30, 0.72);
  border-color: rgba(255, 255, 255, 0.16);
  border-width: 1px;
  border-radius: 14px;
  icon-size: 40px;
  header-mode: always; /* always | hover | transparent */
}

/* Exemplo: grupo totalmente transparente (só ícones) */
.group[title="Aplicativos & Jogos"] {
  background: transparent;
  header-background: transparent;
  border-width: 0px;
  header-mode: hover;
}
```

---

## Como Compilar e Executar

### Pré-requisitos
- **Windows 10 ou 11** (`x86_64-pc-windows-msvc`)
- **[Rust / Cargo](https://rustup.rs/)** (1.80+)

### Build & Run
```powershell
git clone https://github.com/SEU_USUARIO/deskgrid.git
cd deskgrid

# Executar testes unitários
cargo test

# Compilar versão otimizada (sem janela de console)
cargo build --release

# Executar
.\target\release\deskgrid.exe
```

---

## Guia Rápido de Uso

| Ação | Como fazer |
| :--- | :--- |
| **Menu global / sair / ocultar ícones nativos** | Clique no ícone colorido `2×2` na **bandeja do sistema** (perto do relógio) |
| **Personalizar grupo (cor, opacidade, CSS, lado, animação)** | Clique direito no grupo ou no botão `•••` |
| **Criar subpasta aninhada** | Clique direito no grupo → `+ Nova Subpasta aqui` (ou dentro de outra subpasta) |
| **Expandir / recolher subpasta** | 1 clique na barra da subpasta (expande *in-place* dentro da pasta pai) |
| **Mover ícone para subpasta ou outro grupo** | Arraste e solte direto sobre a subpasta (fechada ou aberta) ou sobre outro grupo |
| **Gravar animação Antes ↔ Depois** | Clique direito no grupo → `Animação` → `★ Gravar Antes → Depois (assistente)` |
| **Trocar ícone de qualquer app/pasta** | Clique direito no item → `Trocar ícone...` |

---

## Estrutura do Projeto

```text
deskgrid/
├── assets/
│   └── banner.jpg        # Banner principal do projeto
├── src/
│   ├── main.rs           # Entrada Win32, Per-Monitor V2 DPI, COM e single-instance mutex
│   ├── model.rs          # Grupos, VirtualFolder recursiva, orientações e persistência JSON
│   ├── css.rs            # Parser CSS próprio e resolvedor de estilos por grupo
│   ├── desktop.rs        # Scanner do Desktop, watchers em tempo real e File Picker nativo
│   ├── icons.rs          # Extração HiDPI (Shell + WIC) e cache RGBA em memória
│   ├── renderer.rs       # Motor 2D (tiny-skia + fontdue), layout acordeão e hit-testing
│   └── ui.rs             # Janelas Win32, animações 60 FPS, drag-and-drop e System Tray
├── Cargo.toml
└── LICENSE
```

---

## Autor & Licença

Desenvolvido por **João Girotto** — distribuído sob a licença [MIT](LICENSE).
