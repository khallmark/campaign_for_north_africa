//! §15.79. Columns run from −11 or less through +17 or more.

#[derive(Debug)]
pub(super) struct Outcome {
    pub(super) differential: i64,
    pub(super) column: usize,
    pub(super) attacker_pct: u8,
    pub(super) defender_pct: u8,
    pub(super) retreat: u8,
    pub(super) engaged: bool,
    // §15.73d: the indicated side must roll separately for prisoners from its losses.
    pub(super) attacker_capture: bool,
    pub(super) defender_capture: bool,
    pub(super) overrun: bool,
}

const COLUMN_STARTS: [i64; 17] = [-10, -7, -5, -3, -2, -1, 0, 1, 2, 3, 4, 5, 7, 9, 11, 14, 17];
const PERCENT: [u8; 8] = [50, 40, 30, 25, 20, 15, 10, 5];

// Inclusive upper rolls in printed row order. Zero denotes a dash; rolls
// beyond the last applicable row inflict no loss.
#[rustfmt::skip]
const ATTACKER: [[u8; 18]; 8] = [
    [15,12,11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [24,16,14,11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [33,26,23,15,12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [36,34,32,23,16,12,11,11,11,11, 0, 0, 0, 0, 0, 0, 0, 0],
    [46,43,41,33,26,18,13,12,12,12,12,12,11, 0, 0, 0, 0, 0],
    [56,53,51,44,36,33,26,24,22,16,16,15,13,12,11, 0, 0, 0],
    [63,62,56,53,46,44,42,36,33,31,26,25,21,21,16,16,13,12],
    [66,65,63,61,56,54,52,51,46,44,42,41,35,33,31,26,21,16],
];

// The printed +2 defender column skips 34–36 between 10% and 5%.
// Treat these as 5%, preserving the printed 10% ceiling of 33 as at +1.
#[rustfmt::skip]
const DEFENDER: [[u8; 18]; 8] = [
    [ 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,13,16],
    [ 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,11,12,13,25,26],
    [ 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,11,14,16,22,33,36],
    [ 0, 0, 0, 0, 0, 0, 0, 0, 0,11,11,12,14,22,26,33,43,46],
    [ 0, 0, 0, 0, 0,11,11,12,13,13,14,16,23,31,41,46,55,56],
    [ 0, 0, 0,11,13,13,16,23,22,23,25,33,36,45,56,62,63,63],
    [11,11,13,15,21,23,26,32,33,33,42,45,54,61,63,64,64,65],
    [16,23,26,31,41,44,46,51,51,52,54,56,62,64,65,65,66,66],
];

fn dice_sum(roll: u8) -> Result<u8, &'static str> {
    match (roll / 10, roll % 10) {
        (a @ 1..=6, b @ 1..=6) => Ok(a + b),
        _ => Err("Enter two sequential assault dice, each from 1 to 6."),
    }
}

pub(super) fn column(a_raw: u64, d_raw: u64, differential: i64, shift: i8) -> usize {
    // §15.51 compares raw strengths, not the rounded differential.
    let superiority = if a_raw > d_raw && a_raw / 2 >= d_raw {
        2
    } else if d_raw > a_raw && d_raw / 2 >= a_raw {
        -2
    } else {
        0
    };
    let base = COLUMN_STARTS.partition_point(|&start| start <= differential);
    (base as i16 + i16::from(shift) + superiority).clamp(0, 17) as usize
}

pub(super) fn roll(
    differential: i64,
    column: usize,
    a_roll: u8,
    d_roll: u8,
) -> Result<Outcome, &'static str> {
    let a = dice_sum(a_roll)?;
    let d = dice_sum(d_roll)?;
    let percentage = |rows: &[[u8; 18]; 8], roll| {
        rows.iter()
            .position(|row| roll <= row[column])
            .map_or(0, |i| PERCENT[i])
    };

    let retreat = match (column, d) {
        (15, 11) | (16..=17, 12) => 3,
        (10..=11, 11) | (12..=13, 5) | (14, 8) | (15, 12) | (16, 8 | 10) | (17, 10) => 2,
        (4, 10)
        | (5, 9)
        | (6, 8)
        | (7, 5..=6)
        | (8, 4..=6)
        | (9, 5..=7)
        | (10, 4..=7)
        | (11, 3..=7)
        | (12, 7 | 9)
        | (13, 7..=9 | 12)
        | (14, 4..=7 | 12)
        | (15, 3..=4 | 6..=9)
        | (16, 2 | 5..=7 | 9 | 11)
        | (17, 2..=9 | 11) => 1,
        _ => 0,
    };
    let engaged = retreat == 0
        && match column {
            0 | 6 | 13 => a >= 10,
            1 | 5 => matches!(a, 10..=11),
            2 | 4 => a >= 11,
            3 => a == 12,
            7 | 12 => matches!(a, 9..=10 | 12),
            8 | 14 => matches!(a, 9..=11),
            9 => a >= 9,
            10 => matches!(a, 8..=10 | 12),
            11 => matches!(a, 8..=10),
            _ => false,
        };
    Ok(Outcome {
        differential,
        column,
        attacker_pct: percentage(&ATTACKER, a_roll),
        defender_pct: percentage(&DEFENDER, d_roll),
        retreat,
        engaged,
        attacker_capture: a <= [7, 6, 5, 4, 3, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0][column],
        defender_capture: d <= [0, 0, 0, 0, 0, 0, 0, 2, 2, 2, 3, 3, 4, 4, 5, 6, 7, 8][column],
        overrun: column >= 15,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{allocate, force::Strength, Arm, Unit};
    use super::*;

    fn resolve(a: u64, d: u64, shift: i8, ar: u8, dr: u8) -> Result<Outcome, &'static str> {
        let strength = |raw| Strength {
            raw,
            ..Default::default()
        };
        let diff = strength(a).effective(d) as i64 - strength(d).effective(a) as i64;
        roll(diff, column(a, d, diff, shift), ar, dr)
    }

    fn losses(toe: u16, rating: u16, pct: u8, round_up: bool) -> u16 {
        allocate(
            &[Unit {
                id: 1,
                toe,
                rating,
                arm: Arm::Infantry,
            }],
            pct,
            round_up,
        )[0]
    }

    #[test]
    fn raw_superiority_and_separate_dice_in_rule_examples() {
        let result = resolve(24, 12, 0, 34, 12).unwrap();
        assert_eq!((result.differential, result.column), (1, 10));
        assert_eq!((result.attacker_pct, result.defender_pct), (5, 20));
        assert!(!result.attacker_capture && result.defender_capture);
        assert_eq!(result.retreat, 0);
        assert!(!result.engaged);
        assert_eq!(resolve(12, 24, 1, 11, 66).unwrap().column, 5);
        assert_eq!(resolve(23, 12, 0, 11, 66).unwrap().column, 8);
    }

    #[test]
    fn differential_precedes_column_shifts() {
        assert_eq!(resolve(9, 4, 0, 11, 11).unwrap().differential, 5);
        assert_eq!(resolve(10, 4, 0, 11, 11).unwrap().differential, 1);
        let result = resolve(210, 110, 1, 66, 56).unwrap();
        assert_eq!((result.differential, result.column), (10, 15));
        assert!(result.overrun);
        assert_eq!(result.retreat, 3);
        assert_eq!(resolve(24, 12, 127, 11, 11).unwrap().column, 17);
        let left = resolve(12, 24, -128, 16, 66).unwrap();
        assert_eq!(left.column, 0);
        assert!(left.attacker_capture && !left.defender_capture);
    }

    #[test]
    fn retreat_cancels_engagement_even_with_no_losses() {
        let contact = resolve(10, 10, 3, 66, 66).unwrap();
        assert!(contact.engaged);
        let retreat = resolve(10, 10, 3, 66, 65).unwrap();
        assert_eq!((retreat.attacker_pct, retreat.defender_pct), (0, 0));
        assert_eq!(retreat.retreat, 2);
        assert!(!retreat.engaged);
    }

    #[test]
    fn corrected_defender_range_and_invalid_dice() {
        for (roll, pct) in [(33, 15), (34, 10), (45, 10), (46, 5)] {
            assert_eq!(resolve(10, 10, 4, 11, roll).unwrap().defender_pct, pct);
        }
        for roll in [0, 7, 10, 17, 60, 67, 71, 255] {
            assert!(resolve(10, 10, 0, roll, 11).is_err());
            assert!(resolve(10, 10, 0, 11, roll).is_err());
        }
    }

    #[test]
    fn raw_rounding_then_whole_toe() {
        assert_eq!(losses(7, 2, 15, false), 1);
        assert_eq!(losses(7, 2, 15, true), 2);
        assert_eq!(losses(7, 2, 10, false), 1);
        assert_eq!(losses(1, 2, 10, false), 0);
        assert_eq!(losses(1, 2, 10, true), 1);
        assert_eq!(losses(u16::MAX, u16::MAX, 50, true), 32768);
    }
}
