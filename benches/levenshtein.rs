use divan::{black_box, Bencher};

fn main() {
    divan::main();
}

#[derive(Clone, Copy, Debug)]
enum Case {
    Short,
    Names,
    Ascii(usize),
    ScatteredEdits(usize),
    ShortUnicode,
    Unicode,
    Unequal,
    SharedEnds,
}

const CASES: &[Case] = &[
    Case::Short,
    Case::Names,
    Case::Ascii(16),
    Case::Ascii(64),
    Case::Ascii(128),
    Case::Ascii(192),
    Case::Ascii(256),
    Case::Ascii(257),
    Case::Ascii(512),
    Case::Ascii(1024),
    Case::Ascii(4096),
    Case::ScatteredEdits(4),
    Case::ScatteredEdits(32),
    Case::ScatteredEdits(33),
    Case::ShortUnicode,
    Case::Unicode,
    Case::Unequal,
    Case::SharedEnds,
];

impl Case {
    fn inputs(self) -> (String, String) {
        match self {
            Self::Short => ("kitten".into(), "sitting".into()),
            Self::Names => (
                "Philosopher Friedrich Nietzsche".into(),
                "Philosopher Jean-Paul Sartre".into(),
            ),
            Self::Ascii(len) => {
                let repeat = |s: &str| s.chars().cycle().take(len).collect::<String>();
                (repeat("ACGTAGCT"), repeat("GCTACGTA"))
            }
            Self::ScatteredEdits(count) => {
                let a = "ACGTAGCT".repeat(512);
                let mut b = a.clone();

                // Change both ends so prefix and suffix trimming cannot skip any edits.
                for i in 0..count {
                    let pos = i * (a.len() - 1) / (count - 1);
                    b.replace_range(pos..=pos, "X");
                }

                (a, b)
            }
            Self::ShortUnicode => ("café".into(), "caffè".into()),
            Self::Unicode => ("öঙ香🦀".repeat(32), "香é🦀ঙ".repeat(32)),
            Self::Unequal => ("kitten".into(), "sitting".repeat(128)),
            Self::SharedEnds => {
                let end = "abcd".repeat(32);
                (format!("{end}kitten{end}"), format!("{end}sitting{end}"))
            }
        }
    }
}

#[divan::bench(args = CASES)]
fn strsim(bencher: Bencher, case: Case) {
    let (a, b) = case.inputs();

    bencher.bench(|| strsim::levenshtein(black_box(&a), black_box(&b)));
}

#[divan::bench(args = CASES)]
fn strsimd(bencher: Bencher, case: Case) {
    let (a, b) = case.inputs();

    bencher.bench(|| strsimd::levenshtein(black_box(&a), black_box(&b)));
}
