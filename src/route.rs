//! Which way the line of a relationship runs. All numbers are canvas units.

use gpui_kit::{Bounds, Point, point};

/// How far a line runs straight out of a box, at least.
const STUB: f32 = 24.;
/// How far the upright part of a line stands from the "one" side.
const TRUNK: f32 = 26.;

/// The corners of a line from the row at the height `ay` of `a` to the one at `by` of `b`.
///
/// `a` is the "one" side of a pair from `layout::pairs`. The upright part stands next to it, so
/// that all lines to one entity share a trunk. Lines may cross entities that are in between.
pub fn route(a: Bounds<f32>, ay: f32, b: Bounds<f32>, by: f32) -> Vec<Point<f32>> {
    let path = if a.right() + 2. * STUB <= b.left() {
        let trunk = a.right() + TRUNK;
        vec![point(a.right(), ay), point(trunk, ay), point(trunk, by), point(b.left(), by)]
    } else if b.right() + 2. * STUB <= a.left() {
        let trunk = a.left() - TRUNK;
        vec![point(a.left(), ay), point(trunk, ay), point(trunk, by), point(b.right(), by)]
    } else {
        // Side by side is not possible, so leave and return on the right.
        let outside = a.right().max(b.right()) + STUB;
        vec![point(a.right(), ay), point(outside, ay), point(outside, by), point(b.right(), by)]
    };
    if ay == by && path[0].x != path[3].x { vec![path[0], path[3]] } else { path }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, Point, bounds, point, size};

    use super::route;

    /// A box of 100 × 100.
    fn square(x: f32, y: f32) -> Bounds<f32> {
        bounds(point(x, y), size(100., 100.))
    }

    fn corners<const N: usize>(corners: [(f32, f32); N]) -> Vec<Point<f32>> {
        corners.map(|(x, y)| point(x, y)).into()
    }

    #[test]
    fn leaves_and_enters_on_the_sides_that_face_each_other() {
        let a = square(0., 0.);
        let right = route(a, 20., square(200., 50.), 80.);
        assert_eq!(right, corners([(100., 20.), (126., 20.), (126., 80.), (200., 80.)]));
        let left = route(a, 20., square(-200., 50.), 80.);
        assert_eq!(left, corners([(0., 20.), (-26., 20.), (-26., 80.), (-100., 80.)]));
        let same_height = route(a, 60., square(200., 50.), 60.);
        assert_eq!(same_height, corners([(100., 60.), (200., 60.)]));
    }

    #[test]
    fn goes_around_the_right_where_there_is_no_room_between() {
        let a = square(0., 0.);
        let below = route(a, 20., square(30., 200.), 220.);
        assert_eq!(below, corners([(100., 20.), (154., 20.), (154., 220.), (130., 220.)]));
        // The first distance at which a line fits between the boxes is 48.
        assert_eq!(route(a, 20., square(147., 0.), 80.)[3], point(247., 80.));
        assert_eq!(route(a, 20., square(148., 0.), 80.)[3], point(148., 80.));
    }

    #[test]
    fn an_entity_related_to_itself_gets_a_loop() {
        let a = square(0., 0.);
        assert_eq!(route(a, 20., a, 80.), corners([(100., 20.), (124., 20.), (124., 80.), (100., 80.)]));
    }

    #[test]
    fn lines_to_one_entity_share_a_trunk() {
        let a = square(0., 0.);
        for side in [1., -1.] {
            let near = route(a, 20., square(200. * side, 50.), 80.);
            let far = route(a, 20., square(900. * side, 400.), 480.);
            assert_eq!((near[1].x, near[2].x), (far[1].x, far[2].x));
        }
    }
}
