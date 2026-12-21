//! Stable save identifiers are independent of filenames and the order of play.
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const BOSS_ARENA: i32 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    DuskCoast,
    TidalStation,
    RedCanyon,
    SkyCityOfWinds,
    MoonCity,
    InvertedHarbor,
}

pub struct StageSpec {
    pub title: &'static str,
    pub map: &'static str,
    pub vista: &'static str,
    pub hint: &'static str,
    pub boss: &'static str,
    pub support: Option<&'static str>,
    pub accent: Color,
}

impl Stage {
    pub const ALL: [Self; 6] = [
        Self::DuskCoast,
        Self::TidalStation,
        Self::RedCanyon,
        Self::SkyCityOfWinds,
        Self::MoonCity,
        Self::InvertedHarbor,
    ];

    pub fn number(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap() + 1
    }

    pub fn next(self) -> Option<Self> {
        Self::ALL.get(self.number()).copied()
    }

    pub fn opening(self) -> &'static str {
        match self {
            Self::DuskCoast => "A light blinks beyond the broken bridge.",
            Self::TidalStation => "Someone is tapping on the pipes.",
            Self::RedCanyon => "A wet rope hangs in the dry canyon.",
            Self::SkyCityOfWinds => "A bell rings with no one in the tower.",
            Self::MoonCity => "The last train is waiting for the tide.",
            Self::InvertedHarbor => "The lighthouse hangs below our feet.",
        }
    }

    pub fn spec(self) -> StageSpec {
        match self {
            Self::DuskCoast => StageSpec {
                title: "Dusk Coast",
                map: "levels/dusk_coast.ldtk",
                vista: "images/levels/dusk_coast.png",
                hint: "Hold Jump across long gaps. Climb back from the blue ledges.",
                boss: "Breakwater Knight",
                support: None,
                accent: Color::srgb_u8(255, 177, 104),
            },
            Self::TidalStation => StageSpec {
                title: "Tidal Station",
                map: "levels/tidal_station.ldtk",
                vista: "images/levels/tidal_station.png",
                hint: "Down + Jump drops through a catwalk. Watch for rising steam.",
                boss: "Tide Weaver",
                support: Some("Hive"),
                accent: Color::srgb_u8(112, 248, 231),
            },
            Self::RedCanyon => StageSpec {
                title: "Red Canyon",
                map: "levels/red_canyon.ldtk",
                vista: "images/levels/red_canyon.png",
                hint: "Jump toward a ledge to climb. The lower trail catches falls.",
                boss: "Sunfall",
                support: None,
                accent: Color::srgb_u8(255, 218, 111),
            },
            Self::SkyCityOfWinds => StageSpec {
                title: "Windheart",
                map: "levels/sky_city_of_winds.ldtk",
                vista: "images/levels/windheart.png",
                hint: "Release Left and Right. Hold Jump in a draft to rise.",
                boss: "Bell Tower Giant",
                support: Some("Wind Seal"),
                accent: Color::srgb_u8(169, 255, 224),
            },
            Self::MoonCity => StageSpec {
                title: "Moon City",
                map: "levels/moon_city.ldtk",
                vista: "images/levels/moon_city.png",
                hint: "Take the rooftops for an early strike or drop inside for cover.",
                boss: "Eclipse",
                support: None,
                accent: Color::srgb_u8(195, 180, 255),
            },
            Self::InvertedHarbor => StageSpec {
                title: "Inverted Harbor",
                map: "levels/inverted_harbor.ldtk",
                vista: "images/levels/inverted_harbor.png",
                hint: "Drop through bright reflections. Ride the drafts back up.",
                boss: "Undertow",
                support: Some("Tether"),
                accent: Color::srgb_u8(255, 140, 201),
            },
        }
    }
}

/// Only durable progress crosses a load. An unfinished fight restarts at the lantern.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignProgress {
    pub stage: Stage,
    pub checkpoint_id: i32,
    pub completed_arenas: BTreeSet<i32>,
}

/// Durable, per-run unlocks. Nothing about airborne state or active hitboxes is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    #[default]
    Dart,
    Wheel,
    Bell,
    Anchor,
}

impl Tool {
    pub const ALL: [Self; 4] = [Self::Dart, Self::Wheel, Self::Bell, Self::Anchor];
    pub fn name(self) -> &'static str {
        ["Dart", "Wheel", "Bell", "Anchor"][self as usize]
    }
    pub fn stage(self) -> usize {
        [1, 2, 4, 5][self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relic {
    Lens,
    Turbine,
    Eclipse,
    Feather,
    Ticket,
    Glass,
}
impl Relic {
    pub const ALL: [Self; 6] = [
        Self::Lens,
        Self::Turbine,
        Self::Eclipse,
        Self::Feather,
        Self::Ticket,
        Self::Glass,
    ];
    pub fn name(self) -> &'static str {
        [
            "Beacon lens",
            "Impeller",
            "Sun clasp",
            "Wind feather",
            "Last ticket",
            "Hourglass",
        ][self as usize]
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blessing {
    High,
    Low,
}

/// Serialized by name. Changing the route never changes a save's ability IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    Dart,
    Heavy,
    Chase,
    Rebound,
    Ranged,
    Projection,
    Climb,
    Release,
    Ultimate,
    Echo,
}

impl Skill {
    pub const ALL: [Self; 10] = [
        Self::Dart,
        Self::Heavy,
        Self::Chase,
        Self::Rebound,
        Self::Ranged,
        Self::Projection,
        Self::Climb,
        Self::Release,
        Self::Ultimate,
        Self::Echo,
    ];

    /// Bottom-up tile on the authored surface. Visited maps keep the same kit.
    pub fn site(self) -> (Stage, i32, i32) {
        use Stage::*;
        match self {
            Self::Dart => (DuskCoast, 8, 9),
            Self::Heavy => (DuskCoast, 54, 9),
            Self::Chase => (DuskCoast, 173, 10),
            Self::Rebound => (DuskCoast, 340, 10),
            Self::Ranged => (TidalStation, 18, 12),
            Self::Projection => (TidalStation, 517, 13),
            Self::Climb => (RedCanyon, 31, 11),
            Self::Release => (SkyCityOfWinds, 456, 17),
            Self::Ultimate => (MoonCity, 340, 13),
            Self::Echo => (InvertedHarbor, 54, 9),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Dart => "Dart & recall",
            Self::Heavy => "Heavy strike",
            Self::Chase => "Chase",
            Self::Rebound => "Rebound",
            Self::Ranged => "Ranged attack",
            Self::Projection => "Projection",
            Self::Climb => "Wall climb",
            Self::Release => "Overedge",
            Self::Ultimate => "Ultimate",
            Self::Echo => "Echo",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Voyage {
    pub id: i64,
    pub furthest: usize,
    pub main: Tool,
    pub spare: Option<Tool>,
    pub found: BTreeSet<Relic>,
    pub seals: BTreeSet<Relic>,
    pub worn: Vec<Relic>,
    pub lamps: [Option<i32>; 6],
    pub boon: Option<Blessing>,
    pub best_ticks: Option<u32>,
    /// None preserves the original controls and serialized bytes of old saves.
    /// Only a fresh campaign starts with an explicit, empty skill book.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub learned: Option<BTreeSet<Skill>>,
}
impl Voyage {
    pub fn knows(&self, skill: Skill) -> bool {
        self.learned
            .as_ref()
            .is_none_or(|book| book.contains(&skill))
    }
    pub fn next_skill(&self, stage: Stage) -> Option<Skill> {
        Skill::ALL
            .into_iter()
            .find(|s| s.site().0 == stage && !self.knows(*s))
    }
    /// Reproduce normal tool handoffs without reading a save or discovering
    /// any travel destinations. Optional relics are available to try on.
    pub fn practice(stage: Stage) -> Self {
        let mut kit = Self::default();
        for &stop in &Stage::ALL[..stage.number()] {
            kit.arrive(stop);
            kit.found.insert(Relic::ALL[stop.number() - 1]);
        }
        kit
    }

    pub fn arrive(&mut self, stage: Stage) {
        if let Some(book) = self.learned.as_mut() {
            book.extend(
                Skill::ALL
                    .into_iter()
                    .filter(|s| s.site().0.number() < stage.number()),
            );
        }
        let old = self.furthest;
        self.furthest = self.furthest.clamp(stage.number(), 6);
        if self.furthest > old && self.furthest >= 2 {
            let newest = Tool::ALL
                .into_iter()
                .rev()
                .find(|t| t.stage() <= self.furthest)
                .unwrap();
            if self.main != newest && newest.stage() > old {
                self.spare = Some(self.main);
                self.main = newest;
            }
        }
        if self.main.stage() > self.furthest {
            self.main = Tool::Dart;
        }
        self.spare = self
            .spare
            .filter(|w| w.stage() <= self.furthest && *w != self.main);
        self.worn.retain(|r| self.found.contains(r));
        self.worn.dedup();
        self.worn.truncate(self.slots());
    }
    pub fn slots(&self) -> usize {
        if self.furthest >= 4 { 2 } else { 1 }
    }
    pub fn wear(&mut self, r: Relic) {
        if !self.found.contains(&r) {
            return;
        }
        if self.worn.contains(&r) {
            self.worn.retain(|v| *v != r);
        } else {
            if self.worn.len() >= self.slots() {
                self.worn.remove(0);
            }
            self.worn.push(r);
        }
    }
    pub fn equip(&mut self, t: Tool, secondary: bool) {
        if t.stage() > self.furthest || self.furthest < 2 {
            return;
        }
        if secondary {
            if t == self.main {
                if let Some(prev) = self.spare {
                    self.main = prev;
                    self.spare = Some(t);
                }
            } else {
                self.spare = Some(t)
            }
        } else {
            if self.spare == Some(t) {
                self.spare = Some(self.main);
            }
            self.main = t;
        }
    }
}

impl Stage {
    pub fn folk(self) -> &'static str {
        [
            "images/levels/folk/coast.png",
            "images/levels/folk/pump.png",
            "images/levels/folk/canyon.png",
            "images/levels/folk/wind.png",
            "images/levels/folk/moon.png",
            "images/levels/folk/harbor.png",
        ][self.number() - 1]
    }
}
