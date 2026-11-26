# DeskGrid

Organizador de ícones da Área de Trabalho do Windows em grupos (estilo Stardock Fences), escrito 100% em **Rust**.

## Funcionalidades

- **Agrupamento automático inteligente:** lê os ícones da sua Área de Trabalho (usuário e pública) e organiza automaticamente em categorias (*Aplicativos & Jogos*, *Pastas*, *Documentos*, *Imagens & Mídia*, *Outros*).
- **Janelas translúcidas fixadas no Desktop:** cada grupo é uma janela independente com bordas arredondadas, sem barra de título padrão, fora do `Alt+Tab`, fixada atrás das janelas normais.
- **Arrastar e soltar entre grupos:** arraste qualquer ícone para outro grupo ou reordene dentro do mesmo grupo.
- **Mover, redimensionar e recolher:** arraste o cabeçalho para mover (com alinhamento à grade), redimensione pelas bordas/canto inferior direito ou dê duplo clique no título para recolher/expandir.
- **Personalização completa:** renomeie grupos inline, escolha entre 8 temas de cores, ajuste a opacidade e ordene de A–Z.
- **Ícones nativos reais do Windows:** extrai ícones em alta definição via `IShellItemImageFactory` e abre arquivos/atalhos nativamente.
- **Sincronização em tempo real:** monitora a pasta `Desktop` e atualiza os grupos automaticamente quando você cria, baixa ou apaga arquivos.
- **Controle pela bandeja do sistema (System Tray):** crie grupos, auto-organize, trave posições ou oculte/mostre os ícones nativos do Windows com um clique.
- **Persistência automática:** salva layout, cores, posições e grupos em `%APPDATA%\DeskGrid\layout.json`.

## Como compilar e executar

```powershell
# Compilar versão otimizada (sem janela de console)
cargo build --release

# Executar
.\target\release\deskgrid.exe
```

## Dicas de uso

- **Bandeja do sistema (System Tray):** clique no ícone colorido de grade (2x2) perto do relógio para criar novos grupos, ocultar os ícones nativos do Windows, auto-organizar ou sair.
- **Abrir um ícone:** duplo clique no ícone dentro do grupo (ou clique direito → *Abrir*).
- **Menu do grupo:** clique direito no cabeçalho/fundo do grupo ou clique no botão `•••`.
- **Recolher grupo:** clique na setinha (`▾`) ou dê duplo clique no cabeçalho.
