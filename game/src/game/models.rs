//! Meshes of the game by family. Embedded glTF models (`assets`) take precedence; everything else is generated
//! at startup by the procedural builders.

mod assets;
mod beasts;
mod carbine;
pub mod carrier;
pub mod city;
pub mod antarctica;
pub mod flak;
pub mod fortress;
pub mod jets;
pub mod jungle;
pub mod landing;
pub mod drones;
mod dropship;
#[cfg(test)]
mod lod_tests;
mod officer;
mod props;
pub mod refinery;
pub mod soldier;
mod terrain;
mod weapons;
pub mod vehicles;
mod xeno;
mod zombie;

pub use terrain::{grass_cover, raycast_ground, set_ground_profile, terrain_ceiling, terrain_height, GroundProfile};

use toaster_engine::mesh::flat::tag_material;
use toaster_engine::mesh::{build_parallel, optimize, MeshKind, MeshTraits, OptimizedMesh};
use toaster_engine::types::{MeshData, MAT_CONCRETE, MAT_GUNMETAL, MAT_PAINT, MAT_PLAIN, MAT_SKIN};
use crate::game::ids::MeshId;

fn build(id: usize) -> MeshData {
    match id {
        i if i == MeshId::Terrain as usize => terrain::earth(),
        i if i == MeshId::Box as usize => props::unit_box(),
        i if i == MeshId::Cylinder as usize => props::unit_cylinder(),
        i if i == MeshId::Tree as usize => props::conifer(0),
        i if i == MeshId::Sandbag as usize => props::sandbags(),
        i if i == MeshId::Crate as usize => props::supply_crate(),
        i if i == MeshId::RuinWall as usize => props::ruin_wall(),
        i if i == MeshId::HumanoidBody as usize => soldier::body(),
        i if i == MeshId::HumanoidHead as usize => soldier::helmet(),
        i if i == MeshId::HumanoidUpperArm as usize => soldier::upper_arm(),
        i if i == MeshId::WeaponRifle as usize => weapons::rifle(),
        i if i == MeshId::Tracer as usize => props::tracer(),
        i if i == MeshId::Particle as usize => props::particle(),
        i if i == MeshId::ZombieUnified as usize => zombie::build(0),
        i if i == MeshId::Dropship as usize => dropship::build(),
        i if i == MeshId::AlienHiveSpire as usize => props::hive_spire(),
        i if i == MeshId::AlienEgg as usize => props::alien_egg(),
        i if i == MeshId::XenomorphUnified as usize => xeno::build(0),
        i if i == MeshId::TerrainAlien as usize => terrain::alien(),
        i if i == MeshId::WeaponPistol as usize => weapons::pistol(),
        i if i == MeshId::WeaponSmg as usize => weapons::smg(),
        i if i == MeshId::WeaponFlamer as usize => weapons::flamer(),
        i if i == MeshId::WeaponM249 as usize => weapons::m249(),
        i if i == MeshId::HumanoidForearm as usize => soldier::forearm(false),
        i if i == MeshId::HumanoidForearmR as usize => soldier::forearm(true),
        i if i == MeshId::HumanoidThigh as usize => soldier::thigh(),
        i if i == MeshId::HumanoidFace as usize => soldier::face(),
        i if i == MeshId::HumanoidShin as usize => soldier::shin(),
        i if i == MeshId::ZombieLod as usize => zombie::build(1),
        i if i == MeshId::XenomorphLod as usize => xeno::build(1),
        i if i == MeshId::TreeLod as usize => props::conifer(1),
        i if i == MeshId::Barrel as usize => props::barrel(),
        i if i == MeshId::Truck as usize => props::truck(),
        i if i == MeshId::Watchtower as usize => props::watchtower(),
        i if i == MeshId::GrassPatch as usize => props::grass_patch(),
        i if i == MeshId::Rock as usize => props::rock(),
        i if i == MeshId::HiveArch as usize => props::hive_arch(),
        i if i == MeshId::BarbedWire as usize => props::barbed_wire(),
        i if i == MeshId::ResinWall as usize => props::resin_wall(),
        i if i == MeshId::Rubble as usize => props::rubble(),
        i if i == MeshId::DeadTree as usize => props::dead_tree(),
        i if i == MeshId::HouseWall as usize => props::house_wall(),
        i if i == MeshId::HiveTendrils as usize => props::hive_tendrils(),
        i if i == MeshId::OfficerBody as usize => officer::body(),
        i if i == MeshId::OfficerFace as usize => officer::face(),
        i if i == MeshId::OfficerHelmet as usize => officer::helmet(),
        i if i == MeshId::OfficerUpperArmL as usize => officer::upper_arm(false),
        i if i == MeshId::OfficerUpperArmR as usize => officer::upper_arm(true),
        i if i == MeshId::OfficerForearmL as usize => officer::forearm(false, false),
        i if i == MeshId::OfficerForearmR as usize => officer::forearm(true, false),
        i if i == MeshId::OfficerThighL as usize => officer::thigh(false),
        i if i == MeshId::OfficerThighR as usize => officer::thigh(true),
        i if i == MeshId::OfficerShin as usize => officer::shin(),
        i if i == MeshId::OfficerForearmOpenL as usize => officer::forearm(false, true),
        i if i == MeshId::OfficerForearmOpenR as usize => officer::forearm(true, true),
        i if i == MeshId::WeaponCarbine as usize => carbine::build(),
        i if i == MeshId::TerrainWaste as usize => terrain::waste(),
        i if i == MeshId::TerrainCity as usize => tag_material(city::terrain_city(), MAT_CONCRETE),
        i if i == MeshId::TowerTall as usize => tag_material(city::tower_tall(), MAT_CONCRETE),
        i if i == MeshId::TowerBlock as usize => tag_material(city::tower_block(), MAT_CONCRETE),
        i if i == MeshId::Billboard as usize => tag_material(city::billboard(), MAT_PLAIN),
        i if i == MeshId::BillboardTall as usize => tag_material(city::billboard_tall(), MAT_PLAIN),
        i if i == MeshId::Sedan as usize => tag_material(city::sedan_civilian(), MAT_PAINT),
        i if i == MeshId::Taxi as usize => tag_material(city::sedan_taxi(), MAT_PAINT),
        i if i == MeshId::PoliceCar as usize => tag_material(city::sedan_police(), MAT_PAINT),
        i if i == MeshId::Ambulance as usize => tag_material(city::ambulance(), MAT_PAINT),
        i if i == MeshId::StreetLamp as usize => tag_material(city::street_lamp(), MAT_PAINT),
        i if i == MeshId::TrafficLight as usize => tag_material(city::traffic_light(), MAT_PAINT),
        i if i == MeshId::CityStairs as usize => tag_material(city::city_stairs(), MAT_PLAIN),
        i if i == MeshId::Barrier as usize => tag_material(city::barrier(), MAT_PAINT),
        i if i == MeshId::TankWreck as usize => tag_material(city::tank_wreck(), MAT_PAINT),
        i if i == MeshId::Bomber as usize => tag_material(city::bomber(), MAT_PAINT),
        i if i == MeshId::MachineSpire as usize => tag_material(city::machine_spire(), MAT_GUNMETAL),
        i if i == MeshId::StormCloud as usize => tag_material(city::storm_cloud(), MAT_PLAIN),
        i if i == MeshId::Raptor as usize => tag_material(beasts::raptor(), MAT_SKIN),
        i if i == MeshId::Rex as usize => tag_material(beasts::rex(), MAT_SKIN),
        i if i == MeshId::Squid as usize => tag_material(beasts::squid(), MAT_SKIN),
        i if i == MeshId::Android as usize => tag_material(beasts::android(), MAT_GUNMETAL),
        i if i == MeshId::Juggernaut as usize => tag_material(beasts::juggernaut(), MAT_GUNMETAL),
        i if i == MeshId::Sentinel as usize => tag_material(beasts::sentinel(), MAT_GUNMETAL),
        i if i == MeshId::Walker as usize => tag_material(beasts::walker(), MAT_GUNMETAL),
        i if i == MeshId::DroneGun as usize => drones::gun(),
        i if i == MeshId::DroneMissile as usize => drones::missile_carrier(),
        i if i == MeshId::Missile as usize => drones::missile(),
        i if i == MeshId::TerrainRefinery as usize => terrain::refinery(),
        i if i == MeshId::HallBase as usize => refinery::hall_base(),
        i if i == MeshId::HallTop as usize => refinery::hall_top(),
        i if i == MeshId::Container as usize => refinery::container(false),
        i if i == MeshId::ContainerBurst as usize => refinery::container(true),
        i if i == MeshId::StorageTank as usize => refinery::storage_tank(),
        i if i == MeshId::Column as usize => refinery::column(),
        i if i == MeshId::PipeRack as usize => refinery::pipe_rack(),
        i if i == MeshId::Flare as usize => refinery::flare(),
        i if i == MeshId::LandingPad as usize => refinery::landing_pad(),
        i if i == MeshId::Habitat as usize => refinery::habitat(),
        i if i == MeshId::Dome as usize => refinery::dome(),
        i if i == MeshId::LabStation as usize => refinery::lab_station(),
        i if i == MeshId::Beacon as usize => refinery::beacon(),
        i if i == MeshId::Hangar as usize => refinery::hangar(),
        i if i == MeshId::Mothership as usize => refinery::mothership(),
        i if i == MeshId::ColonyGround as usize => refinery::colony_ground(),
        i if i == MeshId::Helicopter as usize => vehicles::helicopter(),
        i if i == MeshId::Rotor as usize => vehicles::rotor(),
        i if i == MeshId::AssaultBoat as usize => vehicles::boat(),
        i if i == MeshId::TowerGlass as usize => tag_material(city::tower_glass(), MAT_CONCRETE),
        i if i == MeshId::Bus as usize => tag_material(city::bus(), MAT_PAINT),
        i if i == MeshId::FireTruck as usize => tag_material(city::fire_truck(), MAT_PAINT),
        i if i == MeshId::Carrier as usize => carrier::ship(),
        i if i == MeshId::Islet as usize => carrier::islet(),
        i if i == MeshId::Jet as usize => carrier::jet(),
        i if i == MeshId::Sea as usize => carrier::sea(),
        i if i == MeshId::Seabed as usize => carrier::seabed(),
        i if i == MeshId::LittleBird as usize => vehicles::little_bird(),
        i if i == MeshId::LittleRotor as usize => vehicles::little_rotor(),
        i if i == MeshId::Osprey as usize => vehicles::osprey(),
        i if i == MeshId::Nacelle as usize => vehicles::nacelle(),
        i if i == MeshId::ProRotor as usize => vehicles::prop_rotor(),
        i if i == MeshId::SelectRing as usize => vehicles::select_ring(),
        i if i == MeshId::TerrainJungle as usize => jungle::terrain(),
        i if i == MeshId::RiverWater as usize => jungle::water(),
        i if i == MeshId::JungleTree as usize => jungle::tree(),
        i if i == MeshId::Palm as usize => jungle::palm(),
        i if i == MeshId::Fern as usize => jungle::fern(),
        i if i == MeshId::Temple as usize => jungle::temple(),
        i if i == MeshId::TerrainIce as usize => antarctica::terrain(),
        i if i == MeshId::Serac as usize => antarctica::serac(),
        i if i == MeshId::IceModule as usize => antarctica::module(),
        i if i == MeshId::Radome as usize => antarctica::radome(),
        i if i == MeshId::FortressIsle as usize => fortress::terrain(),
        i if i == MeshId::FortWall as usize => fortress::wall(),
        i if i == MeshId::FortTower as usize => fortress::tower(),
        i if i == MeshId::FortGate as usize => fortress::gate(),
        i if i == MeshId::FortBarracks as usize => fortress::barracks(),
        i if i == MeshId::Hedgehog as usize => fortress::hedgehog(),
        i if i == MeshId::JetVtol as usize => jets::body(),
        i if i == MeshId::JetNozzle as usize => jets::nozzle(),
        i if i == MeshId::JetGear as usize => jets::gear(),
        i if i == MeshId::TwinBase as usize => flak::twin_base(),
        i if i == MeshId::TwinCradle as usize => flak::twin_cradle(),
        i if i == MeshId::HeavyBase as usize => flak::heavy_base(),
        i if i == MeshId::HeavyCradle as usize => flak::heavy_cradle(),
        i if i == MeshId::RocketTruck as usize => flak::truck_base(),
        i if i == MeshId::RocketPod as usize => flak::truck_pod(),
        i if i == MeshId::Hovercraft as usize => landing::hovercraft(),
        i if i == MeshId::HoverRamp as usize => landing::ramp(),
        i if i == MeshId::Armor as usize => landing::armor(),
        i if i == MeshId::ArmorTurret as usize => landing::armor_turret(),
        i if i == MeshId::Parachute as usize => landing::parachute(),
        i if i == MeshId::Cabin as usize => landing::cabin(),
        _ => unreachable!("mesh id {id} has no builder"),
    }
}

fn traits(id: usize) -> MeshTraits {
    use MeshId::*;
    let any = |list: &[MeshId]| list.iter().any(|&m| m as usize == id);
    let kind = if any(&[Terrain, TerrainAlien, TerrainWaste, TerrainRefinery, TerrainJungle, TerrainIce, FortressIsle]) {
        MeshKind::Terrain
    } else if any(&[ZombieLod, XenomorphLod, Raptor, Rex, Squid, Android, Juggernaut, Sentinel, Walker]) {
        MeshKind::Creature
    } else if any(&[ZombieUnified, XenomorphUnified, Tree, TreeLod, TerrainCity, Carrier, Sea, Seabed, Islet, SelectRing, RiverWater, JungleTree, Palm, Fern]) {
        MeshKind::Full
    } else if any(&[GrassPatch]) {
        MeshKind::Grass
    } else if any(&[BarbedWire]) {
        MeshKind::Thin
    } else {
        MeshKind::Static
    };
    let flat = any(&[TerrainCity, ColonyGround, Islet, Sea, Seabed, SelectRing, RiverWater, Fern, StormCloud, Tracer, Particle, HiveTendrils, BarbedWire, Rubble, Cabin]);
    MeshTraits {
        kind,
        organic: any(&[AlienHiveSpire, HiveArch, ResinWall, HiveTendrils]),
        casts_shadow: !flat && !matches!(kind, MeshKind::Terrain | MeshKind::Grass),
        water: any(&[Sea, RiverWater]),
        // Conifer shadows are soft blobs at 8 cm per texel: the LOD tree is enough.
        shadow_mesh: any(&[Tree]).then_some(TreeLod.into()),
    }
}

/// Builds every mesh in `MeshId` order and prepares it for the GPU.
pub fn build_all_meshes() -> Vec<OptimizedMesh> {
    let imported = assets::load();
    build_parallel(MeshId::ALL_COUNT, |id| optimize(imported[id].clone().unwrap_or_else(|| build(id)), traits(id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Triangle budgets protect the TOASTER target: hordes are bounded by the LOD meshes.
    #[test]
    fn meshes_are_valid_and_within_budget() {
        let meshes = build_parallel(MeshId::ALL_COUNT, build);
        assert_eq!(meshes.len(), MeshId::ALL_COUNT);
        for (id, m) in meshes.iter().enumerate() {
            let tris = m.indices.len() / 3;
            println!("mesh {id:2}: {:6} verts {tris:6} tris", m.vertices.len());
            assert!(!m.vertices.is_empty() && m.indices.len() % 3 == 0, "mesh {id} is empty or malformed");
            assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()), "mesh {id} index out of range");
            assert!(m.vertices.iter().all(|v| v.position.iter().all(|c| c.is_finite())), "mesh {id} has NaN");
        }
        let tris = |id: MeshId| meshes[id as usize].indices.len() / 3;
        assert!(tris(MeshId::ZombieLod) <= 1_400);
        assert!(tris(MeshId::XenomorphLod) <= 1_800);
        assert!(tris(MeshId::TreeLod) <= 200);
        assert!(tris(MeshId::GrassPatch) <= 600);
        // Beast rigs: the part id range selects the species animation in anim_beast.wgsl.
        for (id, lo, hi) in [
            (MeshId::Raptor, 0, 6),
            (MeshId::Rex, 0, 6),
            (MeshId::Squid, 16, 27),
            (MeshId::Android, 32, 37),
            (MeshId::Juggernaut, 32, 37),
            (MeshId::Sentinel, 48, 57),
            (MeshId::Walker, 64, 70),
        ] {
            let verts = &meshes[id as usize].vertices;
            assert!(verts.iter().all(|v| (lo..=hi).contains(&v.normal[3])), "{id:?} part out of range");
            assert!(verts.iter().any(|v| v.color[3] == toaster_engine::types::MAT_GLOW), "{id:?} has no glow");
        }
        // Ground meshes stay at y >= 0 on the flat city.
        assert!(meshes[MeshId::TerrainCity as usize].vertices.iter().all(|v| v.position[1] >= 0.0));
    }

    /// Triangle winding must agree with the shading normals (area weighted).
    #[test]
    fn winding_matches_normals() {
        for (id, m) in build_parallel(MeshId::ALL_COUNT, build).iter().enumerate() {
            let (mut good, mut bad) = (0.0f32, 0.0f32);
            for t in m.indices.chunks_exact(3) {
                let v: [&toaster_engine::types::Vertex; 3] = [0, 1, 2].map(|k| &m.vertices[t[k] as usize]);
                let p = v.map(|v| glam::Vec3::from_array(v.position));
                let n: glam::Vec3 = v.iter().map(|v| glam::Vec3::new(v.normal[0] as f32, v.normal[1] as f32, v.normal[2] as f32)).sum();
                let g = (p[1] - p[0]).cross(p[2] - p[0]);
                if g.length_squared() < 1e-14 {
                    continue;
                }
                // Two-sided foliage blades intentionally contain one flipped copy.
                if v[0].color[3] == toaster_engine::types::MAT_FOLIAGE || v[0].color[3] == toaster_engine::types::MAT_BARK {
                    continue;
                }
                if g.dot(n) > 0.0 { good += g.length() } else { bad += g.length() }
            }
            println!("winding {id:2}: {:.4}", bad / (good + bad).max(1e-9));
            assert!(bad <= good * 0.02, "mesh {id}: {bad} m2 inverted of {}", good + bad);
        }
    }
}
