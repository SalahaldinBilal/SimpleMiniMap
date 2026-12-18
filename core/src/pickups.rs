use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::c_void;
use std::time::Instant;

use crate::assets::{Assets, Load};
use crate::host;
use crate::objects::is_skill_fruit;
use crate::settings::pickup_kind;
use crate::ue::{self, EngineString, Function, Name, Obj};

const PICKUP_BASE: &str =
    "/Game/Pal/Blueprint/MapObject/Object/PickupItemOnLevel/BP_MapObject_PickupItem_Base.BP_MapObject_PickupItem_Base_C";
const PILE_BASE: &str = "/Game/Pal/Blueprint/MapObject/Object/TreasureBox/BP_MapObject_TreasureBox_VisibleContent.BP_MapObject_TreasureBox_VisibleContent_C";
const SPAWNER_BASE: &str = "/Script/Pal.PalMapObjectSpawnerTreasureBox";
/// EPalItemTypeB::MaterialPalEgg.
const EGG_ITEM_TYPE: u8 = 30;
const ASSET_DATA_SIZE: usize = 0x68;
const ASSET_NAME_OFFSET: usize = 0x10;
const LOTTERY_PARAMETER_SIZE: usize = 0x14;
const OVERRIDE_RECORD_SIZE: usize = 0x78;
const DROP_ITEM_SIZE: usize = 0xC;
const BUDGET_MS: f64 = 1.0;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawArray {
    data: *mut u8,
    num: i32,
    max: i32,
}

// Engine memory, only touched on the game thread, like `Obj`.
unsafe impl Send for RawArray {}

impl RawArray {
    fn len(self) -> usize {
        if self.data.is_null() { 0 } else { usize::try_from(self.num).unwrap_or(0) }
    }
}

enum Job {
    Pickup,
    Spawner,
}

/// One step per frame, so no single frame does all the reading.
enum Step {
    Start,
    Lottery { classes: RawArray },
    MapObjects { classes: RawArray },
    Items { classes: RawArray },
    Tags { classes: RawArray, next: usize },
    Load { pending: Vec<(String, Job)> },
    Done,
}

fn over_budget(started: Instant) -> bool {
    started.elapsed().as_secs_f64() * 1000.0 >= BUDGET_MS
}

/// Every item pickup type the game can place in the world, read from its data: the items of the pickup
/// blueprints, the lottery groups of the spawners that place item piles, and the egg items.
pub struct PickupList {
    step: Step,
    helpers: Obj,
    get_registry: Function,
    assets_by_class: Function,
    tag_value: Function,
    tables: Obj,
    lottery_table: Function,
    map_object_table: Function,
    row_library: Obj,
    row_names: Function,
    utility: Obj,
    item_manager: Function,
    field_offset: usize,
    lottery_item_offset: usize,
    class_soft_offset: usize,
    item_data_offset: usize,
    item_type_offset: usize,
    spawn_object_offset: usize,
    spawn_lottery_offset: usize,
    spawn_multi_flag_offset: usize,
    spawn_multi_offset: usize,
    multi_object_offset: usize,
    multi_lottery_offset: usize,
    templates: Templates,
    parent_tag: Name,
    parents: HashMap<String, String>,
    lottery: HashMap<Name, Vec<Name>>,
    rows: Vec<(Name, String)>,
    piles: HashSet<Name>,
    item_types: HashMap<String, u8>,
    fixed: BTreeSet<String>,
    /// Lottery groups spawners use for item piles, and the ones they use for anything else, such as chests.
    pile_groups: HashMap<Name, String>,
    other_groups: HashSet<Name>,
    finished: Option<Vec<(String, usize)>>,
}

impl PickupList {
    pub fn new() -> Result<Self, String> {
        let helpers = ue::find("/Script/AssetRegistry.Default__AssetRegistryHelpers")?;
        let registry_interface = ue::find("/Script/AssetRegistry.AssetRegistry")?;
        let tables = ue::find("/Script/Pal.Default__PalMasterDataTablesUtility")?;
        let row_library = ue::find("/Script/Engine.Default__DataTableFunctionLibrary")?;
        let utility = ue::find("/Script/Pal.Default__PalUtility")?;
        let lottery = ue::find("/Script/Pal.PalItemLotteryData")?;
        let spawner = ue::find("/Script/Pal.PalMapObjectSpawnerTreasureBox")?;
        let multi = ue::find("/Script/Pal.PalMapObjectSpawnerTreasureBoxLotteryParameter")?;
        Ok(Self {
            step: Step::Start,
            get_registry: Function::resolve(helpers, "GetAssetRegistry", &[])?,
            assets_by_class: Function::resolve(
                registry_interface,
                "GetAssetsByClass",
                &["ClassPathName", "OutAssetData", "bSearchSubClasses"],
            )?,
            tag_value: Function::resolve(helpers, "GetTagValue", &["InAssetData", "InTagName", "OutTagValue"])?,
            lottery_table: Function::resolve(tables, "GetItemLotteryDataTable", &["WorldContextObject"])?,
            map_object_table: Function::resolve(tables, "GetMapObjectDataTable", &["WorldContextObject"])?,
            row_names: Function::resolve(row_library, "GetDataTableRowNames", &["Table", "OutRowNames"])?,
            item_manager: Function::resolve(utility, "GetItemIDManager", &["WorldContextObject"])?,
            field_offset: ue::property_offset(lottery, "FieldName")?,
            lottery_item_offset: ue::property_offset(lottery, "StaticItemId")?,
            class_soft_offset: ue::property_offset(ue::find("/Script/Pal.PalMapObjectMasterData")?, "BlueprintClassSoft")?,
            item_data_offset: ue::property_offset(ue::find("/Script/Pal.PalItemIDManager")?, "StaticItemDataAsset")?,
            item_type_offset: ue::property_offset(ue::find("/Script/Pal.PalStaticItemDataBase")?, "TypeB")?,
            spawn_object_offset: ue::property_offset(spawner, "SpawnMapObjectId")?,
            spawn_lottery_offset: ue::property_offset(spawner, "FieldLotteryName")?,
            spawn_multi_flag_offset: ue::property_offset(spawner, "bLotteryByMultiTreasureBoxLotteryParameters")?,
            spawn_multi_offset: ue::property_offset(spawner, "MultiTreasureBoxLotteryParameters")?,
            multi_object_offset: ue::property_offset(multi, "SpawnMapObjectId")?,
            multi_lottery_offset: ue::property_offset(multi, "FieldLotteryName")?,
            templates: Templates::new()?,
            parent_tag: Name::new("ParentClass"),
            helpers,
            tables,
            row_library,
            utility,
            parents: HashMap::new(),
            lottery: HashMap::new(),
            rows: Vec::new(),
            piles: HashSet::new(),
            item_types: HashMap::new(),
            fixed: BTreeSet::new(),
            pile_groups: HashMap::new(),
            other_groups: HashSet::new(),
            finished: None,
        })
    }

    /// The finished list of item ids with their Item pickups sub-group, handed out once.
    pub fn take_finished(&mut self) -> Option<Vec<(String, usize)>> {
        self.finished.take()
    }

    /// One step of the work per frame. A failure is logged once and ends the list where it is.
    pub fn update(&mut self, world: Obj, assets: &mut Assets) {
        let result = match self.step {
            Step::Start => self.list_classes(),
            Step::Lottery { .. } => self.read_lottery(world),
            Step::MapObjects { .. } => self.read_map_objects(world),
            Step::Items { .. } => self.read_items(world),
            Step::Tags { .. } => self.read_tags(),
            Step::Load { .. } => self.load(world, assets),
            Step::Done => return,
        };
        if let Err(reason) = result {
            host::warning(&format!("item pickup list incomplete: {reason}"));
            self.finish();
        }
    }

    fn list_classes(&mut self) -> Result<(), String> {
        let registry: [*mut c_void; 2] = self.get_registry.call(self.helpers, |_| {}).returned();
        let registry = Obj::from_raw(registry[0]).ok_or("no asset registry")?;
        let class_path = [Name::new("/Script/Engine"), Name::new("BlueprintGeneratedClass")];
        self.assets_by_class.call(registry, |a| {
            a.set(0, class_path);
            a.set(2, false);
        });
        let classes: RawArray = self.assets_by_class.param(1);
        if classes.len() == 0 {
            return Err("the asset registry lists no blueprint classes".to_owned());
        }
        self.step = Step::Lottery { classes };
        Ok(())
    }

    fn read_lottery(&mut self, world: Obj) -> Result<(), String> {
        let Step::Lottery { classes } = self.step else { return Ok(()) };
        let table = self.table(Which::Lottery, world)?;
        let mut rows = Vec::new();
        ue::data_table_rows(table, &mut rows)?;
        for &row in &rows {
            let group: Name = unsafe { ue::read_at(row, self.field_offset) };
            let item: Name = unsafe { ue::read_at(row, self.lottery_item_offset) };
            self.lottery.entry(group).or_default().push(item);
        }
        self.step = Step::MapObjects { classes };
        Ok(())
    }

    fn read_map_objects(&mut self, world: Obj) -> Result<(), String> {
        let Step::MapObjects { classes } = self.step else { return Ok(()) };
        let table = self.table(Which::MapObjects, world)?;
        let mut rows = Vec::new();
        ue::data_table_rows(table, &mut rows)?;
        self.row_names.call(self.row_library, |a| a.set_obj(0, Some(table)));
        let names: RawArray = self.row_names.param(1);
        if names.len() != rows.len() {
            return Err(format!("map object table has {} rows but {} row names", rows.len(), names.len()));
        }
        for (index, &row) in rows.iter().enumerate() {
            let id: Name = unsafe { ue::read_at(names.data.cast(), index * size_of::<Name>()) };
            let path = unsafe { ue::soft_path(row.cast::<u8>().add(self.class_soft_offset)) };
            self.rows.push((id, path));
        }
        self.step = Step::Items { classes };
        Ok(())
    }

    /// The type of every item, which picks its sub-group and tells eggs apart without going by names.
    fn read_items(&mut self, world: Obj) -> Result<(), String> {
        let Step::Items { classes } = self.step else { return Ok(()) };
        let manager: *mut c_void = self.item_manager.call(self.utility, |a| a.set_obj(0, Some(world))).returned();
        let manager = Obj::from_raw(manager).ok_or("no item manager")?;
        let data = unsafe { manager.read_obj(self.item_data_offset) }.ok_or("no item data")?;
        let mut pairs = Vec::new();
        let value_offset = ue::map_entries(ue::find("/Script/Pal.PalStaticItemDataAsset")?, "StaticItemDataMap", data.raw(), &mut pairs)?;
        for &pair in &pairs {
            let Some(item) = Obj::from_raw(unsafe { ue::read_at(pair, value_offset) }) else { continue };
            let id = unsafe { ue::read_at::<Name>(pair, 0) }.text();
            self.item_types.insert(id, unsafe { item.read::<u8>(self.item_type_offset) });
        }
        self.step = Step::Tags { classes, next: 0 };
        Ok(())
    }

    fn table(&mut self, which: Which, world: Obj) -> Result<Obj, String> {
        let function = match which {
            Which::Lottery => &mut self.lottery_table,
            Which::MapObjects => &mut self.map_object_table,
        };
        let table: *mut c_void = function.call(self.tables, |a| a.set_obj(0, Some(world))).returned();
        Obj::from_raw(table).ok_or_else(|| "a master data table is missing".to_owned())
    }

    /// Reads blueprint parent classes from the asset registry tags, a slice per frame.
    fn read_tags(&mut self) -> Result<(), String> {
        let Step::Tags { classes, next } = &mut self.step else { return Ok(()) };
        let (classes, started) = (*classes, Instant::now());
        while *next < classes.len() {
            let asset = unsafe { std::slice::from_raw_parts(classes.data.add(*next * ASSET_DATA_SIZE), ASSET_DATA_SIZE) };
            *next += 1;
            let tag = self.parent_tag;
            self.tag_value.call_reusing(self.helpers, |a| {
                a.set_bytes(0, asset);
                a.set(1, tag);
            });
            if self.tag_value.returned::<bool>() {
                let tag = self.tag_value.param::<EngineString>(2).text();
                let parent = class_path(&tag);
                let package: Name = unsafe { ue::read_at(asset.as_ptr().cast_mut().cast(), 0) };
                let name: Name = unsafe { ue::read_at(asset.as_ptr().cast_mut().cast(), ASSET_NAME_OFFSET) };
                self.parents.insert(format!("{}.{}", package.text(), name.text()), parent.to_owned());
            }
            if over_budget(started) {
                return Ok(());
            }
        }
        self.plan_loads();
        Ok(())
    }

    fn descends(&self, class: &str, base: &str) -> bool {
        let mut current = class;
        for _ in 0..64 {
            if current == base {
                return true;
            }
            let Some(parent) = self.parents.get(current) else { return false };
            current = parent;
        }
        false
    }

    fn plan_loads(&mut self) {
        let mut pending = Vec::new();
        for &(id, ref path) in &self.rows {
            if is_skill_fruit(&id.text()) {
                continue;
            }
            if self.descends(path, PICKUP_BASE) {
                pending.push((path.clone(), Job::Pickup));
            } else if self.descends(path, PILE_BASE) {
                self.piles.insert(id);
            }
        }
        let spawners: Vec<String> =
            self.parents.keys().filter(|class| self.descends(class, SPAWNER_BASE)).cloned().collect();
        pending.extend(spawners.into_iter().map(|class| (class, Job::Spawner)));
        host::info(&format!(
            "item pickup list: {} blueprint classes, {} pickup blueprints and {} treasure box spawners to read",
            self.parents.len(),
            pending.iter().filter(|(_, job)| matches!(job, Job::Pickup)).count(),
            pending.iter().filter(|(_, job)| matches!(job, Job::Spawner)).count(),
        ));
        self.rows.clear();
        self.step = Step::Load { pending };
    }

    /// Asks for the blueprints in the background, starting no more than fits the frame's budget.
    fn load(&mut self, world: Obj, assets: &mut Assets) -> Result<(), String> {
        let Step::Load { pending } = &mut self.step else { return Ok(()) };
        let mut jobs = std::mem::take(pending);
        let started = Instant::now();
        jobs.retain(|(path, job)| {
            if over_budget(started) {
                return true;
            }
            match assets.get(world, path) {
                Load::Waiting => true,
                Load::Failed => {
                    host::warning(&format!("item pickup list: {path} did not load"));
                    false
                }
                Load::Ready(class) => {
                    match job {
                        Job::Pickup => self.fixed.extend(self.templates.drop_items(class)),
                        Job::Spawner => self.read_spawner(path),
                    }
                    false
                }
            }
        });
        if jobs.is_empty() {
            self.finish();
        } else if let Step::Load { pending } = &mut self.step {
            *pending = jobs;
        }
        Ok(())
    }

    /// Sorts the lottery groups a spawner blueprint uses into item pile ones and the rest, from its class defaults.
    fn read_spawner(&mut self, path: &str) {
        let Some((package, name)) = path.rsplit_once('.') else { return };
        let Ok(defaults) = ue::find(&format!("{package}.Default__{name}")) else {
            host::warning(&format!("item pickup list: no class defaults for {path}"));
            return;
        };
        let mut pairs: Vec<(Name, Name)> = Vec::new();
        if unsafe { defaults.read::<u8>(self.spawn_multi_flag_offset) } != 0 {
            if let Some((data, len)) = unsafe { ue::array_at(defaults.raw(), self.spawn_multi_offset) } {
                for index in 0..len {
                    let entry = unsafe { data.cast::<u8>().add(index * LOTTERY_PARAMETER_SIZE) }.cast::<c_void>();
                    pairs.push(unsafe { (ue::read_at(entry, self.multi_object_offset), ue::read_at(entry, self.multi_lottery_offset)) });
                }
            }
        } else {
            pairs.push(unsafe { (defaults.read(self.spawn_object_offset), defaults.read(self.spawn_lottery_offset)) });
        }
        for (object, group) in pairs {
            if self.piles.contains(&object) {
                self.pile_groups.entry(group).or_insert_with(|| name.to_owned());
            } else {
                self.other_groups.insert(group);
            }
        }
    }

    /// A lottery group a spawner also uses for something that is not an item pile, such as a chest, is that
    /// thing's lottery, so its items are left out.
    fn finish(&mut self) {
        let mut from_piles = BTreeSet::new();
        for (group, spawner) in &self.pile_groups {
            if self.other_groups.contains(group) {
                host::info(&format!("item pickup list: left out lottery {} of {spawner}, chests use it too", group.text()));
                continue;
            }
            match self.lottery.get(group) {
                Some(items) => from_piles.extend(items.iter().map(|item| item.text())),
                None => host::warning(&format!("item pickup list: {spawner} uses lottery {}, which is not in the lottery table", group.text())),
            }
        }
        let eggs: BTreeSet<String> =
            self.item_types.iter().filter(|&(_, &kind)| kind == EGG_ITEM_TYPE).map(|(id, _)| id.clone()).collect();
        let all: BTreeSet<&String> = self.fixed.iter().chain(&from_piles).chain(&eggs).collect();
        host::info(&format!(
            "item pickup list: {} items ({} from pickup blueprints, {} from item piles, {} eggs)",
            all.len(),
            self.fixed.len(),
            from_piles.len(),
            eggs.len()
        ));
        self.finished = Some(
            all.into_iter()
                .map(|id| (id.clone(), pickup_kind(self.item_types.get(id).copied().unwrap_or_default())))
                .collect(),
        );
        self.parents = HashMap::new();
        self.lottery = HashMap::new();
        self.item_types = HashMap::new();
        self.step = Step::Done;
    }
}

#[derive(Clone, Copy)]
enum Which {
    Lottery,
    MapObjects,
}

/// `/Script/CoreUObject.Class'/Script/Pal.X'` to `/Script/Pal.X`.
fn class_path(tag: &str) -> &str {
    match (tag.find('\''), tag.rfind('\'')) {
        (Some(start), Some(end)) if end > start => &tag[start + 1..end],
        _ => tag,
    }
}

/// Reads the items of the pickup parameter component templates of a blueprint class and its blueprint parents.
struct Templates {
    blueprint_class: Obj,
    component_class: Obj,
    scs_offset: usize,
    handler_offset: usize,
    nodes_offset: usize,
    node_template_offset: usize,
    records_offset: usize,
    record_template_offset: usize,
    drop_items_offset: usize,
}

impl Templates {
    fn new() -> Result<Self, String> {
        let blueprint_class = ue::find("/Script/Engine.BlueprintGeneratedClass")?;
        let component_class = ue::find("/Script/Pal.PalMapObjectPickupItemParameterComponent")?;
        Ok(Self {
            scs_offset: ue::property_offset(blueprint_class, "SimpleConstructionScript")?,
            handler_offset: ue::property_offset(blueprint_class, "InheritableComponentHandler")?,
            nodes_offset: ue::property_offset(ue::find("/Script/Engine.SimpleConstructionScript")?, "AllNodes")?,
            node_template_offset: ue::property_offset(ue::find("/Script/Engine.SCS_Node")?, "ComponentTemplate")?,
            records_offset: ue::property_offset(ue::find("/Script/Engine.InheritableComponentHandler")?, "Records")?,
            record_template_offset: ue::property_offset(ue::find("/Script/Engine.ComponentOverrideRecord")?, "ComponentTemplate")?,
            drop_items_offset: ue::property_offset(component_class, "DropItems")?,
            blueprint_class,
            component_class,
        })
    }

    /// A child's override comes before its parent's template, so the nearest class with items decides.
    fn drop_items(&self, class: Obj) -> Vec<String> {
        let mut current = Some(class);
        while let Some(class) = current.filter(|&class| ue::is_a(class, self.blueprint_class)) {
            let mut found: Vec<Obj> = Vec::new();
            unsafe {
                if let Some(handler) = class.read_obj(self.handler_offset)
                    && let Some((data, len)) = ue::array_at(handler.raw(), self.records_offset)
                {
                    found.extend((0..len).filter_map(|i| {
                        Obj::from_raw(ue::read_at(data, i * OVERRIDE_RECORD_SIZE + self.record_template_offset))
                    }));
                }
                if let Some(scs) = class.read_obj(self.scs_offset)
                    && let Some((data, len)) = ue::array_at(scs.raw(), self.nodes_offset)
                {
                    found.extend((0..len).filter_map(|i| {
                        Obj::from_raw(ue::read_at(data, i * size_of::<*mut c_void>()))?.read_obj(self.node_template_offset)
                    }));
                }
            }
            let items: Vec<String> = found
                .into_iter()
                .filter(|&template| ue::is_a(template, self.component_class))
                .flat_map(|template| self.items_of(template))
                .collect();
            if !items.is_empty() {
                return items;
            }
            current = ue::super_struct(class);
        }
        Vec::new()
    }

    fn items_of(&self, template: Obj) -> Vec<String> {
        let Some((data, len)) = (unsafe { ue::array_at(template.raw(), self.drop_items_offset) }) else { return Vec::new() };
        (0..len).map(|i| unsafe { ue::read_at::<Name>(data, i * DROP_ITEM_SIZE) }.text()).collect()
    }
}
