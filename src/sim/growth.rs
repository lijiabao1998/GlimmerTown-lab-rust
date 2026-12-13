//! T509/T510 feed the previous surveys into residential growth (L93228).
//! A missing mobility census does not suppress a valid financial report.
pub(super) fn feedback(movement: Option<[f64; 5]>, credit: Option<[f64; 3]>) -> f64 {
    let migration = movement.filter(|v| v[0] > 0.).map_or(
        0.,
        |[pop, latent, capacity, wellbeing, pressure]| {
            let unmet = (latent / pop.max(1.) * 8.).clamp(0., 0.12);
            (unmet * capacity + (wellbeing - 0.55) * 0.05 - pressure * 0.07).clamp(-0.06, 0.14)
        },
    );
    let finance = credit.map_or(0., |[capacity, lock_in, gap]| {
        ((capacity - 0.5) * 0.035 - lock_in * 0.028 - gap * 0.012).clamp(-0.045, 0.045)
    });
    (migration + finance).clamp(-0.08, 0.18)
}

#[cfg(test)]
mod tests {
    use super::feedback;

    #[test]
    fn t509_no_people_keeps_credit_effect_and_both_limits_apply() {
        let poor = Some([0., 1., 1.]);
        assert_eq!(feedback(None, None), 0.);
        assert_eq!(feedback(Some([0., 1., 1., 1., 1.]), poor), -0.045);
        assert_eq!(feedback(Some([120., 0., 0., 0., 1.]), poor), -0.08);
        assert!(
            (feedback(Some([120., 50., 1., 1., 0.]), Some([1., 0., 0.])) - 0.1575).abs() < 1e-12
        );
        assert!((feedback(Some([800., 1., 0.8, 0.55, 0.]), None) - 0.008).abs() < 1e-12);
    }
}
