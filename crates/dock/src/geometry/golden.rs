//! Reads `golden/` (beside this crate): lines of `<what> <numbers…>` that
//! `extension/tests/dock-process-golden-make.ts` computed with the
//! extension's own TypeScript.

/// One golden line: its name (the words before the numbers) and numbers.
pub struct Line {
    pub what: String,
    pub v: Vec<f64>,
    pub text: &'static str,
}

/// Every line of `file`.
pub fn lines(file: &'static str) -> Vec<Line> {
    file.lines()
        .map(|text| {
            let (words, numbers): (Vec<&str>, Vec<&str>) =
                text.split(' ').partition(|w| w.parse::<f64>().is_err());
            let v = numbers
                .iter()
                .map(|n| n.parse().unwrap_or(f64::NAN))
                .collect();
            Line {
                what: words.join(" "),
                v,
                text,
            }
        })
        .collect()
}

/// The value of constant `name` in `constants.txt`.
pub fn constant(name: &str) -> f64 {
    let all = lines(include_str!("../../golden/constants.txt"));
    let found = all.iter().find(|l| l.what == name);
    found.map_or_else(|| panic!("constants.txt has no {name}"), |l| l.v[0])
}

/// Asserts `got` matches the line's last `got.len()` numbers within `slack`.
pub fn check(line: &Line, got: &[f64], slack: f64) {
    assert!(line.v.len() >= got.len(), "{}: too few numbers", line.text);
    let want = &line.v[line.v.len() - got.len()..];
    let close = got.iter().zip(want).all(|(g, w)| (g - w).abs() <= slack);
    assert!(close, "{}\n  got {got:?}", line.text);
}
