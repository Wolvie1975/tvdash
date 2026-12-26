use tvdash_core::models::RgbaImage;

use super::*;

#[test]
fn section_shares_splits_by_size_and_handles_zeros() {
    assert_eq!(section_shares(&[1500, 500], 40), vec![30, 10]);
    assert_eq!(section_shares(&[100], 40), vec![40]);
    assert_eq!(section_shares(&[0, 0, 0], 40), vec![14, 13, 13]);
    assert_eq!(section_shares(&[1, 1, 1], 40), vec![14, 13, 13]);
    assert_eq!(section_shares(&[], 40), Vec::<usize>::new());
}

#[test]
fn box_mosaic_averages_blocks_and_matches_sizes() {
    // 4×2 image: left half red (200, 0, 0), right half blue (0, 0, 100).
    let mut pixels = Vec::new();
    for _y in 0..2 {
        for x in 0..4 {
            if x < 2 {
                pixels.extend_from_slice(&[200, 0, 0, 255]);
            } else {
                pixels.extend_from_slice(&[0, 0, 100, 255]);
            }
        }
    }
    let src = RgbaImage { width: 4, height: 2, pixels };
    let two = box_mosaic(&src, 2, 1);
    assert_eq!((two.width, two.height), (2, 1));
    assert_eq!(&two.pixels[0..4], &[200, 0, 0, 255]);
    assert_eq!(&two.pixels[4..8], &[0, 0, 100, 255]);

    let one = box_mosaic(&src, 1, 1);
    assert_eq!(&one.pixels[0..4], &[100, 0, 50, 255]);
}
