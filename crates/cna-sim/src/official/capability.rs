//! L21 / R79 §6: capability expenditure and persistent cohesion.
//! Standalone accounting, not yet connected to automatic orders. See
//! docs/rules/adjudications/ADJ-ERR.md for the fractional DP interpretation.
//! Callers supply source-resolved costs, not client-provided expenditure. The
//! same account is used during both players' portions of an Operations Stage.
use super::reducer::Unavailable;
use crate::contract::route::Points;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// Signed, exact cohesion: fractional CP expenditure must not disappear when
/// it exceeds CPA. Morale rounding belongs to the particular combat rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cohesion {
    pub numerator: i32,
    pub denominator: NonZeroU32,
}

impl Cohesion {
    pub fn whole(value: i32) -> Self {
        Self {
            numerator: value,
            denominator: NonZeroU32::MIN,
        }
    }

    fn plus(self, numerator: i128, denominator: u128) -> Result<Self, Unavailable> {
        let n = i128::from(self.numerator) * denominator as i128
            + numerator * i128::from(self.denominator.get());
        let d = u128::from(self.denominator.get()) * denominator;
        let gcd = gcd(n.unsigned_abs(), d);
        Ok(Self {
            numerator: i32::try_from(n / gcd as i128).map_err(|_| Unavailable)?,
            denominator: NonZeroU32::new(u32::try_from(d / gcd).map_err(|_| Unavailable)?)
                .ok_or(Unavailable)?,
        })
    }

    /// §6.26 also prohibits defense; adjacency/surrender is resolved by the
    /// movement/combat caller. Refuelling and supply consumption remain allowed.
    pub fn can_fight_or_move(self) -> bool {
        i64::from(self.numerator) > -26 * i64::from(self.denominator.get())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capability {
    pub spent: Points,
    pub cohesion: Cohesion,
    /// Both undergoing and conducting training exclude idle recovery (§6.24).
    pub trained_this_stage: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Movement,
    Combat,
    Other,
}

impl Capability {
    pub fn new(cohesion: Cohesion) -> Result<Self, Unavailable> {
        if i64::from(cohesion.numerator) > 10 * i64::from(cohesion.denominator.get()) {
            return Err(Unavailable);
        }
        Ok(Self {
            spent: Points {
                numerator: 0,
                denominator: NonZeroU32::MIN,
            },
            cohesion,
            trained_this_stage: false,
        })
    }

    /// Charge one action and immediately apply only the newly incurred excess
    /// (§6.21–.22). Legality is checked before the charge, so a single action may
    /// take cohesion past −26. A rejected charge leaves the account unchanged.
    /// `cpa` is the current effective allowance (including motorization/parent
    /// formation rules); a zero-CPA gun gets ten for nonmovement (§6.11).
    pub fn spend(&mut self, cpa: u16, cost: Points, activity: Activity) -> Result<(), Unavailable> {
        if (activity == Activity::Movement && cpa == 0)
            || (activity != Activity::Other && !self.cohesion.can_fight_or_move())
        {
            return Err(Unavailable);
        }
        let allowance = u128::from(if cpa == 0 { 10 } else { cpa });
        let old_n = u128::from(self.spent.numerator);
        let old_d = u128::from(self.spent.denominator.get());
        let cost_d = u128::from(cost.denominator.get());
        let n = old_n * cost_d + u128::from(cost.numerator) * old_d;
        let d = old_d * cost_d;
        let prior_excess = old_n.saturating_sub(allowance * old_d) * cost_d;
        let new_excess = n.saturating_sub(allowance * d) - prior_excess;
        let cohesion = self.cohesion.plus(-(new_excess as i128), d)?;
        let divisor = gcd(n, d);
        let spent = Points {
            numerator: u32::try_from(n / divisor).map_err(|_| Unavailable)?,
            denominator: NonZeroU32::new(u32::try_from(d / divisor).map_err(|_| Unavailable)?)
                .ok_or(Unavailable)?,
        };
        self.spent = spent;
        self.cohesion = cohesion;
        Ok(())
    }

    /// §6.21 / .24: losses of at least 30% earn three DP; a victorious
    /// participant earns three RP only when the defense vacates as a direct
    /// result of Close Assault, not reaction or Retreat Before Assault.
    /// The combat resolver supplies these facts, never a player result form.
    pub fn close_assault_result(
        &mut self,
        lost: Points,
        before: Points,
        victorious_vacated: bool,
    ) -> Result<(), Unavailable> {
        let lost_n = u128::from(lost.numerator) * u128::from(before.denominator.get());
        let before = u128::from(before.numerator) * u128::from(lost.denominator.get());
        if before == 0 || lost_n > before {
            return Err(Unavailable);
        }
        let change = i128::from(victorious_vacated) * 3 - i128::from(lost_n * 10 >= before * 3) * 3;
        let cohesion = self.cohesion.plus(change, 1)?;
        self.cohesion =
            if i64::from(cohesion.numerator) > 10 * i64::from(cohesion.denominator.get()) {
                Cohesion::whole(10)
            } else {
                cohesion
            };
        Ok(())
    }

    /// Exactly once after BOTH player portions (§6.14/.16/.24). Never refresh
    /// at the player hand-off. Positive cohesion is preserved, not reset to zero.
    pub fn finish_stage(&mut self) -> Result<(), Unavailable> {
        if self.spent.numerator == 0 && !self.trained_this_stage && self.cohesion.numerator < 0 {
            let rested = self.cohesion.plus(5, 1)?;
            self.cohesion = if rested.numerator > 0 {
                Cohesion::whole(0)
            } else {
                rested
            };
        }
        self.spent = Points {
            numerator: 0,
            denominator: NonZeroU32::MIN,
        };
        self.trained_this_stage = false;
        Ok(())
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}
