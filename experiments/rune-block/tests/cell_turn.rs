//! Check the display contract against a scripted clock, with no sleeps.
use bijou_rune::CellTurn;
use rune::el;
use std::cell::Cell;

// The closures model the cost of constructing each face, not GPU pixels.
// Check both are submitted only during the moving part of the transition.
fn faces(turn: &CellTurn, native: bool, reduced: bool) -> (bool, bool) {
    let cells = Cell::new(false);
    let widgets = Cell::new(false);
    let _ = turn.present(
        native,
        [9., 18.],
        reduced,
        || {
            cells.set(true);
            el()
        },
        || {
            widgets.set(true);
            el()
        },
    );
    (cells.get(), widgets.get())
}

#[test]
fn a_long_idle_before_a_switch_does_not_skip_the_wave() {
    for from in [false, true] {
        let mut turn = CellTurn::new(from);
        turn.advance_to(from, 0.);
        assert_eq!(faces(&turn, from, false), (!from, from));
        assert!(turn.advance_to(!from, 120.));
        assert_eq!(faces(&turn, !from, false), (true, true));
        assert!(turn.advance_to(!from, 120.48));
        assert!(turn.moving());
        assert!(turn.advance_to(!from, 121.));
        assert_eq!(faces(&turn, !from, false), (from, !from));
        assert!(!turn.advance_to(!from, 122.));
    }
}

#[test]
fn reversing_retraces_only_the_distance_already_travelled() {
    for from in [true, false] {
        for elapsed in [0.03, 0.33, 0.5, 0.9] {
            let mut turn = CellTurn::new(from);
            turn.advance_to(from, 0.);
            turn.advance_to(!from, 1.);
            turn.advance_to(from, 1. + elapsed);
            turn.advance_to(from, 1. + 2. * elapsed - 0.01);
            assert!(turn.moving(), "early snap at {elapsed}");
            turn.advance_to(from, 1. + 2. * elapsed + 0.01);
            assert_eq!(
                faces(&turn, from, false),
                (!from, from),
                "late at {elapsed}"
            );
        }
    }
}

#[test]
fn reduced_motion_builds_only_the_selected_face_during_a_turn() {
    for from in [true, false] {
        let mut turn = CellTurn::new(from);
        turn.advance_to(from, 0.);
        turn.advance_to(!from, 1.);
        turn.advance_to(!from, 1.4);
        assert!(turn.moving());
        assert_eq!(faces(&turn, !from, true), (from, !from));
    }
}
