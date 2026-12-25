//! The same addresses as the Python and JavaScript versions in `tools/`.

use constraint_theory_core::golden::Cell;

#[test]
fn other_languages_find_the_same_cells() {
    let lines = include_str!("data/golden_cells.csv").lines().skip(1);
    let mut n = 0;
    for line in lines {
        let f: Vec<i64> = line
            .rsplit_once(',')
            .unwrap()
            .0
            .split(',')
            .map(|s| s.parse().unwrap())
            .collect();
        let key: u64 = line.rsplit(',').next().unwrap().parse().unwrap();
        let cell = Cell::of([f[0], f[1], f[2]], f[3] as u32).unwrap();
        assert_eq!(cell.key(), key, "{line}");
        n += 1;
    }
    assert!(n > 500);
}
