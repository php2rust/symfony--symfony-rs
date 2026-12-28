//! Upstream: symfony/tui Tests/Style/PaddingTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::style::Padding;
use rstest::rstest;

#[rstest]
#[case::_1_element_all_sides(&[3], 3, 3, 3, 3)]
#[case::_2_elements_y_x(&[1, 2], 1, 2, 1, 2)]
#[case::_3_elements_top_x_bottom(&[1, 2, 3], 1, 2, 3, 2)]
#[case::_4_elements_top_right_bottom_left(&[1, 2, 3, 4], 1, 2, 3, 4)]
fn testFromArray(
    #[case] input: &[i64],
    #[case] top: i64,
    #[case] right: i64,
    #[case] bottom: i64,
    #[case] left: i64,
) {
    let padding = Padding::from_array(input).unwrap();

    assert_eq!(top, padding.top);
    assert_eq!(right, padding.right);
    assert_eq!(bottom, padding.bottom);
    assert_eq!(left, padding.left);
}

#[test]
fn testAll() {
    let padding = Padding::all(7);

    assert_eq!(7, padding.top);
    assert_eq!(7, padding.right);
    assert_eq!(7, padding.bottom);
    assert_eq!(7, padding.left);
}

#[test]
fn testXy() {
    let padding = Padding::xy(3, 1);

    assert_eq!(1, padding.top);
    assert_eq!(3, padding.right);
    assert_eq!(1, padding.bottom);
    assert_eq!(3, padding.left);
}

#[test]
fn testXyDefaultY() {
    let padding = Padding::xy(5, 0);

    assert_eq!(0, padding.top);
    assert_eq!(5, padding.right);
    assert_eq!(0, padding.bottom);
    assert_eq!(5, padding.left);
}

#[test]
fn testNegativeValuesClampedToZero() {
    let padding = Padding::new(-5, -3, -1, -2);

    assert_eq!(0, padding.top);
    assert_eq!(0, padding.right);
    assert_eq!(0, padding.bottom);
    assert_eq!(0, padding.left);
}

#[rstest]
#[case::empty_array(&[])]
#[case::_5_elements(&[1, 2, 3, 4, 5])]
fn testFromInvalidArray(#[case] input: &[i64]) {
    assert!(matches!(
        Padding::from_array(input),
        Err(Exception::InvalidArgument(_))
    ));
}
