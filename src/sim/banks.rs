//! T510, ordinary day without financial interventions, shocks or municipal
//! arrears. The caller supplies one closing snapshot and the previous risk.
//! This calculation does not change the ledger when an inspector is opened.

#[derive(Clone, Copy, Debug)]
pub(super) struct Exposure {
    pub mortgage: f64,
    pub consumer: f64,
    pub firm: f64,
    /// Principal of municipal securities, excluding the legacy loan.
    pub municipal: f64,
    /// Household liquid funds plus 35% of firms' cash.
    pub deposits: f64,
    /// Delinquency weighted by outstanding mortgage and consumer balances.
    pub household_default: f64,
    /// Default probability weighted by firm debt.
    pub firm_default: f64,
    /// Count of bank building roots.
    pub banks: usize,
    pub previous_risk: f64,
    /// The upstream supply network's exposure, before financial concentration.
    pub hidden_exposure: f64,
    pub municipal_refi: f64,
}

impl Default for Exposure {
    fn default() -> Self {
        Self {
            mortgage: 0.,
            consumer: 0.,
            firm: 0.,
            municipal: 0.,
            deposits: 0.,
            household_default: 0.,
            firm_default: 0.,
            banks: 0,
            previous_risk: 0.12, // T510 L107868
            hidden_exposure: 0.,
            municipal_refi: 0.,
        }
    }
}

// L107894–901. With no active policy changing shares, each column already
// totals one. Rows are commercial, cooperative, digital, public development,
// and private credit. Columns are mortgages, consumer, firm, city, deposits.
const ALLOCATION: [[f64; 5]; 5] = [
    [0.55, 0.45, 0.38, 0.42, 0.56],
    [0.18, 0.24, 0.10, 0.05, 0.15],
    [0.17, 0.22, 0.10, 0.03, 0.23],
    [0.10, 0.04, 0.17, 0.38, 0.06],
    [0.00, 0.05, 0.25, 0.12, 0.00],
];
const CAPITAL: [f64; 5] = [0.095, 0.11, 0.09, 0.13, 0.17];
const PRIVATE: usize = 4;

#[derive(Debug)]
struct Balance {
    assets: f64,
    capital: f64,
    liquidity: f64,
    run: f64,
}

pub(super) use crate::sim::fixed;

fn unit(value: f64) -> f64 {
    value.clamp(0., 1.)
}

fn balances(x: &Exposure) -> [Balance; 5] {
    let commercial = 0.36 + 0.08 * (x.banks.min(3) as f64 / 3.);
    let uninsured = [commercial, 0.12, 0.46, 0.05, 0.];
    std::array::from_fn(|i| {
        let [home, personal, business, city, deposit] = ALLOCATION[i];
        let loans =
            home * x.mortgage + personal * x.consumer + business * x.firm + city * x.municipal;
        let deposits = deposit * x.deposits;
        let equity = loans * CAPITAL[i];
        // Surplus deposits stay in reserves. A funding gap requires
        // wholesale borrowing, one quarter of which can be called.
        let reserves = (deposits * 0.10).max(deposits + equity - loans).max(0.);
        let assets = loans + reserves;
        let wholesale = (assets - deposits - equity).max(0.);
        let callable = deposits * uninsured[i] + wholesale * 0.25;
        let liquidity = if callable > 0. {
            (reserves / callable).clamp(0., 2.)
        } else {
            1.5
        };
        let run = uninsured[i] * (1. - unit(liquidity)) * 0.70 + 0.08 * x.previous_risk;

        // L107901 rounds assets and liabilities separately, then computes
        // equity from the reported values. Liquidity uses unrounded reserves.
        let assets = fixed(assets, 100.);
        let liabilities = fixed(deposits + wholesale, 100.);
        Balance {
            assets,
            capital: fixed(assets - liabilities, 100.),
            liquidity: fixed(liquidity, 10_000.),
            run: fixed(unit(run), 10_000.),
        }
    })
}

pub(super) fn nonperforming(inputs: Exposure) -> f64 {
    let housing = inputs.mortgage + inputs.consumer;
    // L107901 applies one borrower mix to all five books, even when their
    // individual portfolios differ. A missing debt class has zero defaults.
    let households = if housing > 0. {
        inputs.household_default
    } else {
        0.
    };
    let companies = if inputs.firm > 0. {
        inputs.firm_default
    } else {
        0.
    };
    fixed(unit(0.52 * companies + 0.34 * households), 10_000.)
}

pub(super) fn systemic_risk(inputs: Exposure) -> f64 {
    let rows = balances(&inputs);
    let housing = inputs.mortgage + inputs.consumer;
    let debt = housing + inputs.firm + inputs.municipal;
    let bad_loans = nonperforming(inputs);

    // L107927 weights reported metrics by assets. Only the capital ratio
    // and household share use their actual positive denominator below $1.
    let assets: f64 = rows.iter().map(|r| r.assets).sum();
    let base = assets.max(1.);
    let weighted =
        |metric: fn(&Balance) -> f64| rows.iter().map(|r| metric(r) * r.assets).sum::<f64>() / base;
    let capital = if assets > 0. {
        rows.iter().map(|r| r.capital).sum::<f64>() / assets
    } else {
        1.
    };
    let liquid = weighted(|r| r.liquidity.min(1.5));
    let runs = weighted(|r| r.run);
    let losses = rows.iter().map(|r| bad_loans * r.assets).sum::<f64>() / base;
    let largest = rows.iter().map(|r| r.assets / base).fold(0., f64::max);
    let private = rows[PRIVATE].assets / base;
    let hidden = unit(0.35 * largest + 0.35 * private + 0.30 * inputs.hidden_exposure);
    let home_share = if debt > 0. { unit(housing / debt) } else { 0. };
    let common = unit(
        0.35 * home_share
            + 0.25 * largest
            + 0.20 * hidden
            + 0.20 * (inputs.municipal / debt.max(1.)),
    );
    let risk = 0.24 * runs
        + 0.25 * losses
        + 0.16 * (1. - unit(capital / 0.12))
        + 0.12 * (1. - unit(liquid))
        + 0.13 * common
        + 0.10 * inputs.municipal_refi;
    fixed(unit(risk), 10_000.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t510_unfunded_city_and_deposit_surplus() {
        let mut x = Exposure {
            household_default: 1.,
            firm_default: 1.,
            ..Exposure::default()
        };
        assert_eq!(systemic_risk(x), 0.12);
        x.deposits = 1000.;
        assert_eq!(systemic_risk(x), 0.1856);
        let rows = balances(&x);
        assert_eq!(rows[0].assets, 560.);
        assert_eq!(rows[0].liquidity, 2.);
        assert_eq!(rows[PRIVATE].assets, 0.);
        assert!(rows.iter().all(|r| r.capital == 0.));
    }

    #[test]
    fn t510_five_books_round_independently_before_weighting() {
        for column in 0..5 {
            assert_eq!(ALLOCATION.iter().map(|row| row[column]).sum::<f64>(), 1.);
        }
        let mut x = Exposure {
            mortgage: 2300.,
            consumer: 700.,
            firm: 4200.,
            municipal: 312.,
            deposits: 3500.,
            household_default: 0.032,
            firm_default: 0.084,
            ..Exposure::default()
        };
        assert_eq!(systemic_risk(x), 0.2042);
        x.previous_risk = 0.217;
        x.hidden_exposure = 0.13;
        x.municipal_refi = 0.105;
        x.banks = 2;
        let rows = balances(&x);
        assert_eq!(
            rows.each_ref().map(|r| r.assets),
            [3503.04, 1070.10, 1054.86, 1111.56, 1122.44]
        );
        assert_eq!(
            rows.each_ref().map(|r| r.capital),
            [314.17, 111.94, 87.69, 141.77, 190.81]
        );
        assert_eq!(rows[0].liquidity, 0.1754);
        assert_eq!(rows[0].run, 0.2559);
        assert_eq!(systemic_risk(x), 0.2224);
        x.banks = 3;
        let saturated = systemic_risk(x);
        x.banks = usize::MAX;
        assert_eq!(systemic_risk(x), saturated);
    }

    #[test]
    fn t510_small_balances_keep_the_asset_floor_and_actual_debt_share() {
        assert_eq!(fixed(2.675, 100.), 2.67);
        assert_eq!(fixed(0.125, 100.), 0.13);
        let x = Exposure {
            mortgage: 0.345,
            consumer: 0.11,
            firm: 0.13,
            municipal: 0.31,
            deposits: 0.58,
            household_default: 0.07,
            firm_default: 0.128,
            banks: 3,
            ..Exposure::default()
        };
        assert_eq!(systemic_risk(x), 0.2076);
    }

    #[test]
    fn t510_new_district_deposits_affect_run_risk_without_changing_bad_debt() {
        // T793 closing statements for the first day after a second
        // residential district entered the credit survey.
        let mut x = Exposure {
            mortgage: 9125.86,
            consumer: 336.16,
            firm: 1505.49,
            deposits: 9647.762,
            firm_default: 0.0817015383695674,
            previous_risk: 0.2231,
            hidden_exposure: 0.5086,
            ..Exposure::default()
        };
        let books = balances(&x);
        assert_eq!(
            books.each_ref().map(|r| r.assets),
            [6282.86, 2018.60, 2378.82, 1239.85, 393.18]
        );
        assert_eq!(systemic_risk(x), 0.2226);
        x.deposits -= 4.29;
        assert_eq!(systemic_risk(x), 0.2227);
    }

    #[test]
    fn t510_debt_class_and_maturing_city_debt_change_exposure() {
        let city = Exposure {
            municipal: 1000.,
            ..Exposure::default()
        };
        assert_eq!(systemic_risk(city), 0.2016);
        assert_eq!(
            systemic_risk(Exposure {
                municipal_refi: 0.5,
                ..city
            }),
            0.2516
        );
        assert_eq!(
            systemic_risk(Exposure {
                mortgage: 1000.,
                ..Exposure::default()
            }),
            0.2678
        );
    }
}
