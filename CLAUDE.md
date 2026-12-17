# SimpleMiniMap

A minimap mod for Palworld (v1.0.5, UE 5.1.1). It is a native UE4SS C++ mod whose logic lives in Rust.

- `shim/` is a thin C++ layer built against UE4SS. It exports `start_mod`/`uninstall_mod`, registers hooks and hands Rust a table of host functions (`shim/include/smm_host.h`).
- `core/` is a Rust `staticlib` linked into the same `main.dll`. All minimap logic is here.
- `deps/RE-UE4SS` is a git submodule pinned to `2281fa311e417b1dfddedbcd49972d764fddb244`, the exact UE4SS build the Palworld Steam Workshop package ships (v3.0.1 Beta). C++ mods must be built against the UE4SS version the game runs, so if the Workshop UE4SS updates, move the submodule and rebuild.

## Working on this project

- Read the user's global `~/.claude/CLAUDE.md` and memory first.
- Research before writing code. Confirm every class, function, parameter and enum value in the SDK dump, and read how the engine or a reference mod handles it. Every in-game test costs the user a launch, so never ship a guess. When the cause is unknown, gather evidence first (log lines, screenshot crops) and say what is known and what is not.
- Batch several researched changes into one build, then ask for one test.
- Only read-only git commands. Give the user any other git command to run.
- Defaults must work without the user setting anything up.
- Pre-release: no migration code for old settings files.
- No em dashes, no semicolons in prose, minimal comments (one line, only for constraints the code cannot show).

## Build and deploy

From the repo root (approved, run it after changes):

```
cmake -S . -B build -G "Visual Studio 18 2026"
cmake --build build --config Game__Shipping__Win64 --target SimpleMiniMap
```

The VS 2026 generator needs CMake 4.2 or newer, like the one that ships with VS 2026 (a Developer PowerShell for VS 2026 puts it on PATH). An older standalone CMake on PATH has no VS 2026 generator. A configure that fails (no compiler found) caches an empty `CMAKE_CXX_FLAGS`, which drops `/EHsc` and later breaks UE4SS's `Unreal` library ("C++ exception handling must be enabled"). Delete `build\CMakeCache.txt` and `build\CMakeFiles` and configure again. Deleting the `build\_deps\*-subbuild` folders made PolyHook's fetch put its `asmjit`, `asmtk` and `zydis` submodules into this repo (root folders plus `.git\modules`), so leave those alone.

The build runs `cargo build --release` for `core/`, links it into `main.dll` and copies it to `C:\Program Files (x86)\Steam\steamapps\common\Palworld\Mods\NativeMods\UE4SS\Mods\SimpleMiniMap-dev\dlls\main.dll` (with `enabled.txt`), so a released copy in `Mods\SimpleMiniMap` is left alone. `SMM_DEPLOY_NAME` sets the folder name. The copy fails while the game is running ("Error copying file"). The build itself still succeeded, so tell the user to close the game and deploy again.

Changing the host interface: `SMM_HOST_API_VERSION` in `smm_host.h` and `API_VERSION` in `core/src/host.rs` must match, and the field order of `SmmHostApi` must match `HostApi` exactly. Remove host functions that end up unused.

## Testing and evidence

- Log: `...\Palworld\Mods\NativeMods\UE4SS\UE4SS.log`, lines tagged `[SimpleMiniMap]`. Every 10 s: `frame budget: N fps, our cost X us average, Y us worst` and a timing tree (`profile.rs`). Time new work with `profile::time("name", || ...)` or `profile::scope("name")`.
- SDK dump: `...\Palworld\Mods\NativeMods\UE4SS\CXXHeaderDump\` (`Pal.hpp`, `Engine.hpp`, `Engine_enums.hpp`, `UMG.hpp`, `PPSkyCreatorPlugin.hpp`, `WBP_*.hpp`). A function is declared on one class: resolve it on that class or a subclass, never on a base class.
- Screenshots: ffmpeg is installed. Crop and enlarge regions (`crop=...,scale=...:flags=neighbor`) into the scratchpad to inspect edges. No Python imaging library.
- User settings: `...\Mods\SimpleMiniMap-dev\settings.ini` for the dev build (each mod folder has its own settings and cache).

## Architecture of `core/`

- `lib.rs`: entry points, frame budget, key handling, actor event queue, panic logging.
- `host.rs`, `ue.rs`: the host table, `Obj`, `Weak` (engine weak pointer), `Function` (resolves a UFunction and its parameter offsets by name, calls ProcessEvent, reads out-parameters and struct fields with `param`/`param_field`), map and data-table helpers.
- `game.rs`: per-frame player state: world, controller, pawn, location, yaws, game screen open (`PalHUDService.IsAnyOverlayUIActive`), screen fading (`IsAnyFadeWidgetActive`, teleports, sleep, cutscenes), in base, inside a stage (`PalUtility.IsInsideStage`). The minimap hides for screens, fades and (optionally) the base.
- `minimap.rs`: markers, culling, badges, chevrons, edge pins, zoom animation, icon scaling, the update loop. The biggest file. `standing()` decides which markers get a backing (`Backing`: disc for landmarks and death drops, colored diamonds for effigies, notes, skill fruit trees, supply drops and treasure maps), can keep their size when zoomed out, and their layer. How much size is kept comes from `KEEP_SIZE_TYPES` and `KeepSize` in `settings.rs` (the Icon zoom tab), worked out at each cull by `keep_share()`. A new standing marker kind needs an entry there.
- `layers.rs`: everything inside the minimap box: shape strips, map and fog images, marker canvases, terrain tile canvases, rim, view cone, generated textures.
- `terrain.rs`: rendered terrain tiles (below).
- `tilecache.rs`: terrain tiles on disk, its index and its worker thread.
- `markers.rs`, `actors.rs`, `objects.rs`, `icons.rs`: location markers and map pins, world actors, world-wide map object models, icon tables.
- Map pins are not locations: your own are `PalLocationManager.CustomMarkers`, your guild's are `GuildMarkers` on `GetLocalPlayerGuild`. The pictures come from the compass pin widget's default `Textures`, indexed by the pin's `IconType`. The full map's `WBP_Map_IconCustom` widget pads them into 64 px, so each picture is baked like a badge (`BakeKey::Pin`): drawn over the dark background and over white side by side, its alpha worked out from the two, trimmed to its visible part, given a dark outline so light pins read on sand and shallow water, and cached as `cache\pin-v2-<type>.png` (`PIN_STYLE` in `badges.rs`, bump it for anything that changes a pin's pixels). The own and guild tints are read once from a `WBP_Map_IconCustom` after `SetColorType` (its `Icon` image's color times its brush tint). Pins are landmarks with their own Icon zoom entries.
- `badges.rs`: pal badges and chevrons, cached as PNG in `Mods\SimpleMiniMap\cache\`.
- `assets.rs`: background asset loads (`KismetSystemLibrary.LoadAsset`, polled, direct load after 5 s).
- `menu.rs`, `widgets.rs`, `keys.rs`: the Alt+J settings window, its UMG toolkit, and key polling with `GetAsyncKeyState`.
- `settings.rs`: `settings.ini`, written with defaults on first run. Missing keys are added automatically. Pickup item ids keep their spelling and match case-insensitively.
- `worldmap.rs`: map regions (main island, Sky Island "Tree") and world-to-UV.

## Engine rules learned the hard way

- Everything touching the engine runs on the game thread in the `EngineTick` post hook. That hook runs after `UGameEngine::Tick` has drawn the frame, so a change made around a scene capture and undone right after is never seen by the game's own view.
- Never hold raw UObject pointers across frames. Use `Weak`. Fast travel destroys actors without a world change.
- Render targets from `CreateRenderTarget2D` are only weakly held. Keep them alive by putting them on an image widget (the collapsed store canvas in `layers.rs`) or as a component's `TextureTarget`.
- Bitfield bools need `ue::set_bool_property` (objects) or `ue::set_struct_bool` (struct values like `FPostProcessSettings`).
- One missing UFunction makes the whole `new()` that resolves it fail, which disables that module silently apart from a warning. Optional extras go in their own resolve step.
- GPU readbacks (`ReadRenderTarget`) stall the game thread, 5 to 50 ms. Use them once, never per frame or per tile.
- A render target resized with `ResizeRenderTarget2D` only takes its new size on the render thread. `BeginDrawCanvasToRenderTarget` in the same tick still sizes its canvas from the old size, so never draw into a target in the tick it was resized.
- The map textures (`T_WorldMap`, `T_TreeMap`) stream, and a UMG image never requests their sharp mips. `keep_full_resolution` forces them resident.
- Markers and tiles are anchored to fractions of the map layer, so a zoom resize moves them with no per-marker calls. `move_map` runs before the cull, which checks the map's shape at its current place.
- Rotation: the minimap's layer turns, icons counter-turn. Offsets drawn next to an icon (chevrons) must be turned by the icons' counter-turn too.
- Dungeons can sit inside the main map region, under the overworld (one was 390 m below sea level). Detect them with `IsInsideStage`, and inside a stage only show markers within 50 m of the player's height.
- The game's icon widgets need their state set after `Setup`: `SetEnable(IsEnableFastTravel)` on teleporters and bases, `UpdateIcon` on towers, `UpdateBossIconState` on bosses. Refreshed once a second while shown.
- The game's location list normally has no dungeon entrances (type 9), so `PalDungeonEntrance` actors are tracked instead, which only exist near the player. `PalDungeonFixedEntrance`, a subclass, is left out: those are single boss rooms. The level comes from `TryGetDungeonInstanceModel` and `GetLevel`. Entrances only exist for open dungeons. `PalDungeonPointMarker` actors are the places one can open, drawn gray unless an entrance is within 30 m.
- A player character within 4 m of the player is the local player (riding and gliding can make your character a different actor from the pawn).

## Rendered terrain (`terrain.rs`)

- 256 m tiles at 512 px, doubling per level up to 4 km so 3 or 4 tiles cover the view. Each tile is captured once by an orthographic `SceneCaptureComponent2D` on the pawn and kept for the session (64 at most). A capture happens only for a missing tile, at most every 0.75 s, never while the minimap is hidden, and not in the 2 s after a teleport. Every character (`/Script/Engine.Character`) is hidden from captures.
- Disk cache (`tilecache.rs`, setting `TerrainCache`, on by default), overworld tiles only: `cache\terrain\v<LOOK_VERSION>-map` or `-natural`, `<level>\<x>_<y>.png`, plus `index.txt` (game build stamp from the exe's size and time, structure fingerprint, save time). Bump `LOOK_VERSION` in `terrain.rs` for anything that changes a tile's pixels. Old look folders are deleted at startup.
  - Saving never reads back on the game thread: a rooted `UFileMediaOutput` and its `UFileMediaCapture` (`CaptureTextureRenderTarget2D`, autostop after one frame) copy the tile off the GPU later and the engine's image write queue writes `cache\terrain\incoming\<prefix><frame>.png`. The worker waits for the file, checks it decodes, and moves it into place. FString fields are set with `ue::set_string` (engine allocation). Both objects are made once and reused for every tile (only `BaseFileName` changes), and are unrooted on world unload or a failed capture. A new capture per tile cost one frame of about 20 ms every time. They are made inside the engine object, never a world: UE4SS cannot find `/Engine/Transient` by path, and its `GetTransientPackage` is not exported from `UE4SS.dll` (linking it pulls in duplicate symbols).
  - Loading: the worker decodes the PNG and re-encodes it with stored deflate blocks, so `ImportBufferAsTexture2D` on the game thread is cheap. One import per frame, in `Terrain::maintain`, which runs every frame shown or not.
  - Stale tiles still show and are captured again when settled: another game build, or a changed fingerprint (FNV hash of player-built models, `BuildPlayerUId` not zero, with their build state, within the tile plus 10 m, from the map object scan). Early tiles are not saved, and neither is anything captured before the first full light search. The menu's Clear button deletes the whole terrain cache.
- Lamps (`Lamps` in `terrain.rs`): every `LocalLightComponent` (point, spot, rect) is found by `ue::scan_objects`, a walk over the object array that stops after 0.2 ms each frame and starts over when done (no defaults or templates). For each capture the lit ones whose `AttenuationRadius` reaches the tile are set to intensity 0 and put back right after. `FindAllOf` in one go cost about 45 ms. Capture show flags cannot do this at runtime: `ShowFlagSettings` only reaches `ShowFlags` through `UpdateShowFlags`, which has no UFunction.
- Settings: `OverworldTerrain` and `DungeonTerrain`, each `Off`, `On` or `Close` (400 m or less across). Dungeon tiles use 10 m height bands with the camera just above the band, so roofs drop out, and are dropped on each new entry.
- Tiles captured within 12 s of a world load, teleport or dungeon entry are marked early and captured once more afterwards, because the area may still be streaming in.
- The map look's targets are made one check before the first capture, which waits for the next one. The first tile of a session used to come out entirely water, with or without water in it, because those targets were made and drawn into in the same tick (see the resize rule above).
- Survey before each capture: 5 by 5 rays down across the tile. All must hit (the ground is streamed in), and the surface camera goes 30 m plus 4% of the tile width over the highest hit, so nothing is cut off.
- Fixed lighting, so tiles match at any time of day. During each capture only: the sky actor (`APPSkyCreator`) sun, moon and sky light are set to intensity 0 (fast update, no shadow rebuild), its volumetric clouds and height fog are hidden, its weather particles are excluded, and two map lights on the pawn are shown (key from the north-west at 50 degrees, fill from above at 60%, no shadows). Exposure is manual, Lumen GI and reflections are off. The key light's brightness is fixed: 15 with the map look's tint, 7.4 without. A per-world calibration from a readback was removed: it measured whatever ground the session started on, so starting on snow dimmed every tile 17 times (desert came out black), and its result varied between sessions. Over grassland it always settled on those two values.
- Capture source `SCS_SceneColorSceneDepth`: lit color, and the depth under the camera in centimetres in alpha (it clamps to opaque in an 8 bit target). It is taken before the tonemapper, so post process color grading does nothing to tiles. `ReadRenderTargetRawPixel` clamps to 0..1, so it cannot read that depth back.
- Map look (`MapStyle`), fitted to the game's map art from screenshot samples: the map lights are tinted linear (0.4, 0.5, 1.0), and each tile then gets a quartic curve (`CURVE`) with canvas draws: Horner's steps in the float scratch, Modulate by the tile and Additive of a white-cleared target for each constant, then copied back. It matches `x(1 + 8x) / 3.4` (the first fit, on grass, trees and sand) up to 0.3 and levels off to 0.8 at 1, because that first fit clipped bright desert and snow to white. No readback. Setting `TerrainMapColors` (on by default). Switching it drops all tiles and sets the lights' color and brightness for the other look.
- Water (map look only). All the game's water is `BP_SimpleWater_C` (none of the Water plugin's classes): flat plane tiles in a `HierarchicalInstancedStaticMesh`, about 2000 across the world. One actor can have tiles at different heights (a waterfall's pools, 1.9 m apart), so each tile's surface and square come from `GetInstanceTransform` and the plane mesh's `GetBoundingBox`, worked out once per actor. With the map look each tile is captured once with every water actor hidden (`HideActorComponents`, then `ClearHiddenComponents` and the pawn hidden again) into an RGBA32F target. For each surface height, the float scratch gets `−gain·D` over that height's squares, then an `AlphaComposite` draw of the capture with color (0, 0, 0, 1/D) scales it by `1 − depth/D`, leaving `gain·(depth − D)` (D is the camera's height over the surface, gain 1/20 cm). That is clamped by the RGBA8 squared target and added into the mask, so heights only add. The game's lakes are often only 50 to 70 cm deep, and a 1 m full depth left them washed out. The mask is box blurred ±3 px (horizontal into the float scratch, vertical back), so shores fade like the game's map. The tile becomes `tile·(1 − m) + shallow·m + (deep − shallow)·m²`, so the fading band gets a lighter shallow teal. Targets read with shifted UVs are clamped: `AddressX/Y` only take effect when the resource is built, so they are made at 8 px, set, then `ResizeRenderTarget2D` to 512. `Function::call_reusing` keeps `GetAllActorsOfClass`'s out array in the engine's own allocation so it does not leak.
- Known limits, not bugs to chase:
  - UE 5.1 orthographic views have no real camera position (view origin W = 0), so anything measured from the camera (foliage cull distances, distance fades) is measured from the world origin. Switching foliage culling off per capture was tried and removed: it cost 3 to 6 ms per capture, and grass blades are vertical cards that are edge-on from straight above anyway, so it only added dark bush blobs.
  - Landscape grass (`LandscapeGrassType`, 60 m end cull) is also only generated around the texture streamer's views. Growing it for far tiles with `PlayerController.ClientAddTextureStreamingLoc` worked, but was removed: the grass is still culled in captures (see above), so it only delayed tiles.
  - Cliff and hill meshes (`M_PalLit_Top`) look flat from above: their top grass texture is a small tiling pattern that blurs at 0.5 m per pixel, while the landscape's texture stays busy. Higher tile resolution is the only lever.
  - In natural colors, lakes that take their colour from reflecting the sky are see-through, because the sky light is off for captures. The map look paints water itself, so it is not affected.
  - Glowing lamp surfaces (bulbs, flames) still show as small bright spots, since they are materials, not lights.
- Removed approaches, do not retry: re-rendering every frame or on a timer (PalMiniMap's cost), a "something overhead" cave mode (an upward trace, set off by trees and overhangs, cut hills flat), a flat `SCS_BaseColor` look (no water, no shading), camera height relative to the player (cut hilltops), frozen auto exposure with the game's own lighting (tiles differ with time of day and shadow cascades).

## Open work

- Performance pass from the timing tree. Known spikes:
  - badge bakes (readbacks)
  - the map icon class poll: `find_instance("WBP_Map_Base_C")` walks every object, 30 to 45 ms, every 10 s until the game's own map has been opened in the session
  - terrain tile saves: the frame a media capture starts is 4 to 20 ms longer, with a new or a reused capture alike. Untried fixes: `ImageWriteBlueprintLibrary.ExportToDisk` with `bAsync`, then our own non-blocking D3D12 copy in the shim. Saving only behind menus was rejected (it moves the hitch into menus).
- Hitches and other known issues are only recorded here, never in `README.md` or the Workshop description.
- Releases: `.github/workflows/release.yml` runs on a `v*.*.*` tag that must match the version in `core/Cargo.toml`, `ModVersion` in `shim/src/dllmain.cpp` and `workshop/Info.json`. It builds with Ninja and `SMM_DEPLOY=OFF`, publishes `SimpleMiniMap-<version>.zip` (a `SimpleMiniMap` folder with `dlls\main.dll` and `enabled.txt`) as a GitHub release, and uploads to the Steam Workshop (Palworld app 1623730) with steamcmd. Release notes come from the version's section in `CHANGELOG.md`, which must not contain double quotes or backslashes either (the Workshop upload rejects them). Changes go under `## [Unreleased]`, and `./scripts/bump-version.ps1 <version>` sets the version in all of them and turns that section into the release's. The Workshop item is built from `workshop/` (`Info.json`, `thumbnail.png`, and `description.txt` in Steam BBCode, with no double quotes or backslashes). Keep `README.md` and `workshop/description.txt` in step with features, keys and defaults. The user runs git.

