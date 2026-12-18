//! The area the specification asks for, computed directly in software: the
//! page shows it next to what the hardware writes.

/// `image` starts at the header: columns, rows, threshold, then the pixels row
/// by row. Bytes after the last pixel are ignored.
pub fn area(image: &[u8]) -> u16 {
    let [columns, rows, threshold, pixels @ ..] = image else {
        return 0;
    };
    let (columns, rows) = (usize::from(*columns), usize::from(*rows));
    let mut rows_seen = (usize::MAX, 0);
    let mut columns_seen = (usize::MAX, 0);
    for (i, &p) in pixels.iter().take(columns * rows).enumerate() {
        if p >= *threshold {
            let (r, c) = (i / columns, i % columns);
            rows_seen = (rows_seen.0.min(r), rows_seen.1.max(r));
            columns_seen = (columns_seen.0.min(c), columns_seen.1.max(c));
        }
    }
    if rows_seen.0 > rows_seen.1 {
        return 0;
    }
    ((rows_seen.1 - rows_seen.0 + 1) * (columns_seen.1 - columns_seen.0 + 1)) as u16
}

#[cfg(test)]
mod tests {
    use super::area;

    #[test]
    fn empty_and_degenerate_images() {
        assert_eq!(area(&[]), 0);
        assert_eq!(area(&[0, 5, 10]), 0);
        assert_eq!(area(&[5, 0, 10]), 0);
        assert_eq!(area(&[2, 2, 9, 1, 1, 1, 1]), 0);
    }

    #[test]
    fn threshold_zero_takes_the_whole_image() {
        assert_eq!(area(&[3, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), 12);
    }

    #[test]
    fn ignores_the_byte_after_the_image() {
        let mut image = vec![4, 3, 50];
        image.extend([0; 12]);
        image.push(255);
        assert_eq!(area(&image), 0);
    }

    #[test]
    fn rectangle_between_two_corners() {
        // 4 x 3, pixels at (row 0, column 1) and (row 2, column 3).
        let image = [4, 3, 10, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 10];
        assert_eq!(area(&image), 3 * 3);
    }
}
