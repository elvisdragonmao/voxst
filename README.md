# Voxst

**English** · [繁體中文](README.zh-TW.md) · [Final project report (Chinese)](REPORT.md)

Voxst is a multiplayer voxel sandbox that runs in a terminal. Fly through Lua-generated landscapes, place and remove blocks, and chat while building with other players. The Rust client renders the world as colored text.

## Quick start

Use an interactive terminal, stable [Rust and Cargo](https://rustup.rs/), Git, and a C compiler. On macOS, run `xcode-select --install` if you need the command-line tools. Cargo builds the bundled Lua 5.4 runtime.

```sh
git clone https://github.com/elvisdragonmao/voxst.git
cd voxst
cargo run --release
```

After the first build, start the game directly.

```sh
./target/release/voxst
```

The executable includes the local server, textures, and five terrain templates. You can copy it to another computer with a compatible OS and CPU architecture. Run it from a writable directory. **Saves and preferences live under `world/saves/` in the current working directory.** Start from the same directory to keep using the same saves.

## Main menu

Use ↑ and ↓ to select, Enter to confirm, and Esc to go back. The game and menus resize with the terminal.

| Menu | Action |
| --- | --- |
| Local worlds | Choose **+ New world** at the top of the list or open a save. |
| Listen | Toggle with Enter or ← / → before opening a local world. Off by default. |
| Multiplayer | Enter an IPv4 address such as `192.168.1.20` or `192.168.1.20:46000`. The last five servers you joined are listed. Use ↑ and ↓ to pick one, or type to replace it. |
| Player | Type a new name, use ← and → to choose a color, then press Enter to save. Tab moves to the color field, where H and L also work. |
| Quit | Exit Voxst. |

The title screen and its menus render the sky islands in ASCII. Recent servers are stored in `world/saves/.servers`. The HUD shows position (x,y,z), yaw, pitch, and the measured client frame rate. Press **?** or **F1** for help over the current world. Esc closes help before it leaves the world.

Menus also accept H / J / K / L as arrow keys, except while you type a name or a chat message.

Players are 0.6 blocks wide and 1.8 tall, so they fit through a one-block doorway. Walking into the edge of an opening within half a block guides you into it. The Player menu previews the avatar and name in the selected color. Duplicate names receive a temporary suffix in that room, such as `EM 2` or `EM 3`. Auto picks an unused color or the least-used of eight colors when all are taken. Manual selections can overlap. The game remembers your name and color in `world/saves/.profile`. Use the current server for live profile updates.

## Controls

| Key | Action |
| --- | --- |
| W / A / S / D | Move forward, left, backward, or right |
| Space | Fly up |
| Shift / `'` | Fly down. See [Terminal compatibility](#terminal-compatibility) for Shift support. |
| H / J / K / L | Look left, down, up, or right |
| 1–4 | Select dirt, grass, log, or planks |
| - / = | Previous or next block |
| C / X | Place against the targeted face or remove the targeted block |
| T | Open chat and history. Enter sends and Esc cancels. |
| ↑ / ↓ or Page Up / Page Down | Scroll chat by one or six lines |
| P | Edit your name and color |
| ? / F1 | Show controls |
| Esc | Leave the current world and return to the main menu |
| Q | Quit the game |

Chat messages fade between six and eight seconds. Press T to review the last 200 messages and join/leave notices from this connection. The input accepts up to 256 characters, including Chinese text and pasted text. Leaving the session clears history.

## Build and run

```sh
cargo build --release --locked --bins
./target/release/voxst --help
./target/release/server --help
cargo test --release --locked
```

Cargo builds the game (`voxst`), standalone server (`server`), and texture converter (`texture`) in `target/release/`. Passing game arguments skips the menu. A direct connection to localhost starts a local server if none is listening. The optional `build.sh` and `run.sh` wrappers still work.

## Multiplayer

To host from the game, set **Listen** to **ON**, open a local world, and press **?**. Share the **Join** address. It uses port 46000, or an assigned port when 46000 is taken. Guests enter that address under **Multiplayer**. Listen ON binds all IPv4 interfaces. Use it only on a trusted network. With Listen OFF the room is reachable only on this computer. Leaving the world closes the built-in server.

For a room that stays online, start the standalone server. Use `127.0.0.1` instead of `0.0.0.0` to limit access to this computer.

```sh
./target/release/server --listen 0.0.0.0 --port 46000 --world world/saves/home.lua
```

Choose **Multiplayer** and enter the host's LAN address, or connect directly. The host can join from another terminal with `./target/release/voxst --name Alex`.

```sh
./target/release/voxst --server 192.168.1.20 --port 46000 --name Sam
```

Names use up to 24 non-whitespace characters. Allow both TCP and UDP on the same port. TCP carries login, profiles, chat, block edits, and positions. UDP carries movement and camera input. Stop the standalone server with Ctrl+C.

## Worlds and saves

Press Esc to return to the title screen, then select **Local worlds → + New world**. Select a terrain with ↑ and ↓, press Enter, then keep the suggested name (`New World`, `New World 2`, …) or type your own using 1–32 ASCII letters, digits, spaces, hyphens, or underscores. Existing names cannot be overwritten.

| Template | Landscape |
| --- | --- |
| [Hillside cabin](world/cabin.lua) | Rolling hills, trees, and a cabin. The default for `home`. |
| [Sky islands](world/sky.lua) | Five floating islands, a wooden bridge, and a lookout. |
| [Winding canyon](world/canyon.lua) | Layered cliffs with two high crossings. |
| [Volcano](world/crater.lua) | A terraced crater with a southern pass and spiral steps. |
| [Flat grassland](world/flat.lua) | An open 33 × 33 building plot. |

### Custom terrain

Save a trusted Lua file in `world/custom/`, for example `world/custom/island.lua`. Reopen **+ New world** to refresh the list without rebuilding. The first line supplies the display name. Without it the file stem is used. Git ignores this folder. The game copies the script into the new save before playing.

```lua
-- name: Pocket Island
for z = -8, 8 do
    for x = -8, 8 do
        if x*x + z*z <= 64 then set(x, 0, z, 2) end
    end
end
```

`set(x, y, z, block)` uses 0 to remove a block, 1 for dirt, 2 for grass, 3 for logs, and 4 for planks.

### Saves

The first visit to Local worlds creates `world/saves/home.lua`. Each new save starts with a copy of its terrain script. The server appends edits to that save. Git ignores the entire save directory. Back it up to keep your worlds and profile. To import an older save, stop the old server and copy its `world.lua` to `world/saves/legacy.lua`. Only load trusted Lua files.

When starting a server from the repository, passing an existing bundled template path selects a same-named save under `world/saves/`. Custom paths are writable saves. A missing custom file starts as grassland. Only one server can lock a save at a time.

```sh
./target/release/voxst --world world/sky.lua --port 46100
./target/release/voxst --world world/saves/demo.lua --port 46101
```

The `--world` flag only applies when starting a server. To run three local rooms with separate saves on ports 46000–46002, build all binaries and run the following command.

```sh
./rooms.sh ./target/release/server 3 46000 127.0.0.1 ./world/saves
```

Join the second room with `./target/release/voxst --port 46001`. Press Ctrl+C in the hosting terminal to stop all three rooms.

## Terminal compatibility

Use a true-color terminal, preferably at least 80 × 24. Voxst uses the reported pixel dimensions for projection when available and falls back to a 10 × 22 cell ratio.

- **Ghostty, Kitty, and iTerm2** — Voxst probes keyboard support at startup. If supported, gameplay tracks key presses and releases. Menus and chat use normal text input. Focus loss clears movement when the terminal reports it. The last line of the help panel shows whether the keyboard mode is Full or Basic.
- **iTerm2** — If help shows Basic, enable **Settings → Profiles → Keys → General → Apps can change how keys are reported**.
- **Shift to fly down** — Full mode reports Shift on its own. In Basic mode Shift only works together with a movement or look key, so use `'` to descend straight down.
- **Stuck keys or remote sessions** — Try `VOXST_KEYBOARD=legacy ./target/release/voxst`. This skips negotiation and holds movement and look keys for 90 ms per input. A long system key-repeat delay can still cause a pause before repeats start.

## Troubleshooting

- **Device not configured** — Run in an interactive terminal with a TTY. Avoid output-only panels and redirected output.
- **Connected but unable to move** — Check UDP reachability on the server port.
- **Unexpected world** — Check for an existing server on the same port. Use another port or select a private world in the menu.

The game and Cargo use [src/server.rs](src/server.rs). [server.c](server.c) is a C version with the same protocol, collision, terrain, and save behavior. Cargo does not build it. It needs Lua 5.4 or later and accepts the same `--listen`, `--port`, and `--world` options. Build it from the project root, which embeds the bundled terrains.

```sh
cc -O2 server.c -o target/server-c $(pkg-config --cflags --libs lua) -lm
./target/server-c --port 46000
```

On Debian or Ubuntu, install `liblua5.4-dev` and use `lua5.4` as the package name.
