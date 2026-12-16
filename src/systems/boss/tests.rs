use super::*;

const ARENA: Arena = Arena {
    left: 0.,
    right: 800.,
    floor: 320.,
};
const ORIGIN: Vec2 = Vec2::new(480., 375.);
const PLAYER: Vec2 = Vec2::new(110., 350.);

fn fight(stage: Stage) -> Duel {
    Duel::new(stage, ARENA, ORIGIN, PLAYER)
}

fn step(duel: &mut Duel, ticks: u16) {
    for _ in 0..ticks {
        duel.advance(ORIGIN, PLAYER, duel.linked, false);
    }
}

fn strike(duel: &Duel) -> Strike {
    let Phase::Strike(s) = duel.phase else {
        panic!("expected a strike")
    };
    s
}

#[test]
fn every_opener_warns_then_exposes_a_solo_counter_window() {
    for stage in Stage::ALL {
        let mut duel = fight(stage);
        let warning = strike(&duel).warning;
        assert!(warning >= 36);
        for _ in 0..warning {
            assert!(!duel.vulnerable() && duel.active_area().is_none());
            step(&mut duel, 1);
        }
        assert!(duel.active_area().is_some());
        for _ in 0..240 {
            if duel.vulnerable() {
                break;
            }
            duel.advance(ORIGIN, PLAYER, false, false);
        }
        for _ in 0..30 {
            assert!(
                duel.vulnerable() && duel.active_area().is_none(),
                "{stage:?}"
            );
            step(&mut duel, 1);
        }

        // At half health every unlinked boss chains attacks, then opens again.
        duel.begin_round(ORIGIN, PLAYER, true);
        let mut strikes = 0;
        for _ in 0..360 {
            if duel.vulnerable() {
                break;
            }
            strikes += usize::from(duel.tick == strike(&duel).warning);
            duel.advance(ORIGIN, PLAYER, false, true);
        }
        assert!(strikes >= 2 && duel.vulnerable(), "{stage:?}");
    }
}

#[test]
fn coast_rush_locks_direction_and_adds_a_half_health_feint() {
    let mut duel = fight(Stage::DuskCoast);
    duel.begin_round(ORIGIN, PLAYER, true);
    assert_eq!(strike(&duel).warning, TELL + 18);
    for _ in 0..TELL + 18 + 23 {
        duel.advance(ORIGIN, Vec2::new(799., 350.), false, true);
    }
    assert_eq!(duel.active_area().unwrap().center().x, 56.);
}

#[test]
fn station_uses_one_lane_at_a_time_and_breaking_the_hive_interrupts_it() {
    let mut duel = fight(Stage::TidalStation);
    let upper = strike(&duel).area;
    step(&mut duel, 74);
    assert_eq!(strike(&duel).attack, Attack::Swarm);
    assert!(upper.intersect(strike(&duel).area).is_empty());
    duel.advance(ORIGIN, PLAYER, false, false);
    assert!(duel.vulnerable());
}

#[test]
fn canyon_locks_third_column_then_lands() {
    let mut duel = fight(Stage::RedCanyon);
    let left = strike(&duel).area.center().x;
    step(&mut duel, 46);
    assert!(left < ARENA.middle() && strike(&duel).area.center().x > ARENA.middle());
    step(&mut duel, 46);
    for _ in 0..TELL {
        duel.advance(ORIGIN, Vec2::ZERO, false, false);
    }
    assert_eq!(duel.active_area().unwrap().center().x, PLAYER.x);
    step(&mut duel, 24);
    assert!(duel.vulnerable());
    assert_eq!(duel.pose(ORIGIN).y, ARENA.floor + 36.);
}

#[test]
fn wind_seal_alternates_and_never_closes_both_drafts() {
    let mut duel = fight(Stage::SkyCityOfWinds);
    assert!(duel.wind_sealed(736.) && !duel.wind_sealed(64.));
    assert!(!duel.wind_sealed(-32.));
    step(&mut duel, 162 + RECOVERY);
    assert!(!duel.wind_sealed(736.) && duel.wind_sealed(64.));
    duel.advance(ORIGIN, PLAYER, false, false);
    assert!(!duel.wind_sealed(64.) && !duel.wind_sealed(736.));
}

#[test]
fn city_alternates_pursuit_and_early_recovery() {
    let mut duel = fight(Stage::MoonCity);
    step(&mut duel, 48);
    assert_eq!(strike(&duel).attack, Attack::Pursuit);
    step(&mut duel, 48 + RECOVERY);
    assert_eq!(strike(&duel).attack, Attack::Sweep);
    step(&mut duel, 48);
    assert!(duel.vulnerable());
}

#[test]
fn harbor_echo_repeats_the_locked_area_exactly_42_ticks_later() {
    let mut duel = fight(Stage::InvertedHarbor);
    duel.advance(ORIGIN, PLAYER, false, false);
    step(&mut duel, RECOVERY + TELL);
    let locked = duel.active_area().unwrap();
    for _ in 0..42 {
        duel.advance(ORIGIN, Vec2::new(740., 446.), false, false);
    }
    assert_eq!(strike(&duel).attack, Attack::Echo);
    assert_eq!(duel.active_area(), Some(locked));
    step(&mut duel, 8);
    assert!(duel.vulnerable());
}
