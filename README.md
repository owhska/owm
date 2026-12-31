# owm

Window manager / compositor Wayland minimalista e rápido feito em **Rust + Smithay**.

---

## Dependências de Sistema

### Arch Linux
```bash
sudo pacman -S wayland libinput seatd systemd-libs mesa libdrm libxkbcommon
```

### Fedora
```bash
sudo dnf install wayland-devel libinput-devel libseat-devel systemd-devel mesa-libgbm-devel libdrm-devel libxkbcommon-devel
```

### Debian / Ubuntu
```bash
sudo apt install libwayland-dev libinput-dev libseat-dev libudev-dev libgbm-dev libdrm-dev libxkbcommon-dev
```

---

## Como Usar o Projeto

### 1. Testando dentro de outra sessão (modo janela / `winit`)
Ideal para desenvolver e testar rapidamente sem sair do seu ambiente atual:

1. Rode `make dev` (ou `make dev-startup` para subir também `waybar`, `mako`, `swaybg`, etc.).
2. O terminal vai imprimir o socket criado, por exemplo:
   `Wayland socket listening (WAYLAND_DISPLAY=wayland-2)`
3. Você pode abrir apps de duas formas:
   - **Pelos atalhos dentro da janela do `owm`** (`Super + Return`, `Super + d`, etc.).
   - **Por outro terminal**, apontando para o socket impresso:
     ```bash
     WAYLAND_DISPLAY=wayland-2 foot
     ```
4. **Dica se você já usa Sway/Hyprland com `Mod4` (`Super`):** o WM hospedeiro pode interceptar a tecla `Super` antes da janela do `owm`. No Sway, adicione um modo *passthrough* temporário para testar as binds sem conflito:
   ```sway
   mode "passthrough" {
       bindsym $mod+F12 mode "default"
   }
   bindsym $mod+F12 mode "passthrough"
   ```
   Aperte `Super + F12` com a janela do `owm` focada para enviar todas as teclas direto para o `owm`, e `Super + F12` de novo para voltar ao Sway.

### 2. Usando como seu Window Manager principal (substituindo GNOME / Sway)
1. Instale no sistema:
   ```bash
   sudo make install
   ```
2. Faça **logout** da sua sessão atual.
3. Na tela de login (GDM, SDDM, LightDM), clique no seu usuário, abra o **ícone de engrenagem** no canto inferior direito e escolha **`owm`**.
4. Ou entre em um TTY (`Ctrl+Alt+F3`), faça login e execute `owm --tty`.

---

## Comandos do Makefile

O [Makefile](file:///home/ow/projects/owm/Makefile) automatiza compilação, testes, verificação e instalação:

| Comando | O que faz |
| --- | --- |
| `make` / `make build` | Compila o binário otimizado (`--release`) apenas com o backend `tty` (produção). |
| `make build-all` | Compila `--release` com os dois backends (`tty` e `winit`). |
| `make build-xwayland` | Compila `--release` com `tty` + suporte a apps X11 (`xwayland`). |
| `make dev` | Compila e executa em janela (`winit`) sem rodar `STARTUP_COMMANDS`. |
| `make dev-startup` | Compila e executa em janela (`winit`) rodando `STARTUP_COMMANDS`. |
| `make check` | Verifica compilação (`cargo check --offline`) nas 3 combinações (`default`, `winit` e `tty`). |
| `sudo make install` | Compila `build` e instala o binário em `/usr/local/bin/owm` e a sessão em `/usr/share/wayland-sessions/owm.desktop`. |
| `sudo make uninstall` | Remove o binário e o arquivo `.desktop` instalados pelo `make install`. |
| `make clean` | Remove os artefatos de compilação (`cargo clean`). |

### Variáveis opcionais do `Makefile`
Você pode sobrescrever os diretórios padrão na linha de comando:
- `PREFIX` (padrão: `/usr/local`)
- `BINDIR` (padrão: `$(PREFIX)/bin`)
- `SESSION_DIR` (padrão: `/usr/share/wayland-sessions`)
- `DESTDIR` (útil para empacotamento em staging)

Exemplo instalando em `~/.local`:
```bash
make install PREFIX=$HOME/.local SESSION_DIR=$HOME/.local/share/wayland-sessions
```

---

## Como Definir Aplicativos Padrão e Startup

Para manter o `owm` o mais leve possível (sem parsers de config em runtime), toda a configuração fica em [src/config.rs](file:///home/ow/projects/owm/src/config.rs). Após editar, recompile com `make build` (ou `sudo make install`).

### Aplicativos padrão
No topo de [src/config.rs](file:///home/ow/projects/owm/src/config.rs), altere as constantes:

```rust
pub const APP_TERMINAL: &str = "foot";
pub const APP_ALT_TERMINAL: &str = "kitty";
pub const APP_BROWSER: &str = "helium-browser";
pub const APP_MENU: &str = "rofi -show drun";
pub const APP_SEARCH: &str = "~/.config/rofi/search.sh";
pub const APP_POWERMENU: &str = "~/.local/bin/powermenu.sh";
pub const APP_CLIPMENU: &str = "cliphist list | rofi -dmenu -config ~/.config/rofi/clip.rasi | cliphist decode | wl-copy";
pub const APP_SCREENSHOT: &str = "grim -g \"$(slurp)\" - | tee ~/Pictures/Screenshots/$(date +'%Y-%m-%d-%H%M%S_grim.png') | wl-copy";
```

### Serviços de inicialização (`STARTUP_COMMANDS`)
Ainda em [src/config.rs](file:///home/ow/projects/owm/src/config.rs), adicione ou remova comandos da lista `STARTUP_COMMANDS`:

```rust
pub const STARTUP_COMMANDS: &[&str] = &[
    "gsettings set org.gnome.desktop.interface gtk-theme 'Adwaita-dark'",
    "swaybg -i /home/ow/Pictures/wall-flower.png -m fill",
    "mako",
    // adicione outros daemons aqui
];
```

---

## Como Definir e Personalizar Binds

As binds ficam na tabela `DEFAULT_BINDS` em [src/config.rs](file:///home/ow/projects/owm/src/config.rs). Cada entrada usa um dos helpers:

- `bind(mods, keysym, action)` — dispara ao pressionar a tecla.
- `bind_no_repeat(mods, keysym, action)` — dispara apenas no primeiro pressionamento (ignora repetição ao segurar).
- `bind_release(mods, keysym, action)` — dispara ao soltar a tecla.
- `bind_locked(mods, keysym, action)` — funciona mesmo com a tela bloqueada.
- `bind_resize(mods, keysym, action)` — ativa apenas dentro do modo `"resize"` (`Super+r`).

### Modificadores disponíveis (`Mods`)
- `Mods::NONE`
- `Mods::SUPER` (`Mod4` / tecla Windows)
- `Mods::SUPER_SHIFT` (`Mod4 + Shift`)
- `Mods::ALT` (`Mod1`)

*(Você também pode combinar qualquer conjunto manualmente com `Mods { super_key: true, alt: false, shift: false, ctrl: true }`.)*

### Exemplos
```rust
// Abrir um app específico com Super + e
bind(Mods::SUPER, keysyms::KEY_e, Action::Spawn("thunar")),

// Segurar Super+p para abrir a waybar e soltar para fechar
bind_no_repeat(Mods::SUPER, keysyms::KEY_p, Action::Spawn("waybar")),
bind_release(Mods::SUPER, keysyms::KEY_p, Action::Spawn("sleep 0.3 && pkill waybar")),
```

---

## Binds Padrão

### Aplicativos & Sistema
| Atalho | Ação |
| --- | --- |
| `Super + Return` | Abrir terminal padrão (`APP_TERMINAL` / `foot`) |
| `Super + z` | Abrir terminal alternativo (`APP_ALT_TERMINAL` / `kitty`) |
| `Super + b` | Abrir navegador (`APP_BROWSER` / `helium-browser`) |
| `Super + d` | Abrir launcher (`APP_MENU` / `rofi -show drun`) |
| `Super + Espaço` | Abrir busca (`APP_SEARCH`) |
| `Super + v` | Histórico de clipboard (`APP_CLIPMENU`) |
| `Alt + F4` | Powermenu (`APP_POWERMENU`) |
| `Super + Shift + q` | Fechar janela focada |
| `Super + Shift + g` | Alternar layout do teclado (`br,us` / `thinkpad`) |
| `Super + o` | Reiniciar `waybar` |
| `Super + p` (segurar / soltar) | Mostrar `waybar` enquanto segura / fechar ao soltar |
| `Super + Shift + n` | Espelhar tela (`wl-mirror`) |
| `Super + Shift + z` | Suspender (`systemctl suspend`) |
| `Super + Shift + e` | Sair do `owm` |

### Navegação, Janelas & Workspaces
| Atalho | Ação |
| --- | --- |
| `Super + h/j/k/l` ou `Setas` | Mover foco entre janelas |
| `Super + Shift + h/j/k/l` ou `Setas` | Mover janela no layout |
| `Super + 1..0` | Ir para workspace `1..10` |
| `Super + Shift + 1..0` | Mover janela focada para workspace `1..10` |
| `Super + Tab` / `Super + Shift + Tab` | Próxima / anterior workspace |
| `Super + f` | Alternar fullscreen |
| `Super + Shift + Espaço` | Alternar floating / tiling |
| `Super + Shift + d` | Habilitar / desabilitar cabeçalho das janelas (CSD ↔ sem borda/título) |
| `Super + Shift + m` | Restaurar última janela minimizada |
| `Super + Clique Esquerdo` | Arrastar janela |
| `Super + Clique Direito` | Redimensionar janela |

### Layouts & Modo Resize
| Atalho | Ação |
| --- | --- |
| `Super + c` | Layout vertical (`SplitV`) |
| `Super + s` | Layout `Stacking` |
| `Super + w` | Layout `Tabbed` |
| `Super + e` | Alternar split (`Master-Stack` / `SplitV`) |
| `Super + r` | Entrar no modo `resize` (`h/j/k/l` ou setas redimensionam; `Return`/`Esc` saem) |

### Mídia, Brilho & Screenshot
| Atalho | Ação |
| --- | --- |
| `XF86AudioMute` / `Lower` / `Raise` | Mute / volume `-5%` / `+5%` |
| `XF86AudioMicMute` | Mute do microfone |
| `XF86MonBrightnessDown` / `Up` | Brilho `-5%` / `+5%` |
| `Print` | Screenshot de área (`grim` + `slurp` + `wl-copy`) |
