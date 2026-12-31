# owm — Árvore de Tarefas & Progresso

Documentação viva do desenvolvimento do **owm** (Wayland compositor em Rust + Smithay).

---

## 1. Fundação do Projeto
- [x] Inicializar `Cargo.toml` enxuto com `smithay 0.7` (`default-features = false`) e features separadas (`winit`, `tty`, `xwayland`)
- [x] Criar `OwmState` base com `Space<Window>`, `CompositorState`, `XdgShellState`, `ShmState`, `SeatState`, `DataDeviceState` e `OutputHandler`
- [x] Criar backend `winit` (desenvolvimento aninhado com `OutputDamageTracker` e `render_output`)
- [x] Criar esqueleto do backend `tty` (`LibSeatSession`, `LibinputInputBackend`, `UdevBackend`, `EventLoop`)
- [x] Documentar dependências por distro e comandos de build no `README.md`

## 2. Configuração & Keybindings (Padrão Sway)
- [x] Criar `src/config.rs` com layout de teclado (`br,us`, `thinkpad`), gaps (`inner 10`, `outer 0`), bordas (`2px`) e cores
- [x] Mapear todas as binds do Sway em tabela tipada (`Bind { mode, mods, key, trigger, locked, action }`)
  - [x] Apps & scripts (`$mod+Return`, `$mod+b`, `$mod+z`, `$mod+d`, `$mod+space`, `Mod1+F4`, `$mod+Shift+z`, `$mod+o`, `$mod+Shift+n`)
  - [x] `--no-repeat` / `--release` (`$mod+p` para `waybar`)
  - [x] Mídia / brilho / print / clipboard (`XF86*`, `Print`, `$mod+v`)
  - [x] Navegação, workspaces `1..10`, `next`/`prev`, modo `resize`, troca de layout XKB (`$mod+Shift+g`)
- [x] Conectar engine de binds no `OwmState` (`Spawn` com `WAYLAND_DISPLAY`, `KillFocused`, `SwitchKeyboardLayout`, `EnterMode`, `Quit`, `--no-repeat`, `--release`)

## 3. Gerenciamento de Janelas, Workspaces & Layout
- [x] Implementar 10 workspaces por output (`1..10`, `next`, `prev`, `move container to workspace`)
- [x] Implementar layout tiling (gaps `inner 10`, `outer 0`, master-stack, `splitv`, `tabbed`, `stacking`)
- [x] Implementar foco direcional (`h/j/k/l` e setas) e movimentação de janelas (`Shift + h/j/k/l`)
- [x] Implementar `fullscreen`, `floating toggle`, `mode "resize"` (`Super+r`), `maximize`, `minimize`, `RestoreMinimized` (`Super+Shift+m`) e `floating_modifier` (arrastar/redimensionar com mouse)
- [x] Renderização de bordas `2px` (`#444444` focado / `#222222` inativo)

## 4. Protocolos Wayland Essenciais (Desktop Real)
- [x] `wlr-layer-shell` (para `waybar`, `rofi`, `mako`, `swaybg`/wallpaper)
- [x] `xdg-decoration`, `viewporter` e `fractional-scale`
- [x] `wlr-data-control` (para `wl-copy`, `wl-paste`, `cliphist`)
- [x] `pointer-constraints` e `relative-pointer` (jogos/apps 3D)
- [ ] `wlr-screencopy` + `xdg-output` (para `grim`, `slurp`, `wl-mirror`, screensharing)
- [ ] `ext-session-lock-v1` (bloqueio de tela + suporte às binds `--locked`)

## 5. Backend TTY / DRM / Hardware (Produção)
- [x] Processar eventos de `libinput` (teclado, mouse, touchpad com `dwt`, `tap`, `natural_scroll`, `middle_emulation`, `drag_lock`)
- [x] Tratamento de troca de VT (`PauseSession`/`ActivateSession` do `LibSeatSession`)
- [x] Startup services (`STARTUP_COMMANDS` no `src/config.rs`)
- [ ] Conectar `DrmDevice` + `GbmAllocator` + `EglDisplay` + `GlesRenderer` + `VBlank`/page-flip por monitor em `src/backend/tty.rs`
- [ ] Troca de resolução/modo dinâmica (`$mod+minus` / `$mod+Shift+minus` no `eDP-1`)

## 6. Portabilidade & Empacotamento
- [x] Arquivo `.desktop` para Display Managers ([owm.desktop](file:///home/ow/projects/owm/owm.desktop))
- [x] `Makefile` completo (`build`, `dev`, `check`, `install`, `uninstall`)
- [ ] (Opcional) `flake.nix` para builds 100% reproduzíveis
- [ ] (Opcional) Integração XWayland atrás da feature `xwayland`
