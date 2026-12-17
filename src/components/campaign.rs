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
