use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::host;

pub const MODIFIER_SHIFT: u8 = 1;
pub const MODIFIER_CONTROL: u8 = 2;
pub const MODIFIER_ALT: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyBind {
    pub key: u8,
    pub modifiers: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    /// Anchor and alignment of the minimap box, as fractions of the screen.
    pub fn anchor(self) -> (f64, f64) {
        match self {
            Corner::TopLeft => (0.0, 0.0),
            Corner::TopRight => (1.0, 0.0),
            Corner::BottomLeft => (0.0, 1.0),
            Corner::BottomRight => (1.0, 1.0),
        }
    }

    pub const ALL: [Corner; 4] = [Corner::TopLeft, Corner::TopRight, Corner::BottomLeft, Corner::BottomRight];

    fn name(self) -> &'static str {
        match self {
            Corner::TopLeft => "TopLeft",
            Corner::TopRight => "TopRight",
            Corner::BottomLeft => "BottomLeft",
            Corner::BottomRight => "BottomRight",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Corner::TopLeft => "Top left",
            Corner::TopRight => "Top right",
            Corner::BottomLeft => "Bottom left",
            Corner::BottomRight => "Bottom right",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Corner::ALL.into_iter().find(|corner| corner.name().eq_ignore_ascii_case(text))
    }
}

/// When the minimap shows terrain rendered from above instead of the game's map art.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TerrainUse {
    Off,
    On,
    Close,
}

impl TerrainUse {
    pub const ALL: [TerrainUse; 3] = [TerrainUse::Off, TerrainUse::On, TerrainUse::Close];

    fn name(self) -> &'static str {
        match self {
            TerrainUse::Off => "Off",
            TerrainUse::On => "On",
            TerrainUse::Close => "Close",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TerrainUse::Off => "Off",
            TerrainUse::On => "On",
            TerrainUse::Close => "When zoomed in close",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        TerrainUse::ALL.into_iter().find(|mode| mode.name().eq_ignore_ascii_case(text))
    }
}

/// Groups of marker categories, each with its own master switch.
pub const GROUPS: [(&str, &str); 6] = [
    ("Map", "Map"),
    ("PalsAndPeople", "Pals and people"),
    ("Items", "Items"),
    ("Resources", "Resources"),
    ("Effigies", "Effigies"),
    ("Pickups", "Item pickups"),
];

/// The group with a switch per effigy type.
pub const EFFIGIES_GROUP: usize = 4;

/// The group whose switches are per item type, read from the game's data rather than fixed.
pub const PICKUPS_GROUP: usize = 5;

/// EPalRelicType names, in the enum's order, as the keys of the [Effigies] section.
pub const RELIC_TYPES: [&str; 13] = [
    "CapturePower",
    "HungerReduction",
    "SwimSpeed",
    "FoodDecayReduction",
    "JumpPower",
    "GliderSpeed",
    "ClimbSpeed",
    "StatusAilmentResist",
    "StaminaReduction",
    "SphereHoming",
    "ExpBonus",
    "RainbowPassiveRate",
    "MoveSpeed",
];

/// Sub-groups of Item pickups and whether their items start shown. Common finds start hidden.
pub const PICKUP_KINDS: [(&str, bool); 9] = [
    ("Eggs", true),
    ("Pal spheres and traps", true),
    ("Pal upgrades and skill fruits", true),
    ("Technology, schematics and treasure maps", true),
    ("Weapons and armor", true),
    ("Key items", true),
    ("Materials", false),
    ("Food", false),
    ("Ammo, supplies and other", false),
];

const EGG_KIND: usize = 0;

/// The sub-group of an item, from its EPalItemTypeB value in the game's item data.
pub fn pickup_kind(item_type: u8) -> usize {
    match item_type {
        30 => 0,
        16..=19 | 67 => 1,
        34 | 38..=45 | 71..=73 => 2,
        35 | 36 | 63 | 68 => 3,
        1..=15 | 20..=22 | 57 | 58 | 62 => 4,
        54..=56 | 65 | 66 | 69 | 70 => 5,
        23..=29 => 6,
        47..=53 => 7,
        _ => 8,
    }
}

/// An item pickup type. Items the game gives the same name and icon (egg sizes) share one switch, kept by
/// `lead`, the index of the first of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Pickup {
    pub id: String,
    pub kind: usize,
    pub shown: bool,
    pub lead: usize,
}

impl Pickup {
    pub fn default_shown(&self) -> bool {
        PICKUP_KINDS[self.kind].1
    }
}

pub struct Category {
    pub key: &'static str,
    pub label: &'static str,
    pub group: Option<usize>,
    pub kinds: &'static [u8],
}

const fn category(key: &'static str, label: &'static str, group: usize, kinds: &'static [u8]) -> Category {
    Category { key, label, group: Some(group), kinds }
}

/// Marker categories that can be switched off, with the marker kinds they cover:
/// EPalLocationType values for map markers, 100 for guild pins, 200 and up for world actors (see actors.rs).
pub const CATEGORIES: [Category; 28] = [
    category("FastTravel", "Fast travel", 0, &[3]),
    category("Bases", "Bases", 0, &[4]),
    category("Dungeons", "Dungeons", 0, &[9, 20]),
    category("Towers", "Towers", 0, &[11]),
    category("Bosses", "Bosses", 0, &[16, 17, 26]),
    category("Quests", "Quests", 0, &[21, 22]),
    category("Warps", "Warps", 0, &[24, 25]),
    category("OilRigs", "Oil rigs", 0, &[18]),
    category("SupplyDrops", "Supply drops", 0, &[19]),
    category("TreasureMaps", "Treasure maps", 0, &[23]),
    category("DeathDrops", "Death drops", 0, &[12, 13]),
    category("Pins", "Own pins", 0, &[15]),
    category("GuildPins", "Guild pins", 0, &[100]),
    category("RespawnPoints", "Respawn points", 0, &[10]),
    category("WildPals", "Wild pals", 1, &[200]),
    category("ShinyPals", "Shiny pals", 1, &[214]),
    category("OwnPals", "Own pals", 1, &[202]),
    category("Humans", "Humans", 1, &[201]),
    category("Players", "Players", 1, &[203]),
    category("Chests", "Chests", 2, &[204]),
    category("Notes", "Notes", 2, &[207]),
    category("Junk", "Junk", 2, &[212]),
    category("Ore", "Ore", 3, &[209]),
    category("SkillFruitTrees", "Skill fruit trees", 3, &[208]),
    category("Lotuses", "Lotuses", 3, &[210]),
    category("Forage", "Forage", 3, &[211]),
    category("FishingSpots", "Fishing spots", 3, &[213]),
    Category { key: "Other", label: "Other", group: None, kinds: &[] },
];

const CATEGORIES_OFF_BY_DEFAULT: [&str; 2] = ["RespawnPoints", "OwnPals"];
pub const DEFAULT_SIZE: f64 = 300.0;
pub const DEFAULT_OFFSET: f64 = 40.0;
pub const SIZE_RANGE: (f64, f64) = (100.0, 1200.0);
pub const ZOOM_RANGE: (f64, f64) = (60.0, 1600.0);
pub const OPACITY_RANGE: (f64, f64) = (0.1, 1.0);
pub const ICON_SCALE_RANGE: (f64, f64) = (0.3, 3.0);
pub const ROUNDNESS_RANGE: (f64, f64) = (0.0, 100.0);
pub const MEGAZOOM_RANGE: (f64, f64) = (400.0, 4000.0);
pub const ICON_ZOOM_RANGE: (f64, f64) = (0.1, 1.0);
pub const LANDMARK_SCALE_RANGE: (f64, f64) = (0.5, 3.0);

pub const KEEP_WITHIN_RANGE: (f64, f64) = (0.0, 3000.0);

/// Marker types that can keep their size when zoomed out: settings key, label, and the marker kinds covered.
pub const KEEP_SIZE_TYPES: [(&str, &str, &[u8]); 16] = [
    ("FastTravel", "Fast travel", &[3]),
    ("Bases", "Bases", &[4]),
    ("OpenDungeons", "Open dungeons", &[9, 20]),
    ("DungeonSpots", "Possible dungeon spots", &[]),
    ("Towers", "Towers", &[11]),
    ("Bosses", "Bosses", &[16, 17, 26]),
    ("Quests", "Quests", &[21, 22]),
    ("Warps", "Warps", &[24, 25]),
    ("DeathDrops", "Death drops", &[12, 13]),
    ("Effigies", "Effigies", &[206]),
    ("Notes", "Notes", &[207]),
    ("SkillFruitTrees", "Skill fruit trees", &[208]),
    ("SupplyDrops", "Supply drops", &[19]),
    ("TreasureMaps", "Treasure maps", &[23]),
    ("Pins", "Own pins", &[15]),
    ("GuildPins", "Guild pins", &[100]),
];
/// Spots share their marker kind with open dungeons, so they are told apart by what is tracked.
pub const DUNGEON_SPOTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeepSize {
    pub keep: bool,
    /// Metres from the player, 0 for any distance.
    pub within: f64,
    pub relative: bool,
    /// How much of the shrinking is held back when `relative`, 0 to 1.
    pub share: f64,
}

impl KeepSize {
    const DEFAULT: KeepSize = KeepSize { keep: true, within: 0.0, relative: false, share: 0.5 };

    /// How much of the shrinking is held back for a marker this far away: 1 keeps its size, 0 shrinks it like
    /// any other icon.
    pub fn share_at(self, metres: f64) -> f64 {
        if !self.keep || (self.within > 0.0 && metres > self.within) {
            0.0
        } else if self.relative {
            self.share
        } else {
            1.0
        }
    }

    pub fn mode(self) -> &'static str {
        if self.relative { "Relative" } else { "Fixed" }
    }

    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(',').map(str::trim);
        Some(Self {
            keep: parse_bool(parts.next()?)?,
            within: parse_number(parts.next()?, KEEP_WITHIN_RANGE.0, KEEP_WITHIN_RANGE.1)?,
            relative: match parts.next()?.to_ascii_lowercase().as_str() {
                "relative" => true,
                "fixed" => false,
                _ => return None,
            },
            share: parse_number(parts.next()?, 0.0, 1.0)?,
        })
    }
}

/// Marker kinds that are places to find again (fast travel, bases, dungeons, towers, pins, bosses, quests, warps).
/// They sit above other markers, and can get a backing.
pub const LANDMARK_KINDS: [u8; 14] = [3, 4, 9, 11, 15, 16, 17, 20, 21, 22, 24, 25, 26, 100];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub enabled: bool,
    pub corner: Corner,
    pub offset_x: f64,
    pub offset_y: f64,
    pub size: f64,
    pub opacity: f64,
    pub zoom_metres: f64,
    /// The zoom inside dungeons, kept apart from the overworld's.
    pub dungeon_zoom_metres: f64,
    pub icon_scale: f64,
    /// Icons shrink as the view widens and grow as it narrows, by `icon_zoom_strength` (1 follows the map fully).
    pub icon_zoom: bool,
    pub icon_zoom_strength: f64,
    /// Size of landmark icons on top of `icon_scale`.
    pub landmark_scale: f64,
    pub landmark_backing: bool,
    /// The nearest unlocked teleporters, warps, bases and quests off the minimap, pinned to its edge.
    pub edge_pins: bool,
    /// The game's clouds over unexplored areas, as on its own map.
    pub fog_of_war: bool,
    pub markers_in_fog: bool,
    pub show_hint: bool,
    /// How round the corners are: 0 is square, 100 a circle.
    pub roundness: f64,
    pub rotate_with_camera: bool,
    pub view_cone: bool,
    pub auto_zoom: bool,
    pub megazoom_metres: f64,
    pub hide_in_base: bool,
    pub overworld_terrain: TerrainUse,
    pub dungeon_terrain: TerrainUse,
    /// Rendered terrain colored to look like the game's map art.
    pub map_colors: bool,
    /// Rendered terrain tiles saved to disk and loaded back in later sessions.
    pub terrain_cache: bool,
    pub toggle_keys: Vec<KeyBind>,
    pub zoom_in_keys: Vec<KeyBind>,
    pub zoom_out_keys: Vec<KeyBind>,
    pub menu_keys: Vec<KeyBind>,
    pub megazoom_keys: Vec<KeyBind>,
    pub categories: Vec<bool>,
    pub groups: Vec<bool>,
    /// One for each of `KEEP_SIZE_TYPES`.
    pub keep_size: Vec<KeepSize>,
    /// One for each of `RELIC_TYPES`.
    pub effigies: Vec<bool>,
    /// Item pickups from the game's data. Only grows during a session, as the menu indexes into it.
    pub pickups: Vec<Pickup>,
    /// Pickup switches read from the file, by item id, applied as the pickups arrive.
    pub pickup_choices: Vec<(String, bool)>,
    /// The old Markers.Eggs switch was off, so egg pickups start hidden. Kept in the file until they arrive.
    pub old_eggs_hidden: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            corner: Corner::TopLeft,
            offset_x: DEFAULT_OFFSET,
            offset_y: DEFAULT_OFFSET,
            size: DEFAULT_SIZE,
            opacity: 1.0,
            zoom_metres: 220.0,
            dungeon_zoom_metres: 120.0,
            icon_scale: 1.0,
            icon_zoom: true,
            icon_zoom_strength: 0.5,
            landmark_scale: 1.3,
            landmark_backing: true,
            edge_pins: true,
            fog_of_war: true,
            markers_in_fog: false,
            show_hint: true,
            roundness: 10.0,
            rotate_with_camera: false,
            view_cone: true,
            auto_zoom: false,
            megazoom_metres: 1500.0,
            hide_in_base: true,
            overworld_terrain: TerrainUse::On,
            dungeon_terrain: TerrainUse::On,
            map_colors: true,
            terrain_cache: true,
            toggle_keys: parse_keys("Alt+N"),
            zoom_in_keys: parse_keys("Alt+Equals, Alt+NumpadPlus"),
            zoom_out_keys: parse_keys("Alt+Minus, Alt+NumpadMinus"),
            menu_keys: parse_keys("Alt+J"),
            megazoom_keys: parse_keys("Alt+K"),
            categories: CATEGORIES
                .iter()
                .map(|category| !CATEGORIES_OFF_BY_DEFAULT.contains(&category.key))
                .collect(),
            groups: vec![true; GROUPS.len()],
            keep_size: KEEP_SIZE_TYPES
                .iter()
                .map(|(key, ..)| match *key {
                    "OpenDungeons" | "DungeonSpots" => KeepSize { relative: true, share: 0.6, ..KeepSize::DEFAULT },
                    _ => KeepSize::DEFAULT,
                })
                .collect(),
            effigies: vec![true; RELIC_TYPES.len()],
            pickups: Vec::new(),
            pickup_choices: Vec::new(),
            old_eggs_hidden: false,
        }
    }
}

impl Settings {
    pub fn shows_kind(&self, kind: u8) -> bool {
        let index = CATEGORIES
            .iter()
            .position(|category| category.kinds.contains(&kind))
            .unwrap_or(CATEGORIES.len() - 1);
        self.categories[index] && CATEGORIES[index].group.is_none_or(|group| self.groups[group])
    }

    pub fn shows_effigy(&self, relic: u8) -> bool {
        self.groups[EFFIGIES_GROUP] && self.effigies.get(usize::from(relic)).copied().unwrap_or(true)
    }

    /// Items not in the list have no switch, so they show.
    pub fn shows_pickup(&self, item: &str) -> bool {
        self.groups[PICKUPS_GROUP]
            && match self.pickups.iter().find(|pickup| pickup.id.eq_ignore_ascii_case(item)) {
                Some(pickup) => pickup.shown,
                None => self.pickup_choice(item).unwrap_or(true),
            }
    }

    fn pickup_choice(&self, item: &str) -> Option<bool> {
        self.pickup_choices.iter().find(|(known, _)| known.eq_ignore_ascii_case(item)).map(|(_, shown)| *shown)
    }

    /// Adds an item pickup type, switched as the file says or else by its sub-group, unless it is already there.
    /// Item ids are matched without regard to case, as the game spells some differently in different places.
    pub fn add_pickup(&mut self, item: &str, kind: usize) {
        if self.pickups.iter().any(|pickup| pickup.id.eq_ignore_ascii_case(item)) {
            return;
        }
        let default = PICKUP_KINDS[kind].1 && !(kind == EGG_KIND && self.old_eggs_hidden);
        let shown = self.pickup_choice(item).unwrap_or(default);
        self.pickups.push(Pickup { id: item.to_owned(), kind, shown, lead: self.pickups.len() });
    }

    /// Makes `index` share the switch of `lead`.
    pub fn share_pickup_switch(&mut self, index: usize, lead: usize) {
        let shown = self.pickups[lead].shown;
        let pickup = &mut self.pickups[index];
        pickup.lead = lead;
        pickup.shown = shown;
    }

    /// Switches a pickup and every item sharing its switch.
    pub fn set_pickup(&mut self, lead: usize, shown: bool) {
        for pickup in self.pickups.iter_mut().filter(|pickup| pickup.lead == lead) {
            pickup.shown = shown;
        }
    }

    /// Every key some binding uses, for the keyboard poll.
    pub fn bound_keys(&self) -> impl Iterator<Item = u8> + '_ {
        [&self.toggle_keys, &self.zoom_in_keys, &self.zoom_out_keys, &self.menu_keys, &self.megazoom_keys]
            .into_iter()
            .flatten()
            .map(|bind| bind.key)
    }

    pub fn load(path: &Path) -> Self {
        let mut settings = Self::default();
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(_) => {
                host::info(&format!("no settings file yet, writing defaults to {}", path.display()));
                settings.save(path);
                return settings;
            }
        };

        let mut section = String::new();
        let mut seen = Vec::new();
        let mut only_shiny = false;
        for (number, raw) in text.lines().enumerate() {
            let Some((line_section, key, value)) = parse_line(raw, &mut section) else { continue };
            // Replaced by the ShinyPals category: "only shiny" is wild pals off, shiny pals on.
            if line_section == "markers" && key.eq_ignore_ascii_case("OnlyShinyWildPals") {
                only_shiny = parse_bool(value) == Some(true);
                continue;
            }
            // Replaced by the Eggs sub-group of Item pickups.
            if line_section == "markers" && key.eq_ignore_ascii_case("Eggs") {
                settings.old_eggs_hidden = parse_bool(value) == Some(false);
                seen.push("markers.eggs".to_owned());
                continue;
            }
            // Replaced by the [Effigies] section, which a file with this line does not have yet.
            if line_section == "markers" && key.eq_ignore_ascii_case("Effigies") {
                if parse_bool(value) == Some(false) {
                    settings.effigies.fill(false);
                }
                continue;
            }
            if settings.apply(&line_section, key, value) {
                seen.push(format!("{line_section}.{}", key.to_ascii_lowercase()));
            } else {
                host::warning(&format!("settings line {} ignored: {raw}", number + 1));
            }
        }
        if only_shiny && let Some(index) = CATEGORIES.iter().position(|category| category.key == "WildPals") {
            settings.categories[index] = false;
        }
        if settings.missing_keys(&seen) {
            host::info("adding new options to the settings file");
            settings.save(path);
        }
        settings
    }

    fn missing_keys(&self, seen: &[String]) -> bool {
        let mut section = String::new();
        self.to_text()
            .lines()
            .filter_map(|raw| parse_line(raw, &mut section))
            .any(|(section, key, _)| !seen.contains(&format!("{section}.{}", key.to_ascii_lowercase())))
    }

    fn apply(&mut self, section: &str, key: &str, value: &str) -> bool {
        // Item ids keep their spelling, as they are written back to the file and shown in the menu.
        if section == "pickups" {
            let Some(shown) = parse_bool(value) else { return false };
            self.pickup_choices.retain(|(known, _)| !known.eq_ignore_ascii_case(key));
            self.pickup_choices.push((key.to_owned(), shown));
            return true;
        }
        let key = key.to_ascii_lowercase();
        match (section, key.as_str()) {
            ("minimap", "enabled") => parse_bool(value).map(|v| self.enabled = v).is_some(),
            ("minimap", "showsettingshint") => parse_bool(value).map(|v| self.show_hint = v).is_some(),
            ("minimap", "corner") => Corner::parse(value).map(|v| self.corner = v).is_some(),
            ("minimap", "offsetx") => parse_number(value, 0.0, 4000.0).map(|v| self.offset_x = v).is_some(),
            ("minimap", "offsety") => parse_number(value, 0.0, 4000.0).map(|v| self.offset_y = v).is_some(),
            ("minimap", "size") => parse_number(value, SIZE_RANGE.0, SIZE_RANGE.1).map(|v| self.size = v).is_some(),
            ("minimap", "opacity") => parse_number(value, OPACITY_RANGE.0, OPACITY_RANGE.1).map(|v| self.opacity = v).is_some(),
            ("minimap", "zoom") => parse_number(value, ZOOM_RANGE.0, ZOOM_RANGE.1).map(|v| self.zoom_metres = v).is_some(),
            ("minimap", "dungeonzoom") => {
                parse_number(value, ZOOM_RANGE.0, ZOOM_RANGE.1).map(|v| self.dungeon_zoom_metres = v).is_some()
            }
            ("minimap", "iconscale") => {
                parse_number(value, ICON_SCALE_RANGE.0, ICON_SCALE_RANGE.1).map(|v| self.icon_scale = v).is_some()
            }
            ("minimap", "scaleiconswithzoom") => parse_bool(value).map(|v| self.icon_zoom = v).is_some(),
            ("minimap", "iconzoomstrength") => {
                parse_number(value, ICON_ZOOM_RANGE.0, ICON_ZOOM_RANGE.1).map(|v| self.icon_zoom_strength = v).is_some()
            }
            ("minimap", "landmarkscale") => {
                parse_number(value, LANDMARK_SCALE_RANGE.0, LANDMARK_SCALE_RANGE.1).map(|v| self.landmark_scale = v).is_some()
            }
            ("minimap", "landmarkbacking") => parse_bool(value).map(|v| self.landmark_backing = v).is_some(),
            ("minimap", "landmarkedgepins") => parse_bool(value).map(|v| self.edge_pins = v).is_some(),
            ("minimap", "fogofwar") => parse_bool(value).map(|v| self.fog_of_war = v).is_some(),
            ("minimap", "markersinfog") => parse_bool(value).map(|v| self.markers_in_fog = v).is_some(),
            ("minimap", "roundness") => {
                parse_number(value, ROUNDNESS_RANGE.0, ROUNDNESS_RANGE.1).map(|v| self.roundness = v).is_some()
            }
            ("minimap", "rotatewithcamera") => parse_bool(value).map(|v| self.rotate_with_camera = v).is_some(),
            ("minimap", "viewcone") => parse_bool(value).map(|v| self.view_cone = v).is_some(),
            ("minimap", "autozoom") => parse_bool(value).map(|v| self.auto_zoom = v).is_some(),
            ("minimap", "megazoom") => {
                parse_number(value, MEGAZOOM_RANGE.0, MEGAZOOM_RANGE.1).map(|v| self.megazoom_metres = v).is_some()
            }
            ("minimap", "hideinbase") => parse_bool(value).map(|v| self.hide_in_base = v).is_some(),
            ("minimap", "overworldterrain") => TerrainUse::parse(value).map(|v| self.overworld_terrain = v).is_some(),
            ("minimap", "dungeonterrain") => TerrainUse::parse(value).map(|v| self.dungeon_terrain = v).is_some(),
            ("minimap", "terrainmapcolors") => parse_bool(value).map(|v| self.map_colors = v).is_some(),
            ("minimap", "terraincache") => parse_bool(value).map(|v| self.terrain_cache = v).is_some(),
            ("keys", "megazoom") => set_keys(&mut self.megazoom_keys, value),
            ("keys", "toggle") => set_keys(&mut self.toggle_keys, value),
            ("keys", "zoomin") => set_keys(&mut self.zoom_in_keys, value),
            ("keys", "zoomout") => set_keys(&mut self.zoom_out_keys, value),
            ("keys", "menu") => set_keys(&mut self.menu_keys, value),
            ("markergroups", name) => match GROUPS.iter().position(|(known, _)| known.eq_ignore_ascii_case(name)) {
                Some(index) => parse_bool(value).map(|v| self.groups[index] = v).is_some(),
                None => false,
            },
            ("effigies", name) => match RELIC_TYPES.iter().position(|known| known.eq_ignore_ascii_case(name)) {
                Some(index) => parse_bool(value).map(|v| self.effigies[index] = v).is_some(),
                None => false,
            },
            ("iconzoom", name) => match KEEP_SIZE_TYPES.iter().position(|(known, ..)| known.eq_ignore_ascii_case(name)) {
                Some(index) => KeepSize::parse(value).map(|v| self.keep_size[index] = v).is_some(),
                None => false,
            },
            ("markers", name) => match CATEGORIES.iter().position(|category| category.key.eq_ignore_ascii_case(name)) {
                Some(index) => parse_bool(value).map(|v| self.categories[index] = v).is_some(),
                None => false,
            },
            _ => false,
        }
    }

    pub fn save(&self, path: &Path) {
        if let Err(error) = std::fs::write(path, self.to_text()) {
            host::warning(&format!("could not save settings to {}: {error}", path.display()));
        }
    }

    fn to_text(&self) -> String {
        let mut text = String::new();
        let _ = writeln!(text, "; SimpleMiniMap settings. Changes made in the game's settings menu are saved here automatically.");
        let _ = writeln!(text);
        let _ = writeln!(text, "[Minimap]");
        let _ = writeln!(text, "Enabled = {}", self.enabled);
        let _ = writeln!(text, "; the line under the minimap that names the settings key");
        let _ = writeln!(text, "ShowSettingsHint = {}", self.show_hint);
        let _ = writeln!(text, "; TopLeft, TopRight, BottomLeft or BottomRight");
        let _ = writeln!(text, "Corner = {}", self.corner.name());
        let _ = writeln!(text, "; distance from the corner, in UI units");
        let _ = writeln!(text, "OffsetX = {}", self.offset_x);
        let _ = writeln!(text, "OffsetY = {}", self.offset_y);
        let _ = writeln!(text, "; width and height of the minimap, in UI units");
        let _ = writeln!(text, "Size = {}", self.size);
        let _ = writeln!(text, "; 0.1 to 1.0");
        let _ = writeln!(text, "Opacity = {}", self.opacity);
        let _ = writeln!(text, "; metres of world shown across the minimap, 60 to 1600");
        let _ = writeln!(text, "Zoom = {:.0}", self.zoom_metres);
        let _ = writeln!(text, "; the same inside dungeons, boss rooms and arenas");
        let _ = writeln!(text, "DungeonZoom = {:.0}", self.dungeon_zoom_metres);
        let _ = writeln!(text, "IconScale = {}", self.icon_scale);
        let _ = writeln!(text, "; icons get smaller as you zoom out and bigger as you zoom in");
        let _ = writeln!(text, "ScaleIconsWithZoom = {}", self.icon_zoom);
        let _ = writeln!(text, "; how strongly, 0.1 to 1.0 (1.0 shrinks them as much as the map)");
        let _ = writeln!(text, "IconZoomStrength = {}", self.icon_zoom_strength);
        let _ = writeln!(text, "; landmarks are fast travel points, bases, dungeons, towers, bosses, quests and warps");
        let _ = writeln!(text, "; their size, 0.5 to 3.0, on top of IconScale. It also covers the other types in [IconZoom]");
        let _ = writeln!(text, "LandmarkScale = {}", self.landmark_scale);
        let _ = writeln!(text, "; a dark round backing behind landmark icons");
        let _ = writeln!(text, "LandmarkBacking = {}", self.landmark_backing);
        let _ = writeln!(text, "; the nearest unlocked fast travel points, warps, bases and quests off the minimap, shown at its edge");
        let _ = writeln!(text, "LandmarkEdgePins = {}", self.edge_pins);
        let _ = writeln!(text, "; the game's clouds over areas you have not explored yet");
        let _ = writeln!(text, "FogOfWar = {}", self.fog_of_war);
        let _ = writeln!(text, "; true shows markers in areas you have not explored yet");
        let _ = writeln!(text, "MarkersInFog = {}", self.markers_in_fog);
        let _ = writeln!(text, "; 0 is square, 100 is a circle");
        let _ = writeln!(text, "Roundness = {}", self.roundness);
        let _ = writeln!(text, "RotateWithCamera = {}", self.rotate_with_camera);
        let _ = writeln!(text, "ViewCone = {}", self.view_cone);
        let _ = writeln!(text, "; zooms out a step or two while moving fast");
        let _ = writeln!(text, "AutoZoom = {}", self.auto_zoom);
        let _ = writeln!(text, "; metres across while the megazoom key is on, 400 to 4000");
        let _ = writeln!(text, "Megazoom = {:.0}", self.megazoom_metres);
        let _ = writeln!(text, "; hides the minimap while you are inside one of your bases");
        let _ = writeln!(text, "HideInBase = {}", self.hide_in_base);
        let _ = writeln!(text, "; terrain rendered from above instead of the game's map art: Off, On, or Close (zoomed in to 400 m or closer)");
        let _ = writeln!(text, "OverworldTerrain = {}", self.overworld_terrain.name());
        let _ = writeln!(text, "; the same for dungeons, boss rooms and arenas");
        let _ = writeln!(text, "DungeonTerrain = {}", self.dungeon_terrain.name());
        let _ = writeln!(text, "; colors rendered terrain to look like the game's own map, false keeps its natural colors");
        let _ = writeln!(text, "TerrainMapColors = {}", self.map_colors);
        let _ = writeln!(text, "; saves rendered overworld terrain to disk, so it shows right away in later sessions");
        let _ = writeln!(text, "TerrainCache = {}", self.terrain_cache);
        let _ = writeln!(text);
        let _ = writeln!(text, "[Keys]");
        let _ = writeln!(text, "; Combine Alt, Ctrl and Shift with a key, separate alternatives with commas.");
        let _ = writeln!(text, "; Keys: A-Z, 0-9, F1-F12, Home, End, Insert, Delete, PageUp, PageDown, Equals, Minus,");
        let _ = writeln!(text, "; NumpadPlus, NumpadMinus, Numpad0-Numpad9, Up, Down, Left, Right");
        let _ = writeln!(text, "Toggle = {}", format_keys(&self.toggle_keys));
        let _ = writeln!(text, "ZoomIn = {}", format_keys(&self.zoom_in_keys));
        let _ = writeln!(text, "ZoomOut = {}", format_keys(&self.zoom_out_keys));
        let _ = writeln!(text, "Menu = {}", format_keys(&self.menu_keys));
        let _ = writeln!(text, "Megazoom = {}", format_keys(&self.megazoom_keys));
        let _ = writeln!(text);
        let _ = writeln!(text, "[MarkerGroups]");
        let _ = writeln!(text, "; false hides every marker in the group, whatever [Markers] says");
        for ((key, _), shown) in GROUPS.iter().zip(&self.groups) {
            let _ = writeln!(text, "{key} = {shown}");
        }
        let _ = writeln!(text);
        let _ = writeln!(text, "[Markers]");
        for (category, shown) in CATEGORIES.iter().zip(&self.categories) {
            let _ = writeln!(text, "{} = {shown}", category.key);
        }
        if self.old_eggs_hidden && !self.pickups.iter().any(|pickup| pickup.kind == EGG_KIND) {
            let _ = writeln!(text, "Eggs = false");
        }
        let _ = writeln!(text);
        let _ = writeln!(text, "[Effigies]");
        let _ = writeln!(text, "; effigies by the status they raise");
        for (key, shown) in RELIC_TYPES.iter().zip(&self.effigies) {
            let _ = writeln!(text, "{key} = {shown}");
        }
        let _ = writeln!(text);
        let _ = writeln!(text, "[IconZoom]");
        let _ = writeln!(text, "; icons that can keep their size when you zoom out, while the rest shrink. Four values for each:");
        let _ = writeln!(text, "; true or false, within how many metres of you (0 is any distance), Fixed or Relative,");
        let _ = writeln!(text, "; and for Relative how much size is kept, 0.0 (shrinks like the rest) to 1.0 (same as Fixed)");
        for ((key, ..), rule) in KEEP_SIZE_TYPES.iter().zip(&self.keep_size) {
            let _ = writeln!(text, "{key} = {}, {:.0}, {}, {}", rule.keep, rule.within, rule.mode(), rule.share);
        }
        let _ = writeln!(text);
        let _ = writeln!(text, "[Pickups]");
        let _ = writeln!(text, "; items lying in the world, by item id. Only ones switched away from their default are listed");
        for pickup in self.pickups.iter().filter(|pickup| pickup.shown != pickup.default_shown()) {
            let _ = writeln!(text, "{} = {}", pickup.id, pickup.shown);
        }
        // Kept until the item list has been read this session, so a session without it loses nothing.
        for (item, shown) in self.pickup_choices.iter().filter(|(item, _)| !self.pickups.iter().any(|pickup| pickup.id.eq_ignore_ascii_case(item))) {
            let _ = writeln!(text, "{item} = {shown}");
        }
        text
    }
}

/// Section, key and value of a settings line, tracking the current section.
fn parse_line<'a>(raw: &'a str, section: &mut String) -> Option<(String, &'a str, &'a str)> {
    let line = raw.split([';', '#']).next().unwrap_or("").trim();
    if line.is_empty() {
        return None;
    }
    if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
        *section = name.trim().to_ascii_lowercase();
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((section.clone(), key.trim(), value.trim()))
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Some(true),
        "false" | "no" | "off" | "0" => Some(false),
        _ => None,
    }
}

fn parse_number(value: &str, min: f64, max: f64) -> Option<f64> {
    value.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(min, max))
}

fn set_keys(target: &mut Vec<KeyBind>, value: &str) -> bool {
    let keys = parse_keys(value);
    let all_valid = keys.len() == value.split(',').filter(|part| !part.trim().is_empty()).count();
    *target = keys;
    all_valid
}

fn parse_keys(value: &str) -> Vec<KeyBind> {
    value.split(',').filter_map(|part| parse_key(part.trim())).collect()
}

fn parse_key(text: &str) -> Option<KeyBind> {
    let mut modifiers = 0;
    let mut key = None;
    for part in text.split('+').map(str::trim).filter(|part| !part.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "alt" => modifiers |= MODIFIER_ALT,
            "ctrl" | "control" => modifiers |= MODIFIER_CONTROL,
            "shift" => modifiers |= MODIFIER_SHIFT,
            name => key = Some(key_code(name)?),
        }
    }
    key.map(|key| KeyBind { key, modifiers })
}

const NAMED_KEYS: [(&str, u8); 18] = [
    ("Home", 0x24),
    ("End", 0x23),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("Equals", 0xBB),
    ("Minus", 0xBD),
    ("NumpadPlus", 0x6B),
    ("NumpadMinus", 0x6D),
    ("Up", 0x26),
    ("Down", 0x28),
    ("Left", 0x25),
    ("Right", 0x27),
    ("Comma", 0xBC),
    ("Period", 0xBE),
    ("Tab", 0x09),
    ("Space", 0x20),
];

fn key_code(name: &str) -> Option<u8> {
    if let Some(&(_, code)) = NAMED_KEYS.iter().find(|(known, _)| known.eq_ignore_ascii_case(name)) {
        return Some(code);
    }
    let bytes = name.as_bytes();
    if bytes.len() == 1 && bytes[0].is_ascii_alphanumeric() {
        return Some(bytes[0].to_ascii_uppercase());
    }
    if let Some(number) = name.strip_prefix("numpad").and_then(|n| n.parse::<u8>().ok()).filter(|n| *n <= 9) {
        return Some(0x60 + number);
    }
    if let Some(number) = name.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=12).contains(n)) {
        return Some(0x6F + number);
    }
    None
}

fn key_name(code: u8) -> String {
    if let Some((name, _)) = NAMED_KEYS.iter().find(|(_, known)| *known == code) {
        return (*name).to_string();
    }
    match code {
        b'A'..=b'Z' | b'0'..=b'9' => (code as char).to_string(),
        0x60..=0x69 => format!("Numpad{}", code - 0x60),
        0x70..=0x7B => format!("F{}", code - 0x6F),
        _ => format!("Key{code}"),
    }
}

/// Every key a binding can use, for capturing a new binding from the keyboard.
pub fn bindable_keys() -> Vec<u8> {
    let mut keys: Vec<u8> = NAMED_KEYS.iter().map(|(_, code)| *code).collect();
    keys.extend(b'A'..=b'Z');
    keys.extend(b'0'..=b'9');
    keys.extend(0x60..=0x69);
    keys.extend(0x70..=0x7B);
    keys
}

pub fn format_keys(keys: &[KeyBind]) -> String {
    keys.iter()
        .map(|bind| {
            let mut parts = Vec::new();
            if bind.modifiers & MODIFIER_CONTROL != 0 {
                parts.push("Ctrl".to_string());
            }
            if bind.modifiers & MODIFIER_ALT != 0 {
                parts.push("Alt".to_string());
            }
            if bind.modifiers & MODIFIER_SHIFT != 0 {
                parts.push("Shift".to_string());
            }
            parts.push(key_name(bind.key));
            parts.join("+")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn mod_folder() -> Option<PathBuf> {
    module_path().and_then(|dll| Some(dll.parent()?.parent()?.to_path_buf()))
}

pub fn path() -> Option<PathBuf> {
    mod_folder().map(|folder| folder.join("settings.ini"))
}

pub fn cache_folder() -> Option<PathBuf> {
    mod_folder().map(|folder| folder.join("cache"))
}

fn module_path() -> Option<PathBuf> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleExW(flags: u32, address: *const u16, module: *mut *mut std::ffi::c_void) -> i32;
        fn GetModuleFileNameW(module: *mut std::ffi::c_void, buffer: *mut u16, size: u32) -> u32;
    }
    const FROM_ADDRESS: u32 = 0x4;
    const UNCHANGED_REFCOUNT: u32 = 0x2;

    let mut module = std::ptr::null_mut();
    let anchor = module_path as *const u16;
    if unsafe { GetModuleHandleExW(FROM_ADDRESS | UNCHANGED_REFCOUNT, anchor, &mut module) } == 0 {
        return None;
    }
    let mut buffer = vec![0u16; 1024];
    let len = unsafe { GetModuleFileNameW(module, buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&buffer[..len])))
}
