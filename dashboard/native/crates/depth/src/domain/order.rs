//! Depth order: far to near, so near dots paint over far ones.

/// Fills `order` with the indices of `depths`, farthest first. Reuses `order`'s buffer.
pub fn back_to_front(depths: &[f32], order: &mut Vec<u32>) {
    order.clear();
    order.extend(0..depths.len() as u32);
    order.sort_unstable_by(|&a, &b| depths[b as usize].total_cmp(&depths[a as usize]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farthest_first() {
        let mut order = Vec::new();
        back_to_front(&[3.0, 9.0, 1.0, 5.0], &mut order);
        assert_eq!(order, vec![1, 3, 0, 2]);
    }
}
