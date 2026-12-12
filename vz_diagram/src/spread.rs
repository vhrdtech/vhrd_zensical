//! Captions spread along a line: each as near its item as it can be, in order, a gap apart, within bounds

/// Centres for items of `sizes`, in the order given, as near `wants` as they can be (least squares), at least `gap`
/// apart and inside `bounds`; `None` when they do not fit
pub(crate) fn spread(
    wants: &[f64],
    sizes: &[f64],
    gap: f64,
    bounds: (f64, f64),
) -> Option<Vec<f64>> {
    assert_eq!(wants.len(), sizes.len(), "one size per item");
    let (Some(first), Some(last)) = (sizes.first(), sizes.last()) else {
        return Some(Vec::new());
    };
    // each centre's least distance from the first one's
    let mut offsets = vec![0.0; sizes.len()];
    for i in 1..sizes.len() {
        offsets[i] = offsets[i - 1] + f64::midpoint(sizes[i - 1], sizes[i]) + gap;
    }
    let low = bounds.0 + first / 2.0;
    let high = bounds.1 - last / 2.0 - offsets[offsets.len() - 1];
    if low > high {
        return None;
    }
    // the first centre each item would allow, made non-decreasing by pooling adjacent violators
    let mut pools: Vec<(f64, usize)> = Vec::new();
    for (want, offset) in wants.iter().zip(&offsets) {
        pools.push((want - offset, 1));
        while let [.., (s0, n0), (s1, n1)] = pools.as_slice() {
            if s0 / *n0 as f64 <= s1 / *n1 as f64 {
                break;
            }
            let merged = (s0 + s1, n0 + n1);
            pools.truncate(pools.len() - 2);
            pools.push(merged);
        }
    }
    let starts = pools
        .iter()
        .flat_map(|(sum, n)| std::iter::repeat_n((sum / *n as f64).clamp(low, high), *n));
    Some(starts.zip(&offsets).map(|(s, o)| s + o).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_with_room_stay_where_they_want() {
        let at = spread(&[10.0, 50.0], &[10.0, 10.0], 4.0, (0.0, 100.0)).unwrap();
        assert_eq!(at, [10.0, 50.0]);
    }

    #[test]
    fn crowded_items_part_evenly_around_their_wants() {
        let at = spread(&[50.0, 50.0], &[10.0, 10.0], 4.0, (0.0, 100.0)).unwrap();
        assert_eq!(at, [43.0, 57.0]);
    }

    #[test]
    fn items_stay_inside_the_bounds() {
        let at = spread(&[0.0, 2.0], &[10.0, 10.0], 4.0, (0.0, 100.0)).unwrap();
        assert_eq!(at, [5.0, 19.0]);
        let at = spread(&[100.0], &[10.0], 4.0, (0.0, 100.0)).unwrap();
        assert_eq!(at, [95.0]);
    }

    #[test]
    fn items_that_do_not_fit_are_refused() {
        assert!(spread(&[5.0, 6.0], &[60.0, 60.0], 4.0, (0.0, 100.0)).is_none());
        assert_eq!(spread(&[], &[], 4.0, (0.0, 1.0)), Some(Vec::new()));
    }
}
