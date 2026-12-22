use crate::engine::types::MeshId;

#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WeaponKind {
    Pistol = 0,
    Smg = 1,
    AssaultRifle = 2,
    Flamethrower = 3,
    M249 = 4,
}

#[derive(Copy, Clone, Debug)]
pub struct WeaponStats {
    pub name: &'static str,
    pub cost: u32,
    pub mag: u32,
    pub fire_interval: f32,
    pub damage: f32,
    pub spread: f32,
    pub reload_time: f32,
    pub range: f32,
    pub shake: f32,
    pub is_flame: bool,
    pub visual_scale: [f32; 3],
    pub visual_color: [f32; 4],
}

impl WeaponKind {
    pub const ALL: [WeaponKind; 5] = [
        Self::Pistol,
        Self::Smg,
        Self::AssaultRifle,
        Self::Flamethrower,
        Self::M249,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Dedicated procedural model for this weapon.
    pub fn mesh(self) -> MeshId {
        match self {
            Self::Pistol => MeshId::WeaponPistol,
            Self::Smg => MeshId::WeaponSmg,
            Self::AssaultRifle => MeshId::WeaponRifle,
            Self::Flamethrower => MeshId::WeaponFlamer,
            Self::M249 => MeshId::WeaponM249,
        }
    }

    /// Muzzle `[y, z]` in weapon-local space (grip at origin, barrel along +Z).
    pub fn muzzle_local(self) -> [f32; 2] {
        match self {
            Self::Pistol => [0.035, 0.17],
            Self::Smg => [0.05, 0.46],
            Self::AssaultRifle => [0.065, 0.62],
            Self::Flamethrower => [0.03, 0.80],
            Self::M249 => [0.05, 0.78],
        }
    }

    /// Where the support palm touches the weapon.
    pub fn support_local(self) -> [f32; 3] {
        match self {
            Self::Pistol => [0.022, -0.060, 0.0],
            Self::Smg => [0.0, 0.020, 0.21],
            Self::AssaultRifle => [0.0, 0.035, 0.25],
            Self::Flamethrower => [0.0, -0.040, 0.30],
            Self::M249 => [0.0, 0.010, 0.28],
        }
    }

    pub fn stats(self) -> WeaponStats {
        match self {
            Self::Pistol => WeaponStats {
                name: "PISTOL",
                cost: 0,
                mag: 15,
                fire_interval: 0.21,
                damage: 28.0,
                spread: 0.022,
                reload_time: 0.95,
                range: 36.0,
                shake: 0.09,
                is_flame: false,
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
            },
            Self::Smg => WeaponStats {
                name: "SMG",
                cost: 100,
                mag: 35,
                fire_interval: 0.068,
                damage: 19.0,
                spread: 0.065,
                reload_time: 1.15,
                range: 34.0,
                shake: 0.08,
                is_flame: false,
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
            },
            Self::AssaultRifle => WeaponStats {
                name: "ASSAULT RIFLE",
                cost: 220,
                mag: 30,
                fire_interval: 0.105,
                damage: 34.0,
                spread: 0.032,
                reload_time: 1.35,
                range: 48.0,
                shake: 0.12,
                is_flame: false,
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
            },
            Self::Flamethrower => WeaponStats {
                name: "FLAMETHROWER",
                cost: 340,
                mag: 80,
                fire_interval: 0.048,
                damage: 16.0,
                spread: 0.12,
                reload_time: 1.85,
                range: 11.5,
                shake: 0.05,
                is_flame: true,
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
            },
            Self::M249 => WeaponStats {
                name: "M249 SAW",
                cost: 500,
                mag: 100,
                fire_interval: 0.072,
                damage: 38.0,
                spread: 0.058,
                reload_time: 2.25,
                range: 52.0,
                shake: 0.15,
                is_flame: false,
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Inventory {
    pub owned: [bool; 5],
    pub ammo: [u32; 5],
    pub active: WeaponKind,
}

impl Inventory {
    pub fn new() -> Self {
        let mut owned = [false; 5];
        owned[WeaponKind::Pistol.index()] = true;

        let mut ammo = [0u32; 5];
        for w in WeaponKind::ALL {
            ammo[w.index()] = w.stats().mag;
        }

        Self {
            owned,
            ammo,
            active: WeaponKind::Pistol,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn is_owned(&self, w: WeaponKind) -> bool {
        self.owned[w.index()]
    }

    pub fn unlock_and_equip(&mut self, w: WeaponKind) {
        let idx = w.index();
        self.owned[idx] = true;
        self.ammo[idx] = w.stats().mag;
        self.active = w;
    }

    pub fn equip(&mut self, w: WeaponKind) -> bool {
        if self.is_owned(w) {
            self.active = w;
            true
        } else {
            false
        }
    }

    pub fn active_stats(&self) -> WeaponStats {
        self.active.stats()
    }

    pub fn active_ammo(&self) -> u32 {
        self.ammo[self.active.index()]
    }

    pub fn consume_ammo(&mut self) -> bool {
        let idx = self.active.index();
        if self.ammo[idx] > 0 {
            self.ammo[idx] -= 1;
            true
        } else {
            false
        }
    }

    pub fn refill_active(&mut self) {
        let idx = self.active.index();
        self.ammo[idx] = self.active.stats().mag;
    }
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new()
    }
}
