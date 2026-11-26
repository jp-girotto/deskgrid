# DeskGrid v0.2.0

Organizador de ícones da Área de Trabalho do Windows em grupos (estilo Stardock Fences), escrito 100% em **Rust**.

## Funcionalidades

- **Animações suaves ao abrir e fechar (60 FPS):** escolha a direção para cada grupo ou globalmente (**Para cima ↑**, **Para baixo ↓**, **Esquerda ←**, **Direita →** ou **Centro / Zoom ⤢**) e ajuste a velocidade (*Instantânea*, *Rápida*, *Suave* ou *Lenta*).
- **Modo "Mostrar todos os ícones":**
  - **Por grupo:** opção *Mostrar todos os ícones (auto-altura)* no menu do grupo para expandir automaticamente sem barra de rolagem.
  - **Global (Bandeja):** *Modo: Mostrar todos os ícones juntos* exibe todos os ícones da Área de Trabalho num único painel (sem perder seus grupos salvos ao desativar), além de *Expandir todos os grupos*.
- **Personalização estilo CSS (com hot-reload ao vivo):**
  - Tire completamente a cor de fundo (**Sem cor / Transparente** ou **Opacidade 0%**) e ajuste transparência de `0%` a `100%`, bordas, arredondamento (`border-radius`), modo do cabeçalho (*Sempre visível*, *Mostrar ao passar o mouse*, *Sem fundo*) e tamanho dos ícones.
  - Edite `%APPDATA%\DeskGrid\style.css` com seletores `.group`, `#group-<id>` e `.group[title="Nome"]` — ao salvar o arquivo, o DeskGrid aplica as mudanças instantaneamente!
- **Troca de ícones personalizada:**
  - Troque o ícone de qualquer atalho/arquivo (clique direito no ícone → *Trocar ícone...*), o ícone do cabeçalho de cada grupo ou o ícone da bandeja do sistema usando `.ico`, `.png`, `.jpg`, `.bmp`, `.webp` ou `.exe`.
- **Agrupamento automático + arrastar e soltar entre grupos**, sincronização em tempo real com a pasta Desktop e persistência em `%APPDATA%\DeskGrid\layout.json`.

## Como compilar e executar

```powershell
cargo build --release
.\target\release\deskgrid.exe
```

## Versões salvas no Git

- `v0.1.0` — versão inicial (tag Git `v0.1.0` + backup `deskgrid-v0.1.0.exe`).
- `v0.2.0` — animações direcionais, modo todos os ícones, CSS ao vivo e troca de ícones.
