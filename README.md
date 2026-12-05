# Horizon Seed Map

See the biomes and structures of any Horizon seed, computed on your PC without launching the game. A single Windows app, nothing to install.

![Overworld map](docs/overworld.jpg)

[**Download the latest version**](../../releases/latest)

- **Three dimensions**: Overworld (surface and caves), Nether, End.
- **Infinite map**: it is computed as you move and zoom.
- **Every Horizon biome**, including Dappled Forest and Sulfur Caves.
- **Structures**: villages, ancient cities, trial chambers, mansions, monuments, strongholds, fortresses, bastions, end cities, and more.
- **Your world**: pick a save and the map adds the areas you explored and the structures you already found.
- **Search**: the closest biome to you, the rarest biomes nearby, or any coordinates.
- **Self-updating**: when a new version is out, the app offers to install it in one click.

| | |
|---|---|
| ![Structures with in-game textures](docs/structures.jpg) | ![Closest biome, with the path to it](docs/recherche.jpg) |
| **Structures** with in-game textures | **Closest biome**, with the path from your position |
| ![Cave layer](docs/grottes.jpg) | ![Nether](docs/nether.jpg) |
| **Caves**: lush caves, dripstone, sulfur caves | **Nether**: fortresses and bastions |
| ![End](docs/end.jpg) | |
| **End**: islands and end cities | |

The interface is in English or French, following your Windows language. The FR/EN button at the top of the panel switches it.

You need to have launched Horizon at least once: the app reads the world generation data and the textures from the launcher's cache (`%APPDATA%\horizon\.horizon-cache`). No game textures are shipped here.

On a test world, 97% of surface biomes and 132 of 133 structures match the game. End cities are approximate: the app does not compute the exact height of the islands.

## Usage

Download `horizon-seed-map.exe` from the [latest release](../../releases/latest), run it, then type a seed or pick a world. Windows SmartScreen may warn you the first time because the exe is not signed: click "More info", then "Run anyway".

- Drag: move. Mouse wheel: zoom.
- Double-click: set your position.
- Right-click a structure: mark it as visited.
- Ctrl+F: search for a biome, a structure or coordinates (`120 -340`).

## Building

Rust stable and WebView2 (included in Windows 10 and 11).

```
cargo build --release
```

The exe ends up in `target/release/horizon-seed-map.exe`.

## License

MIT. Minecraft is a trademark of Mojang. This project is not affiliated with Mojang or with the Horizon team.
