# Installation

1. You need **Pumpkin 0.3.0 or newer** (plugin API v0.2).
2. Install an economy plugin: **PVault** (recommended) or **basics**. Without one, players can browse but cannot sell or buy.
3. Put `pumpkinah.wasm` into the server's `plugins` folder and start the server.
4. On first start Pumpkin asks whether PumpkinAH may use `fs.read.data` and `fs.write.data`. Answer **yes**. The plugin only reads and writes its own folder `plugins/data/PumpkinAH/`.
5. The log shows `[PumpkinAH] Loaded 0 listing(s).` and the folder now holds `config.json`, `gui.json` and `lang/`. That's it: players can use `/ah` right away with the default settings.

To change settings, edit the files and run `/ah reload` in game or in the console. No restart needed.
