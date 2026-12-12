//! Levenshtein distance for long ASCII strings after trimming both ends.

use super::{common_bytes, Block};
use fearless_simd::prelude::*;

const MAX_EDITS: usize = 128;

pub(super) fn distance<S: Simd>(simd: S, a: &[u8], b: &[u8]) -> usize {
    let (rows, columns) = if a.len() >= b.len() { (a, b) } else { (b, a) };

    // Limit the extra work on unrelated strings. Each edit adds two diagonals.
    let limit = (columns.len() / 128).min(MAX_EDITS);
    if columns.len() >= 512 && rows.len() - columns.len() <= limit {
        if let Some(score) = bounded(simd, columns, rows, limit) {
            return score;
        }
    }

    four_blocks(rows, columns)
}

// Each entry holds the largest x reached on diagonal x - y, where x and y
// are offsets into a and b. MAX_EDITS shifts negative diagonals into range.
// The initial common prefix is empty. Search in increasing edit cost so
// the first path that reaches the end gives the exact distance.
fn bounded<S: Simd>(simd: S, a: &[u8], b: &[u8], limit: usize) -> Option<usize> {
    let mut reach = [0; 2 * MAX_EDITS + 1];
    let target = MAX_EDITS - (b.len() - a.len());

    for cost in 1..=limit {
        let mut left = 0;

        for k in MAX_EDITS - cost..=MAX_EDITS + cost {
            // Only one edit can reach either outer diagonal. Inside the
            // band, choose the best deletion, substitution or insertion.
            let mut x = if k == MAX_EDITS - cost {
                reach[k + 1]
            } else if k == MAX_EDITS + cost {
                left + 1
            } else {
                (left.max(reach[k]) + 1).max(reach[k + 1])
            };
            left = reach[k];

            let y = x + MAX_EDITS - k;
            if x < a.len() && y < b.len() && a[x] == b[y] {
                x += common_bytes::<_, false>(simd, &a[x..], &b[y..]);
            }

            reach[k] = x;
            if k == target && x >= a.len() {
                return Some(cost);
            }
        }
    }

    None
}

#[inline(always)]
fn step(block: &mut Block, masks: &[u64; 128], symbol: u8, edge: u8) -> u8 {
    let matches = masks[usize::from(symbol & 0x7f)];
    let (plus, minus, _) = block.advance(matches, u64::from(edge & 1), u64::from(edge >> 1));

    // Encode +1 and -1 in separate bits for the next block.
    ((plus >> 63) | ((minus >> 62) & 2)) as u8
}

fn four_blocks(rows: &[u8], columns: &[u8]) -> usize {
    debug_assert!(rows.is_ascii() && columns.is_ascii());
    debug_assert!(columns.len() >= 4);

    let mut edges = vec![1; columns.len()];
    let mut score = columns.len();

    for stripe in rows.chunks(4 * 64) {
        // Each set bit marks a row that matches the indexed ASCII byte.
        let mut masks = [[0u64; 128]; 4];
        for (table, chunk) in masks.iter_mut().zip(stripe.chunks(64)) {
            for (i, &symbol) in chunk.iter().enumerate() {
                table[usize::from(symbol & 0x7f)] |= 1 << i;
            }
        }

        // Stagger the blocks by one column. Start with 3, 2, 1 and 0
        // columns respectively, then finish the opposite triangle below.
        let mut blocks = [Block::INITIAL; 4];
        for k in 0..3 {
            for j in 0..3 - k {
                edges[j] = step(&mut blocks[k], &masks[k], columns[j], edges[j]);
            }
        }

        // Each block reads the preceding block's output from the previous
        // iteration. The four updates can run independently.
        let mut carry = [edges[2], edges[1], edges[0]];
        for (j, window) in columns.windows(4).enumerate() {
            let incoming = [edges[j + 3], carry[0], carry[1], carry[2]];
            for k in 0..3 {
                carry[k] = step(&mut blocks[k], &masks[k], window[3 - k], incoming[k]);
            }
            edges[j] = step(&mut blocks[3], &masks[3], window[0], incoming[3]);
        }

        let end = columns.len();
        edges[end - 3..].copy_from_slice(&[carry[2], carry[1], carry[0]]);
        for k in 1..4 {
            for j in end - k..end {
                edges[j] = step(&mut blocks[k], &masks[k], columns[j], edges[j]);
            }
        }

        // Ignore unused blocks and any padding in the final block.
        for (block, chunk) in blocks.iter().zip(stripe.chunks(64)) {
            block.add_to(&mut score, u64::MAX >> (64 - chunk.len()));
        }
    }

    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use fearless_simd::{dispatch, Level};

    #[test]
    fn search_limit() {
        let a = "a".repeat(16384);
        for edits in [MAX_EDITS, MAX_EDITS + 1] {
            let mut b = a.clone();
            for i in 0..edits {
                let pos = i * (a.len() - 1) / (edits - 1);
                b.replace_range(pos..=pos, "b");
            }

            let result = dispatch!(Level::new(), simd => bounded(simd, a.as_bytes(), b.as_bytes(), MAX_EDITS));
            assert_eq!(result, (edits <= MAX_EDITS).then_some(edits));
        }
    }
}
