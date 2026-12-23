//! Maps and meshes of the game.

use toaster_engine::types::MeshIndex;

/// Selectable battlefield maps switchable from the Escape menu.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum MapId {
    #[default]
    EarthOutpost = 0,
    AlienHive = 1,
    NeonCity = 2,
    Blackstorm = 3,
    /// LV-2: a refinery with a contaminated warehouse.
    Refinery = 4,
    /// Aircraft carrier at sea: vehicles, no hostiles.
    Carrier = 5,
    /// Jungle with dinosaurs.
    Jungle = 6,
    /// Research station with infected.
    Antarctica = 7,
    /// Island with an old fort: jets, landing craft and soldiers that shoot back.
    Fortress = 8,
}

impl MapId {
    /// Cycles through all maps (Escape menu MAP entry).
    pub fn next(self) -> Self {
        match self {
            Self::EarthOutpost => Self::AlienHive,
            Self::AlienHive => Self::NeonCity,
            Self::NeonCity => Self::Blackstorm,
            Self::Blackstorm => Self::Refinery,
            Self::Refinery => Self::Carrier,
            Self::Carrier => Self::Jungle,
            Self::Jungle => Self::Antarctica,
            Self::Antarctica => Self::Fortress,
            Self::Fortress => Self::EarthOutpost,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::EarthOutpost => "EARTH OUTPOST",
            Self::AlienHive => "LV-426 ALIEN HIVE",
            Self::NeonCity => "NEON SQUARE",
            Self::Blackstorm => "BLACKSTORM FRONT",
            Self::Refinery => "LV-2 REFINERY",
            Self::Carrier => "OPEN SEA CARRIER",
            Self::Jungle => "LOST VALLEY",
            Self::Antarctica => "ANTARCTICA",
            Self::Fortress => "FORTRESS ISLAND",
        }
    }
}

/// Built-in procedural mesh identifiers.
#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum MeshId {
    Terrain = 0,
    Box = 1,
    Cylinder = 2,
    Tree = 3,
    Sandbag = 4,
    Crate = 5,
    RuinWall = 6,
    HumanoidBody = 7,
    HumanoidHead = 8,
    HumanoidUpperArm = 9,
    WeaponRifle = 10,
    Tracer = 11,
    Particle = 12,
    ZombieUnified = 13,
    Dropship = 14,
    AlienHiveSpire = 15,
    AlienEgg = 16,
    XenomorphUnified = 17,
    TerrainAlien = 18,
    WeaponPistol = 19,
    WeaponSmg = 20,
    WeaponFlamer = 21,
    WeaponM249 = 22,
    HumanoidForearm = 23,
    HumanoidThigh = 24,
    HumanoidFace = 25,
    HumanoidShin = 26,
    ZombieLod = 27,
    XenomorphLod = 28,
    TreeLod = 29,
    Barrel = 30,
    Truck = 31,
    Watchtower = 32,
    GrassPatch = 33,
    Rock = 34,
    HiveArch = 35,
    BarbedWire = 36,
    ResinWall = 37,
    Rubble = 38,
    DeadTree = 39,
    HouseWall = 40,
    HiveTendrils = 41,
    /// Mirrored forearm with the thumb on the other side (right hand).
    HumanoidForearmR = 42,
    // Police tactical officer: same skeleton as the marine, left and right limbs modeled apart.
    OfficerBody = 43,
    OfficerFace = 44,
    OfficerHelmet = 45,
    OfficerUpperArmL = 46,
    OfficerUpperArmR = 47,
    OfficerForearmL = 48,
    OfficerForearmR = 49,
    OfficerThighL = 50,
    OfficerThighR = 51,
    OfficerShin = 52,
    /// Forearms with an open hand, used by the bind (T) pose.
    OfficerForearmOpenL = 53,
    OfficerForearmOpenR = 54,
    /// The officer's version of the assault rifle.
    WeaponCarbine = 55,
    // NEON SQUARE and BLACKSTORM.
    TerrainCity = 56,
    TowerTall = 57,
    TowerBlock = 58,
    Billboard = 59,
    BillboardTall = 60,
    Sedan = 61,
    Taxi = 62,
    PoliceCar = 63,
    Ambulance = 64,
    StreetLamp = 65,
    TrafficLight = 66,
    CityStairs = 67,
    Barrier = 68,
    TerrainWaste = 69,
    TankWreck = 70,
    Bomber = 71,
    MachineSpire = 72,
    StormCloud = 73,
    Raptor = 74,
    Rex = 75,
    Squid = 76,
    Android = 77,
    Juggernaut = 78,
    Sentinel = 79,
    Walker = 80,
    DroneGun = 81,
    DroneMissile = 82,
    Missile = 83,
    TerrainRefinery = 84,
    HallBase = 85,
    HallTop = 86,
    Container = 87,
    ContainerBurst = 88,
    StorageTank = 89,
    Column = 90,
    PipeRack = 91,
    Flare = 92,
    LandingPad = 93,
    Habitat = 94,
    Dome = 95,
    LabStation = 96,
    Beacon = 97,
    Hangar = 98,
    Mothership = 99,
    ColonyGround = 100,
    // Vehicles that carry soldiers, and the bigger city.
    Helicopter = 101,
    Rotor = 102,
    AssaultBoat = 103,
    TowerGlass = 104,
    Bus = 105,
    FireTruck = 106,
    // Open sea.
    Carrier = 107,
    Islet = 108,
    Jet = 109,
    Sea = 110,
    TerrainJungle = 111,
    RiverWater = 112,
    JungleTree = 113,
    Palm = 114,
    Fern = 115,
    Temple = 116,
    TerrainIce = 117,
    Serac = 118,
    IceModule = 119,
    Radome = 120,
    LittleBird = 121,
    LittleRotor = 122,
    Osprey = 123,
    Nacelle = 124,
    ProRotor = 125,
    Seabed = 126,
    /// Flat ring of radius 1 under selected vehicles.
    SelectRing = 127,
    // Fortress island.
    FortressIsle = 128,
    FortWall = 129,
    FortTower = 130,
    FortGate = 131,
    FortBarracks = 132,
    Hedgehog = 133,
    // Vertical takeoff fighter and its parts.
    JetVtol = 134,
    JetNozzle = 135,
    JetGear = 136,
    // Anti-aircraft guns: bases and the parts that aim.
    TwinBase = 137,
    TwinCradle = 138,
    HeavyBase = 139,
    HeavyCradle = 140,
    RocketTruck = 141,
    RocketPod = 142,
    // Landing force.
    Hovercraft = 143,
    HoverRamp = 144,
    Armor = 145,
    ArmorTurret = 146,
    Parachute = 147,
    /// Inside of a tiltrotor.
    Cabin = 148,
    COUNT = 149,
}

impl MeshId {
    pub const ALL_COUNT: usize = MeshId::COUNT as usize;
}

impl From<MeshId> for MeshIndex {
    fn from(id: MeshId) -> Self {
        Self(id as usize)
    }
}
