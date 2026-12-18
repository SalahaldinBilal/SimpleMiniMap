use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

use crate::assets::{Assets, Load};
use crate::host;
use crate::keys::{self, Keys};
use crate::settings::{
    self, CATEGORIES, Corner, GROUPS, ICON_SCALE_RANGE, ICON_ZOOM_RANGE, KEEP_SIZE_TYPES, KEEP_WITHIN_RANGE, LANDMARK_SCALE_RANGE, KeyBind, MEGAZOOM_RANGE, MODIFIER_SHIFT, OPACITY_RANGE,
    EFFIGIES_GROUP, PICKUP_KINDS, PICKUPS_GROUP, Pickup, ROUNDNESS_RANGE, SIZE_RANGE, Settings, TerrainUse, ZOOM_RANGE,
};
use crate::ue::{LinearColor, Margin, Obj, Vec2, Weak};
use crate::widgets::{self, CENTER, END, FILL, Place, START, Widgets, rgba};

const TEXT: LinearColor = rgba(0.93, 0.96, 0.98, 1.0);
const DIM: LinearColor = rgba(0.56, 0.64, 0.72, 1.0);
const ACCENT: LinearColor = rgba(0.435, 0.827, 1.0, 1.0);
const ON_ACCENT: LinearColor = rgba(0.02, 0.07, 0.11, 1.0);
const OFF: LinearColor = rgba(0.16, 0.2, 0.25, 1.0);
const OFF_TEXT: LinearColor = rgba(0.42, 0.48, 0.55, 1.0);
const BACKDROP: LinearColor = rgba(0.01, 0.02, 0.04, 0.55);
const PANEL: LinearColor = rgba(0.04, 0.07, 0.12, 0.95);
const HEADER: LinearColor = rgba(0.06, 0.11, 0.17, 1.0);
const ROW: LinearColor = rgba(1.0, 1.0, 1.0, 0.04);
const CARD_EDGE: LinearColor = rgba(0.435, 0.827, 1.0, 0.25);
const CARD_EDGE_OFF: LinearColor = rgba(1.0, 1.0, 1.0, 0.08);
const BANNER: LinearColor = rgba(0.13, 0.3, 0.4, 1.0);
const BANNER_OFF: LinearColor = rgba(0.09, 0.11, 0.14, 1.0);
const TAB_IDLE: LinearColor = rgba(0.09, 0.14, 0.2, 1.0);
const OUTLINE: LinearColor = rgba(0.435, 0.827, 1.0, 0.9);
const DRAG_AREA: LinearColor = rgba(0.435, 0.827, 1.0, 0.08);

const WINDOW_SIZE: Vec2 = Vec2 { x: 920.0, y: 660.0 };
const CONTROL_WIDTH: f32 = 380.0;
const MUTED_ROW: f32 = 0.35;
const INPUT_EVERY: Duration = Duration::from_millis(250);
const CONFIRM_FOR: Duration = Duration::from_secs(3);
const REPEAT_DELAY: Duration = Duration::from_millis(400);
const REPEAT_EVERY: Duration = Duration::from_millis(40);
const MAX_DIGITS: usize = 4;
const MAX_SEARCH: usize = 30;
const SPACE: u8 = 0x20;
const DIGIT_KEYS: RangeInclusive<u8> = b'0'..=b'9';
const NUMPAD_KEYS: RangeInclusive<u8> = 0x60..=0x69;
const HANDLE: f64 = 18.0;
const EDGE: f64 = 2.0;
const Z_MENU: i32 = 50;
const KEY_E: u8 = b'E';
const KEY_R: u8 = b'R';
const TABS: [&str; 4] = ["Minimap", "Markers", "Icon zoom", "Keys"];
const ICON_ZOOM_TAB: usize = 2;
const KEYS_TAB: usize = 3;

#[derive(Clone, Copy)]
enum Toggle {
    Enabled,
    ShowHint,
    MarkersInFog,
    RotateWithCamera,
    ViewCone,
    AutoZoom,
    HideInBase,
    IconZoom,
    LandmarkBacking,
    EdgePins,
    FogOfWar,
    MapColors,
    TerrainCache,
    Category(usize),
    /// Index into `RELIC_TYPES`.
    Effigy(usize),
    Pickup(usize),
    /// Index into `KEEP_SIZE_TYPES`, like every `Keep` setting here.
    KeepSize(usize),
}

/// Where the Markers tab gets its pictures and its item pickup rows.
pub struct MenuContent<'a> {
    /// A texture for a marker category's row.
    pub category_texture: &'a dyn Fn(usize) -> Option<String>,
    /// The game's own icon widget for a category's row, set up like the minimap's, when it uses one.
    pub category_widget: &'a mut dyn FnMut(usize) -> Option<Obj>,
    pub pickups: &'a dyn Fn(&Settings) -> Vec<PickupRow>,
    pub effigies: &'a [PickupRow],
}

/// A row for an item from the game: index into `Settings::pickups` or `Settings::effigies`, display name, icon texture.
pub type PickupRow = (usize, String, String);

#[derive(Clone, Copy)]
enum Number {
    Size,
    Opacity,
    Zoom,
    DungeonZoom,
    IconScale,
    Roundness,
    Megazoom,
    IconZoomStrength,
    LandmarkScale,
    KeepWithin(usize),
    KeepShare(usize),
}

/// A setting picked from a short list with back and forward buttons.
#[derive(Clone, Copy)]
enum Cycle {
    Corner,
    OverworldTerrain,
    DungeonTerrain,
    KeepMode(usize),
}

impl Cycle {
    fn step(self, settings: &mut Settings, forward: bool) {
        fn next<T: Copy + PartialEq>(all: &[T], current: T, forward: bool) -> T {
            let at = all.iter().position(|item| *item == current).unwrap_or(0);
            all[(at + if forward { 1 } else { all.len() - 1 }) % all.len()]
        }
        match self {
            Cycle::Corner => settings.corner = next(&Corner::ALL, settings.corner, forward),
            Cycle::OverworldTerrain => {
                settings.overworld_terrain = next(&TerrainUse::ALL, settings.overworld_terrain, forward);
            }
            Cycle::DungeonTerrain => settings.dungeon_terrain = next(&TerrainUse::ALL, settings.dungeon_terrain, forward),
            Cycle::KeepMode(index) => settings.keep_size[index].relative = !settings.keep_size[index].relative,
        }
    }

    fn label(self, settings: &Settings) -> &'static str {
        match self {
            Cycle::Corner => settings.corner.label(),
            Cycle::OverworldTerrain => settings.overworld_terrain.label(),
            Cycle::DungeonTerrain => settings.dungeon_terrain.label(),
            Cycle::KeepMode(index) => settings.keep_size[index].mode(),
        }
    }
}

#[derive(Clone, Copy)]
enum KeyAction {
    Toggle,
    ZoomIn,
    ZoomOut,
    Menu,
    Megazoom,
}

impl Toggle {
    fn get(self, settings: &Settings) -> bool {
        match self {
            Toggle::Enabled => settings.enabled,
            Toggle::ShowHint => settings.show_hint,
            Toggle::MarkersInFog => settings.markers_in_fog,
            Toggle::RotateWithCamera => settings.rotate_with_camera,
            Toggle::ViewCone => settings.view_cone,
            Toggle::AutoZoom => settings.auto_zoom,
            Toggle::HideInBase => settings.hide_in_base,
            Toggle::IconZoom => settings.icon_zoom,
            Toggle::LandmarkBacking => settings.landmark_backing,
            Toggle::EdgePins => settings.edge_pins,
            Toggle::FogOfWar => settings.fog_of_war,
            Toggle::MapColors => settings.map_colors,
            Toggle::TerrainCache => settings.terrain_cache,
            Toggle::Category(index) => settings.categories[index],
            Toggle::Effigy(index) => settings.effigies[index],
            Toggle::Pickup(index) => settings.pickups.get(index).is_some_and(|pickup| pickup.shown),
            Toggle::KeepSize(index) => settings.keep_size[index].keep,
        }
    }

    fn set(self, settings: &mut Settings, on: bool) {
        match self {
            Toggle::Enabled => settings.enabled = on,
            Toggle::ShowHint => settings.show_hint = on,
            Toggle::MarkersInFog => settings.markers_in_fog = on,
            Toggle::RotateWithCamera => settings.rotate_with_camera = on,
            Toggle::ViewCone => settings.view_cone = on,
            Toggle::AutoZoom => settings.auto_zoom = on,
            Toggle::HideInBase => settings.hide_in_base = on,
            Toggle::IconZoom => settings.icon_zoom = on,
            Toggle::LandmarkBacking => settings.landmark_backing = on,
            Toggle::EdgePins => settings.edge_pins = on,
            Toggle::FogOfWar => settings.fog_of_war = on,
            Toggle::MapColors => settings.map_colors = on,
            Toggle::TerrainCache => settings.terrain_cache = on,
            Toggle::Category(index) => settings.categories[index] = on,
            Toggle::Effigy(index) => settings.effigies[index] = on,
            Toggle::Pickup(index) => settings.set_pickup(index, on),
            Toggle::KeepSize(index) => settings.keep_size[index].keep = on,
        }
    }
}

impl Number {
    /// Slider range, step, and the slider value for a setting.
    fn range(self) -> (f32, f32, f32) {
        let (min, max, step) = match self {
            Number::Size => (SIZE_RANGE.0, SIZE_RANGE.1, 10.0),
            Number::Opacity => (OPACITY_RANGE.0 * 100.0, OPACITY_RANGE.1 * 100.0, 5.0),
            Number::Zoom | Number::DungeonZoom => (ZOOM_RANGE.0, ZOOM_RANGE.1, 10.0),
            Number::IconScale => (ICON_SCALE_RANGE.0 * 100.0, ICON_SCALE_RANGE.1 * 100.0, 5.0),
            Number::Roundness => (ROUNDNESS_RANGE.0, ROUNDNESS_RANGE.1, 5.0),
            Number::Megazoom => (MEGAZOOM_RANGE.0, MEGAZOOM_RANGE.1, 50.0),
            Number::IconZoomStrength => (ICON_ZOOM_RANGE.0 * 100.0, ICON_ZOOM_RANGE.1 * 100.0, 5.0),
            Number::LandmarkScale => (LANDMARK_SCALE_RANGE.0 * 100.0, LANDMARK_SCALE_RANGE.1 * 100.0, 5.0),
            Number::KeepWithin(_) => (KEEP_WITHIN_RANGE.0, KEEP_WITHIN_RANGE.1, 50.0),
            Number::KeepShare(_) => (0.0, 100.0, 5.0),
        };
        (min as f32, max as f32, step as f32)
    }

    fn get(self, settings: &Settings) -> f32 {
        let value = match self {
            Number::Size => settings.size,
            Number::Opacity => settings.opacity * 100.0,
            Number::Zoom => settings.zoom_metres,
            Number::DungeonZoom => settings.dungeon_zoom_metres,
            Number::IconScale => settings.icon_scale * 100.0,
            Number::Roundness => settings.roundness,
            Number::Megazoom => settings.megazoom_metres,
            Number::IconZoomStrength => settings.icon_zoom_strength * 100.0,
            Number::LandmarkScale => settings.landmark_scale * 100.0,
            Number::KeepWithin(index) => settings.keep_size[index].within,
            Number::KeepShare(index) => settings.keep_size[index].share * 100.0,
        };
        value.round() as f32
    }

    /// A dragged slider value rounded to the slider's step.
    fn snap(self, value: f32) -> f32 {
        let step = self.range().2;
        (value / step).round() * step
    }

    /// One unit up or down, or with `coarse` to the next step of the slider.
    fn nudge(self, value: f32, direction: f32, coarse: bool) -> f32 {
        let step = self.range().2;
        match (coarse, direction > 0.0) {
            (false, _) => value + direction,
            (true, true) => ((value / step).floor() + 1.0) * step,
            (true, false) => ((value / step).ceil() - 1.0) * step,
        }
    }

    fn set(self, settings: &mut Settings, value: f32) {
        let (min, max, _) = self.range();
        let value = f64::from(value.round().clamp(min, max));
        match self {
            Number::Size => settings.size = value,
            Number::Opacity => settings.opacity = value / 100.0,
            Number::Zoom => settings.zoom_metres = value,
            Number::DungeonZoom => settings.dungeon_zoom_metres = value,
            Number::IconScale => settings.icon_scale = value / 100.0,
            Number::Roundness => settings.roundness = value,
            Number::Megazoom => settings.megazoom_metres = value,
            Number::IconZoomStrength => settings.icon_zoom_strength = value / 100.0,
            Number::LandmarkScale => settings.landmark_scale = value / 100.0,
            Number::KeepWithin(index) => settings.keep_size[index].within = value,
            Number::KeepShare(index) => settings.keep_size[index].share = value / 100.0,
        }
    }

    fn format(self, value: f32) -> String {
        match self {
            Number::Size => format!("{value:.0}"),
            Number::Opacity
            | Number::IconScale
            | Number::Roundness
            | Number::IconZoomStrength
            | Number::LandmarkScale
            | Number::KeepShare(_) => format!("{value:.0}%"),
            Number::KeepWithin(_) if value == 0.0 => "Always".to_string(),
            Number::Zoom | Number::DungeonZoom | Number::Megazoom | Number::KeepWithin(_) => format!("{value:.0} m"),
        }
    }
}

impl KeyAction {
    fn binds(self, settings: &Settings) -> &[KeyBind] {
        match self {
            KeyAction::Toggle => &settings.toggle_keys,
            KeyAction::ZoomIn => &settings.zoom_in_keys,
            KeyAction::ZoomOut => &settings.zoom_out_keys,
            KeyAction::Menu => &settings.menu_keys,
            KeyAction::Megazoom => &settings.megazoom_keys,
        }
    }

    fn binds_mut(self, settings: &mut Settings) -> &mut Vec<KeyBind> {
        match self {
            KeyAction::Toggle => &mut settings.toggle_keys,
            KeyAction::ZoomIn => &mut settings.zoom_in_keys,
            KeyAction::ZoomOut => &mut settings.zoom_out_keys,
            KeyAction::Menu => &mut settings.menu_keys,
            KeyAction::Megazoom => &mut settings.megazoom_keys,
        }
    }
}

/// A button, with what it looked like last frame so a release over it counts as one click.
struct Clickable {
    button: Weak,
    was_pressed: bool,
}

impl Clickable {
    fn new(button: Obj) -> Self {
        Self { button: Weak::new(button), was_pressed: false }
    }

    fn held(&mut self, w: &mut Widgets) -> bool {
        let pressed = self.button.get().is_some_and(|button| w.pressed(button));
        self.was_pressed = pressed;
        pressed
    }

    fn clicked(&mut self, w: &mut Widgets) -> bool {
        let before = self.was_pressed;
        let now = self.held(w);
        before && !now
    }
}

struct Labeled {
    clickable: Clickable,
    text: Weak,
}

enum Kind {
    Switch { toggle: Toggle, off: Labeled, on: Labeled },
    Cycle { cycle: Cycle, left: Clickable, right: Clickable, text: Weak },
    /// `value` shows the number and is clicked to type one in.
    Slider { number: Number, slider: Weak, value: Labeled, last: f32 },
    Group { group: usize, pill: Labeled, banner: Weak, edge: Weak, count: Weak, rows: Vec<Weak>, members: Vec<Toggle> },
    /// A sub-group card inside Item pickups. Its pill switches all of its items at once.
    PickupCard { kind: usize, open: bool, button: Labeled, pill: Labeled, banner: Weak, edge: Weak, count: Weak, items: Weak, members: Vec<Toggle> },
    /// A card of the Icon zoom tab. `share` is the row that only counts in Relative mode.
    KeepCard { index: usize, open: bool, button: Labeled, banner: Weak, edge: Weak, items: Weak, share: Weak },
    Key { action: KeyAction, button: Labeled },
    /// A one-off action, asked to be clicked twice so it is not done by accident.
    Command { command: Command, button: Labeled, armed_until: Option<Instant> },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    ClearTerrainCache,
}

impl Command {
    fn label(self) -> &'static str {
        match self {
            Command::ClearTerrainCache => "Clear",
        }
    }
}

struct Control {
    tab: usize,
    kind: Kind,
}

struct Window {
    widget: Weak,
    tree: Weak,
    root: Weak,
    backdrop: Weak,
    panel: Weak,
    tabs: Vec<Labeled>,
    pages: Vec<Weak>,
    current: usize,
    footer: Vec<(Clickable, Action)>,
    controls: Vec<Control>,
    listening: Option<usize>,
    icons: Vec<(Weak, String)>,
    edit: Option<Edit>,
    next_input: Instant,
    /// The slider last moved or clicked, which the arrow keys adjust.
    active: Option<usize>,
    /// Digits typed into the active slider's value box.
    typing: Option<String>,
    repeat: Option<(u8, Instant)>,
    mouse_was_held: bool,
    /// Updates run since the window was shown, counted until it is activated.
    shown_for: u32,
    activated: bool,
    /// A game screen (chat, a game menu) opened over the window, which is hidden and leaves input alone until it closes.
    stepped_aside: bool,
    /// How many pickup types the settings had when the Item pickups rows were last brought up to date.
    pickup_count: usize,
    search: String,
    search_focused: bool,
    search_box: Option<Labeled>,
    /// The search the rows were last filtered for, None when they need filtering again.
    search_applied: Option<String>,
    search_rows: Vec<SearchRow>,
    search_cards: Vec<SearchCard>,
    /// Text that only makes sense on its own tab, hidden while searching.
    notes: Vec<Weak>,
}

/// A settings row, found by its label. `parent` is the page or card it sits in.
struct SearchRow {
    text: String,
    row: Weak,
    parent: Weak,
}

/// A card, found by its title, which shows all its rows. `items` holds its rows, `parent` is where it sits.
struct SearchCard {
    text: String,
    edge: Weak,
    items: Weak,
    parent: Weak,
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Edit,
    Reset,
    Close,
    Save,
    Cancel,
}

struct Edit {
    layer: Weak,
    area: Clickable,
    area_slot: Weak,
    handle: Clickable,
    handle_slot: Weak,
    edges: Vec<Weak>,
    buttons: Vec<(Clickable, Action)>,
    before: (f64, f64, f64),
    drag: Option<Drag>,
}

#[derive(Clone, Copy)]
struct Drag {
    resize: bool,
    mouse: Vec2,
    left: f64,
    top: f64,
    size: f64,
}

/// Whether a frame of menu work changed the settings.
#[derive(Default)]
struct Outcome {
    changed: bool,
}

/// The in-game settings window and the minimap move and resize mode.
pub struct Menu {
    w: Widgets,
    window: Option<Window>,
    toggle_requested: bool,
    command: Option<Command>,
}

impl Menu {
    pub fn new() -> Result<Self, String> {
        Ok(Self { w: Widgets::resolve()?, window: None, toggle_requested: false, command: None })
    }

    /// A command clicked in the menu, once.
    pub fn take_command(&mut self) -> Option<Command> {
        self.command.take()
    }

    pub fn widgets(&mut self) -> &mut Widgets {
        &mut self.w
    }

    /// Whether a binding is being captured, or a number or a search typed, so bound actions should not run.
    pub fn capturing_key(&self) -> bool {
        self.window.as_ref().is_some_and(|window| window.listening.is_some() || window.typing.is_some() || window.search_focused)
    }

    /// Keys to watch while the window is open, on top of the bound ones.
    pub fn watched_keys(&self) -> Vec<u8> {
        let Some(window) = &self.window else { return Vec::new() };
        let mut watched: Vec<u8> = DIGIT_KEYS.chain(NUMPAD_KEYS).chain([keys::BACKSPACE]).collect();
        if window.listening.is_some() {
            watched.extend(settings::bindable_keys());
        }
        if window.search_focused {
            watched.extend((b'A'..=b'Z').chain([SPACE]));
        }
        watched
    }

    /// Opens or closes on the next update, where the player controller is at hand.
    pub fn toggle(&mut self) {
        self.toggle_requested = true;
    }

    /// Gives input back to the game, then takes the window down. In this order: Slate keeps a focus path
    /// into the window until input is handed back, and removing the window first crashes the game.
    fn close(&mut self, controller: Obj) {
        let Some(window) = self.window.take() else { return };
        if let Some(widget) = window.widget.get().filter(|_| window.activated) {
            self.w.activate(widget, false);
        }
        self.w.release_input(controller);
        if let Some(widget) = window.widget.get() {
            crate::ue::set_bool_property(widget, "bIsFocusable", false);
            self.w.visibility(widget, widgets::COLLAPSED);
            self.w.remove(widget);
        }
        host::info("settings menu closed");
    }

    /// The world is going away: hand input back while the controller still exists.
    pub fn world_unload(&mut self, controller: Option<Obj>) {
        self.toggle_requested = false;
        match controller {
            Some(controller) => self.close(controller),
            None => self.window = None,
        }
    }

    /// Runs the menu for a frame. Returns true when it changed the settings.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        world: Obj,
        controller: Obj,
        settings: &mut Settings,
        keys: &Keys,
        assets: &mut Assets,
        content: &mut MenuContent<'_>,
        screen_open: bool,
    ) -> bool {
        let mut outcome = Outcome::default();
        let stepped_aside = self.window.as_ref().is_some_and(|window| window.stepped_aside);
        if std::mem::take(&mut self.toggle_requested) && !stepped_aside {
            if self.window.is_some() {
                self.close(controller);
                return false;
            }
            match self.build(world, controller, settings, content) {
                Ok(window) => {
                    self.window = Some(window);
                    host::info("settings menu opened");
                }
                Err(reason) => {
                    self.w.release_input(controller);
                    host::warning(&format!("settings menu could not open: {reason}"));
                }
            }
        }
        let Some(mut window) = self.window.take() else { return false };
        let Some(widget) = window.widget.get() else {
            self.w.release_input(controller);
            return false;
        };
        if screen_open != window.stepped_aside {
            self.step_aside(&mut window, widget, settings, screen_open);
        }
        if window.stepped_aside {
            self.window = Some(window);
            return false;
        }
        // Activated once it has been drawn: CommonUI picks the top window by the layer it last painted on.
        if !window.activated {
            window.shown_for += 1;
            if window.shown_for > 2 {
                if !self.w.activate(widget, true) {
                    host::warning("settings menu is a plain widget, so the game's UI keys (Enter for chat) still reach the HUD");
                }
                window.activated = true;
            }
        }
        // Reapplying input takes focus back to the window, which drops a slider or drag the mouse is holding.
        if Instant::now() >= window.next_input && !keys.mouse_held() {
            window.next_input = Instant::now() + INPUT_EVERY;
            self.w.take_input(controller, widget);
        }
        self.add_new_pickups(&mut window, settings, content);
        self.load_icons(&mut window, world, assets);

        let mut close = false;
        if window.edit.is_some() {
            close = self.update_edit(&mut window, world, settings, keys, &mut outcome);
        } else if let Some(index) = window.listening {
            if keys.plain_pressed(keys::ESCAPE) {
                window.listening = None;
                self.refresh(&mut window, settings);
            } else if let Some(bind) = keys.captured(&settings::bindable_keys()) {
                if let Kind::Key { action, .. } = window.controls[index].kind {
                    *action.binds_mut(settings) = vec![bind];
                    outcome.changed = true;
                }
                window.listening = None;
                self.refresh(&mut window, settings);
            }
        } else {
            close = self.update_window(&mut window, world, settings, keys, &mut outcome);
        }

        self.window = Some(window);
        if close {
            self.close(controller);
        }
        outcome.changed
    }

    fn update_window(&mut self, window: &mut Window, world: Obj, settings: &mut Settings, keys: &Keys, outcome: &mut Outcome) -> bool {
        let w = &mut self.w;
        let mut action = None;
        let mut changed = false;
        let mouse_down = keys.mouse_held() && !window.mouse_was_held;
        window.mouse_was_held = keys.mouse_held();
        // What to do with the typed digits this frame: Some(true) applies them, Some(false) drops them.
        let mut finish_typing = None;
        if let Some(typed) = window.typing.as_mut() {
            if keys.plain_pressed(keys::ESCAPE) {
                finish_typing = Some(false);
            } else if keys.plain_pressed(keys::ENTER) {
                finish_typing = Some(true);
            } else if keys.pressed(keys::BACKSPACE) {
                typed.pop();
                changed = true;
            } else if let Some(digit) = typed_digit(keys).filter(|_| typed.len() < MAX_DIGITS) {
                typed.push(digit);
                changed = true;
            }
        } else if window.search_focused {
            // While typing a search, Esc clears it (or stops typing once empty), and E and R are letters.
            if keys.plain_pressed(keys::ESCAPE) {
                if window.search.is_empty() {
                    window.search_focused = false;
                } else {
                    window.search.clear();
                }
                changed = true;
            } else if keys.plain_pressed(keys::ENTER) {
                window.search_focused = false;
                changed = true;
            } else if keys.pressed(keys::BACKSPACE) {
                window.search.pop();
                changed = true;
            } else if let Some(typed) = typed_char(keys).filter(|_| window.search.chars().count() < MAX_SEARCH) {
                window.search.push(typed);
                changed = true;
            }
        } else if keys.plain_pressed(keys::ESCAPE) {
            action = Some(Action::Close);
        } else if keys.plain_pressed(KEY_E) {
            action = Some(Action::Edit);
        } else if keys.plain_pressed(KEY_R) {
            action = Some(Action::Reset);
        } else if let Some(index) = window.active.filter(|&index| window.controls[index].tab == window.current) {
            if let Some((direction, coarse)) = arrow_press(&mut window.repeat, keys)
                && let Kind::Slider { number, slider, last, .. } = &mut window.controls[index].kind
                && let Some(slider) = slider.get()
            {
                let value = number.nudge(number.get(settings), direction, coarse);
                set_number(w, *number, settings, slider, last, value);
                changed = true;
            }
        }
        if let Some(apply) = finish_typing {
            end_typing(w, window, settings, apply);
            changed = true;
        }
        for (clickable, footer_action) in &mut window.footer {
            if clickable.clicked(w) {
                action = Some(*footer_action);
            }
        }
        let mut tab = None;
        for (index, button) in window.tabs.iter_mut().enumerate() {
            if button.clickable.clicked(w) {
                tab = Some(index);
            }
        }
        if let Some(search_box) = window.search_box.as_mut() {
            if search_box.clickable.clicked(w) {
                window.search_focused = true;
                changed = true;
            } else if window.search_focused && mouse_down && !search_box.clickable.was_pressed {
                window.search_focused = false;
                changed = true;
            }
        }

        let current = window.current;
        let searching = !window.search.is_empty();
        let mut listen = None;
        let mut ran = None;
        for (index, control) in window.controls.iter_mut().enumerate() {
            // A search shows rows from every tab, and they all take clicks.
            if control.tab != current && !searching {
                continue;
            }
            match &mut control.kind {
                Kind::Switch { toggle, off, on } => {
                    let (turn_off, turn_on) = (off.clickable.clicked(w), on.clickable.clicked(w));
                    let wanted = if turn_off { Some(false) } else if turn_on { Some(true) } else { None };
                    if let Some(wanted) = wanted.filter(|&wanted| wanted != toggle.get(settings)) {
                        toggle.set(settings, wanted);
                        // This can hide the slider the arrow keys adjust.
                        if matches!(toggle, Toggle::KeepSize(_)) {
                            window.active = None;
                        }
                        changed = true;
                    }
                }
                Kind::Cycle { cycle, left, right, .. } => {
                    let (back, forward) = (left.clicked(w), right.clicked(w));
                    if back || forward {
                        cycle.step(settings, forward);
                        if matches!(cycle, Cycle::KeepMode(_)) {
                            window.active = None;
                        }
                        changed = true;
                    }
                }
                Kind::Slider { number, slider, value, last } => {
                    let Some(slider) = slider.get() else { continue };
                    let value_clicked = value.clickable.clicked(w);
                    let typing_here = window.typing.is_some() && window.active == Some(index);
                    // Clicking anywhere but this value box applies what was typed into it.
                    if typing_here && (value_clicked || (mouse_down && !value.clickable.was_pressed)) {
                        if let Some(typed) = window.typing.take().and_then(|typed| typed.parse::<f32>().ok()) {
                            set_number(w, *number, settings, slider, last, typed);
                        }
                        changed = true;
                    } else if value_clicked {
                        window.active = Some(index);
                        window.typing = Some(String::new());
                        changed = true;
                    }
                    let dragged = w.slider_value(slider);
                    if (dragged - *last).abs() > 0.01 {
                        *last = dragged;
                        let snapped = number.snap(dragged);
                        number.set(settings, snapped);
                        if let Some(text) = value.text.get() {
                            w.set_text(text, &number.format(snapped));
                        }
                        if window.active != Some(index) {
                            window.active = Some(index);
                            changed = true;
                        }
                        outcome.changed = true;
                    }
                }
                Kind::Group { group, pill, .. } => {
                    if pill.clickable.clicked(w) {
                        settings.groups[*group] = !settings.groups[*group];
                        changed = true;
                    }
                }
                Kind::KeepCard { open, button, .. } => {
                    if button.clickable.clicked(w) {
                        *open = !*open;
                        window.active = None;
                        changed = true;
                    }
                }
                Kind::PickupCard { open, button, pill, members, .. } => {
                    if pill.clickable.clicked(w) {
                        let on = !members.iter().any(|member| member.get(settings));
                        for member in members.iter() {
                            member.set(settings, on);
                        }
                        changed = true;
                    }
                    if button.clickable.clicked(w) {
                        *open = !*open;
                        changed = true;
                    }
                }
                Kind::Key { button, .. } => {
                    if button.clickable.clicked(w) {
                        listen = Some(index);
                    }
                }
                Kind::Command { command, button, armed_until } => {
                    let now = Instant::now();
                    if armed_until.is_some_and(|until| now >= until) {
                        *armed_until = None;
                        changed = true;
                    }
                    if button.clickable.clicked(w) {
                        if armed_until.take().is_some() {
                            ran = Some(*command);
                        } else {
                            *armed_until = Some(now + CONFIRM_FOR);
                        }
                        changed = true;
                    }
                }
            }
        }
        if ran.is_some() {
            self.command = ran;
        }
        if let Some(index) = listen {
            window.listening = Some(index);
            changed = true;
        }

        // Picking a tab ends a search, and the page visibility follows in the refresh.
        if let Some(tab) = tab.filter(|&tab| tab != window.current || searching) {
            window.current = tab;
            window.search.clear();
            window.search_focused = false;
            window.search_applied = None;
            changed = true;
        }

        match action {
            Some(Action::Close) => return true,
            Some(Action::Reset) => {
                window.typing = None;
                let defaults = Settings::default();
                *settings = Settings {
                    toggle_keys: settings.toggle_keys.clone(),
                    zoom_in_keys: settings.zoom_in_keys.clone(),
                    zoom_out_keys: settings.zoom_out_keys.clone(),
                    menu_keys: settings.menu_keys.clone(),
                    pickups: settings.pickups.iter().map(|pickup| Pickup { shown: pickup.default_shown(), ..pickup.clone() }).collect(),
                    ..defaults
                };
                self.sync_sliders(window, settings);
                changed = true;
            }
            Some(Action::Edit) => {
                match self.build_edit(window, world, settings) {
                    Ok(edit) => window.edit = Some(edit),
                    Err(reason) => host::warning(&format!("move and resize mode could not start: {reason}")),
                }
                return false;
            }
            _ => {}
        }
        if changed {
            outcome.changed = true;
            self.refresh(window, settings);
        }
        false
    }

    /// Hides the window and leaves input to a game screen that opened over it, or brings it back once that closes.
    fn step_aside(&mut self, window: &mut Window, widget: Obj, settings: &Settings, aside: bool) {
        window.stepped_aside = aside;
        if aside {
            window.typing = None;
            window.listening = None;
            window.repeat = None;
            if window.activated {
                self.w.activate(widget, false);
                window.activated = false;
            }
            self.w.visibility(widget, widgets::COLLAPSED);
            host::info("a game screen opened over the settings menu, hiding it until that closes");
        } else {
            self.w.visibility(widget, widgets::VISIBLE);
            window.next_input = Instant::now();
            window.shown_for = 0;
            self.refresh(window, settings);
        }
    }

    fn sync_sliders(&mut self, window: &mut Window, settings: &Settings) {
        for control in &mut window.controls {
            if let Kind::Slider { number, slider, value: shown, last } = &mut control.kind {
                let value = number.get(settings);
                *last = value;
                if let Some(slider) = slider.get() {
                    self.w.set_slider(slider, value);
                }
                if let Some(text) = shown.text.get() {
                    self.w.set_text(text, &number.format(value));
                }
            }
        }
    }

    /// Pickup types that reach the settings while the window is open get their rows added to it.
    fn add_new_pickups(&mut self, window: &mut Window, settings: &Settings, content: &MenuContent) {
        if settings.pickups.len() == window.pickup_count {
            return;
        }
        window.pickup_count = settings.pickups.len();
        let Some(tree) = window.tree.get() else { return };
        let mut listed = Vec::new();
        for control in &window.controls {
            if let Kind::Group { group: PICKUPS_GROUP, members, .. } = &control.kind {
                listed.extend(members.iter().filter_map(|member| if let Toggle::Pickup(index) = member { Some(*index) } else { None }));
            }
        }
        let fresh: Vec<PickupRow> = (content.pickups)(settings).into_iter().filter(|(index, ..)| !listed.contains(index)).collect();
        if fresh.is_empty() {
            return;
        }
        if let Err(reason) = add_pickup_rows(&mut self.w, window, tree, settings, fresh) {
            host::warning(&format!("item pickup rows could not be added: {reason}"));
        }
        window.search_applied = None;
        self.refresh(window, settings);
    }

    fn load_icons(&mut self, window: &mut Window, world: Obj, assets: &mut Assets) {
        let w = &mut self.w;
        window.icons.retain(|(image, path)| {
            let Some(image) = image.get() else { return false };
            match assets.get(world, path) {
                Load::Ready(texture) => {
                    w.image_texture(image, texture);
                    w.visibility(image, widgets::HIT_TEST_INVISIBLE);
                    false
                }
                Load::Waiting => true,
                Load::Failed => false,
            }
        });
    }

    /// Brings every control's look in line with the settings.
    fn refresh(&mut self, window: &mut Window, settings: &Settings) {
        let w = &mut self.w;
        for (index, tab) in window.tabs.iter().enumerate() {
            let active = index == window.current;
            if let Some(button) = tab.clickable.button.get() {
                w.button_color(button, if active { ACCENT } else { TAB_IDLE });
            }
            if let Some(text) = tab.text.get() {
                w.text_color(text, if active { ON_ACCENT } else { DIM });
            }
        }
        if let Some(search_box) = &window.search_box {
            let label = match (window.search.is_empty(), window.search_focused) {
                (true, false) => "Search settings".to_owned(),
                (_, true) => format!("{}_", window.search),
                (false, false) => window.search.clone(),
            };
            if let Some(text) = search_box.text.get() {
                w.set_text(text, &label);
                w.text_color(text, if window.search_focused { ON_ACCENT } else if window.search.is_empty() { DIM } else { TEXT });
            }
            if let Some(button) = search_box.clickable.button.get() {
                w.button_color(button, if window.search_focused { ACCENT } else { OFF });
            }
        }
        if window.search_applied.as_ref() != Some(&window.search) {
            apply_search(w, window);
            window.search_applied = Some(window.search.clone());
        }
        let searching = !window.search.is_empty();
        for (index, control) in window.controls.iter().enumerate() {
            match &control.kind {
                Kind::Switch { toggle, off, on } => {
                    let state = toggle.get(settings);
                    paint_choice(w, off, !state);
                    paint_choice(w, on, state);
                }
                Kind::Cycle { cycle, text, .. } => {
                    if let Some(text) = text.get() {
                        w.set_text(text, cycle.label(settings));
                    }
                }
                Kind::Slider { number, value, .. } => {
                    let active = window.active == Some(index);
                    let typed = window.typing.as_ref().filter(|_| active);
                    if let Some(text) = value.text.get() {
                        let label = typed.map_or_else(|| number.format(number.get(settings)), |typed| format!("{typed}_"));
                        w.set_text(text, &label);
                        w.text_color(text, if typed.is_some() { ON_ACCENT } else if active { ACCENT } else { TEXT });
                    }
                    if let Some(button) = value.clickable.button.get() {
                        w.button_color(button, if typed.is_some() { ACCENT } else { OFF });
                    }
                }
                Kind::Group { group, pill, banner, edge, count, rows, members, .. } => {
                    let on = settings.groups[*group];
                    paint_choice(w, pill, on);
                    if let Some(text) = pill.text.get() {
                        w.set_text(text, if on { "ON" } else { "OFF" });
                    }
                    paint_card(w, *banner, *edge, on);
                    let shown = members.iter().filter(|member| member.get(settings)).count();
                    if let Some(count) = count.get() {
                        let text = match (on, members.len()) {
                            (false, _) => "Whole category hidden".to_string(),
                            (true, 0) => "The item list is still being read from the game".to_string(),
                            (true, total) => format!("{shown} of {total} types shown"),
                        };
                        w.set_text(count, &text);
                    }
                    for row in rows.iter().filter_map(|row| row.get()) {
                        w.opacity(row, if on { 1.0 } else { MUTED_ROW });
                    }
                }
                Kind::KeepCard { index, open, button, banner, edge, items, share } => {
                    let rule = settings.keep_size[*index];
                    paint_card(w, *banner, *edge, rule.keep);
                    if let Some(text) = button.text.get() {
                        w.set_text(text, if *open { "-" } else { "+" });
                    }
                    // Hidden, not collapsed, so OFF and ON stay where they are.
                    if let Some(button) = button.clickable.button.get() {
                        w.visibility(button, if rule.keep { widgets::VISIBLE } else { widgets::HIDDEN });
                    }
                    // A search opens the cards it finds rows in.
                    let parts = [(items, *open && rule.keep), (share, rule.relative)];
                    for (part, shown) in parts.into_iter().skip(usize::from(searching)) {
                        if let Some(part) = part.get() {
                            w.visibility(part, if shown { widgets::SELF_HIT_TEST_INVISIBLE } else { widgets::COLLAPSED });
                        }
                    }
                }
                Kind::PickupCard { open, button, pill, banner, edge, count, items, members, .. } => {
                    let shown = members.iter().filter(|member| member.get(settings)).count();
                    paint_card(w, *banner, *edge, shown > 0);
                    paint_choice(w, pill, shown > 0);
                    if let Some(text) = pill.text.get() {
                        w.set_text(text, if shown == 0 { "OFF" } else if shown == members.len() { "ON" } else { "SOME" });
                    }
                    if let Some(text) = count.get() {
                        w.set_text(text, &format!("{shown} of {} shown", members.len()));
                    }
                    if let Some(text) = button.text.get() {
                        w.set_text(text, if *open { "-" } else { "+" });
                    }
                    if let Some(edge) = edge.get().filter(|_| members.is_empty() || !searching) {
                        w.visibility(edge, if members.is_empty() { widgets::COLLAPSED } else { widgets::SELF_HIT_TEST_INVISIBLE });
                    }
                    if let Some(items) = items.get().filter(|_| !searching) {
                        w.visibility(items, if *open { widgets::SELF_HIT_TEST_INVISIBLE } else { widgets::COLLAPSED });
                    }
                }
                Kind::Key { action, button } => {
                    let listening = window.listening == Some(index);
                    let label = if listening {
                        "Press a key (Esc cancels)".to_string()
                    } else {
                        settings::format_keys(action.binds(settings))
                    };
                    if let Some(text) = button.text.get() {
                        w.set_text(text, &label);
                        w.text_color(text, if listening { ON_ACCENT } else { TEXT });
                    }
                    if let Some(button) = button.clickable.button.get() {
                        w.button_color(button, if listening { ACCENT } else { OFF });
                    }
                }
                Kind::Command { command, button, armed_until } => {
                    let armed = armed_until.is_some();
                    if let Some(text) = button.text.get() {
                        w.set_text(text, if armed { "Click again to clear" } else { command.label() });
                        w.text_color(text, if armed { ON_ACCENT } else { TEXT });
                    }
                    if let Some(button) = button.clickable.button.get() {
                        w.button_color(button, if armed { ACCENT } else { OFF });
                    }
                }
            }
        }
    }

    fn build(
        &mut self,
        world: Obj,
        controller: Obj,
        settings: &Settings,
        content: &mut MenuContent,
    ) -> Result<Window, String> {
        let w = &mut self.w;
        let (widget, tree, root) = w.window(world, controller, true)?;

        let backdrop = w.border(tree, BACKDROP, Margin::default())?;
        w.canvas_fill(root, backdrop, 0)?;

        let panel = w.border(tree, PANEL, Margin::default())?;
        let window_box = w.sized(tree, panel, Some(WINDOW_SIZE.x as f32), Some(WINDOW_SIZE.y as f32))?;
        let slot = w.canvas_add(root, window_box, Vec2 { x: 0.5, y: 0.5 }, 1)?;
        w.place(slot, Vec2::default(), None);

        let column = w.make(w.vbox_class, tree)?;
        w.put(panel, column)?;

        let mut window = Window {
            widget: Weak::new(widget),
            tree: Weak::new(tree),
            root: Weak::new(root),
            backdrop: Weak::new(backdrop),
            panel: Weak::new(window_box),
            tabs: Vec::new(),
            pages: Vec::new(),
            current: 0,
            footer: Vec::new(),
            controls: Vec::new(),
            listening: None,
            icons: Vec::new(),
            edit: None,
            next_input: Instant::now(),
            active: None,
            typing: None,
            repeat: None,
            mouse_was_held: false,
            shown_for: 0,
            activated: false,
            stepped_aside: false,
            pickup_count: settings.pickups.len(),
            search: String::new(),
            search_focused: false,
            search_box: None,
            search_applied: Some(String::new()),
            search_rows: Vec::new(),
            search_cards: Vec::new(),
            notes: Vec::new(),
        };

        // Header: title and tabs.
        let header = w.border(tree, HEADER, Margin::xy(20.0, 12.0))?;
        w.vbox_add(column, header, Place::auto())?;
        let header_row = w.make(w.hbox_class, tree)?;
        w.put(header, header_row)?;
        let title = w.text(tree, "SimpleMiniMap", 20, TEXT, true)?;
        w.hbox_add(header_row, title, Place::auto().pad(Margin { right: 28.0, ..Margin::default() }))?;
        for name in TABS {
            let tab = labeled_button(w, tree, name, 15, TAB_IDLE, Some(130.0), Some(36.0))?;
            w.hbox_add(header_row, tab.outer, Place::auto().pad(Margin { right: 8.0, ..Margin::default() }))?;
            window.tabs.push(tab.labeled());
        }

        let search = labeled_button(w, tree, "", 15, OFF, None, Some(36.0))?;
        w.vbox_add(column, search.outer, Place::auto().pad(Margin { left: 20.0, top: 12.0, right: 20.0, bottom: 0.0 }))?;
        window.search_box = Some(search.labeled());

        // Pages, one per tab, in a scroll box.
        let scroll = w.make(w.scroll_class, tree)?;
        w.vbox_add(column, scroll, Place::fill().pad(Margin::xy(20.0, 10.0)))?;
        let mut pages = Vec::new();
        for index in 0..TABS.len() {
            let page = w.make(w.vbox_class, tree)?;
            w.put(scroll, page)?;
            w.visibility(page, if index == 0 { widgets::SELF_HIT_TEST_INVISIBLE } else { widgets::COLLAPSED });
            pages.push(page);
            window.pages.push(Weak::new(page));
        }

        // Minimap tab.
        let page = pages[0];
        add_switch(w, &mut window, tree, page, 0, "Show minimap", Toggle::Enabled, None)?;
        add_switch(w, &mut window, tree, page, 0, "Show settings hint under the minimap", Toggle::ShowHint, None)?;
        add_cycle(w, &mut window, tree, page, 0, "Corner", Cycle::Corner)?;
        add_slider(w, &mut window, tree, page, 0, "Size", Number::Size, settings)?;
        add_slider(w, &mut window, tree, page, 0, "Opacity", Number::Opacity, settings)?;
        add_slider(w, &mut window, tree, page, 0, "Zoom", Number::Zoom, settings)?;
        add_slider(w, &mut window, tree, page, 0, "Zoom in dungeons", Number::DungeonZoom, settings)?;
        add_slider(w, &mut window, tree, page, 0, "Icon size", Number::IconScale, settings)?;
        add_switch(w, &mut window, tree, page, 0, "Scale icons with zoom", Toggle::IconZoom, None)?;
        add_slider(w, &mut window, tree, page, 0, "How much icons follow the zoom", Number::IconZoomStrength, settings)?;
        add_slider(w, &mut window, tree, page, 0, "Landmark icon size", Number::LandmarkScale, settings)?;
        add_switch(w, &mut window, tree, page, 0, "Dark backing behind landmarks", Toggle::LandmarkBacking, None)?;
        add_switch(w, &mut window, tree, page, 0, "Show nearby teleporters at the edge", Toggle::EdgePins, None)?;
        add_slider(w, &mut window, tree, page, 0, "Roundness", Number::Roundness, settings)?;
        add_switch(w, &mut window, tree, page, 0, "Rotate with the camera", Toggle::RotateWithCamera, None)?;
        add_switch(w, &mut window, tree, page, 0, "Show where the camera looks", Toggle::ViewCone, None)?;
        add_switch(w, &mut window, tree, page, 0, "Zoom out while moving fast", Toggle::AutoZoom, None)?;
        add_slider(w, &mut window, tree, page, 0, "Megazoom range", Number::Megazoom, settings)?;
        add_switch(w, &mut window, tree, page, 0, "Hide while in your base", Toggle::HideInBase, None)?;
        add_cycle(w, &mut window, tree, page, 0, "Rendered terrain in the overworld", Cycle::OverworldTerrain)?;
        add_cycle(w, &mut window, tree, page, 0, "Rendered terrain in dungeons", Cycle::DungeonTerrain)?;
        add_switch(w, &mut window, tree, page, 0, "Color terrain like the game's map", Toggle::MapColors, None)?;
        add_switch(w, &mut window, tree, page, 0, "Save rendered terrain between sessions", Toggle::TerrainCache, None)?;
        add_command(w, &mut window, tree, page, 0, "Saved terrain", Command::ClearTerrainCache)?;
        add_switch(w, &mut window, tree, page, 0, "Clouds over unexplored areas", Toggle::FogOfWar, None)?;
        add_switch(w, &mut window, tree, page, 0, "Show markers in unexplored areas", Toggle::MarkersInFog, None)?;

        // Markers tab: one card per group.
        let page = pages[1];
        for (group, (_, label)) in GROUPS.iter().enumerate() {
            add_group(w, &mut window, tree, page, group, label, settings, content)?;
        }

        // Icon zoom tab: one card per marker type.
        let page = pages[ICON_ZOOM_TAB];
        let note = "ON keeps an icon's size while the rest shrink as you zoom out, + shows more options.\nNeeds \"Scale icons with zoom\" in the Minimap tab.";
        let note = w.text(tree, note, 12, DIM, false)?;
        w.vbox_add(page, note, Place::auto())?;
        window.notes.push(Weak::new(note));
        for (index, (_, label, _)) in KEEP_SIZE_TYPES.iter().enumerate() {
            add_keep_size(w, &mut window, tree, page, index, label, settings)?;
        }

        // Keys tab.
        let page = pages[KEYS_TAB];
        add_key(w, &mut window, tree, page, "Show or hide the minimap", KeyAction::Toggle)?;
        add_key(w, &mut window, tree, page, "Zoom in", KeyAction::ZoomIn)?;
        add_key(w, &mut window, tree, page, "Zoom out", KeyAction::ZoomOut)?;
        add_key(w, &mut window, tree, page, "Megazoom on or off", KeyAction::Megazoom)?;
        add_key(w, &mut window, tree, page, "Open this menu", KeyAction::Menu)?;

        // Footer.
        let footer = w.border(tree, HEADER, Margin::xy(20.0, 10.0))?;
        w.vbox_add(column, footer, Place::auto())?;
        let footer_row = w.make(w.hbox_class, tree)?;
        w.put(footer, footer_row)?;
        let spacer = w.make(w.hbox_class, tree)?;
        w.hbox_add(footer_row, spacer, Place::fill())?;
        for (label, action) in [("E   Move and resize", Action::Edit), ("R   Reset to defaults", Action::Reset), ("Esc   Close", Action::Close)] {
            let button = labeled_button(w, tree, label, 14, OFF, None, Some(34.0))?;
            w.hbox_add(footer_row, button.outer, Place::auto().pad(Margin { left: 10.0, ..Margin::default() }))?;
            window.footer.push((Clickable::new(button.button), action));
        }

        w.show_on_screen(widget, Z_MENU);
        crate::ue::set_bool_property(widget, "bIsFocusable", true);
        w.visibility(widget, widgets::VISIBLE);
        w.take_input(controller, widget);
        self.refresh(&mut window, settings);
        Ok(window)
    }

    fn update_edit(&mut self, window: &mut Window, world: Obj, settings: &mut Settings, keys: &Keys, outcome: &mut Outcome) -> bool {
        let w = &mut self.w;
        let Some(edit) = window.edit.as_mut() else { return false };
        let screen = w.screen(world);
        let mouse = w.mouse(world);

        let mut action = None;
        if keys.plain_pressed(keys::ESCAPE) {
            action = Some(Action::Cancel);
        } else if keys.plain_pressed(keys::ENTER) {
            action = Some(Action::Save);
        }
        for (clickable, button_action) in &mut edit.buttons {
            if clickable.clicked(w) {
                action = Some(*button_action);
            }
        }

        let area_held = edit.area.held(w);
        let handle_held = edit.handle.held(w);
        let (left, top) = frame_origin(settings, screen);
        match edit.drag {
            None if handle_held || area_held => {
                edit.drag = Some(Drag { resize: handle_held, mouse, left, top, size: settings.size });
            }
            Some(drag) if (drag.resize && handle_held) || (!drag.resize && area_held) => {
                let (dx, dy) = (mouse.x - drag.mouse.x, mouse.y - drag.mouse.y);
                if drag.resize {
                    let room = (screen.x - drag.left).min(screen.y - drag.top);
                    let size = (drag.size + dx.max(dy)).clamp(SIZE_RANGE.0, SIZE_RANGE.1.min(room.max(SIZE_RANGE.0)));
                    settings.size = size.round();
                    set_origin(settings, screen, drag.left, drag.top);
                } else {
                    let left = (drag.left + dx).clamp(0.0, (screen.x - settings.size).max(0.0));
                    let top = (drag.top + dy).clamp(0.0, (screen.y - settings.size).max(0.0));
                    set_origin(settings, screen, left, top);
                }
                outcome.changed = true;
            }
            Some(_) => edit.drag = None,
            None => {}
        }
        place_edit_layer(w, edit, settings, screen);

        match action {
            Some(Action::Cancel) => {
                (settings.offset_x, settings.offset_y, settings.size) = edit.before;
                outcome.changed = true;
            }
            Some(Action::Save) => {}
            _ => return false,
        }
        if let Some(layer) = edit.layer.get() {
            w.remove(layer);
        }
        window.edit = None;
        // The backdrop catches clicks so they do not reach the game; the panel only passes them to its controls.
        if let Some(backdrop) = window.backdrop.get() {
            w.visibility(backdrop, widgets::VISIBLE);
        }
        if let Some(panel) = window.panel.get() {
            w.visibility(panel, widgets::SELF_HIT_TEST_INVISIBLE);
        }
        self.sync_sliders(window, settings);
        false
    }

    fn build_edit(&mut self, window: &mut Window, world: Obj, settings: &Settings) -> Result<Edit, String> {
        let w = &mut self.w;
        let (Some(tree), Some(root)) = (window.tree.get(), window.root.get()) else { return Err("menu is gone".into()) };
        for widget in [window.backdrop.get(), window.panel.get()].into_iter().flatten() {
            w.visibility(widget, widgets::COLLAPSED);
        }

        let layer = w.make(w.canvas_class, tree)?;
        w.canvas_fill(root, layer, 5)?;

        let area = w.button(tree, DRAG_AREA)?;
        let area_slot = w.canvas_add(layer, area, Vec2::default(), 1)?;
        let mut edges = Vec::new();
        for _ in 0..4 {
            let edge = w.border(tree, OUTLINE, Margin::default())?;
            let slot = w.canvas_add(layer, edge, Vec2::default(), 2)?;
            w.visibility(edge, widgets::HIT_TEST_INVISIBLE);
            edges.push(Weak::new(slot));
        }
        let handle = w.button(tree, ACCENT)?;
        let handle_slot = w.canvas_add(layer, handle, Vec2::default(), 3)?;

        let bar = w.border(tree, PANEL, Margin::xy(20.0, 10.0))?;
        let bar_slot = w.canvas_add(layer, bar, Vec2 { x: 0.5, y: 1.0 }, 4)?;
        w.place(bar_slot, Vec2 { x: 0.0, y: -40.0 }, None);
        let row = w.make(w.hbox_class, tree)?;
        w.put(bar, row)?;
        for hint in ["Drag the minimap to move it", "Drag the corner square to resize it"] {
            let text = w.text(tree, hint, 14, DIM, false)?;
            w.hbox_add(row, text, Place::auto().pad(Margin { right: 24.0, ..Margin::default() }))?;
        }
        let mut buttons = Vec::new();
        for (label, action) in [("Enter   Save", Action::Save), ("Esc   Cancel", Action::Cancel)] {
            let button = labeled_button(w, tree, label, 14, OFF, None, Some(34.0))?;
            w.hbox_add(row, button.outer, Place::auto().pad(Margin { left: 10.0, ..Margin::default() }))?;
            buttons.push((Clickable::new(button.button), action));
        }

        let mut edit = Edit {
            layer: Weak::new(layer),
            area: Clickable::new(area),
            area_slot: Weak::new(area_slot),
            handle: Clickable::new(handle),
            handle_slot: Weak::new(handle_slot),
            edges,
            buttons,
            before: (settings.offset_x, settings.offset_y, settings.size),
            drag: None,
        };
        let screen = w.screen(world);
        place_edit_layer(w, &mut edit, settings, screen);
        Ok(edit)
    }
}

fn group_members(group: usize) -> impl Iterator<Item = usize> {
    CATEGORIES
        .iter()
        .enumerate()
        .filter(move |(_, category)| category.group == Some(group))
        .map(|(index, _)| index)
}

/// A letter, digit or space typed into the search.
fn typed_char(keys: &Keys) -> Option<char> {
    if let Some(letter) = (b'A'..=b'Z').find(|&key| keys.pressed(key)) {
        return Some(char::from(letter.to_ascii_lowercase()));
    }
    if keys.pressed(SPACE) {
        return Some(' ');
    }
    typed_digit(keys)
}

/// Shows only the rows whose label holds the search, from every tab, and the cards they sit in. A card whose
/// title holds it shows all its rows. With no search, every page but the current one is hidden again.
fn apply_search(w: &mut Widgets, window: &Window) {
    let query = window.search.to_lowercase();
    let searching = !query.is_empty();
    let visible = |shown: bool| if shown { widgets::SELF_HIT_TEST_INVISIBLE } else { widgets::COLLAPSED };
    for (index, page) in window.pages.iter().enumerate() {
        if let Some(page) = page.get() {
            w.visibility(page, visible(searching || index == window.current));
        }
    }
    for note in window.notes.iter().filter_map(|note| note.get()) {
        w.visibility(note, visible(!searching));
    }
    let cards = &window.search_cards;
    let card_of: HashMap<Weak, usize> = cards.iter().enumerate().map(|(index, card)| (card.items, index)).collect();
    let chain = |mut container: Weak| {
        let mut found = Vec::new();
        while let Some(&card) = card_of.get(&container) {
            found.push(card);
            container = cards[card].parent;
        }
        found
    };
    let titled: Vec<bool> = cards.iter().map(|card| searching && card.text.contains(&query)).collect();
    let mut shown_cards = vec![!searching; cards.len()];
    for (index, card) in cards.iter().enumerate().filter(|&(index, _)| titled[index]) {
        shown_cards[index] = true;
        for outer in chain(card.parent) {
            shown_cards[outer] = true;
        }
    }
    for row in &window.search_rows {
        let around = chain(row.parent);
        let shown = !searching || row.text.contains(&query) || around.iter().any(|&card| titled[card]);
        if let Some(widget) = row.row.get() {
            w.visibility(widget, visible(shown));
        }
        if shown && searching {
            for card in around {
                shown_cards[card] = true;
            }
        }
    }
    for (card, shown) in cards.iter().zip(shown_cards) {
        for part in [card.edge, card.items] {
            if let Some(part) = part.get() {
                w.visibility(part, visible(shown));
            }
        }
    }
}

fn typed_digit(keys: &Keys) -> Option<char> {
    let key = DIGIT_KEYS.chain(NUMPAD_KEYS).find(|&key| keys.pressed(key))?;
    let digit = if NUMPAD_KEYS.contains(&key) { key - NUMPAD_KEYS.start() } else { key - DIGIT_KEYS.start() };
    char::from_digit(u32::from(digit), 10)
}

/// Left or right this frame, with key repeat while held: the direction, and whether Shift asks for a whole step.
fn arrow_press(repeat: &mut Option<(u8, Instant)>, keys: &Keys) -> Option<(f32, bool)> {
    let now = Instant::now();
    let key = if let Some(key) = [keys::LEFT, keys::RIGHT].into_iter().find(|&key| keys.pressed(key)) {
        *repeat = Some((key, now + REPEAT_DELAY));
        key
    } else {
        let (key, at) = (*repeat)?;
        if !keys.held(key) {
            *repeat = None;
            return None;
        }
        if now < at {
            return None;
        }
        *repeat = Some((key, now + REPEAT_EVERY));
        key
    };
    let coarse = match keys.modifiers() {
        0 => false,
        MODIFIER_SHIFT => true,
        _ => return None,
    };
    Some((if key == keys::RIGHT { 1.0 } else { -1.0 }, coarse))
}

fn set_number(w: &mut Widgets, number: Number, settings: &mut Settings, slider: Obj, last: &mut f32, value: f32) {
    number.set(settings, value);
    let value = number.get(settings);
    w.set_slider(slider, value);
    *last = value;
}

/// Leaves the typing box, setting its slider to the typed number when `apply` is true.
fn end_typing(w: &mut Widgets, window: &mut Window, settings: &mut Settings, apply: bool) {
    let Some(typed) = window.typing.take() else { return };
    let (Some(index), true, Ok(value)) = (window.active, apply, typed.parse::<f32>()) else { return };
    if let Kind::Slider { number, slider, last, .. } = &mut window.controls[index].kind
        && let Some(slider) = slider.get()
    {
        set_number(w, *number, settings, slider, last, value);
    }
}

fn paint_choice(w: &mut Widgets, choice: &Labeled, active: bool) {
    if let Some(button) = choice.clickable.button.get() {
        w.button_color(button, if active { ACCENT } else { OFF });
    }
    if let Some(text) = choice.text.get() {
        w.text_color(text, if active { ON_ACCENT } else { OFF_TEXT });
    }
}

fn paint_card(w: &mut Widgets, banner: Weak, edge: Weak, on: bool) {
    if let Some(banner) = banner.get() {
        w.border_color(banner, if on { BANNER } else { BANNER_OFF });
    }
    if let Some(edge) = edge.get() {
        w.border_color(edge, if on { CARD_EDGE } else { CARD_EDGE_OFF });
    }
}

/// A button holding a centred label, wrapped in a size box.
struct LabeledButton {
    outer: Obj,
    button: Obj,
    text: Obj,
}

impl LabeledButton {
    fn labeled(&self) -> Labeled {
        Labeled { clickable: Clickable::new(self.button), text: Weak::new(self.text) }
    }
}

fn labeled_button(
    w: &mut Widgets,
    tree: Obj,
    label: &str,
    size: i32,
    color: LinearColor,
    width: Option<f32>,
    height: Option<f32>,
) -> Result<LabeledButton, String> {
    let button = w.button(tree, color)?;
    let text = w.text(tree, label, size, TEXT, true)?;
    w.center_text(text);
    w.put(button, text)?;
    let outer = w.sized(tree, button, width, height)?;
    Ok(LabeledButton { outer, button, text })
}

/// A settings row: label on the left, the control on the right. Returns the row and the control's box.
fn row(w: &mut Widgets, window: &mut Window, tree: Obj, page: Obj, label: &str, icon: Option<Obj>, indent: f32) -> Result<(Obj, Obj), String> {
    let border = w.border(tree, ROW, Margin::xy(14.0, 6.0))?;
    w.vbox_add(page, border, Place::auto().pad(Margin { left: indent, top: 3.0, ..Margin::default() }))?;
    let line = w.make(w.hbox_class, tree)?;
    w.put(border, line)?;
    if let Some(icon) = icon {
        let sized = w.sized(tree, icon, Some(26.0), Some(26.0))?;
        w.hbox_add(line, sized, Place::auto().pad(Margin { right: 10.0, ..Margin::default() }).align(START, CENTER))?;
    }
    let text = w.text(tree, label, 15, TEXT, false)?;
    w.hbox_add(line, text, Place::fill().align(FILL, CENTER))?;
    let control = w.make(w.hbox_class, tree)?;
    let sized = w.sized(tree, control, Some(CONTROL_WIDTH), Some(34.0))?;
    w.hbox_add(line, sized, Place::auto().align(END, CENTER))?;
    window.search_rows.push(SearchRow { text: label.to_lowercase(), row: Weak::new(border), parent: Weak::new(page) });
    Ok((border, control))
}

#[allow(clippy::too_many_arguments)]
fn add_switch(
    w: &mut Widgets,
    window: &mut Window,
    tree: Obj,
    page: Obj,
    tab: usize,
    label: &str,
    toggle: Toggle,
    icon: Option<(Obj, f32)>,
) -> Result<Obj, String> {
    let (icon, indent) = icon.map_or((None, 0.0), |(icon, indent)| (Some(icon), indent));
    let (row_border, control) = row(w, window, tree, page, label, icon, indent)?;
    add_off_on(w, window, tree, control, tab, toggle)?;
    Ok(row_border)
}

/// The OFF and ON buttons of a switch, sharing the width of `line`.
fn add_off_on(w: &mut Widgets, window: &mut Window, tree: Obj, line: Obj, tab: usize, toggle: Toggle) -> Result<(), String> {
    let off = labeled_button(w, tree, "OFF", 14, OFF, None, Some(30.0))?;
    w.hbox_add(line, off.outer, Place::fill().pad(Margin { right: 6.0, ..Margin::default() }).align(FILL, CENTER))?;
    let on = labeled_button(w, tree, "ON", 14, OFF, None, Some(30.0))?;
    w.hbox_add(line, on.outer, Place::fill().align(FILL, CENTER))?;
    window.controls.push(Control { tab, kind: Kind::Switch { toggle, off: off.labeled(), on: on.labeled() } });
    Ok(())
}

fn add_cycle(w: &mut Widgets, window: &mut Window, tree: Obj, page: Obj, tab: usize, label: &str, cycle: Cycle) -> Result<Obj, String> {
    let (row_border, control) = row(w, window, tree, page, label, None, 0.0)?;
    let left = labeled_button(w, tree, "<", 16, OFF, Some(40.0), Some(30.0))?;
    w.hbox_add(control, left.outer, Place::auto().align(START, CENTER))?;
    let text = w.text(tree, "", 15, TEXT, true)?;
    w.center_text(text);
    w.hbox_add(control, text, Place::fill().align(CENTER, CENTER))?;
    let right = labeled_button(w, tree, ">", 16, OFF, Some(40.0), Some(30.0))?;
    w.hbox_add(control, right.outer, Place::auto().align(END, CENTER))?;
    window.controls.push(Control {
        tab,
        kind: Kind::Cycle { cycle, left: Clickable::new(left.button), right: Clickable::new(right.button), text: Weak::new(text) },
    });
    Ok(row_border)
}

#[allow(clippy::too_many_arguments)]
fn add_slider(
    w: &mut Widgets,
    window: &mut Window,
    tree: Obj,
    page: Obj,
    tab: usize,
    label: &str,
    number: Number,
    settings: &Settings,
) -> Result<Obj, String> {
    let (row_border, control) = row(w, window, tree, page, label, None, 0.0)?;
    let (min, max, step) = number.range();
    let value = number.get(settings);
    let slider = w.slider(tree, min, max, step, value, OFF, ACCENT)?;
    w.hbox_add(control, slider, Place::fill().align(FILL, CENTER))?;
    let shown = labeled_button(w, tree, &number.format(value), 15, OFF, Some(80.0), Some(30.0))?;
    w.hbox_add(control, shown.outer, Place::auto().pad(Margin { left: 12.0, ..Margin::default() }).align(END, CENTER))?;
    window.controls.push(Control {
        tab,
        kind: Kind::Slider { number, slider: Weak::new(slider), value: shown.labeled(), last: value },
    });
    Ok(row_border)
}

/// The picture slot of a marker row: an image that shows once its texture has loaded, else the game's own
/// icon widget fitted to the slot. Hidden rather than collapsed while loading, so every label lines up.
fn row_icon(w: &mut Widgets, window: &mut Window, tree: Obj, widget: Option<Obj>, texture: Option<String>) -> Result<Obj, String> {
    if let (None, Some(widget)) = (&texture, widget) {
        let fit = w.make(w.scale_box_class, tree)?;
        w.put(fit, widget)?;
        w.visibility(widget, widgets::HIT_TEST_INVISIBLE);
        return Ok(fit);
    }
    let image = w.image(tree, rgba(1.0, 1.0, 1.0, 1.0))?;
    w.visibility(image, widgets::HIDDEN);
    if let Some(path) = texture {
        window.icons.push((Weak::new(image), path));
    }
    Ok(image)
}

/// A titled card: `line` holds the title with room on its right, `items` the rows.
struct Card {
    edge: Obj,
    banner: Obj,
    line: Obj,
    titles: Obj,
    items: Obj,
}

fn add_card(w: &mut Widgets, window: &mut Window, tree: Obj, page: Obj, title: &str) -> Result<Card, String> {
    // The card's edge is a border one unit wider than its content.
    let edge = w.border(tree, CARD_EDGE, Margin::all(1.0))?;
    w.vbox_add(page, edge, Place::auto().pad(Margin { top: 14.0, ..Margin::default() }))?;
    let card = w.make(w.vbox_class, tree)?;
    w.put(edge, card)?;

    let banner = w.border(tree, BANNER, Margin::xy(16.0, 10.0))?;
    w.vbox_add(card, banner, Place::auto())?;
    let line = w.make(w.hbox_class, tree)?;
    w.put(banner, line)?;
    let titles = w.make(w.vbox_class, tree)?;
    w.hbox_add(line, titles, Place::fill().align(FILL, CENTER))?;
    let heading = w.text(tree, &title.to_uppercase(), 17, TEXT, true)?;
    w.vbox_add(titles, heading, Place::auto())?;

    let items = w.make(w.vbox_class, tree)?;
    w.vbox_add(card, items, Place::auto().pad(Margin { left: 20.0, top: 4.0, right: 8.0, bottom: 8.0 }))?;
    window.search_cards.push(SearchCard {
        text: title.to_lowercase(),
        edge: Weak::new(edge),
        items: Weak::new(items),
        parent: Weak::new(page),
    });
    Ok(Card { edge, banner, line, titles, items })
}

fn add_keep_size(w: &mut Widgets, window: &mut Window, tree: Obj, page: Obj, index: usize, label: &str, settings: &Settings) -> Result<(), String> {
    let Card { edge, banner, line, items, .. } = add_card(w, window, tree, page, label)?;
    let tab = ICON_ZOOM_TAB;
    let switch = w.make(w.hbox_class, tree)?;
    let sized = w.sized(tree, switch, Some(200.0), Some(30.0))?;
    w.hbox_add(line, sized, Place::auto().align(END, CENTER))?;
    add_off_on(w, window, tree, switch, tab, Toggle::KeepSize(index))?;
    let button = labeled_button(w, tree, "+", 16, OFF, Some(40.0), Some(30.0))?;
    w.hbox_add(line, button.outer, Place::auto().pad(Margin { left: 12.0, ..Margin::default() }).align(END, CENTER))?;

    add_slider(w, window, tree, items, tab, "Only within this distance of you", Number::KeepWithin(index), settings)?;
    add_cycle(w, window, tree, items, tab, "Size mode", Cycle::KeepMode(index))?;
    let share = add_slider(w, window, tree, items, tab, "How much size it keeps", Number::KeepShare(index), settings)?;
    window.controls.push(Control {
        tab,
        kind: Kind::KeepCard {
            index,
            open: false,
            button: button.labeled(),
            banner: Weak::new(banner),
            edge: Weak::new(edge),
            items: Weak::new(items),
            share: Weak::new(share),
        },
    });
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn add_group(
    w: &mut Widgets,
    window: &mut Window,
    tree: Obj,
    page: Obj,
    group: usize,
    label: &str,
    settings: &Settings,
    content: &mut MenuContent,
) -> Result<(), String> {
    let Card { edge, banner, line, titles, items } = add_card(w, window, tree, page, label)?;
    let count = w.text(tree, "", 12, DIM, false)?;
    w.vbox_add(titles, count, Place::auto())?;
    let pill = labeled_button(w, tree, "ON", 14, ACCENT, Some(96.0), Some(34.0))?;
    w.hbox_add(line, pill.outer, Place::auto().align(END, CENTER))?;

    let mut rows = Vec::new();
    let mut members = Vec::new();
    if group == EFFIGIES_GROUP {
        for (relic, name, texture) in content.effigies {
            let icon = row_icon(w, window, tree, None, Some(texture.clone()))?;
            let toggle = Toggle::Effigy(*relic);
            rows.push(Weak::new(add_switch(w, window, tree, items, 1, name, toggle, Some((icon, 0.0)))?));
            members.push(toggle);
        }
    } else if group != PICKUPS_GROUP {
        for category in group_members(group) {
            let texture = (content.category_texture)(category);
            let widget = if texture.is_none() { (content.category_widget)(category) } else { None };
            let icon = row_icon(w, window, tree, widget, texture)?;
            let toggle = Toggle::Category(category);
            rows.push(Weak::new(add_switch(w, window, tree, items, 1, CATEGORIES[category].label, toggle, Some((icon, 0.0)))?));
            members.push(toggle);
        }
    }

    window.controls.push(Control {
        tab: 1,
        kind: Kind::Group { group, pill: pill.labeled(), banner: Weak::new(banner), edge: Weak::new(edge), count: Weak::new(count), rows, members },
    });
    if group == PICKUPS_GROUP {
        for (kind, (label, _)) in PICKUP_KINDS.iter().enumerate() {
            add_pickup_card(w, window, tree, items, kind, label)?;
        }
        let spacer = w.make(w.hbox_class, tree)?;
        let spacer = w.sized(tree, spacer, None, Some(14.0))?;
        w.vbox_add(items, spacer, Place::auto())?;
        add_pickup_rows(w, window, tree, settings, (content.pickups)(settings))?;
    }
    Ok(())
}

fn add_pickup_card(w: &mut Widgets, window: &mut Window, tree: Obj, page: Obj, kind: usize, label: &str) -> Result<(), String> {
    let Card { edge, banner, line, titles, items } = add_card(w, window, tree, page, label)?;
    let count = w.text(tree, "", 12, DIM, false)?;
    w.vbox_add(titles, count, Place::auto())?;
    let pill = labeled_button(w, tree, "ON", 14, ACCENT, Some(96.0), Some(30.0))?;
    w.hbox_add(line, pill.outer, Place::auto().align(END, CENTER))?;
    let button = labeled_button(w, tree, "+", 16, OFF, Some(40.0), Some(30.0))?;
    w.hbox_add(line, button.outer, Place::auto().pad(Margin { left: 12.0, ..Margin::default() }).align(END, CENTER))?;
    window.controls.push(Control {
        tab: 1,
        kind: Kind::PickupCard {
            kind,
            open: false,
            button: button.labeled(),
            pill: pill.labeled(),
            banner: Weak::new(banner),
            edge: Weak::new(edge),
            count: Weak::new(count),
            items: Weak::new(items),
            members: Vec::new(),
        },
    });
    Ok(())
}

/// Adds pickup rows to their sub-group card, and counts them in the Item pickups card.
fn add_pickup_rows(w: &mut Widgets, window: &mut Window, tree: Obj, settings: &Settings, pickups: Vec<PickupRow>) -> Result<(), String> {
    for (index, name, texture) in pickups {
        let Some(wanted) = settings.pickups.get(index).map(|pickup| pickup.kind) else { continue };
        let card = window.controls.iter().position(|control| matches!(control.kind, Kind::PickupCard { kind, .. } if kind == wanted));
        let Some(card) = card else { continue };
        let Kind::PickupCard { items, .. } = &window.controls[card].kind else { continue };
        let Some(items) = items.get() else { continue };
        let icon = row_icon(w, window, tree, None, Some(texture))?;
        let toggle = Toggle::Pickup(index);
        let row = Weak::new(add_switch(w, window, tree, items, 1, &name, toggle, Some((icon, 0.0)))?);
        if let Kind::PickupCard { members, .. } = &mut window.controls[card].kind {
            members.push(toggle);
        }
        for control in &mut window.controls {
            if let Kind::Group { group: PICKUPS_GROUP, rows, members, .. } = &mut control.kind {
                rows.push(row);
                members.push(toggle);
            }
        }
    }
    Ok(())
}

fn add_key(w: &mut Widgets, window: &mut Window, tree: Obj, page: Obj, label: &str, action: KeyAction) -> Result<(), String> {
    let (_, control) = row(w, window, tree, page, label, None, 0.0)?;
    let button = labeled_button(w, tree, "", 14, OFF, None, Some(30.0))?;
    w.hbox_add(control, button.outer, Place::fill().align(FILL, CENTER))?;
    window.controls.push(Control { tab: KEYS_TAB, kind: Kind::Key { action, button: button.labeled() } });
    Ok(())
}

fn add_command(w: &mut Widgets, window: &mut Window, tree: Obj, page: Obj, tab: usize, label: &str, command: Command) -> Result<(), String> {
    let (_, control) = row(w, window, tree, page, label, None, 0.0)?;
    let button = labeled_button(w, tree, command.label(), 14, OFF, None, Some(30.0))?;
    w.hbox_add(control, button.outer, Place::fill().align(FILL, CENTER))?;
    window.controls.push(Control { tab, kind: Kind::Command { command, button: button.labeled(), armed_until: None } });
    Ok(())
}

/// Top left corner of the minimap on screen, in UI units.
pub fn frame_origin(settings: &Settings, screen: Vec2) -> (f64, f64) {
    let (ax, ay) = settings.corner.anchor();
    let left = if ax == 0.0 { settings.offset_x } else { screen.x - settings.offset_x - settings.size };
    let top = if ay == 0.0 { settings.offset_y } else { screen.y - settings.offset_y - settings.size };
    (left, top)
}

fn set_origin(settings: &mut Settings, screen: Vec2, left: f64, top: f64) {
    let (ax, ay) = settings.corner.anchor();
    settings.offset_x = (if ax == 0.0 { left } else { screen.x - left - settings.size }).max(0.0).round();
    settings.offset_y = (if ay == 0.0 { top } else { screen.y - top - settings.size }).max(0.0).round();
}

fn place_edit_layer(w: &mut Widgets, edit: &mut Edit, settings: &Settings, screen: Vec2) {
    let (left, top) = frame_origin(settings, screen);
    let size = settings.size;
    if let Some(slot) = edit.area_slot.get() {
        w.place(slot, Vec2 { x: left, y: top }, Some(Vec2 { x: size, y: size }));
    }
    if let Some(slot) = edit.handle_slot.get() {
        w.place(
            slot,
            Vec2 { x: left + size - HANDLE / 2.0, y: top + size - HANDLE / 2.0 },
            Some(Vec2 { x: HANDLE, y: HANDLE }),
        );
    }
    let outline = [
        (left - EDGE, top - EDGE, size + 2.0 * EDGE, EDGE),
        (left - EDGE, top + size, size + 2.0 * EDGE, EDGE),
        (left - EDGE, top, EDGE, size),
        (left + size, top, EDGE, size),
    ];
    for (slot, (x, y, width, height)) in edit.edges.iter().zip(outline) {
        if let Some(slot) = slot.get() {
            w.place(slot, Vec2 { x, y }, Some(Vec2 { x: width, y: height }));
        }
    }
}
