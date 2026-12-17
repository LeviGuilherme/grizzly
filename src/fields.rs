//! The ranges of private fields (IMP-013, R4 of
//! `specs/016-proofs-and-references`). A private integer field that is
//! compared with constants, or given a remainder by one, gets a candidate
//! range from zero to the largest of them. `bounds` assumes the candidates
//! where a field is read through a variable (`q.count`), and checks every
//! write: struct literals in functions and in module constants, assignments,
//! compound assignments, and `&` of the field, which may store anything. The
//! zero value is in every range by construction. A field with a write that
//! may leave its range is dropped, and the others are checked again, until
//! none is dropped. What is left holds everywhere: every value the field ever
//! has is zero or was written inside its range.
//!
//! Only the field's module can name it, so only its functions write it; the
//! pass reads every function of the program today, and stage 10, which
//! compiles modules on their own, gives it the module's functions alone.

use crate::bounds;
use crate::sigs::Sigs;
use crate::tast::TFn;
use std::collections::HashMap;

/// A field: the struct and the position of the field in it.
pub type FieldKey = (usize, usize);

/// The values each field may hold, both ends included.
pub type FieldRanges = HashMap<FieldKey, (i128, i128)>;

/// The proven ranges of the fields of a program.
pub fn prove(sigs: &Sigs, fns: &[TFn]) -> FieldRanges {
    fixed_point(bounds::candidates(sigs, fns), |r| {
        bounds::audit(sigs, fns, r)
    })
}

/// Drops the candidates `audit` finds a write against, until there is none.
pub fn fixed_point(
    mut ranges: FieldRanges,
    mut audit: impl FnMut(&FieldRanges) -> Vec<FieldKey>,
) -> FieldRanges {
    while !ranges.is_empty() {
        let failed = audit(&ranges);
        if failed.is_empty() {
            break;
        }
        for k in failed {
            ranges.remove(&k);
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranges(keys: &[(FieldKey, i128)]) -> FieldRanges {
        keys.iter().map(|&(k, hi)| (k, (0, hi))).collect()
    }

    #[test]
    fn every_write_inside_keeps_all() {
        let r = fixed_point(ranges(&[((0, 1), 8), ((0, 2), 7)]), |_| Vec::new());
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn a_write_outside_drops_only_its_field() {
        let r = fixed_point(ranges(&[((0, 1), 8), ((0, 2), 7)]), |r| {
            if r.contains_key(&(0, 2)) {
                vec![(0, 2)]
            } else {
                Vec::new()
            }
        });
        assert_eq!(r, ranges(&[((0, 1), 8)]));
    }

    #[test]
    fn a_field_proven_by_a_dropped_one_is_dropped_next() {
        // `b` stays inside only while `a` has its range.
        let mut rounds = 0;
        let r = fixed_point(ranges(&[((0, 0), 8), ((0, 1), 8)]), |r| {
            rounds += 1;
            let mut failed = Vec::new();
            if r.contains_key(&(0, 0)) {
                failed.push((0, 0));
            } else if r.contains_key(&(0, 1)) {
                failed.push((0, 1));
            }
            failed
        });
        assert!(r.is_empty());
        assert_eq!(rounds, 2);
    }

    #[test]
    fn nothing_to_check_asks_nothing() {
        let r = fixed_point(FieldRanges::new(), |_| panic!("no candidate to check"));
        assert!(r.is_empty());
    }
}
