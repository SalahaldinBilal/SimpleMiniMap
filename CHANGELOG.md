# Changelog

## [Unreleased]

- Fixed a random crash, sometimes after hours of play, that happened while the game's own map had not been opened yet in the session. The mod kept a map widget class the game can unload and load again, and then read it after it was freed.

## [0.3.0] - 2026-12-19

- The Item pickups list in the settings window has every item that can lie in the world from the start, read from the game's own data. Before, an item only showed up there after you came across one, and the list emptied again after a restart. settings.ini now only lists pickups you switched away from their default.
- Item pickups are sorted into groups by item type, like Eggs, Pal spheres and traps, and Materials, each with a switch for the whole group. Common finds such as materials, food, ammo and supplies are now hidden by default.
- The settings window has a search box. It finds settings and marker types across all tabs by name.
- Effigies have their own card in the Markers tab, with a switch for each kind of effigy.
- Eggs are only under Item pickups now, with a switch per egg type. The separate Eggs switch under Items is gone, as it covered the same eggs. Egg sizes the game gives the same name share one row.
- Built against UE4SS v4.0.0, the version UE4SS Experimental on the Workshop now ships.

## [0.2.8] - 2026-12-18

- Humans in your party or base, like the boss characters you get from 1.1's boss quests, now count as Own pals instead of Humans, so they no longer show on the minimap unless Own pals is on.

## [0.2.7] - 2026-12-17

- Pins you put on the game's map show on the minimap, and so do your guild's. They stay big when zoomed out like other landmarks, and each kind has its own switch, Own pins and Guild pins.

## [0.2.6] - 2026-12-15

- Dungeons near you show on the minimap: blue with the dungeon's level for open ones, gray for places where one can open. Before, they were missing almost all the time.
- New Icon zoom tab in the settings window for the icons that stay big when you zoom out, like fast travel points, bosses and effigies. For each type you can turn that off, limit it to a distance from you, or let the icon shrink partway.

## [0.2.5] - 2026-12-05

- Slider values in the settings window can be typed in: click the number, type, and press Enter. The left and right arrow keys move the last used slider by 1, or to the next step with Shift held.
- Fixed Enter opening the game's chat while the settings window was open, which locked up input until the game was restarted. If a game screen still opens over the settings window, the window now hides until it closes.

## [0.2.4] - 2026-11-27

- Rendered overworld terrain is saved to disk and loaded back in later sessions, so areas you have been to show right away. Tiles are captured again when the game updates or when structures in them change. Pals and people are left out of all rendered terrain now, and lamps no longer light up tiles captured at night. The settings window has a switch to turn saving off and a button to clear what was saved.

## [0.2.3] - 2026-11-27

- With map colors on, rendered terrain draws water from the game's own water surfaces, so lakes and ponds show up instead of showing through to the lake bed. Each tile now takes one capture instead of two.

## [0.2.2] - 2026-11-12

- Predator pals get a red ring instead of the gold boss ring.
- The teleporter icon sits centered on its disc.

## [0.2.1] - 2026-11-10

- The first terrain tile after loading in no longer shows up as solid water for a few seconds.

## [0.2.0] - 2026-11-10

- Rendered terrain is color matched to the game's own map: cooler colors, pinker sand, deeper greens and darker trees. On by default, and the Color terrain like the game's map setting turns it off.
- Effigies, notes, skill fruit trees, supply drops and treasure maps sit on colored diamonds, keep their size when zoomed out and are drawn above pals and other markers.
- Death drops are treated like landmarks, with a red ring.
- Rendered terrain always uses the same lighting, so it no longer comes out too dark when a session starts on snow or sand, and bright desert and snow keep their color instead of turning white.
- Tiles captured right after a load or teleport are captured again once the area has streamed in, so they no longer come out as a square of water.
- With map colors on, water in rendered terrain is painted the game's map water color instead of coming out nearly black.

## [0.1.1] - 2026-10-30

First release.
